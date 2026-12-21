//! The captures of a lambda or an anonymous object: what its body takes from the code around it.
//! A local of the enclosing code is captured by value, and so is the `this` of the enclosing class.
//! The captures are in the order kotlinc's `ClosureAnnotator` gives them: the values a body uses
//! itself, in the order they are first used, then the closures it includes (a nested lambda, an
//! anonymous object, a called local function, a member of an anonymous object), each in turn.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/ClosureAnnotator.kt:ClosureBuilder.buildClosure

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::classpath::Classpath;
use crate::fir::{
    Argument, Body, Capture, Expr, Lambda, Local, LocalId, LocalKind, Statement, ThisTarget,
};
use crate::names::ClassId;
use crate::symbols::{FunctionSymbol, Owner};
use crate::types::Type;

/// Whether a user inline function copies its crossinline parameter `index` into a closure of its body, so
/// the copy of the lambda argument holds the captured locals (row 15h243a1).
pub type CopyOracle<'r, 'a> = dyn Fn(&Rc<FunctionSymbol<'a>>, usize) -> bool + 'r;

/// Collects the captures of one lambda or anonymous object. The `own` class of an anonymous object
/// is its own `this`: a use of it is not a capture.
pub struct Captures<'l> {
    locals: &'l [Local],
    own: Option<ClassId>,
    declared: HashSet<LocalId>,
    declared_receivers: HashSet<u32>,
    uses: Vec<Capture>,
    /// The classes whose `this` the body uses (`None` through a closure of unknown class).
    this_classes: Vec<Option<ClassId>>,
    /// The closures this one includes, in the order they are met: their values follow the values
    /// this body uses itself.
    nested: Vec<Vec<Capture>>,
    /// The captures of the local functions declared before, by the checker's key: a call of one of
    /// them takes these values too.
    callees: &'l HashMap<u32, Vec<Capture>>,
    /// The local functions the body calls, directly or in the closures it includes, by the checker's
    /// key. A recursive call of a function still being checked has no closure in `callees` yet, so the
    /// lambda's captures lack the function's values; the lowering adds them from the function.
    calls: Vec<u32>,
}

impl<'l> Captures<'l> {
    /// The captures of a lambda, from its parameters and body.
    pub fn of_lambda(
        locals: &'l [Local],
        lambda: &Lambda<'_>,
        callees: &'l HashMap<u32, Vec<Capture>>,
    ) -> (Vec<Capture>, Vec<Option<ClassId>>, Vec<u32>) {
        let mut captures = Captures {
            locals,
            own: None,
            declared: HashSet::new(),
            declared_receivers: HashSet::from([lambda.key]),
            uses: Vec::new(),
            this_classes: Vec::new(),
            nested: Vec::new(),
            callees,
            calls: Vec::new(),
        };
        captures.declared.extend(lambda.parameters.iter().copied());
        captures.expr(&lambda.body);
        let this_classes = std::mem::take(&mut captures.this_classes);
        let mut calls = std::mem::take(&mut captures.calls);
        calls.sort_unstable();
        calls.dedup();
        (captures.finish(), this_classes, calls)
    }

    /// The captures of an anonymous object with the class `own`, from the bodies of its members.
    ///
    /// The first `direct` bodies (property initializers, `init` blocks, the superclass constructor
    /// call) are the class's own; each one after them is a member function, whose closure the
    /// class includes.
    pub fn of_members(
        locals: &'l [Local],
        own: ClassId,
        bodies: &[&Body<'_>],
        direct: usize,
        receivers: &[u32],
        callees: &'l HashMap<u32, Vec<Capture>>,
    ) -> Vec<Capture> {
        let mut captures = Captures {
            locals,
            own: Some(own.clone()),
            declared: HashSet::new(),
            declared_receivers: receivers.iter().copied().collect(),
            uses: Vec::new(),
            this_classes: Vec::new(),
            nested: Vec::new(),
            callees,
            calls: Vec::new(),
        };
        for (index, body) in bodies.iter().enumerate() {
            if index < direct {
                captures.body(body);
            } else {
                let mut member = Captures {
                    locals,
                    own: Some(own.clone()),
                    declared: HashSet::new(),
                    declared_receivers: receivers.iter().copied().collect(),
                    uses: Vec::new(),
                    this_classes: Vec::new(),
                    nested: Vec::new(),
                    callees,
                    calls: Vec::new(),
                };
                member.body(body);
                let calls = std::mem::take(&mut member.calls);
                let member = member.finish();
                captures.calls.extend(calls);
                captures.nested.push(member);
            }
        }
        captures.finish()
    }

    /// The captures of a local function, from its parameters and body. Its receiver, if it is an
    /// extension, is the receiver with the key.
    pub fn of_local(
        locals: &'l [Local],
        body: &Body<'_>,
        receiver: Option<u32>,
        callees: &'l HashMap<u32, Vec<Capture>>,
    ) -> Vec<Capture> {
        let mut captures = Captures {
            locals,
            own: None,
            declared: HashSet::new(),
            declared_receivers: receiver.into_iter().collect(),
            uses: Vec::new(),
            this_classes: Vec::new(),
            nested: Vec::new(),
            callees,
            calls: Vec::new(),
        };
        captures.body(body);
        captures.finish()
    }

    fn finish(mut self) -> Vec<Capture> {
        for group in std::mem::take(&mut self.nested) {
            for capture in group {
                self.include(&capture);
            }
        }
        let declared = self.declared;
        let declared_receivers = self.declared_receivers;
        self.uses
            .into_iter()
            .filter(|capture| match capture {
                Capture::Local { id, .. } => !declared.contains(id),
                Capture::Receiver { key, .. } => !declared_receivers.contains(key),
                Capture::This => true,
            })
            .collect()
    }

    fn receiver(&mut self, key: u32, ty: &Type) {
        if !self
            .uses
            .iter()
            .any(|capture| matches!(capture, Capture::Receiver { key: used, .. } if *used == key))
        {
            self.uses.push(Capture::Receiver {
                key,
                ty: ty.clone(),
            });
        }
    }

    /// A value of an included closure.
    fn include(&mut self, capture: &Capture) {
        match capture {
            Capture::Local { id, .. } => self.local(*id),
            Capture::Receiver { key, ty } => self.receiver(*key, ty),
            Capture::This => {
                if !self.this_classes.contains(&None) {
                    self.this_classes.push(None);
                }
                self.this_use();
            }
        }
    }

    /// A closure nested in this one: a lambda, or a local function's body.
    fn sub(&self) -> Captures<'l> {
        Captures {
            locals: self.locals,
            own: self.own.clone(),
            declared: HashSet::new(),
            declared_receivers: HashSet::new(),
            uses: Vec::new(),
            this_classes: Vec::new(),
            nested: Vec::new(),
            callees: self.callees,
            calls: Vec::new(),
        }
    }

    fn local(&mut self, id: LocalId) {
        if self
            .uses
            .iter()
            .any(|capture| matches!(capture, Capture::Local { id: used, .. } if *used == id))
        {
            return;
        }
        let (name, ty, shared) =
            self.locals
                .get(id as usize)
                .map_or((String::new(), Type::Error, false), |local| {
                    let shared = local.kind == LocalKind::Var && ref_cell(&local.ty).is_some();
                    (local.name.clone(), local.ty.clone(), shared)
                });
        self.uses.push(Capture::Local {
            id,
            name,
            ty,
            shared,
        });
    }

    fn this(&mut self, class: &ClassId) {
        if self.own.as_ref() != Some(class) {
            if !self.this_classes.iter().any(|c| c.as_ref() == Some(class)) {
                self.this_classes.push(Some(class.clone()));
            }
            self.this_use();
        }
    }

    fn this_use(&mut self) {
        if !self
            .uses
            .iter()
            .any(|capture| matches!(capture, Capture::This))
        {
            self.uses.push(Capture::This);
        }
    }

    fn declare(&mut self, id: LocalId) {
        self.declared.insert(id);
    }

    fn body(&mut self, body: &Body<'_>) {
        self.declared.extend(body.parameters.iter().copied());
        for default in body.defaults.iter().flatten() {
            self.expr(default);
        }
        if let Some(value) = &body.body {
            self.expr(value);
        }
    }

    fn argument(&mut self, argument: &Argument<'_>) {
        match argument {
            Argument::Value(value) => self.expr(value),
            Argument::Vararg(values, _) => {
                for (_, value) in values {
                    self.expr(value);
                }
            }
            Argument::Default => {}
        }
    }

    fn optional(&mut self, value: Option<&Expr<'_>>) {
        if let Some(value) = value {
            self.expr(value);
        }
    }

    fn statement(&mut self, statement: &Statement<'_>) {
        match statement {
            Statement::Expr(value) => self.expr(value),
            Statement::Local { id, value, .. } => {
                self.declare(*id);
                self.optional(value.as_ref());
            }
            Statement::DelegatedGetter { .. }
            | Statement::DelegatedSetter { .. }
            | Statement::LocalClass => {}
            Statement::Destructuring {
                temporary,
                value,
                components,
            } => {
                self.declare(*temporary);
                self.expr(value);
                for (id, component) in components {
                    self.declare(*id);
                    self.expr(component);
                }
            }
            Statement::While {
                condition, body, ..
            } => {
                self.expr(condition);
                self.expr(body);
            }
            Statement::DoWhile {
                body, condition, ..
            } => {
                self.expr(body);
                self.expr(condition);
            }
            Statement::For {
                variable,
                destructured,
                iterable,
                body,
                ..
            } => {
                self.declare(*variable);
                self.expr(iterable);
                for (id, component) in destructured {
                    self.declare(*id);
                    self.expr(component);
                }
                self.expr(body);
            }
            Statement::Function { id, body, .. } => {
                self.declare(*id);
                let mut local = self.sub();
                local.body(body);
                let calls = std::mem::take(&mut local.calls);
                let local = local.finish();
                self.calls.extend(calls);
                self.nested.push(local);
            }
        }
    }

    fn expr(&mut self, expr: &Expr<'_>) {
        match expr {
            Expr::Const { .. }
            | Expr::Object { .. }
            | Expr::EnumEntry { .. }
            | Expr::Break { .. }
            | Expr::Continue { .. } => {}
            Expr::Template { parts, .. } => {
                for part in parts {
                    self.expr(part);
                }
            }
            Expr::GetLocal { id, .. } => self.local(*id),
            Expr::SetLocal { id, value, .. } => {
                self.local(*id);
                self.expr(value);
            }
            Expr::This { target, ty, .. } => match target {
                ThisTarget::Class(class) => self.this(class),
                ThisTarget::Receiver(key) => self.receiver(*key, ty),
            },
            Expr::Super { class, .. } => self.this(class),
            Expr::Call {
                function,
                dispatch,
                extension,
                args,
                ..
            } => {
                self.optional(dispatch.as_deref());
                self.optional(extension.as_deref());
                for argument in args {
                    self.argument(argument);
                }
                // A call of a local function includes its closure.
                if let Owner::Local(key) = &function.owner {
                    self.calls.push(*key);
                }
                if let Owner::Local(key) = &function.owner
                    && let Some(callee) = self.callees.get(key)
                {
                    self.nested.push(callee.clone());
                }
            }
            // The captured locals of a local class's constructor call are reads of the locals (row 15u37d4d1d:
            // the superclass call of an anonymous object passes them, so the object captures them too).
            Expr::New { args, captured, .. } => {
                for value in captured {
                    self.expr(value);
                }
                for argument in args {
                    self.argument(argument);
                }
            }
            Expr::GetProperty {
                dispatch,
                extension,
                ..
            } => {
                self.optional(dispatch.as_deref());
                self.optional(extension.as_deref());
            }
            Expr::IsInitialized { dispatch, .. } => self.optional(dispatch.as_deref()),
            Expr::SetProperty {
                dispatch,
                extension,
                value,
                ..
            } => {
                self.optional(dispatch.as_deref());
                self.optional(extension.as_deref());
                self.expr(value);
            }
            Expr::SafeCompound {
                receiver, value, ..
            } => {
                self.expr(receiver);
                self.expr(value);
            }
            Expr::TypeOp { operand, .. } | Expr::NotNull { operand, .. } => self.expr(operand),
            Expr::ProvideDelegate { delegate, .. } => self.expr(delegate),
            Expr::Elvis { left, right, .. }
            | Expr::Equality { left, right, .. }
            | Expr::Comparison { left, right, .. }
            | Expr::And { left, right, .. }
            | Expr::Or { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expr::If {
                condition,
                then,
                otherwise,
                ..
            } => {
                self.expr(condition);
                self.expr(then);
                self.optional(otherwise.as_deref());
            }
            Expr::When {
                subject, branches, ..
            } => {
                if let Some((id, value)) = subject {
                    self.declare(*id);
                    self.expr(value);
                }
                for branch in branches {
                    for condition in &branch.conditions {
                        self.expr(condition);
                    }
                    self.expr(&branch.body);
                }
            }
            Expr::Try {
                body,
                catches,
                finally,
                ..
            } => {
                self.expr(body);
                for catch in catches {
                    self.declare(catch.parameter);
                    self.expr(&catch.body);
                }
                self.optional(finally.as_deref());
            }
            Expr::Throw { value, .. } => self.expr(value),
            Expr::Return { value, .. } => self.optional(value.as_deref()),
            Expr::Block { statements, .. } => {
                for statement in statements {
                    self.statement(statement);
                }
            }
            Expr::Lambda(lambda) => {
                let mut inner = self.sub();
                inner.declare_all(&lambda.parameters);
                inner.declared_receivers.insert(lambda.key);
                inner.expr(&lambda.body);
                for class in std::mem::take(&mut inner.this_classes) {
                    if !self.this_classes.contains(&class) {
                        self.this_classes.push(class);
                    }
                }
                let calls = std::mem::take(&mut inner.calls);
                let inner = inner.finish();
                self.calls.extend(calls);
                self.nested.push(inner);
            }
            Expr::CallableReference { bound, .. } | Expr::ClassLiteral { bound, .. } => {
                self.optional(bound.as_deref());
            }
            Expr::AnonymousObject { captures, .. } => {
                let included = captures
                    .iter()
                    .filter(|capture| !matches!(capture, Capture::This) || self.own.is_none())
                    .cloned()
                    .collect();
                self.nested.push(included);
            }
            Expr::IncDec { target, .. } | Expr::SafeIncDec { target, .. } => self.expr(target),
        }
    }

    fn declare_all(&mut self, ids: &[LocalId]) {
        self.declared.extend(ids.iter().copied());
    }
}

/// The writes of a body to a local that a non-inline closure of it captures. kotlinc keeps such a
/// `var` in a `Ref` cell that the closure and the code around it share; rmt passes the value, so
/// the write would be lost. Such a body is refused (row 15r44b).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SharedVariablesLowering.kt:collectSharedVariables
#[derive(Default)]
struct SharedWrites<'c, 'a> {
    /// The library of the module, which says which inline functions copy their lambda (row 15u21a1a).
    classpath: Option<&'c Classpath>,
    /// Whether a user inline function copies its crossinline parameter `index` into a closure of its body,
    /// so the copy of the lambda argument holds the captured locals (row 15h243a1).
    copies: Option<&'c CopyOracle<'c, 'a>>,
    /// Every write to a local, at any depth, with its line.
    writes: Vec<(LocalId, u32)>,
    /// The locals that a non-inline closure (a lambda, a local function, an anonymous object) takes.
    captured: HashSet<LocalId>,
    /// The locals read or written inside the body of an inlined lambda, and the ones declared there (row 15r44c1).
    inline_references: HashSet<LocalId>,
    inline_declared: HashSet<LocalId>,
    /// How many inlined lambda bodies the scan is in.
    inline_depth: usize,
    /// The locals that an anonymous object or a local function captures (row 15u40k1: not lowered for `lateinit`).
    object_captured: HashSet<LocalId>,
    /// How many suspend lambda bodies the scan is in (row 15u35f2b3b).
    suspend_depth: usize,
    /// The locals read inside an inlined lambda's body that is inside a suspend lambda's body.
    suspend_inline_references: HashSet<LocalId>,
}

/// Refuses a body whose non-inline closures capture a local that the body writes (row 15r44b).
/// Marks the `var`s of a body that a non-inline closure captures as shared, and refuses the writes
/// to a captured local whose kind is not lowered yet (row 15r44b, row 15r44g). A shared local is
/// kept in a `Ref` cell by the backend. An inline lambda's body is part of the code around it, so
/// its writes are not captures.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SharedVariablesLowering.kt:collectSharedVariables
pub fn refuse_shared_writes<'a>(
    body: &mut Body<'a>,
    classpath: &Classpath,
    copies: &CopyOracle<'_, 'a>,
) -> Result<(), String> {
    let mut scan = SharedWrites {
        classpath: Some(classpath),
        copies: Some(copies),
        ..SharedWrites::default()
    };
    for default in body.defaults.iter().flatten() {
        scan.expr(default);
    }
    if let Some(value) = &body.body {
        scan.expr(value);
    }
    // A `var` that an inlined lambda reads inside a suspend lambda's body is a shared local too (kotlinc boxes it in a
    // `Ref` cell, even though the lambda is inlined; row 15u35f2b3b). Derived from kotlinc 2.4.21 output (fixture
    // `seqref15u35f2b3b`); a local declared in that inlined body is not one.
    let suspended: Vec<LocalId> = scan
        .suspend_inline_references
        .difference(&scan.inline_declared)
        .copied()
        .collect();
    scan.captured.extend(suspended);
    // A `lateinit` local that a lambda captures is kept in a `Ref` cell with its check on each read (row 15u40k1).
    // One that an anonymous object or a local function captures (row 15u40k1b), or an inline lambda uses
    // (row 15u40k1a), is not lowered yet.
    let lateinit_refused = |id: &LocalId, row: &str| -> Result<(), String> {
        if body
            .locals
            .get(*id as usize)
            .is_some_and(|local| local.lateinit)
        {
            return Err(format!(
                "a lateinit local captured by an object or a local function, or used in an inline lambda, is not lowered yet ({row})"
            ));
        }
        Ok(())
    };
    for id in &scan.object_captured {
        lateinit_refused(id, "row 15u40k1b")?;
    }
    for id in &scan.inline_references {
        lateinit_refused(id, "row 15u40k1a")?;
    }
    for id in &scan.captured {
        if let Some(local) = body.locals.get_mut(*id as usize)
            && local.kind == LocalKind::Var
            && ref_cell(&local.ty).is_some()
        {
            local.shared = true;
        }
    }
    for id in scan.inline_references.difference(&scan.inline_declared) {
        if let Some(local) = body.locals.get_mut(*id as usize) {
            local.inline_referenced = true;
        }
    }
    scan.check(&body.locals)
}

/// Marks the shared locals of an accessor's expression (a getter or a setter body, whose locals are
/// the property's: `locals`), then refuses the writes that are not lowered (row 15r44b, row 15r44g).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SharedVariablesLowering.kt:collectSharedVariables
pub fn refuse_shared_writes_accessor<'a>(
    locals: &mut [Local],
    expr: &Expr<'a>,
    classpath: &Classpath,
    copies: &CopyOracle<'_, 'a>,
) -> Result<(), String> {
    let mut scan = SharedWrites {
        classpath: Some(classpath),
        copies: Some(copies),
        ..SharedWrites::default()
    };
    scan.expr(expr);
    for id in &scan.captured {
        if let Some(local) = locals.get_mut(*id as usize)
            && local.kind == LocalKind::Var
            && ref_cell(&local.ty).is_some()
        {
            local.shared = true;
        }
    }
    scan.check(locals)
}

/// The `Ref` cell that a captured `var` of this type is kept in: `IntRef`, `LongRef`, ... for a
/// primitive (`JvmSharedVariablesManager.kt:declareSharedVariable`, one cell per primitive type), and
/// `ObjectRef` for a reference type, a nullable primitive (boxed in its cell) and a type parameter.
/// `None` for `Unit` and `Nothing`, not lowered (row 15r44g1).
pub fn ref_cell(ty: &Type) -> Option<&'static str> {
    match ty {
        Type::Class { id, nullable, .. } => {
            if id.package == "kotlin" && matches!(id.relative.as_str(), "Unit" | "Nothing") {
                return None;
            }
            let primitive = id.package == "kotlin" && !*nullable;
            Some(match id.relative.as_str() {
                "Int" if primitive => "IntRef",
                "Long" if primitive => "LongRef",
                "Short" if primitive => "ShortRef",
                "Byte" if primitive => "ByteRef",
                "Char" if primitive => "CharRef",
                "Double" if primitive => "DoubleRef",
                "Float" if primitive => "FloatRef",
                "Boolean" if primitive => "BooleanRef",
                _ => "ObjectRef",
            })
        }
        // A type parameter's cell holds the value boxed (`ObjectRef`, `Object` element; row 15r44g1).
        Type::Param { .. } => Some("ObjectRef"),
        _ => None,
    }
}

/// Refuses the members of an anonymous object whose writes reach a local the object captures
/// (row 15r44b). The writes of the enclosing body are checked by `refuse_shared_writes`.
pub fn refuse_shared_member_writes<'a>(
    bodies: &[&Body<'a>],
    captures: &[Capture],
    classpath: &Classpath,
    copies: &CopyOracle<'_, 'a>,
) -> Result<(), String> {
    let mut scan = SharedWrites {
        classpath: Some(classpath),
        copies: Some(copies),
        ..SharedWrites::default()
    };
    for body in bodies {
        for default in body.defaults.iter().flatten() {
            scan.expr(default);
        }
        if let Some(value) = &body.body {
            scan.expr(value);
        }
    }
    // A shared local's cell is written through by its members (row 15r44g3), so only a local that is
    // not shared, whose kind is not lowered, is refused when a member writes it.
    for capture in captures {
        if let Capture::Local { id, shared, .. } = capture
            && !shared
        {
            scan.captured.insert(*id);
        }
    }
    scan.check(&[])
}

impl<'a> SharedWrites<'_, 'a> {
    /// Refuses a write to a captured local that is not a shared one (its kind is not lowered).
    fn check(&self, locals: &[Local]) -> Result<(), String> {
        match self.writes.iter().find(|(id, _)| {
            self.captured.contains(id)
                && !locals.get(*id as usize).is_some_and(|local| local.shared)
        }) {
            Some((_, line)) => Err(format!(
                "line {line}: a `var` captured by a non-inline closure and written is not lowered yet (row 15r44g1)"
            )),
            None => Ok(()),
        }
    }

    fn capture_locals(&mut self, captures: &[Capture]) {
        for capture in captures {
            if let Capture::Local { id, .. } = capture {
                self.captured.insert(*id);
            }
        }
    }

    /// The captures of a local function or an anonymous object: closures, as a lambda's are.
    fn capture_object_locals(&mut self, captures: &[Capture]) {
        self.capture_locals(captures);
        for capture in captures {
            if let Capture::Local { id, .. } = capture {
                self.object_captured.insert(*id);
            }
        }
    }

    fn argument(&mut self, argument: &Argument<'a>) {
        match argument {
            Argument::Value(value) => self.expr(value),
            Argument::Vararg(values, _) => {
                for (_, value) in values {
                    self.expr(value);
                }
            }
            Argument::Default => {}
        }
    }

    fn optional(&mut self, value: Option<&Expr<'a>>) {
        if let Some(value) = value {
            self.expr(value);
        }
    }

    fn statement(&mut self, statement: &Statement<'a>) {
        match statement {
            Statement::Expr(value) => self.expr(value),
            Statement::Local { id, value, .. } => {
                if self.inline_depth > 0 {
                    self.inline_declared.insert(*id);
                }
                self.optional(value.as_ref());
            }
            Statement::DelegatedGetter { .. }
            | Statement::DelegatedSetter { .. }
            | Statement::LocalClass => {}
            Statement::Destructuring {
                value, components, ..
            } => {
                self.expr(value);
                for (_, component) in components {
                    self.expr(component);
                }
            }
            Statement::While {
                condition, body, ..
            } => {
                self.expr(condition);
                self.expr(body);
            }
            Statement::DoWhile {
                body, condition, ..
            } => {
                self.expr(body);
                self.expr(condition);
            }
            Statement::For {
                iterable,
                destructured,
                body,
                ..
            } => {
                self.expr(iterable);
                for (_, component) in destructured {
                    self.expr(component);
                }
                self.expr(body);
            }
            Statement::Function { body, captures, .. } => {
                // A local function is a closure of the code around it.
                self.capture_object_locals(captures);
                for default in body.defaults.iter().flatten() {
                    self.expr(default);
                }
                self.optional(body.body.as_ref());
            }
        }
    }

    fn expr(&mut self, expr: &Expr<'a>) {
        match expr {
            Expr::GetLocal { id, .. } => self.reference(*id),
            Expr::Const { .. }
            | Expr::Object { .. }
            | Expr::EnumEntry { .. }
            | Expr::This { .. }
            | Expr::Super { .. }
            | Expr::Break { .. }
            | Expr::Continue { .. } => {}
            Expr::Template { parts, .. } => {
                for part in parts {
                    self.expr(part);
                }
            }
            Expr::SetLocal {
                id, value, line, ..
            } => {
                self.write(*id, *line);
                self.expr(value);
            }
            Expr::Call {
                function,
                dispatch,
                extension,
                args,
                ..
            } => {
                self.optional(dispatch.as_deref());
                self.optional(extension.as_deref());
                for (index, argument) in args.iter().enumerate() {
                    // A lambda passed to an inline parameter is inlined into this body (no closure).
                    let inlined = function.flags.inline
                        && function
                            .params
                            .get(index)
                            .is_some_and(|parameter| !parameter.noinline);
                    // A lambda that the inline function copies into an object of its own is a closure
                    // of the caller, which shares the `var`s it captures (row 15u21a1a).
                    // A user inline function's crossinline parameter that its body copies into a closure is
                    // copied the same way (row 15h243a1), read from its checked body.
                    let copied = self
                        .classpath
                        .is_some_and(|classpath| classpath.copies_lambda(function, index))
                        || (inlined
                            && matches!(argument, Argument::Value(Expr::Lambda(_)))
                            && self.copies.is_some_and(|copies| copies(function, index)));
                    match argument {
                        Argument::Value(Expr::Lambda(lambda)) if inlined && !copied => {
                            self.inline_depth += 1;
                            self.expr(&lambda.body);
                            self.inline_depth -= 1;
                        }
                        _ => self.argument(argument),
                    }
                }
            }
            // The captured locals of a local class's constructor call are reads of the locals (row 15u37d4d1d:
            // the superclass call of an anonymous object passes them, so the object captures them too).
            Expr::New { args, captured, .. } => {
                // A local class takes a local by its closure: a `var` it takes is a shared cell (row 15u37d3c).
                for value in captured {
                    if let Expr::GetLocal { id, .. } = value {
                        self.captured.insert(*id);
                    }
                    self.expr(value);
                }
                for argument in args {
                    self.argument(argument);
                }
            }
            Expr::GetProperty {
                dispatch,
                extension,
                ..
            } => {
                self.optional(dispatch.as_deref());
                self.optional(extension.as_deref());
            }
            Expr::IsInitialized { dispatch, .. } => self.optional(dispatch.as_deref()),
            Expr::SetProperty {
                dispatch,
                extension,
                value,
                ..
            } => {
                self.optional(dispatch.as_deref());
                self.optional(extension.as_deref());
                self.expr(value);
            }
            Expr::SafeCompound {
                receiver, value, ..
            } => {
                self.expr(receiver);
                self.expr(value);
            }
            Expr::TypeOp { operand, .. } | Expr::NotNull { operand, .. } => self.expr(operand),
            Expr::ProvideDelegate { delegate, .. } => self.expr(delegate),
            Expr::Elvis { left, right, .. }
            | Expr::Equality { left, right, .. }
            | Expr::Comparison { left, right, .. }
            | Expr::And { left, right, .. }
            | Expr::Or { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expr::If {
                condition,
                then,
                otherwise,
                ..
            } => {
                self.expr(condition);
                self.expr(then);
                self.optional(otherwise.as_deref());
            }
            Expr::When {
                subject, branches, ..
            } => {
                if let Some((_, value)) = subject {
                    self.expr(value);
                }
                for branch in branches {
                    for condition in &branch.conditions {
                        self.expr(condition);
                    }
                    self.expr(&branch.body);
                }
            }
            Expr::Try {
                body,
                catches,
                finally,
                ..
            } => {
                self.expr(body);
                for catch in catches {
                    self.expr(&catch.body);
                }
                self.optional(finally.as_deref());
            }
            Expr::Throw { value, .. } => self.expr(value),
            Expr::Return { value, .. } => self.optional(value.as_deref()),
            Expr::Block { statements, .. } => {
                for statement in statements {
                    self.statement(statement);
                }
            }
            Expr::Lambda(lambda) => {
                // A lambda that is not inlined is a closure of the code around it.
                self.capture_locals(&lambda.captures);
                let suspend = matches!(&lambda.ty, Type::Class { meta, .. } if meta.is_suspend());
                self.suspend_depth += usize::from(suspend);
                self.expr(&lambda.body);
                self.suspend_depth -= usize::from(suspend);
            }
            Expr::CallableReference { bound, .. } | Expr::ClassLiteral { bound, .. } => {
                self.optional(bound.as_deref());
            }
            Expr::AnonymousObject { captures, .. } => self.capture_object_locals(captures),
            Expr::IncDec { target, .. } => {
                if let Expr::GetLocal { id, line, .. } = target.as_ref() {
                    self.write(*id, *line);
                }
                self.expr(target);
            }
            Expr::SafeIncDec { target, .. } => self.expr(target),
        }
    }

    /// Records a write to a local, and whether it is inside an inlined lambda's body.
    fn write(&mut self, id: LocalId, line: u32) {
        self.writes.push((id, line));
        self.reference(id);
    }

    /// Records a reference to a local inside an inlined lambda's body.
    fn reference(&mut self, id: LocalId) {
        if self.inline_depth > 0 {
            self.inline_references.insert(id);
            if self.suspend_depth > 0 {
                self.suspend_inline_references.insert(id);
            }
        }
    }
}

/// Refuses an expression of a body whose non-inline closures capture a local that it writes (row
/// 15r44b): an accessor or a constructor body, checked in the code around it.
pub fn refuse_shared_writes_expr<'a>(
    expr: &Expr<'a>,
    classpath: &Classpath,
    copies: &CopyOracle<'_, 'a>,
) -> Result<(), String> {
    let mut scan = SharedWrites {
        classpath: Some(classpath),
        copies: Some(copies),
        ..SharedWrites::default()
    };
    scan.expr(expr);
    scan.check(&[])
}

/// The locals of a body that one of its non-inline closures captures: a lambda, an anonymous object or a
/// local function (row 15h243a1, the copy decision of a crossinline parameter).
pub fn closure_captured<'a>(
    body: &Body<'a>,
    classpath: &Classpath,
    copies: &CopyOracle<'_, 'a>,
) -> HashSet<LocalId> {
    let mut scan = SharedWrites {
        classpath: Some(classpath),
        copies: Some(copies),
        ..SharedWrites::default()
    };
    for default in body.defaults.iter().flatten() {
        scan.expr(default);
    }
    if let Some(value) = &body.body {
        scan.expr(value);
    }
    scan.captured
}
