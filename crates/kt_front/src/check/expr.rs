//! Checking expressions and statements.

use std::collections::HashMap;
use std::rc::Rc;

use kt_parse::ast;

use super::call::{Explicit, function_type_parts, retype};
use super::lookup;
use super::{Checker, FlowKey, LocalScope, Receiver, ReceiverValue, ReturnTarget, TowerElement};
use crate::captures::Captures;
use crate::fir::{
    Argument, Capture, Catch, ComparisonOperator, Constant, EqualityOperator, Expr, Lambda, Local,
    LocalId, LocalKind, PropertyTarget, Statement, ThisTarget, TypeOperator, WhenBranch,
};
use crate::names::ClassId;
use crate::relations::is_nothing;
use crate::resolve::Classifier;
use crate::session::{Session, substitute};
use crate::symbols::{ClassKind, ContractCondition, ContractReturn, FunctionSymbol, Origin, Owner};
use crate::types::{Type, TypeArg, TypeParamId, Variance, kotlin};

/// What a name in receiver position refers to: a value, a class (for its statics, nested classes,
/// companion and enum entries), or a package.
enum Qualifier<'a> {
    Value(Expr<'a>),
    Class(ClassId),
    Package(String),
}

impl<'s, 'a> Checker<'s, 'a> {
    pub fn local_type(&self, id: LocalId) -> Type {
        self.locals[id as usize].ty.clone()
    }

    /// The value a `val` local is known to hold (`known_null`), or `None` for a local a lambda being checked captures:
    /// kotlinc keeps the captured read's null test in the lambda's body (`val acc: Int? = 10` read in `map { acc?.plus(x) }`,
    /// and in a `val` lambda; derived from kotlinc output, probes `a`, `g`, `i`).
    pub fn known_local_null(&self, id: LocalId) -> Option<bool> {
        if (id as usize) < self.lambda_local_base {
            return None;
        }
        self.locals[id as usize].known_null
    }

    pub fn narrowed(&self, key: &FlowKey) -> Option<Type> {
        let (index, found) = self
            .flow
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, level)| level.get(key).map(|found| (index, found.clone())))?;
        if let FlowKey::Local(id) = key {
            for frame in self.loop_flows.borrow_mut().iter_mut() {
                if index < frame.depth && !frame.stored.contains(id) && !frame.early.contains(id) {
                    frame.early.push(*id);
                }
            }
        }
        Some(found)
    }

    /// Records that a local is stored (or declared) in every loop being checked.
    pub fn note_store(&self, id: LocalId) {
        for frame in self.loop_flows.borrow_mut().iter_mut() {
            frame.stored.insert(id);
        }
    }

    /// Starts the flow record of a loop: the flow levels pushed so far are those from before the loop. The facts of
    /// the locals the loop assigns are forgotten first, as the back edge changes them (kotlinc's
    /// `PreliminaryLoopVisitor`; row 15u36b).
    // Kotlin: compiler/fir/semantics/src/org/jetbrains/kotlin/fir/resolve/dfa/FirDataFlowAnalyzer.kt:enterWhileLoop
    pub fn enter_loop_flow(&mut self, assigned: &[String]) {
        for name in assigned {
            if let Some(id) = self.lookup_local(name) {
                self.forget_flow(&FlowKey::Local(id));
            }
        }
        self.loop_flows.borrow_mut().push(super::LoopFlow {
            depth: self.flow.len(),
            ..super::LoopFlow::default()
        });
    }

    /// Ends the flow record of a loop. A local the loop stores, read before the store with a flow from before the
    /// loop, is read with a value the back edge changes: kotlinc merges it at the loop head, rmt does not yet.
    // Derived from kotlinc output (probes `c1`, `c3`: `var acc: Int? = null` then `acc = (acc ?: 0) + 3` in a loop is
    // `aload; dup; ifnull` at each iteration, rmt folded the first read to `0`).
    pub fn leave_loop_flow(&self, line: u32) -> Result<(), String> {
        let frame = self.loop_flows.borrow_mut().pop();
        match frame {
            Some(frame) if frame.early.iter().any(|id| frame.stored.contains(id)) => Err(format!(
                "line {line}: a local that the loop assigns is read before the assignment with a value from before the loop (the back edge is not merged; not lowered yet, row 15u36b)"
            )),
            _ => Ok(()),
        }
    }

    /// A read of a local, with its smart cast if it has one.
    pub fn read_local(&self, id: LocalId, line: u32) -> Expr<'a> {
        let declared = self.local_type(id);
        // A local delegated property is read through its getter, called with the hidden `Lazy` (row 15u35a).
        let read = match self.delegated_getters.get(&id) {
            Some((function, delegate)) => Expr::Call {
                function: function.clone(),
                dispatch: None,
                extension: None,
                type_args: Vec::new(),
                args: vec![Argument::Value(Expr::GetLocal {
                    id: *delegate,
                    ty: self.local_type(*delegate),
                    line,
                })],
                safe: false,
                in_operator: false,
                ty: declared.clone(),
                line,
                end_line: line,
                site: 0,
            },
            None => Expr::GetLocal {
                id,
                ty: declared.clone(),
                line,
            },
        };
        match self.narrowed(&FlowKey::Local(id)) {
            Some(narrowed) if narrowed != declared && !is_nothing(&narrowed) => Expr::TypeOp {
                operator: TypeOperator::SmartCast,
                operand: Box::new(read),
                target: narrowed.clone(),
                ty: narrowed,
                line,
            },
            _ => read,
        }
    }

    /// A read of a stable value with the type a smart cast narrowed it to.
    fn with_smart_cast(&self, read: Expr<'a>) -> Expr<'a> {
        let Some(key) = flow_key(self.session, &read) else {
            return read;
        };
        match self.narrowed(&key) {
            Some(narrowed) if narrowed != read.ty() && !is_nothing(&narrowed) => {
                let line = read.line();
                Expr::TypeOp {
                    operator: TypeOperator::SmartCast,
                    operand: Box::new(read),
                    target: narrowed.clone(),
                    ty: narrowed,
                    line,
                }
            }
            _ => read,
        }
    }

    fn lookup_local(&self, name: &str) -> Option<LocalId> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.values.get(name).copied())
    }

    fn set_flow(&mut self, key: FlowKey, ty: Type) {
        if let Some(level) = self.flow.last_mut() {
            level.insert(key, ty);
        }
    }

    fn forget_flow(&mut self, key: &FlowKey) {
        for level in &mut self.flow {
            level.remove(key);
        }
    }

    /// Checks an expression, with the type the context expects if there is one.
    pub fn expr(
        &mut self,
        expr: &'a ast::Expr,
        expected: Option<&Type>,
    ) -> Result<Expr<'a>, String> {
        let line = expr.line();
        Ok(match expr {
            ast::Expr::Integer { text, line } => integer_literal(text, expected, *line, false),
            ast::Expr::Real { text, line } => {
                if text.ends_with('f') || text.ends_with('F') {
                    let value: f32 = text
                        .trim_end_matches(['f', 'F'])
                        .replace('_', "")
                        .parse()
                        .unwrap_or(0.0);
                    Expr::Const {
                        value: Constant::Float(value),
                        ty: Type::simple(kotlin("Float")),
                        line: *line,
                    }
                } else {
                    let value: f64 = text.replace('_', "").parse().unwrap_or(0.0);
                    Expr::Const {
                        value: Constant::Double(value),
                        ty: Type::simple(kotlin("Double")),
                        line: *line,
                    }
                }
            }
            ast::Expr::Char { value, line } => Expr::Const {
                value: Constant::Char(*value),
                ty: Type::simple(kotlin("Char")),
                line: *line,
            },
            ast::Expr::Boolean { value, line } => Expr::Const {
                value: Constant::Boolean(*value),
                ty: Type::boolean(),
                line: *line,
            },
            ast::Expr::Null { line } => Expr::Const {
                value: Constant::Null,
                ty: Type::nothing().with_nullable(true),
                line: *line,
            },
            ast::Expr::String { parts, line, .. } => {
                let mut checked = Vec::with_capacity(parts.len());
                for part in parts {
                    checked.push(match part {
                        ast::StringPart::Text(text) => Expr::Const {
                            value: Constant::String(text.clone()),
                            ty: Type::string(),
                            line: *line,
                        },
                        ast::StringPart::Expression(value) => self.expr(value, None)?,
                    });
                }
                if checked.len() == 1 && matches!(&checked[0], Expr::Const { .. }) {
                    checked.remove(0)
                } else if checked.is_empty() {
                    Expr::Const {
                        value: Constant::String(String::new()),
                        ty: Type::string(),
                        line: *line,
                    }
                } else {
                    Expr::Template {
                        parts: checked,
                        line: *line,
                    }
                }
            }
            ast::Expr::Name { name, line } => self.name(name, *line, expected)?,
            ast::Expr::This { label, line } => self.this(label.as_deref(), *line),
            ast::Expr::Super { line, ty, .. } => {
                let class = self
                    .enclosing_class()
                    .unwrap_or_else(|| ClassId::new("", "?"));
                let supertype = match ty {
                    Some(ty) => self.written_type(ty),
                    None => match self.session.class(&class)? {
                        Some(symbol) => {
                            let mut chosen =
                                symbol.supertypes.first().cloned().unwrap_or_else(Type::any);
                            for supertype in &symbol.supertypes {
                                if let Some(id) = supertype.class_id()
                                    && let Some(s) = self.session.class(id)?
                                    && s.kind != ClassKind::Interface
                                {
                                    chosen = supertype.clone();
                                }
                            }
                            chosen
                        }
                        None => Type::any(),
                    },
                };
                Expr::Super {
                    class,
                    ty: supertype,
                    line: *line,
                }
            }
            ast::Expr::Parenthesized(inner) => self.expr(inner, expected)?,
            ast::Expr::Call {
                callee,
                type_arguments,
                arguments,
                trailing_lambda,
                line,
                end_line,
                ..
            } => {
                let mut result = self.call(
                    callee,
                    type_arguments,
                    arguments,
                    trailing_lambda.as_deref(),
                    expected,
                    *line,
                )?;
                match &mut result {
                    Expr::Call { end_line: el, .. } | Expr::New { end_line: el, .. } => {
                        *el = *end_line;
                    }
                    _ => {}
                }
                result
            }
            ast::Expr::Index {
                receiver,
                indices,
                line,
            } => {
                // The `get` is on the line where its receiver chain starts (`(a ?: b)\n.f()[k]`).
                let start = leftmost_line(receiver);
                let receiver = self.expr(receiver, None)?;
                let line = if start != 0 { start } else { *line };
                self.operator_call(receiver, "get", indices.iter().collect(), expected, line)?
            }
            ast::Expr::Member {
                receiver,
                name,
                safe,
                line,
            } => self.member(receiver, name, *safe, expected, *line)?,
            ast::Expr::Prefix {
                operator,
                operand,
                line,
            } => self.prefix(operator, operand, expected, *line)?,
            ast::Expr::Postfix {
                operator,
                operand,
                line,
            } => match operator.as_str() {
                "!!" => {
                    let value = self.expr(
                        operand,
                        expected.map(|t| t.clone().with_nullable(true)).as_ref(),
                    )?;
                    let ty = value.ty().with_nullable(false);
                    if let Some(key) = flow_key(self.session, &value) {
                        self.set_flow(key, ty.clone());
                    }
                    // A `val` initialized with a non-null literal is not null: kotlinc writes no `!!` check on it
                    // (`val t: String? = "abc"; t!!.length`, `val k: Int? = 42; k!!`), it reads the local as the
                    // non-null type (derived from kotlinc output, probes `s1` and `ag1`).
                    if let Expr::GetLocal { id, .. } = &value
                        && self.known_local_null(*id) == Some(false)
                    {
                        Expr::TypeOp {
                            operator: crate::fir::TypeOperator::SmartCast,
                            operand: Box::new(value),
                            target: ty.clone(),
                            ty,
                            line: *line,
                        }
                    } else {
                        Expr::NotNull {
                            operand: Box::new(value),
                            ty,
                            line: *line,
                        }
                    }
                }
                _ => self.increment(operand, operator, false, *line)?,
            },
            ast::Expr::Binary {
                operator,
                left,
                right,
                line,
            } => match long_literal_arithmetic(expr, expected) {
                // An integer literal expression of an expected `Long` is a `Long` constant (kotlinc's integer literal type).
                Some(value) => Expr::Const {
                    value: Constant::Long(value as i64),
                    ty: Type::simple(kotlin("Long")),
                    line: *line,
                },
                None => self.binary(operator, left, right, expected, *line)?,
            },
            ast::Expr::Is {
                value,
                negated,
                ty,
                line,
            } => {
                let value = self.expr(value, None)?;
                let target = self.written_type(ty);
                let target = self.complete_star_arguments(&target, &value.ty())?;
                Expr::TypeOp {
                    operator: if *negated {
                        TypeOperator::NotIs
                    } else {
                        TypeOperator::Is
                    },
                    operand: Box::new(value),
                    target,
                    ty: Type::boolean(),
                    line: *line,
                }
            }
            ast::Expr::As {
                value,
                safe,
                ty,
                line,
            } => {
                let value = self.expr(value, None)?;
                let target = self.written_type(ty);
                let target = self.complete_star_arguments(&target, &value.ty())?;
                if !*safe && let Some(key) = flow_key(self.session, &value) {
                    self.set_flow(key, target.clone());
                }
                Expr::TypeOp {
                    operator: if *safe {
                        TypeOperator::SafeAs
                    } else {
                        TypeOperator::As
                    },
                    operand: Box::new(value),
                    target: target.clone(),
                    ty: if *safe {
                        target.with_nullable(true)
                    } else {
                        target
                    },
                    line: *line,
                }
            }
            ast::Expr::Lambda(lambda) => self.lambda(lambda, expected, lambda.label.clone())?,
            ast::Expr::AnonymousFunction(function) => {
                self.anonymous_function(function, expected)?
            }
            ast::Expr::Object {
                supertypes,
                body,
                line,
            } => {
                // An anonymous object in a property initializer reads the properties, not the
                // constructor parameters of the same names, as a lambda there does (derived from
                // kotlinc output: `open val multi = object : ... { ... location ... }` captures only
                // `this$0`).
                let hidden = self.hide_constructor_parameters();
                let object = self.object_expression(supertypes, body.as_ref(), *line);
                self.restore_scopes(hidden);
                object?
            }
            ast::Expr::If {
                condition,
                then,
                otherwise,
                line,
            } => self.if_expr(condition, then, otherwise.as_deref(), expected, *line)?,
            ast::Expr::When {
                subject,
                entries,
                line,
                end_line,
            } => self.when_expr(subject.as_deref(), entries, expected, *line, *end_line)?,
            ast::Expr::Try {
                body,
                catches,
                finally,
                line,
            } => {
                let mut end_line = body.end_line;
                let body = self.block(body, expected, false)?;
                let mut checked = Vec::new();
                let mut types = vec![body.ty()];
                for catch in catches {
                    self.scopes.push(LocalScope::default());
                    let ty = self.written_type(&catch.ty);
                    let parameter = self.declare_local(
                        &catch.name,
                        ty.clone(),
                        LocalKind::CatchParameter,
                        catch.line,
                    );
                    end_line = catch.body.end_line;
                    let body = self.block(&catch.body, expected, false)?;
                    types.push(body.ty());
                    self.scopes.pop();
                    checked.push(Catch {
                        parameter,
                        ty,
                        body,
                        line: catch.line,
                    });
                }
                let finally = match finally {
                    Some(block) => {
                        end_line = block.end_line;
                        Some(Box::new(self.block(block, Some(&Type::unit()), false)?))
                    }
                    None => None,
                };
                let ty = match expected {
                    Some(expected) if !matches!(expected, Type::Error) => expected.clone(),
                    _ => self.session.common_supertype(&types)?,
                };
                Expr::Try {
                    body: Box::new(body),
                    catches: checked,
                    finally,
                    ty,
                    line: *line,
                    end_line,
                }
            }
            ast::Expr::Throw { value, line } => {
                let value = self.expr(value, None)?;
                Expr::Throw {
                    value: Box::new(value),
                    line: *line,
                }
            }
            ast::Expr::Return { label, value, line } => {
                let index = match label {
                    Some(label) => self
                        .targets
                        .iter()
                        .rposition(|t| t.label.as_deref() == Some(label.as_str())),
                    None => {
                        // A plain `return` leaves the innermost function, not a lambda.
                        self.targets
                            .iter()
                            .rposition(|t| t.key != 0 && !self.lambda_keys_contains(t.key))
                    }
                };
                let Some(index) = index else {
                    self.error(*line, "`return` outside a function");
                    return Ok(Checker::error_expr(*line));
                };
                let target_key = self.targets[index].key;
                let expected = self.targets[index].expected.clone();
                let value = match value {
                    Some(value) => {
                        let checked = self.expr(value, expected.as_ref())?;
                        self.targets[index].returned.push(checked.ty());
                        Some(Box::new(checked))
                    }
                    None => {
                        self.targets[index].returned.push(Type::unit());
                        None
                    }
                };
                Expr::Return {
                    target: target_key,
                    value,
                    line: *line,
                }
            }
            ast::Expr::Break { label, line } | ast::Expr::Continue { label, line } => {
                let found = match label {
                    Some(label) => self
                        .loops
                        .iter()
                        .rev()
                        .find(|(_, l)| l.as_deref() == Some(label.as_str())),
                    None => self.loops.last(),
                };
                let Some((loop_key, _)) = found.cloned() else {
                    self.error(*line, "`break` or `continue` outside a loop");
                    return Ok(Checker::error_expr(*line));
                };
                if matches!(expr, ast::Expr::Break { .. }) {
                    Expr::Break {
                        loop_key,
                        line: *line,
                    }
                } else {
                    Expr::Continue {
                        loop_key,
                        line: *line,
                    }
                }
            }
            ast::Expr::CallableReference {
                receiver,
                name,
                line,
            } => {
                // Numbered at its first check, in check order, with the lambdas (`fromHeader$1` for `.map(String::trim)`
                // before `.map { .. }` in the same function, derived from kotlinc output, fixture `getorelse15s8m`).
                let checked =
                    self.callable_reference(receiver.as_deref(), name, expected, *line)?;
                self.number_callable_reference(checked, expr as *const ast::Expr as usize)
            }
            ast::Expr::ClassLiteral { receiver, line } => {
                let mut reified = None;
                let (class, bound) = match self.qualifier(receiver)? {
                    Qualifier::Class(id) => {
                        let class = self.session.class(&id)?;
                        let args = class
                            .map(|c| c.type_params.iter().map(|_| TypeArg::Star).collect())
                            .unwrap_or_default();
                        (Type::class(id, args), None)
                    }
                    Qualifier::Value(Expr::Const {
                        value: Constant::Null,
                        ty: Type::Param { id, .. },
                        ..
                    }) => {
                        reified = self
                            .context
                            .params
                            .iter()
                            .rev()
                            .find(|(_, param)| *param == id)
                            .map(|(name, _)| name.clone());
                        (Type::param(id), None)
                    }
                    Qualifier::Value(value) => {
                        (value.ty().with_nullable(false), Some(Box::new(value)))
                    }
                    Qualifier::Package(name) => {
                        self.error(*line, format!("class literal of package {name}"));
                        (Type::Error, None)
                    }
                };
                let ty = Type::class(
                    ClassId::new("kotlin.reflect", "KClass"),
                    vec![TypeArg::Type(
                        if bound.is_some() {
                            Variance::Out
                        } else {
                            Variance::Invariant
                        },
                        class.clone(),
                    )],
                );
                Expr::ClassLiteral {
                    class,
                    bound,
                    reified,
                    ty,
                    line: *line,
                }
            }
            ast::Expr::Labeled { label, value, line } => match value.as_ref() {
                ast::Expr::Lambda(lambda) => self.lambda(lambda, expected, Some(label.clone()))?,
                ast::Expr::Statement(statement) => {
                    let statement = self.statement(statement, Some(label.clone()))?;
                    self.refuse_delegate_outside_block(*line);
                    Expr::Block {
                        statements: vec![statement],
                        ty: Type::unit(),
                        line: *line,
                        end_line: *line,
                    }
                }
                other => self.expr(other, expected)?,
            },
            ast::Expr::Annotated { value, .. } => self.expr(value, expected)?,
            ast::Expr::Block(block) => self.block(block, expected, false)?,
            ast::Expr::Statement(statement) => {
                let statement = self.statement(statement, None)?;
                self.refuse_delegate_outside_block(line);
                match statement {
                    Statement::Expr(expr) => expr,
                    other => Expr::Block {
                        statements: vec![other],
                        ty: Type::unit(),
                        line,
                        end_line: line,
                    },
                }
            }
        })
    }

    fn lambda_keys_contains(&self, key: u32) -> bool {
        self.lambda_keys.contains(&key)
    }

    /// For `x is List<*>` style checks where the written type has fewer arguments than the class,
    /// nothing changes; a written type is used as is.
    /// The type arguments of a generic class named without them in an `is` check (`is Full`), as kotlinc infers them
    /// from the subject: the subject's own arguments when it is the class, else the arguments that the class's
    /// supertype of the subject's class takes (`Full<X> : Box<X>` checked on a `Box<R>` gives `Full<R>`). Derived from
    /// kotlinc output (probes g3 b2, b3: `f(value)` with `value: R` of the smart cast); a class whose arguments are not
    /// all determined stays as written.
    fn complete_star_arguments(&self, target: &Type, value: &Type) -> Result<Type, String> {
        let Type::Class {
            id,
            args,
            nullable,
            extension,
            meta,
        } = target
        else {
            return Ok(target.clone());
        };
        let Some(class) = self.session.class(id)? else {
            return Ok(target.clone());
        };
        let params = class.type_params.clone();
        let bare = args.is_empty() || args.iter().all(|arg| matches!(arg, TypeArg::Star));
        if params.is_empty() || !bare || args.len() != params.len() && !args.is_empty() {
            return Ok(target.clone());
        }
        let Type::Class {
            id: subject_id,
            args: subject_args,
            ..
        } = value.clone().with_nullable(false)
        else {
            return Ok(target.clone());
        };
        // A subject of the class itself makes the check statically true, which kotlinc drops (no `instanceof`): not
        // lowered, so the target stays as written (row 15u37g2).
        let solved: Option<Vec<TypeArg>> = if &subject_id == id {
            None
        } else {
            let own = Type::Class {
                id: id.clone(),
                args: params
                    .iter()
                    .map(|param| {
                        TypeArg::Type(
                            Variance::Invariant,
                            Type::Param {
                                id: *param,
                                nullable: false,
                                meta: Default::default(),
                            },
                        )
                    })
                    .collect(),
                nullable: false,
                extension: false,
                meta: Default::default(),
            };
            match self.session.supertype_of_class(&own, &subject_id)? {
                Some(Type::Class {
                    args: super_args, ..
                }) if super_args.len() == subject_args.len() => {
                    let mut found: Vec<Option<TypeArg>> = vec![None; params.len()];
                    for (super_arg, subject_arg) in super_args.iter().zip(&subject_args) {
                        if let TypeArg::Type(_, Type::Param { id: param, .. }) = super_arg
                            && let Some(index) = params.iter().position(|p| p == param)
                        {
                            found[index] = Some(subject_arg.clone());
                        }
                    }
                    found.into_iter().collect()
                }
                _ => None,
            }
        };
        Ok(match solved {
            Some(args) => Type::Class {
                id: id.clone(),
                args,
                nullable: *nullable,
                extension: *extension,
                meta: meta.clone(),
            },
            None => target.clone(),
        })
    }

    fn enclosing_class(&self) -> Option<ClassId> {
        self.tower.iter().rev().find_map(|element| match element {
            TowerElement::Receiver(Receiver {
                value: ReceiverValue::This(ThisTarget::Class(id)),
                ..
            }) => Some(id.clone()),
            TowerElement::Receiver(Receiver {
                value: ReceiverValue::Object(id),
                label: Some(_),
                ..
            }) => Some(id.clone()),
            _ => None,
        })
    }

    fn this(&mut self, label: Option<&str>, line: u32) -> Expr<'a> {
        for receiver in self.tower.clone().iter().rev() {
            let TowerElement::Receiver(receiver) = receiver else {
                continue;
            };
            if receiver.label.is_none() && label.is_some() {
                continue;
            }
            if let Some(label) = label
                && receiver.label.as_deref() != Some(label)
            {
                continue;
            }
            // Companions are not `this` unless named.
            if label.is_none()
                && let ReceiverValue::Object(_) = receiver.value
                && receiver.label.is_none()
            {
                continue;
            }
            return self.receiver_expr(receiver, line);
        }
        self.error(line, "`this` with no receiver");
        Checker::error_expr(line)
    }

    // ---- names ----

    fn name(&mut self, name: &str, line: u32, expected: Option<&Type>) -> Result<Expr<'a>, String> {
        if let Some(local) = self.lookup_local(name) {
            return Ok(self.read_local(local, line));
        }
        if let Some(found) = self.property_in_tower(name, None, line)? {
            return Ok(found);
        }
        match self.qualifier_of_name(name)? {
            Some(Qualifier::Class(id)) => {
                if let Some(value) = self.class_as_value(&id, line)? {
                    return Ok(value);
                }
                self.error(line, format!("class {id} used as a value"));
            }
            Some(Qualifier::Package(package)) => {
                self.error(line, format!("package {package} used as a value"))
            }
            Some(Qualifier::Value(value)) => return Ok(value),
            None => {
                let _ = expected;
                self.error(line, format!("unresolved name `{name}`"));
            }
        }
        Ok(Checker::error_expr(line))
    }

    /// An object, or the companion object of a class, used as a value.
    fn class_as_value(&mut self, id: &ClassId, line: u32) -> Result<Option<Expr<'a>>, String> {
        let Some(class) = self.session.class(id)? else {
            return Ok(None);
        };
        if matches!(class.kind, ClassKind::Object | ClassKind::Companion) {
            return Ok(Some(Expr::Object {
                class: id.clone(),
                companion_of: super::companion_of(self.session, id),
                implicit: false,
                ty: Type::simple(id.clone()),
                line,
            }));
        }
        if let Some(companion) = &class.companion {
            return Ok(Some(Expr::Object {
                class: companion.clone(),
                companion_of: super::companion_of(self.session, companion),
                implicit: false,
                ty: Type::simple(companion.clone()),
                line,
            }));
        }
        Ok(None)
    }

    /// A property named `name` found through the tower: of an implicit receiver, an extension on
    /// one, or a top-level property; or an enum entry or Java static field of an enclosing class.
    fn property_in_tower(
        &mut self,
        name: &str,
        _expected: Option<&Type>,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let tower = self.tower.clone();
        for element in tower.iter().rev() {
            match element {
                TowerElement::Receiver(receiver) => {
                    // A smart-cast receiver has both its cast and its declared type.
                    for value in self.receiver_views(receiver, line) {
                        if let Some(found) =
                            self.member_property(value.clone(), name, false, line)?
                        {
                            return Ok(Some(found));
                        }
                        if let Some(found) = self.extension_property(value, name, false, line)? {
                            return Ok(Some(found));
                        }
                    }
                }
                TowerElement::Static(class) => {
                    if let Some(found) = self.static_member(class, name, line)? {
                        return Ok(Some(found));
                    }
                }
                TowerElement::Importing(kind) => {
                    let found =
                        lookup::importing_scope_callables(self.session, self.file, *kind, name)?;
                    if let Some(property) =
                        found.properties.into_iter().find(|p| p.receiver.is_none())
                    {
                        let ty = self.property_type(&property)?;
                        return Ok(Some(Expr::GetProperty {
                            property: PropertyTarget::Property(property),
                            dispatch: None,
                            extension: None,
                            safe: false,
                            ty,
                            line,
                        }));
                    }
                    if *kind == lookup::ImportKind::ExplicitSimple {
                        for (object, found) in
                            lookup::imported_object_members(self.session, self.file, name)?
                        {
                            if let Some(property) = found.properties.into_iter().next() {
                                let ty = self.property_type(&property)?;
                                return Ok(Some(Expr::GetProperty {
                                    property: PropertyTarget::Property(property),
                                    dispatch: Some(Box::new(Expr::Object {
                                        class: object.clone(),
                                        companion_of: super::companion_of(self.session, &object),
                                        implicit: false,
                                        ty: Type::simple(object),
                                        line,
                                    })),
                                    extension: None,
                                    safe: false,
                                    ty,
                                    line,
                                }));
                            }
                            // An imported enum entry or nested object.
                            if let Some(entry) = self.static_member(&object, name, line)? {
                                return Ok(Some(entry));
                            }
                        }
                        // `import a.B.C` of an enum entry `C`.
                        for import in self.session.module.files[self.file]
                            .file
                            .imports
                            .iter()
                            .filter(|i| !i.star)
                        {
                            let visible = import.alias.as_deref().unwrap_or_else(|| {
                                import.path.last().map(String::as_str).unwrap_or_default()
                            });
                            if visible != name {
                                continue;
                            }
                            let (member, prefix) =
                                import.path.split_last().expect("the parser starts every import path with a name (parser.rs `import`)");
                            let parts: Vec<ast::TypePart> = prefix
                                .iter()
                                .map(|p| ast::TypePart {
                                    name: p.clone(),
                                    arguments: Vec::new(),
                                })
                                .collect();
                            if parts.is_empty() {
                                continue;
                            }
                            if let Some(Classifier::Class(owner)) = self
                                .session
                                .resolver
                                .classifier_in(&parts, self.file, &[], &[])?
                                && let Some(found) = self.static_member(&owner, member, line)?
                            {
                                return Ok(Some(found));
                            }
                        }
                    }
                }
            }
        }
        Ok(None)
    }

    /// An enum entry, Java static field, or nested object of a class.
    pub(super) fn static_member(
        &mut self,
        class: &ClassId,
        name: &str,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let Some(symbol) = self.session.class(class)? else {
            return Ok(None);
        };
        if symbol.enum_entries.iter().any(|e| e == name) {
            return Ok(Some(Expr::EnumEntry {
                class: class.clone(),
                name: name.to_owned(),
                ty: Type::simple(class.clone()),
                line,
            }));
        }
        if let Some(field) = lookup::static_properties(self.session, class, name)?
            .into_iter()
            .next()
        {
            let ty = field.ty.clone();
            return Ok(Some(Expr::GetProperty {
                property: PropertyTarget::Property(field),
                dispatch: None,
                extension: None,
                safe: false,
                ty,
                line,
            }));
        }
        Ok(None)
    }

    /// A member property (or Java getter) of a value.
    fn member_property(
        &mut self,
        value: Expr<'a>,
        name: &str,
        safe: bool,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let ty = value.ty();
        if matches!(ty, Type::Error) {
            return Ok(None);
        }
        if let Some(member) = lookup::member_properties(self.session, &ty, name)?
            .into_iter()
            .next()
            && member.symbol.receiver.is_none()
        {
            let declared = self.property_type(&member.symbol)?;
            let mut ty = substitute(&declared, &member.substitution);
            if let Some(java) = lookup::java_override_of_builtin_property(
                self.session,
                &value.ty(),
                &member.symbol,
            )? {
                ty = java;
            }
            let read = Expr::GetProperty {
                property: PropertyTarget::Property(member.symbol),
                dispatch: Some(Box::new(value)),
                extension: None,
                safe,
                ty: if safe { ty.with_nullable(true) } else { ty },
                line,
            };
            return Ok(Some(self.with_smart_cast(read)));
        }
        if let Some((getter, setter)) = lookup::java_accessor(self.session, &ty, name)? {
            let ty = substitute(&getter.symbol.return_type, &getter.substitution);
            return Ok(Some(Expr::GetProperty {
                property: PropertyTarget::JavaAccessor {
                    getter: getter.symbol,
                    setter: setter.map(|s| s.symbol),
                },
                dispatch: Some(Box::new(value)),
                extension: None,
                safe,
                ty: if safe { ty.with_nullable(true) } else { ty },
                line,
            }));
        }
        Ok(None)
    }

    /// An extension property on a value, from the local and non-local scopes.
    fn extension_property(
        &mut self,
        value: Expr<'a>,
        name: &str,
        safe: bool,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let value_type = value.ty();
        if matches!(value_type, Type::Error) {
            return Ok(None);
        }
        for element in self.tower.clone().iter().rev() {
            // A member extension property is read on its implicit dispatch receiver (the enclosing class's `this`, or
            // the companion's), which is kept with it (`dispatch`), as a member extension function call's is.
            let candidates: Vec<(Rc<crate::symbols::PropertySymbol<'a>>, Option<Expr<'a>>)> =
                match element {
                    TowerElement::Importing(kind) => {
                        lookup::importing_scope_callables(self.session, self.file, *kind, name)?
                            .properties
                            .into_iter()
                            .map(|property| (property, None))
                            .collect()
                    }
                    TowerElement::Receiver(owner) => {
                        // Member extension properties.
                        let owner_value = self.receiver_expr(owner, line);
                        lookup::member_properties(self.session, &owner.ty, name)?
                            .into_iter()
                            .filter(|m| m.symbol.receiver.is_some())
                            .map(|m| (m.symbol, Some(owner_value.clone())))
                            .collect()
                    }
                    TowerElement::Static(_) => Vec::new(),
                };
            for (property, dispatch) in candidates {
                let Some(receiver) = &property.receiver else {
                    continue;
                };
                let mut inference = super::infer::Inference::new(self.session);
                let map = inference.fresh(&property.type_params);
                let receiver = substitute(receiver, &map);
                if !inference.add_subtype(&value_type, &receiver)? {
                    continue;
                }
                inference.fix_all()?;
                let declared = self.property_type(&property)?;
                let ty = inference.apply(&substitute(&declared, &map));
                return Ok(Some(Expr::GetProperty {
                    property: PropertyTarget::Property(property),
                    dispatch: dispatch.map(Box::new),
                    extension: Some(Box::new(value)),
                    safe,
                    ty: if safe { ty.with_nullable(true) } else { ty },
                    line,
                }));
            }
        }
        Ok(None)
    }

    /// What a receiver expression is: a value, or a class or package qualifier.
    fn qualifier(&mut self, expr: &'a ast::Expr) -> Result<Qualifier<'a>, String> {
        match expr {
            ast::Expr::Name { name, line } => {
                if let Some(local) = self.lookup_local(name) {
                    return Ok(Qualifier::Value(self.read_local(local, *line)));
                }
                if let Some(found) = self.property_in_tower(name, None, *line)? {
                    return Ok(Qualifier::Value(found));
                }
                match self.qualifier_of_name(name)? {
                    Some(qualifier) => Ok(qualifier),
                    // Derived from kotlinc output (tri15g6gc, qualname15g6gc): a receiver name
                    // that is no class, property or local starts a package path
                    // (`java.lang.String.valueOf(1)`); the member step walks the segments and
                    // reports an unknown one there.
                    None => Ok(Qualifier::Package(name.clone())),
                }
            }
            ast::Expr::Member {
                receiver,
                name,
                safe: false,
                line,
            } => match self.qualifier(receiver)? {
                Qualifier::Value(value) => Ok(Qualifier::Value(
                    self.member_access(value, name, false, *line)?,
                )),
                Qualifier::Class(id) => {
                    let nested = id.nested(name);
                    if self.session.class(&nested)?.is_some() {
                        return Ok(Qualifier::Class(nested));
                    }
                    Ok(Qualifier::Value(self.class_member(&id, name, *line)?))
                }
                Qualifier::Package(package) => {
                    let id = ClassId::new(package.clone(), name.clone());
                    if self.session.class(&id)?.is_some() {
                        return Ok(Qualifier::Class(id));
                    }
                    let path = format!("{package}.{name}");
                    if self.session.module.packages.contains(&path)
                        || self.session.classpath.has_package(&path)
                    {
                        return Ok(Qualifier::Package(path));
                    }
                    // A top-level property of the package.
                    let scope = self.session.package(&package)?;
                    if let Some(property) =
                        scope.properties.get(name).and_then(|p| p.first()).cloned()
                    {
                        let ty = self.property_type(&property)?;
                        return Ok(Qualifier::Value(Expr::GetProperty {
                            property: PropertyTarget::Property(property),
                            dispatch: None,
                            extension: None,
                            safe: false,
                            ty,
                            line: *line,
                        }));
                    }
                    self.error(*line, format!("unresolved `{name}` in package {package}"));
                    Ok(Qualifier::Value(Checker::error_expr(*line)))
                }
            },
            ast::Expr::Call {
                callee,
                type_arguments,
                trailing_lambda: None,
                parenthesized: false,
                ..
            } if !type_arguments.is_empty() => {
                // `List<String>::class`: a class with type arguments.
                match self.qualifier(callee)? {
                    Qualifier::Class(id) => Ok(Qualifier::Class(id)),
                    other => Ok(other),
                }
            }
            other => Ok(Qualifier::Value(self.expr(other, None)?)),
        }
    }

    /// The expanded type of a simple name that is a typealias without type parameters.
    fn alias_qualifier_type(&mut self, expr: &'a ast::Expr) -> Result<Option<Type>, String> {
        let ast::Expr::Name { name, .. } = expr else {
            return Ok(None);
        };
        if self.lookup_local(name).is_some()
            || self
                .scopes
                .iter()
                .any(|scope| scope.classes.contains_key(name))
        {
            return Ok(None);
        }
        let names: Vec<String> = self.context.params.iter().map(|(n, _)| n.clone()).collect();
        let parts = [ast::TypePart {
            name: name.to_owned(),
            arguments: Vec::new(),
        }];
        let Some(Classifier::TypeAlias(package, alias)) = self.session.resolver.classifier_in(
            &parts,
            self.file,
            &names,
            &self.context.classes,
        )?
        else {
            return Ok(None);
        };
        match self.session.typealias_sam_type(&package, &alias)? {
            Some((params, expanded)) if params.is_empty() => Ok(Some(expanded)),
            _ => Ok(None),
        }
    }

    /// A simple name as a class or package.
    fn qualifier_of_name(&mut self, name: &str) -> Result<Option<Qualifier<'a>>, String> {
        for scope in self.scopes.iter().rev() {
            if let Some(class) = scope.classes.get(name) {
                return Ok(Some(Qualifier::Class(class.clone())));
            }
        }
        let names: Vec<String> = self.context.params.iter().map(|(n, _)| n.clone()).collect();
        let parts = [ast::TypePart {
            name: name.to_owned(),
            arguments: Vec::new(),
        }];
        match self.session.resolver.classifier_in(
            &parts,
            self.file,
            &names,
            &self.context.classes,
        )? {
            Some(Classifier::Class(id)) => return Ok(Some(Qualifier::Class(id))),
            Some(Classifier::TypeAlias(package, alias)) => {
                let ty = self.session.type_of(
                    &ast::TypeRef::Named {
                        parts: vec![ast::TypePart {
                            name: alias.clone(),
                            arguments: Vec::new(),
                        }],
                        nullable: false,
                        line: 0,
                    },
                    &self.context,
                )?;
                let _ = package;
                if let Some(id) = ty.class_id() {
                    return Ok(Some(Qualifier::Class(id.clone())));
                }
            }
            Some(Classifier::TypeParameter(_)) => {
                // A reified type parameter used as `T::class`.
                if let Some((_, id)) = self.context.params.iter().rev().find(|(n, _)| n == name) {
                    return Ok(Some(Qualifier::Value(Expr::Const {
                        value: Constant::Null,
                        ty: Type::param(*id),
                        line: 0,
                    })));
                }
            }
            None => {}
        }
        if self.session.module.packages.contains(name) || self.session.classpath.has_package(name) {
            return Ok(Some(Qualifier::Package(name.to_owned())));
        }
        Ok(None)
    }

    /// `Class.name`: an enum entry, a static, a member of the companion, or a nested object.
    fn class_member(&mut self, class: &ClassId, name: &str, line: u32) -> Result<Expr<'a>, String> {
        if let Some(found) = self.static_member(class, name, line)? {
            return Ok(found);
        }
        if let Some(symbol) = self.session.class(class)? {
            let companion = if matches!(symbol.kind, ClassKind::Object | ClassKind::Companion) {
                Some(class.clone())
            } else {
                symbol.companion.clone()
            };
            if let Some(companion) = companion {
                let value = Expr::Object {
                    class: companion.clone(),
                    companion_of: super::companion_of(self.session, &companion),
                    implicit: false,
                    ty: Type::simple(companion),
                    line,
                };
                if let Some(found) = self.member_property(value.clone(), name, false, line)? {
                    return Ok(found);
                }
                if let Some(found) = self.extension_property(value, name, false, line)? {
                    return Ok(found);
                }
            }
        }
        let nested = class.nested(name);
        if let Some(value) = self.class_as_value(&nested, line)? {
            return Ok(value);
        }
        self.error(line, format!("unresolved `{name}` in {class}"));
        Ok(Checker::error_expr(line))
    }

    /// `value.name`: a member or extension property.
    fn member_access(
        &mut self,
        value: Expr<'a>,
        name: &str,
        safe: bool,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let receiver = if safe {
            retype(value.clone(), value.ty().with_nullable(false))
        } else {
            value.clone()
        };
        if let Some(found) = self.member_property(receiver.clone(), name, safe, line)? {
            return Ok(found);
        }
        if let Some(found) = self.extension_property(receiver, name, safe, line)? {
            return Ok(found);
        }
        // A smart-cast value also has its declared type (the cast is an intersection).
        if let Expr::TypeOp {
            operator: TypeOperator::SmartCast,
            operand,
            ..
        } = &value
        {
            let declared = operand.as_ref().clone();
            if let Some(found) = self.member_property(declared.clone(), name, safe, line)? {
                return Ok(found);
            }
            if let Some(found) = self.extension_property(declared, name, safe, line)? {
                return Ok(found);
            }
        }
        if matches!(value.ty(), Type::Error) {
            return Ok(Checker::error_expr(line));
        }
        let ty = self.describe(&value.ty());
        self.error(line, format!("unresolved property `{name}` on {ty}"));
        Ok(Checker::error_expr(line))
    }

    fn member(
        &mut self,
        receiver: &'a ast::Expr,
        name: &str,
        safe: bool,
        _expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        if safe {
            let keep = std::mem::take(&mut self.keep_safe_access);
            let value = self.expr(receiver, None)?;
            let known =
                known_safe_receiver(&value, &self.locals, self.lambda_local_base).filter(|_| !keep);
            // A class-typed receiver that is not nullable (a smart cast, a non-null declaration) makes the access a plain
            // one with a nullable type (kotlinc: `UNNECESSARY_SAFE_CALL`, no `null` test; probe `k3` of row 15u36ah2).
            // Outside lambdas only, as in `call.rs`.
            let unnecessary = self.lambda_depth == 0
                && super::call::plain_class_receiver(self.session, &value.ty());
            let mut access = self.member_access(value, name, true, line)?;
            if unnecessary
                && let Expr::Call { safe, ty, .. } | Expr::GetProperty { safe, ty, .. } =
                    &mut access
            {
                *safe = false;
                *ty = ty.clone().with_nullable(true);
            }
            return Ok(fold_known_safe(access, known));
        }
        // `::name.isInitialized` and `this::name.isInitialized` on a `lateinit` property (row 15r19p).
        if name == "isInitialized"
            && let ast::Expr::CallableReference {
                receiver: reference_receiver,
                name: property_name,
                ..
            } = receiver
        {
            let implicit = reference_receiver
                .as_deref()
                .is_none_or(|r| matches!(r, ast::Expr::This { label: None, .. }));
            if implicit && self.lookup_local(property_name).is_none() {
                let value = self.name(property_name, line, None)?;
                if let Expr::GetProperty {
                    property: PropertyTarget::Property(symbol),
                    dispatch,
                    ..
                } = value
                    && symbol.is_lateinit
                {
                    return Ok(Expr::IsInitialized {
                        property: PropertyTarget::Property(symbol),
                        dispatch,
                        ty: Type::boolean(),
                        line,
                    });
                }
            }
            self.error(
                line,
                format!("isInitialized of `{property_name}` is not lowered yet (row 15r19p)"),
            );
            return Ok(Checker::error_expr(line));
        }
        match self.qualifier(receiver)? {
            Qualifier::Value(value) => self.member_access(value, name, false, line),
            Qualifier::Class(id) => {
                let nested = id.nested(name);
                if let Some(value) = self.class_as_value(&nested, line)?
                    && self
                        .session
                        .class(&nested)?
                        .is_some_and(|c| matches!(c.kind, ClassKind::Object | ClassKind::Companion))
                {
                    return Ok(value);
                }
                self.class_member(&id, name, line)
            }
            Qualifier::Package(package) => {
                let id = ClassId::new(package.clone(), name);
                if let Some(value) = self.class_as_value(&id, line)? {
                    return Ok(value);
                }
                let scope = self.session.package(&package)?;
                if let Some(property) = scope.properties.get(name).and_then(|p| p.first()).cloned()
                {
                    let ty = self.property_type(&property)?;
                    return Ok(Expr::GetProperty {
                        property: PropertyTarget::Property(property),
                        dispatch: None,
                        extension: None,
                        safe: false,
                        ty,
                        line,
                    });
                }
                self.error(line, format!("unresolved `{name}` in package {package}"));
                Ok(Checker::error_expr(line))
            }
        }
    }

    // ---- calls ----

    fn call(
        &mut self,
        callee: &'a ast::Expr,
        type_arguments: &'a [ast::TypeArgument],
        arguments: &'a [ast::Argument],
        trailing: Option<&'a ast::Lambda>,
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        // The leading arguments that are lambdas or callable references of a call by name take their local numbers in
        // source order, before any argument is checked: a postponed lambda or an overload check would check them out
        // of order (`Box({ .. }, Locale::toLanguageTag)` numbers the lambda `$1` and the reference `$2`, derived from
        // kotlinc output, fixture `multiline15g6bj`). A receiver or a nested call before them is checked first, so
        // they are not numbered here.
        // A literal or a name before them numbers nothing, so it does not stop the scan (`pipeline("ab", { .. },
        // finish = String::length)` numbers the lambda `$1` and the reference `$2`, derived from kotlinc output).
        if matches!(callee, ast::Expr::Name { .. }) {
            for argument in arguments {
                match &argument.value {
                    ast::Expr::Lambda(_) | ast::Expr::CallableReference { .. } => {
                        self.pre_number_argument(&argument.value);
                    }
                    ast::Expr::Integer { .. }
                    | ast::Expr::Real { .. }
                    | ast::Expr::Char { .. }
                    | ast::Expr::Boolean { .. }
                    | ast::Expr::Null { .. }
                    | ast::Expr::Name { .. } => {}
                    ast::Expr::String { parts, .. }
                        if parts
                            .iter()
                            .all(|part| matches!(part, ast::StringPart::Text(_))) => {}
                    _ => break,
                }
            }
        }
        match callee {
            ast::Expr::Name { name, .. } => self.resolve_call(
                name,
                Explicit::None,
                arguments,
                trailing,
                type_arguments,
                expected,
                line,
            ),
            ast::Expr::Member {
                receiver,
                name,
                safe,
                ..
            } => {
                if *safe {
                    let keep = std::mem::take(&mut self.keep_safe_access);
                    let value = self.expr(receiver, None)?;
                    let known = known_safe_receiver(&value, &self.locals, self.lambda_local_base)
                        .filter(|_| !keep);
                    let call = self.resolve_call(
                        name,
                        Explicit::Value { value, safe: true },
                        arguments,
                        trailing,
                        type_arguments,
                        expected,
                        line,
                    )?;
                    return Ok(fold_known_safe(call, known));
                }
                if let ast::Expr::Super { .. } = receiver.as_ref() {
                    let value = self.expr(receiver, None)?;
                    return self.resolve_call(
                        name,
                        Explicit::Super(value),
                        arguments,
                        trailing,
                        type_arguments,
                        expected,
                        line,
                    );
                }
                match self.qualifier(receiver)? {
                    Qualifier::Value(value) => self.resolve_call(
                        name,
                        Explicit::Value { value, safe: false },
                        arguments,
                        trailing,
                        type_arguments,
                        expected,
                        line,
                    ),
                    Qualifier::Class(id) => self.qualified_call(
                        &id,
                        name,
                        arguments,
                        trailing,
                        type_arguments,
                        expected,
                        line,
                    ),
                    Qualifier::Package(package) => {
                        let id = ClassId::new(package.clone(), name.clone());
                        if let Some(class) = self.session.class(&id)? {
                            // Written type arguments of a qualified constructor (`java.util.ArrayList<Int>()`) are
                            // its type arguments, as for an unqualified one.
                            let explicit: Vec<Type> = type_arguments
                                .iter()
                                .map(|argument| match argument {
                                    ast::TypeArgument::Star => Type::nullable_any(),
                                    ast::TypeArgument::Type { ty, .. } => self.written_type(ty),
                                })
                                .collect();
                            // The class is named without type arguments: they come from the written
                            // arguments or the call's inference, not from the class's own parameters.
                            let ty = Type::class(id.clone(), Vec::new());
                            let constructors = class.constructors.clone();
                            return self.resolve_constructor_call(
                                &constructors,
                                &ty,
                                arguments,
                                trailing,
                                None,
                                &explicit,
                                line,
                            );
                        }
                        // A function of the package, called by its qualified name.
                        let scope = self.session.package(&package)?;
                        let Some(functions) = scope.functions.get(name.as_str()).cloned() else {
                            self.error(line, format!("unresolved `{name}` in package {package}"));
                            return Ok(Checker::error_expr(line));
                        };
                        self.resolve_among(
                            functions,
                            None,
                            arguments,
                            trailing,
                            type_arguments,
                            expected,
                            line,
                            name,
                        )
                    }
                }
            }
            other => {
                let value = self.expr(other, None)?;
                self.resolve_invoke(value, arguments, trailing, expected, line)
            }
        }
    }

    /// `Class.name(args)`: a constructor of a nested class, a Java static, a companion member, or
    /// an enum entry's `invoke`.
    #[allow(clippy::too_many_arguments)]
    fn qualified_call(
        &mut self,
        class: &ClassId,
        name: &str,
        arguments: &'a [ast::Argument],
        trailing: Option<&'a ast::Lambda>,
        type_arguments: &'a [ast::TypeArgument],
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let nested = class.nested(name);
        // A nested object called as a function: its `invoke` operator.
        if let Some(symbol) = self.session.class(&nested)?
            && matches!(symbol.kind, ClassKind::Object | ClassKind::Companion)
        {
            let value = Expr::Object {
                class: nested.clone(),
                companion_of: super::companion_of(self.session, &nested),
                implicit: false,
                ty: Type::simple(nested.clone()),
                line,
            };
            return self.resolve_invoke(value, arguments, trailing, expected, line);
        }
        if let Some(symbol) = self.session.class(&nested)?
            && !matches!(symbol.kind, ClassKind::Object | ClassKind::Companion)
        {
            // A nested class named without type arguments (`Outer.G(..)`) has its arguments inferred, as
            // a top-level class does; written type arguments (`Outer.G<Int>(..)`) are passed on.
            let ty = Type::class(nested.clone(), Vec::new());
            let explicit: Vec<Type> = type_arguments
                .iter()
                .map(|argument| match argument {
                    ast::TypeArgument::Star => Type::nullable_any(),
                    ast::TypeArgument::Type { ty, .. } => self.written_type(ty),
                })
                .collect();
            if symbol.kind == ClassKind::Interface {
                // A SAM constructor of a nested functional interface.
                return self.resolve_call(
                    name,
                    Explicit::None,
                    arguments,
                    trailing,
                    type_arguments,
                    expected,
                    line,
                );
            }
            let constructors = symbol.constructors.clone();
            return self.resolve_constructor_call(
                &constructors,
                &ty,
                arguments,
                trailing,
                expected,
                &explicit,
                line,
            );
        }
        let statics = lookup::static_functions(self.session, class, name)?;
        if !statics.is_empty() {
            return self.resolve_among(
                statics,
                None,
                arguments,
                trailing,
                type_arguments,
                expected,
                line,
                name,
            );
        }
        let Some(symbol) = self.session.class(class)? else {
            self.error(line, format!("unresolved class {class}"));
            return Ok(Checker::error_expr(line));
        };
        let object = if matches!(symbol.kind, ClassKind::Object | ClassKind::Companion) {
            Some(class.clone())
        } else {
            symbol.companion.clone()
        };
        if let Some(object) = object {
            let value = Expr::Object {
                class: object.clone(),
                companion_of: super::companion_of(self.session, &object),
                implicit: false,
                ty: Type::simple(object),
                line,
            };
            return self.resolve_call(
                name,
                Explicit::Value { value, safe: false },
                arguments,
                trailing,
                type_arguments,
                expected,
                line,
            );
        }
        if let Some(entry) = self.static_member(class, name, line)? {
            return self.resolve_invoke(entry, arguments, trailing, expected, line);
        }
        // An inner class constructed through an outer instance (`Outer(4).In()`, `this.In()`) is
        // not resolved yet (row 15u20).
        if let Some(nested_class) = self.session.class(&class.nested(name))?
            && nested_class.is_inner
        {
            self.error(
                line,
                format!(
                    "`{name}`: an inner class constructed through its outer instance is not resolved yet (row 15u20)"
                ),
            );
            return Ok(Checker::error_expr(line));
        }
        self.error(line, format!("unresolved call `{name}` on {class}"));
        Ok(Checker::error_expr(line))
    }

    /// Resolves a call among given functions (statics, a package's functions).
    #[allow(clippy::too_many_arguments)]
    fn resolve_among(
        &mut self,
        functions: Vec<Rc<FunctionSymbol<'a>>>,
        dispatch: Option<Expr<'a>>,
        arguments: &'a [ast::Argument],
        trailing: Option<&'a ast::Lambda>,
        type_arguments: &'a [ast::TypeArgument],
        expected: Option<&Type>,
        line: u32,
        name: &str,
    ) -> Result<Expr<'a>, String> {
        // Put the functions in a temporary local scope and resolve as an unqualified call.
        let _ = dispatch;
        let saved_tower = std::mem::take(&mut self.tower);
        let saved_scopes = std::mem::take(&mut self.scopes);
        let mut scope = LocalScope::default();
        scope.functions.insert(name.to_owned(), functions);
        self.scopes.push(scope);
        // Arguments are checked in the caller's scopes.
        let mut arguments_scope = saved_scopes.clone();
        arguments_scope.push(self.scopes.pop().expect("pushed above"));
        self.scopes = arguments_scope;
        self.tower = saved_tower.clone();
        // The local-function level is the innermost: it is found first.
        let result = self.resolve_call(
            name,
            Explicit::None,
            arguments,
            trailing,
            type_arguments,
            expected,
            line,
        );
        self.tower = saved_tower;
        self.scopes = saved_scopes;
        result
    }

    /// `receiver.op(args)` for an operator convention (`get`, `contains`, `plus`, ...).
    pub fn operator_call(
        &mut self,
        receiver: Expr<'a>,
        name: &str,
        arguments: Vec<&'a ast::Expr>,
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let arguments: Vec<ast::Argument> = arguments
            .into_iter()
            .map(|value| ast::Argument {
                name: None,
                spread: false,
                value: value.clone(),
            })
            .collect();
        // The synthesized arguments live as long as the session's arena of checked bodies.
        let arguments: &'a [ast::Argument] = Box::leak(arguments.into_boxed_slice());
        let nullable_receiver = receiver.ty().is_marked_nullable();
        let call = self.resolve_call(
            name,
            Explicit::Value {
                value: receiver,
                safe: false,
            },
            arguments,
            None,
            &[],
            expected,
            line,
        )?;
        // kotlinc refuses a member operator on a nullable receiver (`g * 2.0` with `g: Double?`, `operator
        // call is prohibited on a nullable receiver`). `kotlin.String.plus` is the exception: its member is
        // not applicable to a nullable receiver, and kotlinc calls the stdlib's `String?.plus`. Refused, not
        // compiled (row 15u12d2).
        if let Expr::Call { function, .. } = &call
            && nullable_receiver
            && function.receiver.is_none()
            && !(name == "plus"
                && matches!(&function.owner, Owner::Class(id) if id.internal_name() == "kotlin/String"))
        {
            return Err(format!(
                "operator call `{name}` on a nullable receiver is prohibited (row 15u12d2)"
            ));
        }
        Ok(call)
    }

    /// `operator_call` as a trial: an unresolved call pushes its error and returns an error expression, so the
    /// diagnostics it added are dropped and `None` is returned. The caller resolves the chosen candidate again.
    fn trial_operator_call(
        &mut self,
        receiver: Expr<'a>,
        name: &str,
        arguments: Vec<&'a ast::Expr>,
        line: u32,
    ) -> Option<Expr<'a>> {
        let mark = self.errors.len();
        let result = self.operator_call(receiver, name, arguments, None, line);
        let failed = self.errors.len() > mark || result.is_err();
        self.errors.truncate(mark);
        if failed { None } else { result.ok() }
    }

    fn prefix(
        &mut self,
        operator: &str,
        operand: &'a ast::Expr,
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        match operator {
            "-" if matches!(operand, ast::Expr::Integer { .. }) => {
                // Not reached from user input: the match guard above already matched an integer.
                let ast::Expr::Integer { text, .. } = operand else {
                    unreachable!()
                };
                Ok(integer_literal(text, expected, line, true))
            }
            "-" | "+" | "!" => {
                let name = match operator {
                    "-" => "unaryMinus",
                    "+" => "unaryPlus",
                    _ => "not",
                };
                let value = self.expr(operand, None)?;
                self.operator_call(value, name, Vec::new(), None, line)
            }
            _ => self.increment(operand, operator, true, line),
        }
    }

    fn increment(
        &mut self,
        operand: &'a ast::Expr,
        operator: &str,
        prefix: bool,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let target = self.expr(operand, None)?;
        if let Some(safe) = self.safe_increment(&target, operator, prefix, line)? {
            return Ok(safe);
        }
        if let Expr::GetProperty { safe: true, .. } = &target {
            return Err(format!(
                "line {line}: increment through a safe call `c?.p++` of this receiver or property type is not lowered yet (kotlinc accepts it for an Int or Long var; a receiver known not to be null is row 15r44a2a1, row 15r44a2a)"
            ));
        }
        // kotlinc refuses an increment of a `val`, a parameter or a nullable value, as an error.
        let reassignable = match &target {
            Expr::GetLocal { id, .. } => self.locals[*id as usize].kind == LocalKind::Var,
            Expr::GetProperty {
                property: PropertyTarget::Property(property),
                ..
            } => property.is_var,
            _ => true,
        };
        if !reassignable || target.ty().is_marked_nullable() {
            return Err(format!(
                "line {line}: increment of a val, a parameter or a nullable value (kotlinc refuses a val, a parameter or a nullable var)"
            ));
        }
        let name = if operator == "++" { "inc" } else { "dec" };
        let call = self.operator_call(target.clone(), name, Vec::new(), None, line)?;
        let Expr::Call { function, ty, .. } = call else {
            return Ok(call);
        };
        if let Some(key) = flow_key(self.session, &target) {
            if let FlowKey::Local(id) = key {
                self.note_store(id);
            }
            self.forget_flow(&key);
            // `x++` on a local smart cast to `Int` stores an `Int`, so the smart cast holds after it: kotlinc
            // still reads `x` with `intValue` and passes it to `println(I)` (fixture `nullsmart15u12a`).
            if let Expr::TypeOp { ty, .. } = &target
                && matches!(ty, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Int")
            {
                self.set_flow(key, ty.clone());
            }
        }
        let setter = self.delegated_setter_of(&target);
        Ok(Expr::IncDec {
            target: Box::new(target),
            function,
            prefix,
            ty,
            line,
            setter,
        })
    }

    /// `c?.n++`, `++c?.n`, `c?.n--`, `--c?.n` on a `var` of type `Int` or `Long` of a nullable receiver (row 15r44a2a).
    /// `None` for any other safe target. The `inc` or `dec` is looked up on the not-null property type, as
    /// `safe_compound` looks up its operator; the receiver is copied to a temporary that the member increment reads.
    fn safe_increment(
        &mut self,
        target: &Expr<'a>,
        operator: &str,
        prefix: bool,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let Expr::GetProperty {
            property: property @ PropertyTarget::Property(symbol),
            dispatch: Some(dispatch),
            extension: None,
            safe: true,
            ty,
            ..
        } = target
        else {
            return Ok(None);
        };
        let member_ty = ty.clone().with_nullable(false);
        let primitive = matches!(&member_ty, Type::Class { id, .. } if id.internal_name() == "kotlin/Int" || id.internal_name() == "kotlin/Long");
        // The receiver's nullability is its declared one: the safe call smart casts the receiver to its not-null
        // type inside the call (a `TypeOp` or a read typed not null), and a local's type is read from its declaration.
        let mut inner: &Expr<'a> = dispatch;
        while let Expr::TypeOp {
            operator: TypeOperator::SmartCast,
            operand,
            ..
        } = inner
        {
            inner = operand;
        }
        let declared = match inner {
            Expr::GetLocal { id, .. } => self.locals[*id as usize].ty.is_marked_nullable(),
            other => other.ty().is_marked_nullable(),
        };
        // A receiver that a check made not null (`if (c != null) c?.n++`) has no null test in kotlinc (a warning only),
        // a shape not lowered (row 15r44a2a1).
        let known_not_null = flow_key(self.session, dispatch).is_some_and(|key| {
            self.flow
                .iter()
                .any(|level| level.get(&key).is_some_and(|ty| !ty.is_marked_nullable()))
        });
        let nullable = declared && !known_not_null;
        if !symbol.is_var || !nullable || !primitive {
            return Ok(None);
        }
        let receiver_ty = dispatch.ty().with_nullable(false);
        let name = if operator == "++" { "inc" } else { "dec" };
        let id = self.push_local(
            "<receiver>",
            receiver_ty.clone(),
            LocalKind::Temporary,
            line,
        );
        let member = Expr::GetProperty {
            property: property.clone(),
            dispatch: Some(Box::new(Expr::GetLocal {
                id,
                ty: receiver_ty,
                line,
            })),
            extension: None,
            safe: false,
            ty: member_ty.clone(),
            line,
        };
        let Expr::Call { function, .. } =
            self.operator_call(member, name, Vec::new(), None, line)?
        else {
            return Err(format!(
                "line {line}: increment through a safe call of this property type is not lowered yet (row 15r44a2a)"
            ));
        };
        Ok(Some(Expr::SafeIncDec {
            target: Box::new(target.clone()),
            temp: id,
            function,
            prefix,
            ty: member_ty.with_nullable(true),
            line,
        }))
    }

    /// The setter of the local delegated `var` whose getter call is `target` (row 15u35a1c), `None` for any other target.
    fn delegated_setter_of(&self, target: &Expr<'a>) -> Option<Rc<FunctionSymbol<'a>>> {
        let Expr::Call { function, .. } = target else {
            return None;
        };
        let (id, _) = self
            .delegated_getters
            .iter()
            .find(|(_, (getter, _))| Rc::ptr_eq(getter, function))?;
        // A `Map` setter is not measured as an increment's (row 15u35a1ca), so it is refused there.
        self.delegated_setters
            .get(id)
            .filter(|(_, _, map)| !map)
            .map(|(set, _, _)| set.clone())
    }

    fn binary(
        &mut self,
        operator: &str,
        left: &'a ast::Expr,
        right: &'a ast::Expr,
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        Ok(match operator {
            "&&" | "||" => {
                let left_checked = self.expr(left, Some(&Type::boolean()))?;
                let (on_true, on_false) = self.condition_info(&left_checked);
                self.flow
                    .push(if operator == "&&" { on_true } else { on_false });
                let right_checked = self.expr(right, Some(&Type::boolean()));
                self.flow.pop();
                let right_checked = right_checked?;
                if operator == "&&" {
                    Expr::And {
                        left: Box::new(left_checked),
                        right: Box::new(right_checked),
                        line,
                    }
                } else {
                    Expr::Or {
                        left: Box::new(left_checked),
                        right: Box::new(right_checked),
                        line,
                    }
                }
            }
            "==" | "!=" | "===" | "!==" => {
                let left = self.expr(left, None)?;
                let right = self.expr(right, None)?;
                // `null`-initialized `val` compared with `null` with `==`/`!=`: a constant
                // (`meta15r42`, kotlinc output).
                if matches!(operator, "==" | "!=") {
                    let is_null = |e: &Expr<'a>| {
                        matches!(
                            e,
                            Expr::Const {
                                value: Constant::Null,
                                ..
                            }
                        )
                    };
                    let known_null = |e: &Expr<'a>, other: &Expr<'a>| {
                        matches!(e, Expr::GetLocal { id, .. } if self.known_local_null(*id) == Some(true))
                            && is_null(other)
                    };
                    if known_null(&left, &right) || known_null(&right, &left) {
                        return Ok(Expr::Const {
                            value: Constant::Boolean(operator == "=="),
                            ty: Type::boolean(),
                            line,
                        });
                    }
                }
                Expr::Equality {
                    operator: match operator {
                        "==" => EqualityOperator::Equals,
                        "!=" => EqualityOperator::NotEquals,
                        "===" => EqualityOperator::Identity,
                        _ => EqualityOperator::NotIdentity,
                    },
                    left: Box::new(left),
                    right: Box::new(right),
                    line,
                }
            }
            "<" | ">" | "<=" | ">=" => {
                let left_checked = self.expr(left, None)?;
                let call =
                    self.operator_call(left_checked.clone(), "compareTo", vec![right], None, line)?;
                let (right_checked, compare_to) = match call {
                    Expr::Call {
                        function, mut args, ..
                    } => {
                        let right = match args.pop() {
                            Some(Argument::Value(value)) => value,
                            _ => Checker::error_expr(line),
                        };
                        (right, Some(function))
                    }
                    other => (other, None),
                };
                Expr::Comparison {
                    operator: match operator {
                        "<" => ComparisonOperator::Less,
                        ">" => ComparisonOperator::Greater,
                        "<=" => ComparisonOperator::LessOrEqual,
                        _ => ComparisonOperator::GreaterOrEqual,
                    },
                    left: Box::new(left_checked),
                    right: Box::new(right_checked),
                    compare_to,
                    line,
                }
            }
            "?:" => {
                // A safe access on the left is folded by the elvis below, not by the access (see `keep_safe_access`).
                self.keep_safe_access = match left {
                    ast::Expr::Member { safe, .. } => *safe,
                    ast::Expr::Call { callee, .. } => {
                        matches!(callee.as_ref(), ast::Expr::Member { safe: true, .. })
                    }
                    _ => false,
                };
                // Without an expected type, a generic call on the left takes the right side's type as its expected type
                // (`println(tryOr(null) { abort() } ?: "none")`: kotlinc fixes `T` to `String?`, with a `checkcast String`
                // on the call, derived from kotlinc output, fixture `elvisnothing15u49abaaa`). Only a string literal on the
                // right is typed first: a right call such as `emptyMap()` needs the left type (`safechain15s4`).
                // A right call with explicit type arguments and no arguments (`emptyList<String>()`) has its type without
                // the left side, so it is typed first too (derived from kotlinc output, fixture `elvisjoint15u49abaaaa`:
                // kotlinc fixes `T` to `List<String>?` and casts the left call's result to `List`).
                let right_typed_call = matches!(right, ast::Expr::Call { type_arguments, arguments, trailing_lambda: None, .. }
                    if !type_arguments.is_empty() && arguments.is_empty());
                let (left, right) = if expected.is_none()
                    && matches!(left, ast::Expr::Call { .. })
                    && (matches!(right, ast::Expr::String { .. }) || right_typed_call)
                {
                    let keep_safe = std::mem::replace(&mut self.keep_safe_access, false);
                    let right = self.expr(right, None)?;
                    let right_type = right.ty();
                    let left_expected =
                        (!is_nothing(&right_type)).then(|| right_type.with_nullable(true));
                    self.keep_safe_access = keep_safe;
                    let left = self.expr(left, left_expected.as_ref());
                    self.keep_safe_access = false;
                    (left?, right)
                } else {
                    let left = self.expr(
                        left,
                        expected.map(|t| t.clone().with_nullable(true)).as_ref(),
                    );
                    self.keep_safe_access = false;
                    let left = left?;
                    let left_type = left.ty();
                    let right = self.expr(
                        right,
                        expected.or(Some(&left_type.clone().with_nullable(false))),
                    )?;
                    (left, right)
                };
                let left_type = left.ty();
                let right_type = right.ty();
                // An elvis on a `val` whose value is known (`val acc: Int? = 10; acc ?: 0`): kotlinc folds the whole
                // elvis, to the left side as non-null for a literal, to the right side for `null`; the local is stored
                // unboxed (derived from kotlinc output, probes `a`, `c`, `f`, `e`, sweep `s15u40o1b`).
                if let Expr::GetLocal { id, .. } = &left {
                    match self.known_local_null(*id) {
                        Some(false) => {
                            let target = left_type.with_nullable(false);
                            return Ok(Expr::TypeOp {
                                operator: TypeOperator::SmartCast,
                                operand: Box::new(left),
                                target: target.clone(),
                                ty: target,
                                line,
                            });
                        }
                        Some(true) => return Ok(right),
                        None => {}
                    }
                }
                // A safe call on a `val` whose value is known (`val s: String? = null; s?.length ?: -1`): kotlinc
                // evaluates the right side only, for a `null` value, and calls without the null test, for a literal.
                // The test goes because the value is known at the bytecode level: an `ifnull` on a known value is
                // decided (compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt:transformTrivialChecks).
                // FIR adds no type statement for a literal initializer (compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/dfa/FirDataFlowAnalyzer.kt:exitVariableInitialization).
                // Derived from kotlinc output (sweep `s07`, `s15u14a5a`).
                if let Some(id) = safe_receiver_local(&left) {
                    if self.known_local_null(id) == Some(true) {
                        return Ok(right);
                    }
                    if self.known_local_null(id) == Some(false) {
                        let mut left = left;
                        if let Expr::Call { safe, ty, .. } | Expr::GetProperty { safe, ty, .. } =
                            &mut left
                        {
                            *safe = false;
                            *ty = ty.clone().with_nullable(false);
                        }
                        return Ok(left);
                    }
                }
                // kotlinc folds `x ?: y` on a local whose value is known: `y` after `x = null`, `x` after
                // `x = 5` (derived from kotlinc output, fixtures `nullsmart15u12`: no `ifnull` in either).
                if let Some(FlowKey::Local(id)) = flow_key(self.session, &left)
                    && let Some(known) = self.narrowed(&FlowKey::Local(id))
                    && is_nothing(&known)
                {
                    return Ok(right);
                }
                if let Some(FlowKey::Local(id)) = flow_key(self.session, &left)
                    && let Some(known) = self.narrowed(&FlowKey::Local(id))
                    && !known.is_marked_nullable()
                    && !is_nothing(&known)
                {
                    // A smart-cast left keeps its cast to the elvis type: kotlinc writes `checkcast N$A; checkcast N` for
                    // `return n ?: x` after `n is N.A` (derived from kotlinc output, probe smartret15u41i5e, `pickElvis`).
                    // The outer smart cast to the elvis type marks it, so the return is not the bare smart cast.
                    if let Expr::TypeOp {
                        operator: TypeOperator::SmartCast,
                        ..
                    } = &left
                    {
                        let target = left_type.with_nullable(false);
                        return Ok(Expr::TypeOp {
                            operator: TypeOperator::SmartCast,
                            operand: Box::new(left),
                            target: target.clone(),
                            ty: target,
                            line,
                        });
                    }
                    return Ok(left);
                }
                let ty = if is_nothing(&right_type) && !right_type.is_marked_nullable() {
                    if let Some(key) = flow_key(self.session, &left) {
                        self.set_flow(key, left_type.clone().with_nullable(false));
                    }
                    left_type.with_nullable(false)
                } else {
                    self.session
                        .common_supertype(&[left_type.with_nullable(false), right_type])?
                };
                Expr::Elvis {
                    left: Box::new(left),
                    right: Box::new(right),
                    ty,
                    line,
                }
            }
            "in" | "!in" => {
                let collection = self.expr(right, None)?;
                let mut call =
                    self.operator_call(collection, "contains", vec![left], None, line)?;
                let left_nullable = matches!(&call, Expr::Call { args, .. }
                    if matches!(args.as_slice(), [Argument::Value(value)] if value.ty().is_marked_nullable()));
                // A nullable element over a collection (`s in listOf("a")` with `s: String?`) is kotlinc's
                // `CollectionsKt.contains(Iterable, Object)`; rmt resolves a `kotlin.ranges` extension with a
                // type-parameter receiver instead (a `checkcast ClosedRange` that fails at run time). Refused
                // until that resolution is lowered (row 15u39b).
                if matches!(&call, Expr::Call { function, .. }
                    if left_nullable && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.ranges"))
                {
                    // kotlinc resolves a nullable element to the `Iterable<T>.contains` extension of kotlin.collections
                    // (`CollectionsKt.contains(Iterable, Object)` after `checkcast java/lang/Iterable`, derived from
                    // kotlinc output, probe `in` of row 15u39b): the call is rebuilt on it.
                    match self.iterable_contains_call(&call, line)? {
                        Some(rebuilt) => call = rebuilt,
                        None => {
                            return Err(format!(
                                "`in` of a nullable value over a collection is not lowered yet (row 15u39b) (line {line})"
                            ));
                        }
                    }
                }
                // The `contains` of an `in` operator has kotlinc's origin `IN` (`RangeContainsLowering` lowers only that).
                if let Expr::Call { in_operator, .. } = &mut call {
                    *in_operator = true;
                }
                if operator == "!in" {
                    self.not(call, line)?
                } else {
                    call
                }
            }
            "+" | "-" | "*" | "/" | "%" | ".." | "..<" => {
                let name = match operator {
                    "+" => "plus",
                    "-" => "minus",
                    "*" => "times",
                    "/" => "div",
                    "%" => "rem",
                    ".." => "rangeTo",
                    _ => "rangeUntil",
                };
                let left = self.expr(left, None)?;
                self.operator_call(left, name, vec![right], None, line)?
            }
            infix => {
                let left = self.expr(left, None)?;
                // The operand is copied once per infix node, so a lambda in it keeps one AST address across the checks
                // of the call (its local number is memoized by address, `lambda_numbers_by_ast`).
                let arguments: &'a [ast::Argument] = match self
                    .infix_arguments
                    .get(&(right as *const ast::Expr as usize))
                {
                    Some(arguments) => arguments,
                    None => {
                        let arguments: &'a [ast::Argument] = Box::leak(
                            vec![ast::Argument {
                                name: None,
                                spread: false,
                                value: right.clone(),
                            }]
                            .into_boxed_slice(),
                        );
                        self.infix_arguments
                            .insert(right as *const ast::Expr as usize, arguments);
                        arguments
                    }
                };
                self.resolve_call(
                    infix,
                    Explicit::Value {
                        value: left,
                        safe: false,
                    },
                    arguments,
                    None,
                    &[],
                    expected,
                    line,
                )?
            }
        })
    }

    /// `!value`, as the call of `Boolean.not`.
    /// The `contains` of an `in` over a collection of a nullable element, as kotlin.collections' `Iterable<T>.contains`
    /// extension: `call` (a kotlin.ranges extension) with the same receiver and argument. `None` when that extension is
    /// not found.
    fn iterable_contains_call(
        &mut self,
        call: &Expr<'a>,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let Expr::Call {
            extension,
            dispatch,
            args,
            ..
        } = call
        else {
            return Ok(None);
        };
        let Some(receiver) = extension.as_ref().or(dispatch.as_ref()) else {
            return Ok(None);
        };
        let [Argument::Value(element)] = args.as_slice() else {
            return Ok(None);
        };
        let package = self.session.package("kotlin.collections")?;
        let Some(contains) = package.functions.get("contains").and_then(|candidates| {
            candidates.iter().find(|function| {
                function.params.len() == 1
                    && matches!(&function.receiver, Some(Type::Class { id, .. })
                        if id.internal_name() == "kotlin/collections/Iterable")
            })
        }) else {
            return Ok(None);
        };
        let element_type = element.ty();
        Ok(Some(Expr::Call {
            function: Rc::clone(contains),
            dispatch: None,
            extension: Some(receiver.clone()),
            type_args: vec![element_type.clone()],
            args: vec![Argument::Value(element.clone())],
            safe: false,
            in_operator: true,
            ty: Type::boolean(),
            line,
            end_line: line,
            site: 0,
        }))
    }

    fn not(&mut self, value: Expr<'a>, line: u32) -> Result<Expr<'a>, String> {
        let not = lookup::member_functions(self.session, &Type::boolean(), "not")?
            .into_iter()
            .next()
            .map(|m| m.symbol);
        Ok(match not {
            Some(function) => Expr::Call {
                function,
                dispatch: Some(Box::new(value)),
                extension: None,
                type_args: Vec::new(),
                args: Vec::new(),
                safe: false,
                in_operator: false,
                ty: Type::boolean(),
                line,
                end_line: line,
                site: 0,
            },
            None => value,
        })
    }

    // ---- smart casts ----

    /// What a condition tells when it is true and when it is false.
    pub fn condition_info(
        &self,
        condition: &Expr<'a>,
    ) -> (HashMap<FlowKey, Type>, HashMap<FlowKey, Type>) {
        let mut on_true = HashMap::new();
        let mut on_false = HashMap::new();
        match condition {
            Expr::TypeOp {
                operator: operator @ (TypeOperator::Is | TypeOperator::NotIs),
                operand,
                target,
                ..
            } => {
                if let Some(key) = flow_key(self.session, operand) {
                    let narrowed = target.clone();
                    if *operator == TypeOperator::Is {
                        on_true.insert(key, narrowed);
                    } else {
                        on_false.insert(key, narrowed);
                    }
                }
            }
            Expr::Equality {
                operator:
                    operator @ (EqualityOperator::Equals
                    | EqualityOperator::NotEquals
                    | EqualityOperator::Identity
                    | EqualityOperator::NotIdentity),
                left,
                right,
                ..
            } => {
                let null_check = |value: &Expr<'a>, other: &Expr<'a>| -> Option<(FlowKey, Type)> {
                    let is_null = matches!(
                        other,
                        Expr::Const {
                            value: Constant::Null,
                            ..
                        }
                    );
                    if !is_null {
                        return None;
                    }
                    flow_key(self.session, value).map(|key| (key, value.ty().with_nullable(false)))
                };
                let found = null_check(left, right).or_else(|| null_check(right, left));
                if let Some((key, ty)) = found {
                    if matches!(
                        operator,
                        EqualityOperator::NotEquals | EqualityOperator::NotIdentity
                    ) {
                        on_true.insert(key, ty);
                    } else {
                        on_false.insert(key, ty);
                    }
                }
            }
            Expr::And { left, right, .. } => {
                let (left_true, _) = self.condition_info(left);
                let (right_true, _) = self.condition_info(right);
                on_true.extend(left_true);
                on_true.extend(right_true);
            }
            Expr::Or { left, right, .. } => {
                let (_, left_false) = self.condition_info(left);
                let (_, right_false) = self.condition_info(right);
                on_false.extend(left_false);
                on_false.extend(right_false);
            }
            Expr::Call {
                function,
                dispatch: Some(value),
                args,
                ..
            } if function.name == "not" && args.is_empty() => {
                let (inner_true, inner_false) = self.condition_info(value);
                on_true = inner_false;
                on_false = inner_true;
            }
            Expr::Call { function, .. } if !function.contract.is_empty() => {
                on_true = self.contract_facts(condition, ContractReturn::True);
                on_false = self.contract_facts(condition, ContractReturn::False);
            }
            _ => {}
        }
        (on_true, on_false)
    }

    /// What a call's contract tells when the call returns this way: the smart casts of its
    /// arguments (`isNullOrBlank` returning `false` implies a non-null receiver).
    pub fn contract_facts(
        &self,
        call: &Expr<'a>,
        returns: ContractReturn,
    ) -> HashMap<FlowKey, Type> {
        let mut facts = HashMap::new();
        let Expr::Call {
            function,
            dispatch,
            extension,
            args,
            ..
        } = call
        else {
            return facts;
        };
        let argument = |parameter: usize| -> Option<&Expr<'a>> {
            if parameter == 0 {
                return extension.as_deref().or(dispatch.as_deref());
            }
            match args.get(parameter - 1)? {
                Argument::Value(value) => Some(value),
                _ => None,
            }
        };
        fn collect<'e, 'a: 'e>(
            session: &Session<'_>,
            condition: &ContractCondition,
            argument: &dyn Fn(usize) -> Option<&'e Expr<'a>>,
            facts: &mut HashMap<FlowKey, Type>,
        ) {
            match condition {
                ContractCondition::Null {
                    parameter,
                    negated: true,
                } => {
                    if let Some(value) = argument(*parameter)
                        && let Some(key) = flow_key(session, value)
                    {
                        facts.insert(key, value.ty().with_nullable(false));
                    }
                }
                ContractCondition::Is {
                    parameter,
                    negated: false,
                    ty,
                } => {
                    if let Some(value) = argument(*parameter)
                        && let Some(key) = flow_key(session, value)
                    {
                        facts.insert(key, ty.clone());
                    }
                }
                ContractCondition::And(parts) => {
                    for part in parts {
                        collect(session, part, argument, facts);
                    }
                }
                _ => {}
            }
        }
        for effect in function.contract.iter().filter(|e| e.returns == returns) {
            collect(self.session, &effect.condition, &argument, &mut facts);
        }
        facts
    }

    // ---- control flow ----

    fn if_expr(
        &mut self,
        condition: &'a ast::Expr,
        then: &'a ast::Expr,
        otherwise: Option<&'a ast::Expr>,
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let condition = self.expr(condition, Some(&Type::boolean()))?;
        let (on_true, on_false) = self.condition_info(&condition);
        let then_start = self.errors.len();
        self.flow.push(on_true.clone());
        let then_checked = self.branch(then, expected);
        self.flow.pop();
        let then_checked = then_checked?;
        let else_start = self.errors.len();
        self.flow.push(on_false.clone());
        let otherwise_checked = otherwise.map(|otherwise| self.branch(otherwise, expected));
        self.flow.pop();
        let otherwise_checked = otherwise_checked.transpose()?;
        // A branch whose generic call had nothing to infer from takes the other branch's type
        // (FIR completes `if` as one call over its branches).
        let (then_checked, otherwise_checked) = match (&otherwise_checked, otherwise) {
            (Some(other), Some(other_ast)) if expected.is_none() => {
                if self.is_unconstrained(&then_checked) && !self.is_unconstrained(other) {
                    let wanted = other.ty();
                    self.errors.drain(then_start..else_start);
                    self.flow.push(on_true);
                    let rechecked = self.branch(then, Some(&wanted));
                    self.flow.pop();
                    (rechecked?, otherwise_checked)
                } else if self.is_unconstrained(other) && !self.is_unconstrained(&then_checked) {
                    let wanted = then_checked.ty();
                    self.errors.truncate(else_start);
                    self.flow.push(on_false.clone());
                    let rechecked = self.branch(other_ast, Some(&wanted));
                    self.flow.pop();
                    (then_checked, Some(rechecked?))
                } else {
                    (then_checked, otherwise_checked)
                }
            }
            _ => (then_checked, otherwise_checked),
        };
        let then_jumps = is_nothing(&then_checked.ty()) && !then_checked.ty().is_marked_nullable();
        let else_jumps = otherwise_checked
            .as_ref()
            .is_some_and(|e| is_nothing(&e.ty()) && !e.ty().is_marked_nullable());
        // After an `if` whose branch always jumps, the other branch's knowledge holds.
        if then_jumps && !else_jumps {
            for (key, ty) in on_false {
                self.set_flow(key, ty);
            }
        }
        let ty = match &otherwise_checked {
            None => Type::unit(),
            Some(otherwise) => match expected {
                Some(expected)
                    if !matches!(expected, Type::Error) && !expected.is_class(&kotlin("Unit")) =>
                {
                    self.session
                        .common_supertype(&[then_checked.ty(), otherwise.ty()])?
                }
                _ => self
                    .session
                    .common_supertype(&[then_checked.ty(), otherwise.ty()])?,
            },
        };
        Ok(Expr::If {
            condition: Box::new(condition),
            then: Box::new(then_checked),
            otherwise: otherwise_checked.map(Box::new),
            ty,
            line,
        })
    }

    /// A branch of `if` or `when`: a block (whose last expression is the value) or an expression.
    fn branch(&mut self, body: &'a ast::Expr, expected: Option<&Type>) -> Result<Expr<'a>, String> {
        self.branch_depth += 1;
        let checked = match body {
            ast::Expr::Block(block) => self.block(block, expected, false),
            other => self.expr(other, expected),
        };
        self.branch_depth -= 1;
        checked
    }

    fn when_expr(
        &mut self,
        subject: Option<&'a ast::WhenSubject>,
        entries: &'a [ast::WhenEntry],
        expected: Option<&Type>,
        line: u32,
        end_line: u32,
    ) -> Result<Expr<'a>, String> {
        // A `when` inside a branch of an `if` or a `when` is typed by its branches alone: FIR
        // completes it as part of the outer one, which casts the branch's value once (derived from
        // kotlinc output: `if (c) { val y = ..; when { .. } } else ".."` returned as a
        // `CharSequence` has one `checkcast` after the inner `when`, `UriKt.toPathSegmentEncoded`).
        let nested = self.branch_depth > 0;
        self.scopes.push(LocalScope::default());
        let subject_checked = match subject {
            Some(ast::WhenSubject::Expression(value)) => {
                let value = self.expr(value, None)?;
                let key = flow_key(self.session, &value);
                let id = self.declare_local("<subject>", value.ty(), LocalKind::Temporary, line);
                Some((id, value, key))
            }
            Some(ast::WhenSubject::Variable { name, ty, value }) => {
                let declared = ty.as_ref().map(|t| self.written_type(t));
                let value = self.expr(value, declared.as_ref())?;
                let ty = declared.unwrap_or_else(|| value.ty());
                let id = self.declare_local(name, ty, LocalKind::Val, line);
                Some((id, value, Some(FlowKey::Local(id))))
            }
            None => None,
        };
        let mut branches = Vec::new();
        let mut types = Vec::new();
        let mut has_else = false;
        let mut accumulated_false: Vec<HashMap<FlowKey, Type>> = Vec::new();
        for entry in entries {
            let mut conditions = Vec::new();
            let mut on_true = HashMap::new();
            // `is A, is B ->` on a subject: the targets, whose common supertype is the smart cast.
            let mut is_targets: Vec<Type> = Vec::new();
            // The conditions see what the failed branches before them ruled out.
            let mut before: HashMap<FlowKey, Type> = HashMap::new();
            for falses in &accumulated_false {
                before.extend(falses.clone());
            }
            self.flow.push(before);
            for condition in &entry.conditions {
                let checked = match (condition, &subject_checked) {
                    (ast::WhenCondition::Expression(value), Some((id, _, _))) => {
                        let value = self.expr(value, None)?;
                        let subject = Expr::GetLocal {
                            id: *id,
                            ty: self.local_type(*id),
                            line: entry.line,
                        };
                        Expr::Equality {
                            operator: EqualityOperator::Equals,
                            left: Box::new(subject),
                            right: Box::new(value),
                            line: entry.line,
                        }
                    }
                    (ast::WhenCondition::Expression(value), None) => {
                        self.expr(value, Some(&Type::boolean()))?
                    }
                    (ast::WhenCondition::In { negated, range }, Some((id, _, _))) => {
                        let collection = self.expr(range, None)?;
                        let subject: &'a ast::Expr = Box::leak(Box::new(ast::Expr::Name {
                            name: "<subject>".to_owned(),
                            line: entry.line,
                        }));
                        // The subject is passed as the temporary.
                        let _ = subject;
                        let subject_value = Expr::GetLocal {
                            id: *id,
                            ty: self.local_type(*id),
                            line: entry.line,
                        };
                        let call = self.contains_call(collection, subject_value, entry.line)?;
                        if *negated {
                            self.not(call, entry.line)?
                        } else {
                            call
                        }
                    }
                    (ast::WhenCondition::Is { negated, ty }, Some((id, _, key))) => {
                        let target = self.written_type(ty);
                        let target =
                            self.complete_star_arguments(&target, &self.local_type(*id))?;
                        if !*negated {
                            if entry.conditions.len() == 1 {
                                on_true.insert(FlowKey::Local(*id), target.clone());
                                if let Some(key) = key {
                                    on_true.insert(key.clone(), target.clone());
                                }
                            } else {
                                is_targets.push(target.clone());
                            }
                        }
                        Expr::TypeOp {
                            operator: if *negated {
                                TypeOperator::NotIs
                            } else {
                                TypeOperator::Is
                            },
                            operand: Box::new(Expr::GetLocal {
                                id: *id,
                                ty: self.local_type(*id),
                                line: entry.line,
                            }),
                            target,
                            ty: Type::boolean(),
                            line: entry.line,
                        }
                    }
                    (_, None) => {
                        self.error(entry.line, "a `when` condition without a subject");
                        Checker::error_expr(entry.line)
                    }
                };
                if subject_checked.is_none() {
                    let (cond_true, _) = self.condition_info(&checked);
                    if entry.conditions.len() == 1 {
                        on_true.extend(cond_true);
                    }
                }
                conditions.push(checked);
            }
            // Every condition is a positive `is`: the subject is smart cast to the common supertype
            // of the targets. Derived from kotlinc output (probe `p2`, `f3`: `is Num, is Var -> e`
            // returns the subject as `Expr` with no `checkcast`); the upstream rule is not fetched.
            if entry.conditions.len() > 1
                && is_targets.len() == entry.conditions.len()
                && let Some((id, _, key)) = &subject_checked
            {
                let wanted = self.session.common_supertype(&is_targets)?;
                if !matches!(wanted, Type::Error) {
                    on_true.insert(FlowKey::Local(*id), wanted.clone());
                    if let Some(key) = key {
                        on_true.insert(key.clone(), wanted);
                    }
                }
            }
            self.flow.pop();
            if entry.conditions.is_empty() {
                has_else = true;
            }
            let mut level: HashMap<FlowKey, Type> = HashMap::new();
            for falses in &accumulated_false {
                level.extend(falses.clone());
            }
            level.extend(on_true);
            self.flow.push(level);
            let body = self.branch(&entry.body, expected);
            self.flow.pop();
            let body = body?;
            if subject_checked.is_none() && conditions.len() == 1 {
                let (_, cond_false) = self.condition_info(&conditions[0]);
                accumulated_false.push(cond_false);
            }
            // `null ->` on a subject: the later branches see the subject as non-null.
            if let Some((id, _, key)) = &subject_checked
                && entry.conditions.len() == 1
                && matches!(
                    &entry.conditions[0],
                    ast::WhenCondition::Expression(ast::Expr::Null { .. })
                )
            {
                let non_null = self.local_type(*id).with_nullable(false);
                let mut facts = HashMap::from([(FlowKey::Local(*id), non_null.clone())]);
                if let Some(key) = key {
                    facts.insert(key.clone(), non_null);
                }
                accumulated_false.push(facts);
            }
            types.push(body.ty());
            branches.push(WhenBranch {
                conditions,
                body,
                line: entry.line,
            });
        }
        if expected.is_none() {
            let settled: Vec<Type> = branches
                .iter()
                .filter(|b| !self.is_unconstrained(&b.body))
                .map(|b| b.body.ty())
                .collect();
            if !settled.is_empty() && settled.len() < branches.len() {
                let wanted = self.session.common_supertype(&settled)?;
                for (index, entry) in entries.iter().enumerate() {
                    if self.is_unconstrained(&branches[index].body) {
                        let rechecked = self.branch(&entry.body, Some(&wanted))?;
                        types[index] = rechecked.ty();
                        branches[index].body = rechecked;
                    }
                }
            }
        }
        self.scopes.pop();
        let exhaustive = has_else || self.when_is_exhaustive(&subject_checked, &branches)?;
        let ty = if exhaustive {
            let common = self.session.common_supertype(&types)?;
            // A `when` with an expected class type has that type, as kotlinc types it: its branches
            // are cast to it (`when (this) { is M -> M(..); else -> M(..) }` returning `Event`).
            match expected {
                Some(
                    wanted @ Type::Class {
                        nullable: false, ..
                    },
                ) if !nested
                    && !wanted.is_class(&kotlin("Unit"))
                    && matches!(
                        common,
                        Type::Class {
                            nullable: false,
                            ..
                        }
                    )
                    && self.session.is_subtype(&common, wanted)? =>
                {
                    wanted.clone()
                }
                _ => common,
            }
        } else {
            Type::unit()
        };
        Ok(Expr::When {
            subject: subject_checked.map(|(id, value, _)| (id, Box::new(value))),
            branches,
            ty,
            exhaustive: exhaustive && !has_else,
            line,
            end_line,
        })
    }

    /// Whether a `when` without `else` covers every case: all entries of an enum, all subclasses of
    /// a sealed class, or both Boolean values.
    fn when_is_exhaustive(
        &self,
        subject: &Option<(LocalId, Expr<'a>, Option<FlowKey>)>,
        branches: &[WhenBranch<'a>],
    ) -> Result<bool, String> {
        let Some((id, _, _)) = subject else {
            return Ok(false);
        };
        let ty = self.local_type(*id);
        let Some(class_id) = ty.class_id() else {
            return Ok(false);
        };
        let Some(class) = self.session.class(class_id)? else {
            return Ok(false);
        };
        if class.kind == ClassKind::Enum {
            let mut covered = Vec::new();
            for branch in branches {
                for condition in &branch.conditions {
                    if let Expr::Equality { right, .. } = condition
                        && let Expr::EnumEntry { name, .. } = right.as_ref()
                    {
                        covered.push(name.clone());
                    }
                }
            }
            return Ok(class
                .enum_entries
                .iter()
                .all(|entry| covered.contains(entry)));
        }
        if class.modality == crate::symbols::Modality::Sealed {
            return Ok(true);
        }
        if class_id.package == "kotlin" && class_id.relative == "Boolean" {
            // Both constants covered make the `when` exhaustive, in one branch (`true, false ->`) or in two.
            // Derived from kotlinc output (probe `nc` of fixture `s15u22b3ba`, row 15u22b3ba): a single branch with
            // both constants gets kotlinc's `NoWhenBranchMatchedException`.
            let mut values = Vec::new();
            for branch in branches {
                for condition in &branch.conditions {
                    boolean_constants(condition, &mut values);
                }
            }
            return Ok(values.contains(&true) && values.contains(&false));
        }
        Ok(false)
    }

    fn contains_call(
        &mut self,
        collection: Expr<'a>,
        element: Expr<'a>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        // Resolve `collection.contains(element)` with an already checked argument.
        let id = self.declare_local("<element>", element.ty(), LocalKind::Temporary, line);
        let name: &'a ast::Expr = Box::leak(Box::new(ast::Expr::Name {
            name: "<element>".to_owned(),
            line,
        }));
        let _ = id;
        let mut call = self.operator_call(collection, "contains", vec![name], None, line)?;
        // The `in` condition of a `when` (origin `IN`, see the `in` operator above).
        if let Expr::Call { in_operator, .. } = &mut call {
            *in_operator = true;
        }
        // Replace the temporary read with the element itself.
        Ok(replace_local(call, id, element))
    }

    // ---- blocks and statements ----

    /// A block; its value is its last expression (`Unit` if it has none or it is not an expression).
    pub fn block(
        &mut self,
        block: &'a ast::Block,
        expected: Option<&Type>,
        function_body: bool,
    ) -> Result<Expr<'a>, String> {
        self.block_in(block, expected, function_body, false)
    }

    /// A block whose scope stays open when `keep_scope` is set: the caller pops it. A `do { } while`
    /// body's locals are in scope in its condition (`do { val next = i + 1 } while (next < n)`).
    fn block_in(
        &mut self,
        block: &'a ast::Block,
        expected: Option<&Type>,
        function_body: bool,
        keep_scope: bool,
    ) -> Result<Expr<'a>, String> {
        self.scopes.push(LocalScope::default());
        self.flow.push(HashMap::new());
        let mut statements = Vec::new();
        let count = block.statements.len();
        for (index, statement) in block.statements.iter().enumerate() {
            let last = index + 1 == count;
            let mut checked = if last && !function_body {
                match statement {
                    ast::Statement::Expression(value) => {
                        Statement::Expr(self.expr(value, expected)?)
                    }
                    other => self.statement(other, None)?,
                }
            } else {
                self.statement(statement, None)?
            };
            if self.lambda_depth == 0 {
                self.assign_numbers_stmt(&mut checked);
            }
            // A call whose contract says what holds once it returns (`require(x != null)`).
            if let Statement::Expr(call @ Expr::Call { function, .. }) = &checked
                && !function.contract.is_empty()
            {
                for (key, ty) in self.contract_facts(call, ContractReturn::Any) {
                    self.set_flow(key, ty);
                }
            }
            statements.push(checked);
            // The getter of a local delegated property follows its declaration (row 15u35a).
            if let Some(pending) = self.delegate_pending.take() {
                let function = self.delegate_getter(&pending);
                self.delegated_getters
                    .insert(pending.getter, (function.clone(), pending.delegate));
                statements.push(Statement::DelegatedGetter {
                    function,
                    line: pending.line,
                    user: pending.user.clone(),
                    map: pending.map,
                    interface: pending.interface,
                });
                // The setter of a local `var` follows its getter (row 15u35a1).
                if pending.set.is_some() || pending.set_map.is_some() || pending.interface.is_some()
                {
                    let function = self.delegate_setter(&pending);
                    self.delegated_setters.insert(
                        pending.getter,
                        (
                            function.clone(),
                            pending.delegate,
                            pending.set_map.is_some(),
                        ),
                    );
                    statements.push(Statement::DelegatedSetter {
                        function,
                        line: pending.line,
                        user: pending.set.clone(),
                        map: pending.set_map,
                        interface: pending.interface,
                    });
                }
            }
        }
        self.flow.pop();
        if !keep_scope {
            self.scopes.pop();
        }
        let ty = if function_body {
            Type::unit()
        } else {
            match statements.last() {
                Some(Statement::Expr(value)) => value.ty(),
                _ => Type::unit(),
            }
        };
        Ok(Expr::Block {
            statements,
            ty,
            line: block.line,
            end_line: block.end_line,
        })
    }

    /// Drops the getters of the locals a restored local list no longer holds, whose ids are reused (row 15u35a).
    fn forget_getters_after(&mut self, kept: usize) {
        self.delegated_getters.retain(|id, _| (*id as usize) < kept);
        self.delegated_setters.retain(|id, _| (*id as usize) < kept);
    }

    /// A local delegated property is only written in a block, after its declaration (row 15u35a3).
    fn refuse_delegate_outside_block(&mut self, line: u32) {
        if let Some(pending) = self.delegate_pending.take() {
            self.error(
                line,
                format!(
                    "a local delegated property `{}` outside a block is not lowered yet (row 15u35a3)",
                    pending.name
                ),
            );
        }
    }

    pub fn statement(
        &mut self,
        statement: &'a ast::Statement,
        label: Option<String>,
    ) -> Result<Statement<'a>, String> {
        Ok(match statement {
            ast::Statement::Expression(value) => Statement::Expr(self.expr(value, None)?),
            ast::Statement::Declaration(ast::Declaration::Property(property)) => {
                let declared = property.ty.as_ref().map(|t| self.written_type(t));
                let value = match (&property.initializer, &property.delegate) {
                    (Some(value), _) => {
                        // An object in a local's initializer is named after the local, at any depth (`MainKt$r6$o$1`
                        // for `val o = object : Base() {}`, `MainKt$main$d$1` for `val d = D(object : Named {})`), as
                        // kotlinc names it: every local class inside a variable's declaration takes the variable's name.
                        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:visitDeclaration
                        self.name_path.push(property.name.clone());
                        let checked = self.expr(value, declared.as_ref());
                        self.name_path.pop();
                        Some(checked?)
                    }
                    (None, Some(delegate)) => {
                        // `val n by lazy { .. }` (row 15u35a): the `Lazy` is kept in a hidden local `n$delegate`,
                        // and each read of `n` calls the getter `main$lambda$N(Lazy)`, written after the
                        // declaration (`Statement::DelegatedGetter`, `delegate_getter`). Derived from kotlinc
                        // output (probes `a`, `c`, `d1`: `numbers$delegate` in slot 0, `main$lambda$1` reads it).
                        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDelegatedPropertiesLowering.kt
                        // The delegate's lambdas start at `$2` in the local's scope: the first number is reserved for the
                        // property reference (`$numbers$2$1` for `val numbers by lazy { .. }`, derived from kotlinc output,
                        // fixture `localdelegate15u35a`). The post-pass reserves it the same way.
                        self.name_path.push(property.name.clone());
                        if self.lambda_depth == 0
                            && let Some((package, outer, scope)) = self.scope_prefix()
                        {
                            let mut prefix = format!("{package}/{outer}${scope}");
                            for part in &self.name_path {
                                prefix.push('$');
                                prefix.push_str(part);
                            }
                            let count = self.anonymous_count.entry(prefix).or_insert(0);
                            *count = (*count).max(1);
                        }
                        // `Delegates.observable(null)` of a declared `var` takes its type argument from the declared type, as a
                        // class property does (row 15u35a1ab; `check/mod.rs` `expected_delegate`, row 15r44a1a2e).
                        let expected = (property.mutable
                            && declared.is_some()
                            && super::is_observable_call(delegate))
                        .then(|| Type::Class {
                            id: ClassId::new("kotlin.properties", "ReadWriteProperty"),
                            args: vec![
                                TypeArg::Star,
                                TypeArg::Type(
                                    Variance::Invariant,
                                    declared.clone().unwrap_or(Type::Error),
                                ),
                            ],
                            nullable: false,
                            extension: false,
                            meta: Default::default(),
                        })
                        // `val s: String? by lazy { null }`: the declared type is the `Lazy`'s type argument, so the
                        // lambda returns `String?`, not `Nothing?` (a `Nothing` result makes a class, row 15u35a5).
                        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/indy/LambdaMetafactoryArguments.kt:computeReturnTypeAdaptationConstraint
                        .or_else(|| {
                            declared
                                .as_ref()
                                .filter(|_| super::is_lazy_call(delegate))
                                .map(|ty| Type::Class {
                                    id: ClassId::new("kotlin", "Lazy"),
                                    args: vec![TypeArg::Type(Variance::Out, ty.clone())],
                                    nullable: false,
                                    extension: false,
                                    meta: Default::default(),
                                })
                        });
                        let checked = self.expr(delegate, expected.as_ref());
                        self.name_path.pop();
                        let checked = checked?;
                        // A member function's user delegates index the class's `$$delegatedProperties` (row 15u35a2b),
                        // a file's the facade's (row 15u35a1).
                        let member = matches!(
                            self.enclosing.as_ref().map(|enclosing| &enclosing.owner),
                            Some(crate::symbols::Owner::Class(_))
                        );
                        // A member function's user delegate takes the next index of the class's `$$delegatedProperties`,
                        // after the class's user-delegated properties and member locals before it in source order
                        // (row 15u35a2bb; derived from kotlinc output, probe `mixdeleg15u35a2bb`).
                        // A file's local user delegate takes the next index of the file's `$$delegatedProperties`, after
                        // the `Delegates` properties and the local user delegates before it in source order (row 15u35a1ba).
                        let index = if member {
                            self.class_user_delegates
                        } else {
                            self.file_delegate_count_before()
                        };
                        // A user delegate's `provideDelegate` (row 15h254d3): a local's `thisRef` is `null` (probe `p1`).
                        let checked = self.provide_delegate_wrap(
                            checked,
                            index,
                            crate::fir::ProvideThis::Null,
                            property.line,
                        )?;
                        // A user class delegate (`var n by D()`) is read through its `getValue` and written through its
                        // `setValue`, with the property reference in `$$delegatedProperties` (row 15u35a1). Derived
                        // from kotlinc output, probe `v` and `w`. `lazy` keeps its `Lazy` (`accessors` is `None`).
                        let (value_type, accessors) = self.member_delegate(
                            &checked.ty(),
                            property.mutable,
                            property.line,
                            crate::check::is_delegates_inline(&checked),
                            false,
                            false,
                        )?;
                        let value_type = declared.clone().unwrap_or(value_type);
                        // A `val` `Map` delegate is a user delegate with no accessor: its reference is in
                        // `$$delegatedProperties`, and its getter reads the map (row 15u35a1a).
                        // A `var` `Map` delegate is written with `Map.put` (row 15u35a1aa), so its setter is `set_map`.
                        let map = accessors.as_ref().is_some_and(|accessors| accessors.map);
                        let set_map = (map && property.mutable).then_some(index);
                        // A `Delegates.observable` delegate is read and written through its `ReadWriteProperty`
                        // (row 15u35a1ab), with the property reference at the same index.
                        let interface = accessors
                            .as_ref()
                            .is_some_and(|accessors| accessors.interface);
                        let (user, set) = match accessors {
                            None => {
                                if property.mutable && !matches!(value_type, Type::Error) {
                                    self.error(
                                        property.line,
                                        format!(
                                            "a local delegated `var` `{}` with `lazy` is not lowered yet (row 15u35a1)",
                                            property.name
                                        ),
                                    );
                                }
                                (None, None)
                            }
                            // A `Map` delegate has no accessors: its getter reads the map and its `var` setter `Map.put`s
                            // (row 15u35a1a, row 15u35a1aa).
                            Some(_) if map => (None, None),
                            // `Delegates.observable`: no accessor, the interface is called (row 15u35a1ab).
                            Some(accessors) if accessors.interface => (None, None),
                            Some(accessors) => (
                                accessors
                                    .get
                                    .map(|accessor| crate::fir::LocalAccessor { accessor, index }),
                                accessors
                                    .set
                                    .map(|accessor| crate::fir::LocalAccessor { accessor, index }),
                            ),
                        };
                        let delegate_type = checked.ty();
                        let delegate_id = self.push_local(
                            &format!("{}$delegate", property.name),
                            delegate_type,
                            LocalKind::Val,
                            property.line,
                        );
                        let getter = self.declare_local(
                            &property.name,
                            value_type.clone(),
                            LocalKind::Val,
                            property.line,
                        );
                        // A member function's local delegates are in its class's metadata, not the file facade's
                        // (`class_local_variable`, row 15u35a2a).
                        let user_delegate = user.is_some() || map || interface;
                        let local = crate::check::LocalDelegate {
                            name: property.name.clone(),
                            ty: value_type.clone(),
                            user: user_delegate,
                            interface,
                            mutable: property.mutable,
                            index,
                        };
                        if member {
                            if user_delegate {
                                self.class_user_delegates += 1;
                            }
                            self.member_local_delegates.push(local);
                        } else {
                            self.local_delegates.push(local);
                        }
                        self.delegate_pending = Some(crate::check::DelegatePending {
                            getter,
                            delegate: delegate_id,
                            name: property.name.clone(),
                            value: value_type,
                            line: property.line,
                            user,
                            map: map.then_some(index),
                            set,
                            set_map,
                            interface: interface.then_some(index),
                        });
                        return Ok(Statement::Local {
                            id: delegate_id,
                            value: Some(checked),
                            line: property.line,
                        });
                    }
                    (None, None) => None,
                };
                let mut ty = declared
                    .unwrap_or_else(|| value.as_ref().map(|v| v.ty()).unwrap_or(Type::Error));
                // A local initialized with a Java class's `toString()` (which overrides
                // `Any.toString()`) is a `String`, which kotlinc checks at the store
                // (`val text = StringWriter().toString()`).
                if property.ty.is_none()
                    && let Some(Expr::Call {
                        function,
                        dispatch: Some(_),
                        safe: false,
                        ..
                    }) = &value
                    && matches!(function.origin, crate::symbols::Origin::Java)
                    && function.name == "toString"
                    && function.params.is_empty()
                    && !function.flags.is_static
                    && let Type::Flexible(lower, _) = &ty
                {
                    ty = lower.as_ref().clone();
                }
                // An undeclared local of a platform value has its lower bound as its type: `val x = i.get(0)`
                // is an `Int` read with its check (kotlinc: `istore_1`, `dup; ldc "get(...)";
                // checkNotNullExpressionValue`). Derived from kotlinc 2.4.21 output (probe `pLocal` of
                // `target/probe-15u42a6b6a/p.kt`). A declared `Int?` keeps the platform value (`pNullable`).
                if property.ty.is_none()
                    && let Type::Flexible(lower, _) = &ty
                    && value.as_ref().is_some_and(super::is_generic_platform_call)
                {
                    ty = lower.as_ref().clone();
                }
                let id = self.declare_local(
                    &property.name,
                    ty,
                    if property.mutable {
                        LocalKind::Var
                    } else {
                        LocalKind::Val
                    },
                    property.line,
                );
                // A `lateinit var` local has no initializer (row 15u40k): its reads are checked, and its value is
                // `null` until the first store. Other shapes are refused, not written.
                if property.modifiers.has("lateinit") {
                    if !property.mutable || value.is_some() || property.delegate.is_some() {
                        return Err(format!(
                            "line {}: this lateinit local is not lowered yet (row 15u40k)",
                            property.line
                        ));
                    }
                    self.locals[id as usize].lateinit = true;
                }
                // A `val` initialized with `null` is known to be `null` after its store: kotlinc folds a
                // `== null` test of it (`val h: Holder? = null; h == null` is `iconst_1`). Derived from
                // kotlinc output (`meta15r42`); the local itself is still stored.
                if value.as_ref().is_some_and(yields_null)
                    && matches!(self.locals[id as usize].kind, LocalKind::Val)
                {
                    self.locals[id as usize].known_null = Some(true);
                }
                // A `val` initialized with a `String` literal is known to be non-null: kotlinc drops the null test of
                // a safe call on it (`val t: String? = "abc"; t?.length ?: -1` is `aload; invokevirtual length`). Derived
                // from kotlinc output (sweep `s07`); the local is still stored.
                // An `Int` literal is not null too: `val k: Int? = 42; k!!` has no check, and reads the local as an `Int`
                // (derived from kotlinc output, probe `ag1`: `bipush 42; istore; iload; iconst_1; iadd`). The smart cast
                // of a `val` to its non-null initializer's type is FIR's type statement of the initializer.
                // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/dfa/FirDataFlowAnalyzer.kt:exitVariableInitialization
                if value.as_ref().is_some_and(yields_non_null_literal)
                    && matches!(self.locals[id as usize].kind, LocalKind::Val)
                {
                    self.locals[id as usize].known_null = Some(false);
                }
                // A `var` initialized with `null` is known to be `null` until it is assigned (`x ?: y` folds to `y`).
                if property.mutable
                    && let Some(initial) = &value
                    && assigned_null(&self.local_type(id), initial)
                {
                    self.locals[id as usize].start_null = true;
                    self.set_flow(FlowKey::Local(id), Type::nothing().with_nullable(true));
                }
                // A `var` of a nullable primitive initialized with a non-null value of it is smart cast to that
                // primitive until it is assigned, as kotlinc's local keeps the primitive (row 15u12b1).
                // Also a `val` initialized with a non-null `Int` value (`val x: Int? = n`, `n: Int`): kotlinc keeps the
                // primitive local and `x!!` is no check (derived from kotlinc output, sweep `s15s4i2` `bangLocal`).
                if let Some(initial) = &value
                    && (property.mutable || !matches!(initial, Expr::Const { .. }))
                    && let Some(assigned) = assigned_int(&self.local_type(id), initial)
                {
                    self.set_flow(FlowKey::Local(id), assigned);
                }
                // A `var` of a nullable `String` initialized with a `String` literal is known non-null until it is
                // assigned: `var t: String? = "q"; t = t ?: "z"` folds to `t` (derived from kotlinc output, sweep
                // `s15u12c`: `astore_1; aload_1; println`, no `dup; ifnonnull`).
                if let Some(Expr::Const {
                    value: Constant::String(_),
                    ..
                }) = &value
                    && property.mutable
                    && self.local_type(id).is_marked_nullable()
                    && self.local_type(id).with_nullable(false) == Type::string()
                {
                    self.set_flow(FlowKey::Local(id), self.local_type(id).with_nullable(false));
                }
                // A `val` initialized with a smart-cast value keeps the cast type.
                Statement::Local {
                    id,
                    value,
                    line: property.line,
                }
            }
            ast::Statement::Declaration(ast::Declaration::Function(function)) => {
                let key = self.key();
                // The local classes in scope name the parameter types (`fun show(t: Tick)`, probe `lf`), as
                // `written_type` lets them name the types of a `val` (row 15u37d4).
                let saved_context = self.context.clone();
                for scope in &self.scopes {
                    self.context.classes.extend(scope.classes.values().cloned());
                }
                let symbol = self.session.source_function(
                    function,
                    Owner::Local(key),
                    &self.context,
                    Origin::Source { file: self.file },
                );
                self.context = saved_context;
                let symbol = Rc::new(symbol?);
                if let Some(name) = &function.name
                    && let Some(scope) = self.scopes.last_mut()
                {
                    scope
                        .functions
                        .entry(name.clone())
                        .or_default()
                        .push(Rc::clone(&symbol));
                }
                let id = self.declare_local(
                    function.name.as_deref().unwrap_or("<anonymous>"),
                    Type::Error,
                    LocalKind::Val,
                    function.line,
                );
                let saved_scopes = self.scopes.clone();
                let saved_locals = self.locals.clone();
                let (body, _, captures) = self.check_local_function(&symbol)?;
                if let Owner::Local(key) = symbol.owner {
                    self.local_captures.insert(key, captures.clone());
                }
                self.scopes = saved_scopes;
                self.forget_getters_after(saved_locals.len());
                self.locals = saved_locals;
                Statement::Function {
                    id,
                    function: symbol,
                    body,
                    captures,
                }
            }
            ast::Statement::Declaration(ast::Declaration::Class(class)) => {
                // A registered local class is checked before its function (`check_file`); here it is only
                // in scope from its declaration on, and the declaration emits no code (derived from kotlinc
                // output, probe `lc1`: the function's code has only `new MainKt$countDown$Tick`).
                let registered = self
                    .session
                    .module
                    .local_classes
                    .get(&std::ptr::from_ref(class.as_ref()))
                    .cloned();
                // A local class of a lambda body is named by the lambda's key (`MainKt$main$1`), which the module
                // took from its own count of the lambdas; the checker's number must be the same (row 15u37d4e1).
                let key_matches = registered
                    .as_ref()
                    .and_then(|id| self.session.module.lambda_scopes.get(id))
                    .is_none_or(|scope| scope.key == self.name_path.join("$"));
                if !key_matches {
                    self.error(
                        class.line,
                        "a local class of a lambda body is numbered differently by the checker (row 15u37d4e1)",
                    );
                    return Ok(Statement::Expr(Checker::error_expr(class.line)));
                }
                match registered {
                    Some(id) => {
                        let name = crate::module::class_name(class).to_owned();
                        if let Some(scope) = self.scopes.last_mut() {
                            scope.classes.insert(name, id.clone());
                        }
                        self.local_bodies += self.check_local_class(&id)?;
                        Statement::LocalClass
                    }
                    None => {
                        self.error(
                            class.line,
                            "a local class is lowered only when it is a plain class declared directly in a top-level function body (row 15u37d4)",
                        );
                        Statement::Expr(Checker::error_expr(class.line))
                    }
                }
            }
            ast::Statement::Declaration(ast::Declaration::TypeAlias(alias)) => {
                self.error(alias.line, "local typealiases are not supported");
                Statement::Expr(Checker::error_expr(alias.line))
            }
            ast::Statement::Destructuring {
                names,
                value,
                line,
                mutable,
            } => {
                let value = self.expr(value, None)?;
                let temporary =
                    self.declare_local("<destruct>", value.ty(), LocalKind::Temporary, *line);
                let mut components = Vec::new();
                for (index, name) in names.iter().enumerate() {
                    let receiver = Expr::GetLocal {
                        id: temporary,
                        ty: value.ty(),
                        line: *line,
                    };
                    let component = format!("component{}", index + 1);
                    let call = self.resolve_call(
                        &component,
                        Explicit::Value {
                            value: receiver,
                            safe: false,
                        },
                        &[],
                        None,
                        &[],
                        None,
                        *line,
                    )?;
                    if let Some(name) = name {
                        let id = self.declare_local(
                            name,
                            call.ty(),
                            if *mutable {
                                LocalKind::Var
                            } else {
                                LocalKind::Val
                            },
                            *line,
                        );
                        components.push((id, call));
                    }
                }
                Statement::Destructuring {
                    temporary,
                    value,
                    components,
                }
            }
            ast::Statement::Assignment {
                operator,
                target,
                value,
                line,
            } => Statement::Expr(self.assignment(operator, target, value, *line)?),
            ast::Statement::For {
                variable,
                iterable,
                body,
                line,
                label: _,
            } => {
                let iterable_checked = self.expr(iterable, None)?;
                let iterator_call = self.resolve_call(
                    "iterator",
                    Explicit::Value {
                        value: iterable_checked.clone(),
                        safe: false,
                    },
                    &[],
                    None,
                    &[],
                    None,
                    *line,
                )?;
                let iterator_type = iterator_call.ty();
                let Expr::Call {
                    function: iterator, ..
                } = iterator_call
                else {
                    return Ok(Statement::Expr(Checker::error_expr(*line)));
                };
                let iterator_value = Expr::Const {
                    value: Constant::Null,
                    ty: iterator_type.clone(),
                    line: *line,
                };
                let has_next = self.resolve_call(
                    "hasNext",
                    Explicit::Value {
                        value: iterator_value.clone(),
                        safe: false,
                    },
                    &[],
                    None,
                    &[],
                    None,
                    *line,
                )?;
                let next = self.resolve_call(
                    "next",
                    Explicit::Value {
                        value: iterator_value,
                        safe: false,
                    },
                    &[],
                    None,
                    &[],
                    None,
                    *line,
                )?;
                let (
                    Expr::Call {
                        function: has_next, ..
                    },
                    Expr::Call {
                        function: next,
                        ty: element,
                        ..
                    },
                ) = (has_next, next)
                else {
                    return Ok(Statement::Expr(Checker::error_expr(*line)));
                };
                // A value class element of a Java collection (`HashSet<Key>`) is platform typed (`Key!`) by `next()`. The
                // loop variable is the value class itself, as kotlinc types it (derived from kotlinc output, fixture
                // vckeys15u39e10i3: `dup; checkNotNullExpressionValue; checkcast Key; unbox-impl`, then `x.s` on `Key`).
                let element = match &element {
                    Type::Flexible(lower, _) => match lower.as_ref() {
                        Type::Class {
                            id,
                            nullable: false,
                            ..
                        } if self.session.class(id)?.is_some_and(|class| class.is_value) => {
                            lower.as_ref().clone()
                        }
                        _ => element.clone(),
                    },
                    _ => element.clone(),
                };
                self.scopes.push(LocalScope::default());
                let loop_key = self.key();
                let (variable_id, destructured, discard) = match variable {
                    ast::LoopVariable::Name { name, ty } => {
                        let ty = ty
                            .as_ref()
                            .map(|t| self.written_type(t))
                            .unwrap_or(element.clone());
                        (
                            self.declare_local(name, ty, LocalKind::LoopVariable, *line),
                            Vec::new(),
                            false,
                        )
                    }
                    ast::LoopVariable::Destructuring(names) => {
                        // `for ((_, _) in ..)` reads no component: kotlinc casts the element and pops it (row 15u11d).
                        let discard = names.iter().all(Option::is_none);
                        let id = self.declare_local(
                            "<loop>",
                            element.clone(),
                            LocalKind::LoopVariable,
                            *line,
                        );
                        let mut parts = Vec::new();
                        for (index, name) in names.iter().enumerate() {
                            let receiver = Expr::GetLocal {
                                id,
                                ty: element.clone(),
                                line: *line,
                            };
                            let component = format!("component{}", index + 1);
                            let call = self.resolve_call(
                                &component,
                                Explicit::Value {
                                    value: receiver,
                                    safe: false,
                                },
                                &[],
                                None,
                                &[],
                                None,
                                *line,
                            )?;
                            if let Some(name) = name {
                                let local =
                                    self.declare_local(name, call.ty(), LocalKind::Val, *line);
                                parts.push((local, call));
                            }
                        }
                        (id, parts, discard)
                    }
                };
                self.loops.push((loop_key, label));
                let mut assigned = Vec::new();
                super::loop_assigns::assigned_names(body, &mut assigned);
                self.enter_loop_flow(&assigned);
                let body = self.branch(body, None);
                self.loops.pop();
                let flow = self.leave_loop_flow(*line);
                self.scopes.pop();
                flow?;
                Statement::For {
                    loop_key,
                    variable: variable_id,
                    destructured,
                    discard,
                    iterable: iterable_checked,
                    iterator,
                    has_next,
                    next,
                    body: body?,
                    line: *line,
                }
            }
            ast::Statement::While {
                condition,
                body,
                line,
                ..
            } => {
                let mut assigned = Vec::new();
                super::loop_assigns::assigned_names(condition, &mut assigned);
                super::loop_assigns::assigned_names(body, &mut assigned);
                self.enter_loop_flow(&assigned);
                let condition = match self.expr(condition, Some(&Type::boolean())) {
                    Ok(condition) => condition,
                    Err(error) => {
                        self.loop_flows.borrow_mut().pop();
                        return Err(error);
                    }
                };
                let loop_key = self.key();
                self.loops.push((loop_key, label));
                let (on_true, _) = self.condition_info(&condition);
                self.flow.push(on_true);
                let body = self.branch(body, None);
                self.flow.pop();
                self.loops.pop();
                let flow = self.leave_loop_flow(*line);
                flow?;
                Statement::While {
                    loop_key,
                    condition,
                    body: body?,
                    line: *line,
                }
            }
            ast::Statement::DoWhile {
                body,
                condition,
                line,
                ..
            } => {
                let loop_key = self.key();
                self.loops.push((loop_key, label));
                let mut assigned = Vec::new();
                super::loop_assigns::assigned_names(body, &mut assigned);
                super::loop_assigns::assigned_names(condition, &mut assigned);
                self.enter_loop_flow(&assigned);
                // The body's locals stay in scope in the condition, as kotlinc allows.
                let block_body = matches!(&**body, ast::Expr::Block(_));
                let body = match &**body {
                    ast::Expr::Block(block) => {
                        self.branch_depth += 1;
                        let checked = self.block_in(block, None, false, true);
                        self.branch_depth -= 1;
                        checked
                    }
                    other => self.branch(other, None),
                };
                self.loops.pop();
                let checked = match body {
                    Ok(body) => self
                        .expr(condition, Some(&Type::boolean()))
                        .map(|condition| (body, condition)),
                    Err(error) => Err(error),
                };
                if block_body {
                    self.scopes.pop();
                }
                let flow = self.leave_loop_flow(*line);
                let (body, condition) = checked?;
                flow?;
                Statement::DoWhile {
                    loop_key,
                    body,
                    condition,
                    line: *line,
                }
            }
        })
    }

    fn check_local_function(
        &mut self,
        symbol: &Rc<FunctionSymbol<'a>>,
    ) -> Result<(crate::fir::Body<'a>, Type, Vec<Capture>), String> {
        // A local function sees the enclosing scopes: check it in place. Its receiver is the key.
        let saved_scopes = self.scopes.clone();
        let saved_locals = self.locals.clone();
        let key = self.key();
        // The local function's statements are numbered in its own scope (`outer$fib`), as its body is
        // walked after it is checked (`assign_numbers_stmt`), so that an inline lambda in it takes its
        // number there, not in the enclosing function's counter.
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:visitFunction
        let saved_member = self.member_scope.replace(match &self.member_scope {
            Some(member) => format!("{member}${}", symbol.name),
            None => symbol.name.clone(),
        });
        let result = self.check_function_in_place(symbol, key);
        self.member_scope = saved_member;
        let captures = match &result {
            Ok((body, _)) => {
                Captures::of_local(&self.locals, body, Some(key), &self.local_captures)
            }
            Err(_) => Vec::new(),
        };
        self.scopes = saved_scopes;
        self.forget_getters_after(saved_locals.len());
        self.locals = saved_locals;
        result.map(|(body, ty)| (body, ty, captures))
    }

    fn check_function_in_place(
        &mut self,
        symbol: &Rc<FunctionSymbol<'a>>,
        key: u32,
    ) -> Result<(crate::fir::Body<'a>, Type), String> {
        let Some(declaration) = symbol.declaration else {
            return Ok((
                crate::fir::Body {
                    locals: Vec::new(),
                    parameters: Vec::new(),
                    defaults: Vec::new(),
                    body: None,
                    receiver_key: None,
                    return_key: None,
                },
                symbol.return_type.clone(),
            ));
        };
        let saved_tower = self.tower.clone();
        let saved_context = self.context.clone();
        for (parameter, id) in declaration.type_parameters.iter().zip(&symbol.type_params) {
            self.context.params.push((parameter.name.clone(), *id));
        }
        self.scopes.push(LocalScope::default());
        let mut parameters = Vec::new();
        for (parameter, value) in declaration.parameters.iter().zip(&symbol.params) {
            parameters.push(self.declare_local(
                &parameter.name,
                value.ty.clone(),
                LocalKind::Parameter,
                parameter.line,
            ));
        }
        if let Some(receiver) = &symbol.receiver {
            self.tower.push(TowerElement::Receiver(Receiver {
                ty: receiver.clone(),
                value: ReceiverValue::This(ThisTarget::Receiver(key)),
                label: declaration.name.clone(),
            }));
        }
        let implicit = declaration.return_type.is_none()
            && matches!(declaration.body, Some(ast::FunctionBody::Expression(_)));
        let expected = if implicit {
            None
        } else {
            Some(symbol.return_type.clone())
        };
        self.targets.push(ReturnTarget {
            key,
            label: declaration.name.clone(),
            expected: expected.clone(),
            returned: Vec::new(),
        });
        let (body, ty) = match &declaration.body {
            Some(ast::FunctionBody::Expression(value)) => {
                let checked = self.expr(value, expected.as_ref())?;
                let ty = if implicit {
                    checked.ty()
                } else {
                    symbol.return_type.clone()
                };
                (Some(checked), ty)
            }
            Some(ast::FunctionBody::Block(block)) => (
                Some(self.block(block, None, true)?),
                symbol.return_type.clone(),
            ),
            None => (None, symbol.return_type.clone()),
        };
        self.targets.pop();
        self.tower = saved_tower;
        self.context = saved_context;
        if implicit {
            self.session
                .set_inferred_type(declaration as *const _ as usize, ty.clone());
        }
        // The table of the locals as the function leaves it: a local function's locals are in the
        // enclosing table, which the checker restores after it.
        Ok((
            crate::fir::Body {
                locals: self.locals.clone(),
                parameters,
                defaults: Vec::new(),
                body,
                receiver_key: symbol.receiver.as_ref().map(|_| key),
                return_key: Some(key),
            },
            ty,
        ))
    }

    fn assignment(
        &mut self,
        operator: &str,
        target: &'a ast::Expr,
        value: &'a ast::Expr,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        if operator != "=" {
            // `a += b`: `plusAssign` if it exists, else `a = a + b`.
            let name = match operator {
                "+=" => "plus",
                "-=" => "minus",
                "*=" => "times",
                "/=" => "div",
                _ => "rem",
            };
            let target_value = self.expr(target, None)?;
            // `c?.n += 1`: kotlinc stores the receiver in a temporary (`dup; ifnull; astore; ...`), shape measured
            // in row 15u41e3 but not lowered (row 15u41e6).
            if let ast::Expr::Member { safe: true, .. } = target {
                if let Some(block) = self.safe_compound(&target_value, name, value, line)? {
                    return Ok(block);
                }
                return Err(format!(
                    "line {line}: a compound assignment through a safe call `a?.p {operator} v` is not lowered yet (row 15u41e6)"
                ));
            }
            // An indexed compound assignment on a receiver read from a type parameter (`arr.value[0] += 9` of `Box<IntArray>`)
            // stores the receiver in a temporary in kotlinc, and the erased read is not lowered with it yet (row 15u36i).
            let assign_name = format!("{name}Assign");
            let members = lookup::member_functions(self.session, &target_value.ty(), &assign_name)?;
            let local_var = matches!(target, ast::Expr::Name { name, .. } if self.lookup_local(name).is_some_and(|id| self.locals[id as usize].kind == LocalKind::Var));
            // A target that cannot be assigned (a `val`) takes only the `plusAssign` form, a member
            // or an extension (`received += e` for a `val received: CopyOnWriteArrayList<E>`).
            // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/transformers/body/resolve/FirExpressionsResolveTransformer.kt:transformAugmentedAssignment
            let reassignable = match &target_value {
                Expr::GetLocal { id, .. } => self.locals[*id as usize].kind == LocalKind::Var,
                Expr::GetProperty {
                    property: PropertyTarget::Property(property),
                    ..
                } => property.is_var,
                Expr::GetProperty {
                    property: PropertyTarget::JavaAccessor { setter, .. },
                    ..
                } => setter.is_some(),
                _ => true,
            };
            if (!members.is_empty() && !local_var) || !reassignable {
                return self.operator_call(target_value, &assign_name, vec![value], None, line);
            }
            // A `var` local takes `plusAssign` when `a = a op b` does not resolve or its result is not a subtype of the
            // variable's type. Both candidates resolving is an ambiguity. Kotlin: compiler/fir/resolve/src/org/jetbrains/
            // kotlin/fir/resolve/transformers/body/resolve/FirExpressionsResolveTransformer.kt:transformAugmentedAssignment
            // (`operatorReturnTypeMatches`, `reportAmbiguity`; row 15h241b).
            if local_var {
                let plus = self.trial_operator_call(target_value.clone(), name, vec![value], line);
                let fits = match &plus {
                    Some(call) => self.session.is_subtype(&call.ty(), &target_value.ty())?,
                    None => false,
                };
                if fits {
                    if self
                        .trial_operator_call(target_value.clone(), &assign_name, vec![value], line)
                        .is_some()
                    {
                        return Err(format!(
                            "ambiguity between assign operator candidates `{name}` and `{assign_name}` (row 15h241b)"
                        ));
                    }
                } else if let Some(call) =
                    self.trial_operator_call(target_value.clone(), &assign_name, vec![value], line)
                {
                    return Ok(call);
                }
                let combined = match plus {
                    Some(call) => call,
                    None => self.operator_call(target_value, name, vec![value], None, line)?,
                };
                return self.store(target, combined, line);
            }
            if let ast::Expr::Index {
                receiver, indices, ..
            } = target
                && let Some(block) = self.indexed_compound(receiver, indices, name, value, line)?
            {
                return Ok(block);
            }
            if let ast::Expr::Member { safe: false, .. } = target
                && let Some(block) = self.member_compound(&target_value, name, value, line)?
            {
                return Ok(block);
            }
            if let ast::Expr::Member { safe: false, .. } = target
                && let Some(block) = self.extension_compound(&target_value, name, value, line)?
            {
                return Ok(block);
            }
            let combined = self.operator_call(target_value, name, vec![value], None, line)?;
            return self.store(target, combined, line);
        }
        // A property target takes its type as the expected type of the value: `acc.limit = 1000` of a `Long`
        // property is a `Long` constant, as kotlinc writes it (row 15u41e1; the `Int` literal was pushed as `I` and
        // the `(J)V` setter then underflowed). Index targets keep no expected type.
        // An indexed store `receiver[indices] = value` is the `set` call with the value as its last argument, so the
        // value is checked against the `set` parameter as a direct call checks it: an `Int` literal for a `Long`
        // parameter is a `Long` constant (row 15h243d; derived from kotlinc output, probe `p1`). The receiver and the
        // indices are checked first, as kotlinc evaluates them before the value.
        if let ast::Expr::Index {
            receiver, indices, ..
        } = target
        {
            let receiver = self.expr(receiver, None)?;
            let mut arguments: Vec<&'a ast::Expr> = indices.iter().collect();
            arguments.push(value);
            return self.operator_call(receiver, "set", arguments, None, line);
        }
        let expected = match target {
            ast::Expr::Name { name, .. } => match self.lookup_local(name) {
                Some(id) => Some(self.local_type(id)),
                None => self.expr(target, None).ok().map(|t| t.ty()),
            },
            // A safe store takes the property's own (not-null) type: `maybe?.total = 9` is a `Long` constant.
            ast::Expr::Member { safe, .. } => self.expr(target, None).ok().map(|t| {
                if *safe {
                    t.ty().with_nullable(false)
                } else {
                    t.ty()
                }
            }),
            _ => None,
        };
        let value = self.expr(value, expected.as_ref())?;
        self.store(target, value, line)
    }

    /// Stores a value into a local, a property, or an indexed element.
    /// `receiver[indices] = value`: the `set` call, with the value's local standing for it in the arguments.
    fn store_index(
        &mut self,
        receiver: Expr<'a>,
        indices: Vec<&'a ast::Expr>,
        value: Expr<'a>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let id = self.declare_local("<value>", value.ty(), LocalKind::Temporary, line);
        let name: &'a ast::Expr = Box::leak(Box::new(ast::Expr::Name {
            name: "<value>".to_owned(),
            line,
        }));
        let mut arguments = indices;
        arguments.push(name);
        let scope_value = value.clone();
        if let Some(scope) = self.scopes.last_mut() {
            scope.values.insert("<value>".to_owned(), id);
        }
        let call = self.operator_call(receiver, "set", arguments, None, line)?;
        Ok(replace_local(call, id, scope_value))
    }

    /// A local that is read in place by kotlinc: a `val` or a parameter (a `var` is copied to a temporary).
    /// A `var` of a companion that has no setter method to take a receiver: a `@JvmField` one (a static field of the
    /// outer class), or one with a `private set` and no setter body.
    fn companion_direct_store(&self, property: &crate::fir::PropertyTarget<'a>) -> bool {
        let crate::fir::PropertyTarget::Property(symbol) = property else {
            return false;
        };
        let in_companion = matches!(&symbol.owner, crate::symbols::Owner::Class(id)
            if super::companion_of(self.session, id).is_some());
        in_companion
            && symbol.is_var
            && (symbol.is_jvm_field
                || symbol
                    .declaration
                    .and_then(|declaration| declaration.setter.as_ref())
                    .is_some_and(|setter| setter.body.is_none() && setter.modifiers.has("private")))
    }

    fn is_stable_local(&self, value: &Expr<'a>) -> bool {
        matches!(value, Expr::GetLocal { id, .. }
            if matches!(self.locals[*id as usize].kind, LocalKind::Val | LocalKind::Parameter))
    }

    /// An indexed compound assignment (`h.arr[0] += 9`) whose receiver or index is not read in place: kotlinc stores the
    /// receiver in a temporary (`getArr; astore t`), and the index too unless it is a constant or a `val` or a parameter,
    /// and the `get` and the `set` read the temporaries (derived from kotlinc output, probes `i1`, `m1`, `m6`..`m11`: a
    /// `var` local receiver and a `var` index are copied the same way). `None`: the receiver and the index are read in
    /// place, the form the caller already lowers.
    fn indexed_compound(
        &mut self,
        receiver: &'a ast::Expr,
        indices: &'a [ast::Expr],
        name: &str,
        value: &'a ast::Expr,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let [index] = indices else {
            return Ok(None);
        };
        let receiver_expr = self.expr(receiver, None)?;
        let index_expr = self.expr(index, None)?;
        let stable_receiver = self.is_stable_local(&receiver_expr);
        let stable_index =
            matches!(index_expr, Expr::Const { .. }) || self.is_stable_local(&index_expr);
        if stable_receiver && stable_index {
            return Ok(None);
        }
        let mut statements = Vec::new();
        let array_read = if stable_receiver {
            receiver_expr
        } else {
            let ty = receiver_expr.ty();
            let id = self.push_local("<array>", ty.clone(), LocalKind::Temporary, line);
            statements.push(Statement::Local {
                id,
                value: Some(receiver_expr),
                line,
            });
            Expr::GetLocal { id, ty, line }
        };
        let index_argument: &'a ast::Expr = if stable_index {
            index
        } else {
            let id = self.push_local("<index>", index_expr.ty(), LocalKind::Temporary, line);
            statements.push(Statement::Local {
                id,
                value: Some(index_expr),
                line,
            });
            if let Some(scope) = self.scopes.last_mut() {
                scope.values.insert("<index>".to_owned(), id);
            }
            Box::leak(Box::new(ast::Expr::Name {
                name: "<index>".to_owned(),
                line,
            }))
        };
        let element =
            self.operator_call(array_read.clone(), "get", vec![index_argument], None, line)?;
        let combined = self.operator_call(element, name, vec![value], None, line)?;
        let store = self.store_index(array_read, vec![index_argument], combined, line)?;
        statements.push(Statement::Expr(store));
        Ok(Some(Expr::Block {
            statements,
            ty: Type::unit(),
            line,
            end_line: line,
        }))
    }

    /// A property compound assignment on a receiver that is not read in place (`nested.value.value += 41`, `c.n += 3`
    /// of a `var c`): kotlinc stores the receiver in a temporary (`getValue; checkcast Box; astore t`), and the `get` and
    /// the `set` read the temporary (derived from kotlinc output, probes `p21` and `p22`). `None` when the receiver is
    /// `this` or a `val` or a parameter, the form the caller already lowers.
    /// `a?.p op= v` on a `var` property (row 15u41e6): `Expr::SafeCompound`, whose temporary takes the
    /// receiver after its `null` test. The getter and the setter read the temporary, and the operator
    /// is the property's `plus`, `minus` or `times` (no `plusAssign` on the property's type).
    /// Derived from kotlinc output: `aload; dup; ifnull L; astore t; aload t; aload t; getP; <v>; op; setP; goto end; L: pop; end:`.
    fn safe_compound(
        &mut self,
        target_value: &Expr<'a>,
        name: &str,
        value: &'a ast::Expr,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let Expr::GetProperty {
            property: property @ PropertyTarget::Property(symbol),
            dispatch: Some(dispatch),
            extension: None,
            safe: true,
            ty,
            ..
        } = target_value
        else {
            return Ok(None);
        };
        if !symbol.is_var {
            return Ok(None);
        }
        let receiver_ty = dispatch.ty().with_nullable(false);
        let member_ty = ty.clone().with_nullable(false);
        if !lookup::member_functions(self.session, &member_ty, &format!("{name}Assign"))?.is_empty()
        {
            return Ok(None);
        }
        let id = self.push_local(
            "<receiver>",
            receiver_ty.clone(),
            LocalKind::Temporary,
            line,
        );
        let member = Expr::GetProperty {
            property: property.clone(),
            dispatch: Some(Box::new(Expr::GetLocal {
                id,
                ty: receiver_ty,
                line,
            })),
            extension: None,
            safe: false,
            ty: member_ty,
            line,
        };
        let combined = self.operator_call(member, name, vec![value], None, line)?;
        Ok(Some(Expr::SafeCompound {
            property: property.clone(),
            receiver: dispatch.clone(),
            temp: id,
            value: Box::new(combined),
            line,
        }))
    }

    fn member_compound(
        &mut self,
        target_value: &Expr<'a>,
        name: &str,
        value: &'a ast::Expr,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let Expr::GetProperty {
            property,
            dispatch: Some(dispatch),
            extension: None,
            safe: false,
            ..
        } = target_value
        else {
            return Ok(None);
        };
        // Only a receiver that is read (a property, a call, a `var` local) is stored: an object or a companion is
        // named, not read, and kotlinc does not copy it (`Companion.n += 1`, fixture `compset15r44a5a`).
        let read = matches!(
            dispatch.as_ref(),
            Expr::GetProperty { .. } | Expr::Call { .. } | Expr::GetLocal { .. }
        );
        // A `private set` (no body) or a `@JvmField` var of a companion has no setter method that takes the receiver,
        // so the receiver is read once and kotlinc keeps no temporary for it (`make().n += 2` is `invokestatic make;
        // invokevirtual getN; iconst_2; iadd; invokestatic access$setN$cp`; derived from kotlinc output, probe `a`;
        // `make().raw += 2` in the companion is `invokestatic make; pop; getstatic raw; ...`, probe `b`). The set's
        // dispatch is the same expression, evaluated by the backend's store.
        if read && self.companion_direct_store(property) {
            let combined =
                self.operator_call(target_value.clone(), name, vec![value], None, line)?;
            return Ok(Some(Expr::SetProperty {
                property: property.clone(),
                dispatch: Some(dispatch.clone()),
                extension: None,
                value: Box::new(combined),
                line,
                safe: false,
            }));
        }
        if !read || self.is_stable_local(dispatch) {
            return Ok(None);
        }
        let ty = dispatch.ty();
        let id = self.push_local("<receiver>", ty.clone(), LocalKind::Temporary, line);
        let mut member = target_value.clone();
        if let Expr::GetProperty {
            dispatch: Some(dispatch),
            ..
        } = &mut member
        {
            **dispatch = Expr::GetLocal {
                id,
                ty: ty.clone(),
                line,
            };
        }
        let combined = self.operator_call(member, name, vec![value], None, line)?;
        let store = Expr::SetProperty {
            property: property.clone(),
            dispatch: Some(Box::new(Expr::GetLocal { id, ty, line })),
            extension: None,
            value: Box::new(combined),
            line,
            safe: false,
        };
        Ok(Some(Expr::Block {
            statements: vec![
                Statement::Local {
                    id,
                    value: Some(dispatch.as_ref().clone()),
                    line,
                },
                Statement::Expr(store),
            ],
            ty: Type::unit(),
            line,
            end_line: line,
        }))
    }

    /// A compound assignment to a top-level extension property on a receiver that is read (`make().count += 2`, a
    /// `var` local `s.count += 2`): the receiver is stored in a temporary once, and the `get` and the `set` read it. A
    /// constant, `this`, or a `val` or a parameter is read in place (`s.count += 2` of a `val s`), so `None`. Derived
    /// from kotlinc output, probes `p5` (`make; istore_1; iload_1; iload_1; getCount; iconst_2; iadd; setCount`) and
    /// `p8` (a `var` local is copied); without the temporary the receiver's call ran twice.
    fn extension_compound(
        &mut self,
        target_value: &Expr<'a>,
        name: &str,
        value: &'a ast::Expr,
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let Expr::GetProperty {
            property,
            dispatch: None,
            extension: Some(receiver),
            safe: false,
            ..
        } = target_value
        else {
            return Ok(None);
        };
        let read = matches!(
            receiver.as_ref(),
            Expr::GetProperty { safe: false, .. }
                | Expr::Call { safe: false, .. }
                | Expr::GetLocal { .. }
        );
        if !read || self.is_stable_local(receiver) {
            return Ok(None);
        }
        let ty = receiver.ty();
        let id = self.push_local("<receiver>", ty.clone(), LocalKind::Temporary, line);
        let mut member = target_value.clone();
        if let Expr::GetProperty {
            extension: Some(extension),
            ..
        } = &mut member
        {
            **extension = Expr::GetLocal {
                id,
                ty: ty.clone(),
                line,
            };
        }
        let combined = self.operator_call(member, name, vec![value], None, line)?;
        let store = Expr::SetProperty {
            property: property.clone(),
            dispatch: None,
            extension: Some(Box::new(Expr::GetLocal {
                id,
                ty: ty.clone(),
                line,
            })),
            value: Box::new(combined),
            line,
            safe: false,
        };
        Ok(Some(Expr::Block {
            statements: vec![
                Statement::Local {
                    id,
                    value: Some(receiver.as_ref().clone()),
                    line,
                },
                Statement::Expr(store),
            ],
            ty: Type::unit(),
            line,
            end_line: line,
        }))
    }

    fn store(
        &mut self,
        target: &'a ast::Expr,
        value: Expr<'a>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        match target {
            ast::Expr::Name { name, line } => {
                if let Some(id) = self.lookup_local(name) {
                    // A local known to be `null` (`var x: Int? = null`, then `x = null`) is assigned an `Int`:
                    // after it, `x` is smart cast to that `Int`, read with `intValue` (row 15u12). Any other
                    // local keeps its declared type.
                    self.note_store(id);
                    let prior = self.narrowed(&FlowKey::Local(id));
                    let known_null = prior.as_ref().is_some_and(is_nothing);
                    self.forget_flow(&FlowKey::Local(id));
                    if let Some(assigned) = assigned_int(&self.local_type(id), &value) {
                        // kotlinc keeps a local whose start is `null` boxed (`var x: Int? = null; x = 5; x = 6`), but
                        // stores one whose start is a non-null `Int` as a primitive (`var x: Int? = 5; x = 6`, derived
                        // from kotlinc output, row 15u12b). Only the boxed form is lowered: a start known to be
                        // `null`, or an `Int` assigned before, which is the boxed local's smart cast.
                        let boxed_start = known_null
                            || self.locals[id as usize].start_null
                            || prior.as_ref().is_some_and(|known| {
                                matches!((known, &assigned), (Type::Class { id, nullable: false, .. }, Type::Class { id: value_id, .. })
                                    if id.internal_name() == value_id.internal_name())
                            });
                        if !boxed_start {
                            return Err(format!(
                                "line {line}: assigning a non-null value to a nullable local with a non-null start is not lowered yet (row 15u12b)"
                            ));
                        }
                        self.set_flow(FlowKey::Local(id), assigned);
                    } else if assigned_null(&self.local_type(id), &value) {
                        // After `x = null` the value is known to be `null`, which folds `x ?: y` to `y`.
                        self.set_flow(FlowKey::Local(id), Type::nothing().with_nullable(true));
                    } else if self.local_type(id).with_nullable(false) == Type::string()
                        && self.local_type(id).is_marked_nullable()
                        && value.ty() == Type::string()
                    {
                        // A `String?` local assigned a non-null `String` is smart cast to `String` until it is assigned
                        // again (`t = t ?: "z"`, then `println(t)`; derived from kotlinc output, sweep `s15u12c`).
                        self.set_flow(FlowKey::Local(id), Type::string());
                    }
                    // A local delegated `var` is written through its setter, called with the hidden delegate
                    // (`main$lambda$1(n$delegate, 5)`, row 15u35a1).
                    if let Some((function, delegate, _)) = self.delegated_setters.get(&id).cloned()
                    {
                        return Ok(Expr::Call {
                            function,
                            dispatch: None,
                            extension: None,
                            type_args: Vec::new(),
                            args: vec![
                                Argument::Value(Expr::GetLocal {
                                    id: delegate,
                                    ty: self.local_type(delegate),
                                    line: *line,
                                }),
                                Argument::Value(value),
                            ],
                            safe: false,
                            in_operator: false,
                            ty: Type::unit(),
                            line: *line,
                            end_line: *line,
                            site: 0,
                        });
                    }
                    return Ok(Expr::SetLocal {
                        id,
                        value: Box::new(value),
                        line: *line,
                    });
                }
                match self.property_in_tower(name, None, *line)? {
                    Some(Expr::GetProperty {
                        property,
                        dispatch,
                        extension,
                        ..
                    }) => Ok(Expr::SetProperty {
                        property,
                        dispatch,
                        extension,
                        value: Box::new(value),
                        line: *line,
                        safe: false,
                    }),
                    _ => {
                        self.error(*line, format!("cannot assign to `{name}`"));
                        Ok(Checker::error_expr(*line))
                    }
                }
            }
            // `acc?.limit = 3`: the receiver is tested for `null` and the store is made on the not-null path
            // (`dup; ifnull; 3; setLimit`, derived from kotlinc output, fixture `safeset15u41e3`). A safe store
            // of an extension property is not lowered yet (row 15u41e3).
            ast::Expr::Member { safe: true, .. } => match self.expr(target, None)? {
                Expr::GetProperty {
                    property,
                    dispatch: Some(dispatch),
                    extension: None,
                    safe: true,
                    ..
                } => Ok(Expr::SetProperty {
                    property,
                    dispatch: Some(dispatch),
                    extension: None,
                    value: Box::new(value),
                    line,
                    safe: true,
                }),
                _ => {
                    self.error(
                        line,
                        "an assignment through a safe call `a?.p = v` of an extension property is not lowered yet (row 15u41e3)",
                    );
                    Ok(Checker::error_expr(line))
                }
            },
            ast::Expr::Member { .. } => match self.expr(target, None)? {
                Expr::GetProperty {
                    property,
                    dispatch,
                    extension,
                    ..
                } => Ok(Expr::SetProperty {
                    property,
                    dispatch,
                    extension,
                    value: Box::new(value),
                    line,
                    safe: false,
                }),
                _ => {
                    self.error(line, "cannot assign to this member");
                    Ok(Checker::error_expr(line))
                }
            },
            ast::Expr::Index {
                receiver, indices, ..
            } => {
                let receiver = self.expr(receiver, None)?;
                let arguments: Vec<&'a ast::Expr> = indices.iter().collect();
                self.store_index(receiver, arguments, value, line)
            }
            ast::Expr::Parenthesized(inner) => self.store(inner, value, line),
            _ => {
                self.error(line, "cannot assign to this expression");
                Ok(Checker::error_expr(line))
            }
        }
    }

    // ---- lambdas, functions, objects ----

    /// A lambda, against the function type its context expects (which gives its parameter types).
    pub fn lambda(
        &mut self,
        lambda: &'a ast::Lambda,
        expected: Option<&Type>,
        label: Option<String>,
    ) -> Result<Expr<'a>, String> {
        let hidden = self.hide_constructor_parameters();
        let bound = self.lambda_result_bound.take();
        let callee = self.lambda_callee.take();
        let result = self.lambda_body(lambda, expected, label, bound);
        self.restore_scopes(hidden);
        let mut result = result?;
        if let Expr::Lambda(value) = &mut result
            && let Some(value) = Rc::get_mut(value)
        {
            value.receiver_name = callee;
        }
        Ok(result)
    }

    /// Removes the constructor parameters of a property initializer from the scopes, so that a
    /// lambda in the initializer reads the property. Returns them with their positions.
    fn hide_constructor_parameters(&mut self) -> Vec<(usize, LocalScope<'a>)> {
        let mut hidden = Vec::new();
        let mut kept = Vec::new();
        for (index, scope) in std::mem::take(&mut self.scopes).into_iter().enumerate() {
            if scope.hidden_in_lambdas {
                hidden.push((index, scope));
            } else {
                kept.push(scope);
            }
        }
        self.scopes = kept;
        hidden
    }

    fn restore_scopes(&mut self, hidden: Vec<(usize, LocalScope<'a>)>) {
        for (index, scope) in hidden {
            self.scopes.insert(index, scope);
        }
    }

    fn lambda_body(
        &mut self,
        lambda: &'a ast::Lambda,
        expected: Option<&Type>,
        label: Option<String>,
        result_bound: Option<Type>,
    ) -> Result<Expr<'a>, String> {
        let expected = match expected {
            Some(Type::Flexible(lower, _)) => Some(lower.as_ref().clone()),
            other => other.cloned(),
        };
        let parts = match &expected {
            Some(ty) => match function_type_parts(ty) {
                Some(parts) => Some(parts),
                None => self
                    .sam_function_type(ty)?
                    .and_then(|t| function_type_parts(&t)),
            },
            None => None,
        };
        // A lambda for a functional interface that is not a function type implements its method.
        let sam = match &expected {
            Some(ty) if function_type_parts(ty).is_none() => self
                .sam_method(ty)?
                .and_then(|method| ty.class_id().cloned().map(|id| (id, method))),
            _ => None,
        };
        let (receiver, expected_params, expected_result) = match parts {
            Some((receiver, params, result)) => (receiver, params, Some(result)),
            None => (None, Vec::new(), None),
        };
        self.scopes.push(LocalScope::default());
        let key = self.key();
        self.lambda_keys.push(key);
        let mut parameters = Vec::new();
        let mut parameter_types = Vec::new();
        // The components of destructured parameters, bound at the start of the body.
        let mut destructured: Vec<Statement<'a>> = Vec::new();
        // A lambda for a Java functional interface (`Predicate<Int> { it }`) has platform parameters: an undeclared
        // parameter of a class type is `Int!` (lower bound `Int`, upper `Int?`), as kotlinc types it. Derived from
        // kotlinc output (probe `a` of row 15u40e1aaa: `val y = it` keeps the wrapper).
        let platform_sam = std::mem::take(&mut self.lambda_platform_sam);
        if lambda.has_arrow || !lambda.parameters.is_empty() {
            for (index, parameter) in lambda.parameters.iter().enumerate() {
                let expected_type = expected_params.get(index).cloned().unwrap_or(Type::Error);
                match parameter {
                    ast::LambdaParameter::Name { name, ty } => {
                        let ty = ty
                            .as_ref()
                            .map(|t| self.written_type(t))
                            .unwrap_or_else(|| {
                                platform_lambda_parameter(expected_type, platform_sam)
                            });
                        parameter_types.push(ty.clone());
                        parameters.push(self.declare_local(
                            name,
                            ty,
                            LocalKind::Parameter,
                            lambda.line,
                        ));
                    }
                    ast::LambdaParameter::Destructuring(names) => {
                        parameter_types.push(expected_type.clone());
                        let id = self.declare_local(
                            "<destruct>",
                            expected_type.clone(),
                            LocalKind::Parameter,
                            lambda.line,
                        );
                        parameters.push(id);
                        let mut components = Vec::new();
                        for (index, name) in names.iter().enumerate() {
                            let receiver = Expr::GetLocal {
                                id,
                                ty: expected_type.clone(),
                                line: lambda.line,
                            };
                            let component = format!("component{}", index + 1);
                            let call = self.resolve_call(
                                &component,
                                Explicit::Value {
                                    value: receiver,
                                    safe: false,
                                },
                                &[],
                                None,
                                &[],
                                None,
                                lambda.line,
                            )?;
                            if let Some(name) = name {
                                let local = self.declare_local(
                                    name,
                                    call.ty(),
                                    LocalKind::Val,
                                    lambda.line,
                                );
                                components.push((local, call));
                            }
                        }
                        // The parameter is taken apart before the body, with no line of its
                        // own (kotlinc's first line entry is the body's first statement).
                        destructured.push(Statement::Destructuring {
                            temporary: id,
                            value: Expr::GetLocal {
                                id,
                                ty: expected_type.clone(),
                                line: 0,
                            },
                            components,
                        });
                    }
                }
            }
        } else if expected_params.len() == 1 {
            let it_type = platform_lambda_parameter(expected_params[0].clone(), platform_sam);
            parameter_types.push(it_type.clone());
            parameters.push(self.declare_local("it", it_type, LocalKind::Parameter, lambda.line));
        }
        let saved_tower = self.tower.clone();
        if let Some(receiver) = &receiver {
            self.tower.push(TowerElement::Receiver(Receiver {
                ty: receiver.clone(),
                value: ReceiverValue::This(ThisTarget::Receiver(key)),
                label: label.clone(),
            }));
        }
        let unit_result = expected_result
            .as_ref()
            .is_some_and(|r| r.is_class(&kotlin("Unit")));
        // A result that is a variable of the call is not an expected type of the body, but the
        // variable's upper bound is: FIR checks the body's result in the call's constraint system,
        // so a generic call there is bounded by it (`{ t -> store[t][name] }` for a result `F`
        // with `F <: T?` makes `get<X>` return a `T?`). The lambda's result stays the body's type.
        // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/inference/PostponedArgumentsAnalyzer.kt:analyzeLambda
        let expected_body = expected_result
            .clone()
            .filter(|r| {
                !unit_result && !matches!(r, Type::Param { .. }) && !matches!(r, Type::Error)
            })
            .or_else(|| result_bound.filter(|_| !unit_result));
        self.targets.push(ReturnTarget {
            key,
            label: label.clone(),
            expected: expected_body.clone(),
            returned: Vec::new(),
        });
        // The lambda's local number is taken here, in check order, so an object in its body is named
        // after it (`MainKt$main$a$1$1` for `val a = make { object : X {} }`). The post-pass reuses it.
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:visitFunctionExpression
        // A lambda checked again (an overload candidate) keeps the number of its first check.
        let local_number = self.lambda_number(lambda as *const ast::Lambda as usize);
        if local_number != 0 {
            self.checked_lambda_numbers.insert(key, local_number);
            self.name_path.push(local_number.to_string());
        }
        self.lambda_depth += 1;
        let saved_lambda_id = self.enter_lambda();
        let saved_lambda_base = std::mem::replace(&mut self.lambda_local_base, self.locals.len());
        let saved_branch_depth = std::mem::replace(&mut self.branch_depth, 0);
        let block_result = self.block(&lambda.body, expected_body.as_ref(), false);
        self.branch_depth = saved_branch_depth;
        self.lambda_local_base = saved_lambda_base;
        self.lambda_depth -= 1;
        self.lambda_id = saved_lambda_id;
        if local_number != 0 {
            self.name_path.pop();
        }
        let mut body = block_result?;
        // An increment as the lambda's result is lowered for a local (row 15r44c) and for a property (row 15r44c8, probes
        // `c8`, `c9`): the backend keeps the value or discards it as kotlinc does.
        if let Expr::Block { statements, .. } = &mut body {
            statements.splice(0..0, destructured);
        }
        let target = self.targets.pop().expect("pushed above");
        self.tower = saved_tower;
        self.scopes.pop();
        let result = if unit_result {
            Type::unit()
        } else {
            let mut types: Vec<Type> = target.returned;
            if !lambda.body.statements.is_empty() {
                let last_is_expression = matches!(
                    lambda.body.statements.last(),
                    Some(ast::Statement::Expression(_))
                );
                types.push(if last_is_expression {
                    body.ty()
                } else {
                    Type::unit()
                });
            } else {
                types.push(Type::unit());
            }
            let inferred = self.session.common_supertype(&types)?; // A lambda whose result is a subtype of its expected result has that result, as kotlinc types it.
            // A result that is not a subtype of a concrete expected result is an error at the body's last
            // expression, and marks the lambda a mismatch so a call tries its other candidates first.
            // Concrete class types only: a type variable is fixed later by inference (`call.rs:complete`). A
            // SAM interface is not checked: a lambda or a function value there is converted to it
            // (`return@Filter { ... }` for `fun interface Filter { fun invoke(next: Handler): Handler }`, `sam15r35m`).
            // Derived from kotlinc output, probes `rej1` and `rej2` of row 15h243e1 (`return type mismatch:
            // expected 'Int', actual 'String'`); the rule is not fetched at the pinned commit.
            if let Some(expected) = &expected_result
                && is_class_without_params(expected)
                && is_class_without_params(&inferred)
                && function_type_parts(expected).is_none()
                && self.sam_method(expected)?.is_none()
                && !self.session.is_subtype(&inferred, expected)?
            {
                let line = match lambda.body.statements.last() {
                    Some(ast::Statement::Expression(last)) => last.line(),
                    _ => lambda.line,
                };
                self.lambda_mismatch = true;
                self.error(
                    line,
                    format!(
                        "return type mismatch: expected '{}', actual '{}'",
                        without_packages(&self.describe(expected)),
                        without_packages(&self.describe(&inferred))
                    ),
                );
            }
            match &expected_result {
                Some(expected)
                    if !matches!(expected, Type::Param { .. } | Type::Error)
                        && self.session.is_subtype(&inferred, expected)? =>
                {
                    expected.clone()
                }
                _ => inferred,
            }
        };
        // A lambda for a functional interface keeps the function type; the call converts it.
        let mut ty = Type::function(receiver.clone(), parameter_types.clone(), result.clone());
        // A lambda of a `suspend` function type (`sequence { }`) is a suspend lambda: its type keeps the mark.
        if matches!(&expected, Some(Type::Class { meta, .. }) if meta.is_suspend())
            && let Type::Class { meta, .. } = &mut ty
        {
            meta.set_suspend();
        }
        let mut value = Lambda {
            key,
            parameters,
            receiver,
            return_type: result,
            ty,
            body: Box::new(body),
            line: lambda.line,
            captures: Vec::new(),
            local_calls: Vec::new(),
            this_classes: Vec::new(),
            from_reference: false,
            sam_via_function: false,
            sam_in_projection: false,
            site: 0,
            sam,
            local_number: 0,
            lambda_ordinal: None,
            local_path: String::new(),
            receiver_name: None,
        };
        (value.captures, value.this_classes, value.local_calls) =
            Captures::of_lambda(&self.locals, &value, &self.local_captures);
        Ok(Expr::Lambda(Rc::new(value)))
    }

    fn anonymous_function(
        &mut self,
        function: &'a ast::FunctionDeclaration,
        expected: Option<&Type>,
    ) -> Result<Expr<'a>, String> {
        let key = self.key();
        let symbol = Rc::new(self.session.source_function(
            function,
            Owner::Local(key),
            &self.context,
            Origin::Source { file: self.file },
        )?);
        self.lambda_depth += 1;
        let saved_lambda_id = self.enter_lambda();
        let saved_lambda_base = std::mem::replace(&mut self.lambda_local_base, self.locals.len());
        let saved_branch_depth = std::mem::replace(&mut self.branch_depth, 0);
        let checked_local = self.check_local_function(&symbol);
        self.branch_depth = saved_branch_depth;
        self.lambda_local_base = saved_lambda_base;
        self.lambda_depth -= 1;
        self.lambda_id = saved_lambda_id;
        let (body, ty, _) = checked_local?;
        let params: Vec<Type> = symbol.params.iter().map(|p| p.ty.clone()).collect();
        let function_type = Type::function(symbol.receiver.clone(), params, ty.clone());
        let _ = expected;
        let mut value = Lambda {
            key,
            parameters: body.parameters.clone(),
            receiver: symbol.receiver.clone(),
            return_type: ty,
            ty: function_type,
            body: Box::new(
                body.body
                    .unwrap_or_else(|| Checker::error_expr(function.line)),
            ),
            line: function.line,
            captures: Vec::new(),
            local_calls: Vec::new(),
            this_classes: Vec::new(),
            from_reference: false,
            sam_via_function: false,
            sam_in_projection: false,
            site: 0,
            sam: None,
            local_number: 0,
            lambda_ordinal: None,
            local_path: String::new(),
            receiver_name: None,
        };
        (value.captures, value.this_classes, value.local_calls) =
            Captures::of_lambda(&self.locals, &value, &self.local_captures);
        Ok(Expr::Lambda(Rc::new(value)))
    }

    fn object_expression(
        &mut self,
        supertypes: &'a [ast::Supertype],
        body: Option<&'a ast::ClassBody>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let id = self.anonymous_class_id();
        let mut types = Vec::new();
        let mut super_call = None;
        let mut delegates = Vec::new();
        for supertype in supertypes {
            let ty = self.written_type(&supertype.ty);
            if let Some(arguments) = &supertype.arguments {
                super_call = self.check_super_call(&ty, arguments, supertype.line)?;
                if let Some(ref mut sc) = super_call {
                    self.assign_numbers_expr(sc);
                }
            }
            // `I by expr`: the delegate is computed where the object is made, from the captured values.
            if let Some(delegate) = &supertype.delegate {
                let expr = self.expr(delegate, Some(&ty))?;
                let members = lookup::delegable_members(self.session, &ty)?;
                delegates.push(super::CheckedDelegate {
                    interface: ty.clone(),
                    expr,
                    line: supertype.line,
                    members,
                });
            }
            types.push(ty);
        }
        let empty = ast::ClassBody::default();
        let body: &'a ast::ClassBody = match body {
            Some(body) => body,
            None => Box::leak(Box::new(empty)),
        };
        let end_line = body.end_line;
        // kotlinc lifts the superclass call's non-trivial arguments out of the object (its
        // `AnonymousObjectSuperConstructorLowering`): they are evaluated first, by the enclosing code.
        let mut lifted = Vec::new();
        let super_call = match super_call {
            Some(call) => Some(self.lift_super_call(call, &mut lifted)?),
            None => None,
        };
        let super_params: Vec<(LocalId, Type)> =
            lifted.iter().map(|(id, ty, _)| (*id, ty.clone())).collect();
        let (id, _, captures) = self.check_anonymous_members(
            id,
            body,
            types,
            super_call,
            super_params.clone(),
            delegates,
            line,
        )?;
        let object = Expr::AnonymousObject {
            class: id.clone(),
            ty: Type::simple(id),
            line,
            end_line,
            captures,
            super_params,
        };
        if lifted.is_empty() {
            return Ok(object);
        }
        let ty = object.ty();
        let mut statements: Vec<Statement<'a>> = lifted
            .into_iter()
            .map(|(id, _, value)| Statement::Local {
                id,
                value: Some(value),
                line,
            })
            .collect();
        statements.push(Statement::Expr(object));
        Ok(Expr::Block {
            statements,
            ty,
            line,
            end_line,
        })
    }

    /// The superclass call of an anonymous object with its non-trivial arguments lifted: each is
    /// declared as a temporary of the enclosing code (`lifted`, with its type and value) and read
    /// by the call instead.
    fn lift_super_call(
        &mut self,
        call: Expr<'a>,
        lifted: &mut Vec<(LocalId, Type, Expr<'a>)>,
    ) -> Result<Expr<'a>, String> {
        let Expr::New {
            constructor,
            type_args,
            args,
            ty,
            line,
            end_line,
            outer,
            captured,
            site,
        } = call
        else {
            return Ok(call);
        };
        let mut lifted_args = Vec::with_capacity(args.len());
        for argument in args {
            lifted_args.push(match argument {
                Argument::Value(value) => Argument::Value(self.lift_super_value(value, lifted)),
                Argument::Default => Argument::Default,
                Argument::Vararg(..) => {
                    return Err(
                        "an anonymous object whose superclass call takes a vararg is not lowered yet"
                            .to_owned(),
                    );
                }
            });
        }
        Ok(Expr::New {
            constructor,
            type_args,
            args: lifted_args,
            ty,
            line,
            end_line,
            outer,
            captured,
            site,
        })
    }

    /// One superclass call argument: a constant, a local, `this`, or a cast of one of those stays in
    /// the call (a cast's operand is lifted when it is not one of those); any other value is lifted.
    fn lift_super_value(
        &mut self,
        value: Expr<'a>,
        lifted: &mut Vec<(LocalId, Type, Expr<'a>)>,
    ) -> Expr<'a> {
        match value {
            Expr::Const { .. } | Expr::GetLocal { .. } | Expr::This { .. } => value,
            Expr::TypeOp {
                operator,
                operand,
                target,
                ty,
                line,
            } => {
                let operand = self.lift_super_value(*operand, lifted);
                Expr::TypeOp {
                    operator,
                    operand: Box::new(operand),
                    target,
                    ty,
                    line,
                }
            }
            other => {
                let ty = other.ty();
                let line = other.line();
                let id = self.declare_local("<super>", ty.clone(), LocalKind::Temporary, line);
                lifted.push((id, ty.clone(), other));
                Expr::GetLocal { id, ty, line }
            }
        }
    }

    /// Binds the type parameters of a declared receiver (`Collection<T>`) to the type that the receiver
    /// has (`List<String>`), through the supertypes of that type.
    fn bind_receiver(
        &self,
        pattern: &Type,
        actual: &Type,
        substitution: &mut HashMap<TypeParamId, TypeArg>,
    ) -> Result<(), String> {
        match pattern {
            Type::Param { .. } => bind_type_parameters(pattern, actual, substitution),
            Type::Class { id, args, .. } => {
                let Some((_, map)) = lookup::hierarchy(self.session, actual)?
                    .into_iter()
                    .find(|(found, _)| found == id)
                else {
                    return Ok(());
                };
                let params = self
                    .session
                    .class(id)?
                    .map(|class| class.type_params.clone())
                    .unwrap_or_default();
                for (argument, param) in args.iter().zip(params) {
                    if let (TypeArg::Type(_, argument), Some(TypeArg::Type(_, actual))) =
                        (argument, map.get(&param))
                    {
                        self.bind_receiver(argument, actual, substitution)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Whether `function`'s declared parameters are each a subtype of `other`'s (the same count), so that
    /// `function` is the more specific overload of a callable reference.
    fn params_more_specific(
        &self,
        function: &FunctionSymbol<'a>,
        other: &FunctionSymbol<'a>,
    ) -> Result<bool, String> {
        if function.params.len() != other.params.len() {
            return Ok(false);
        }
        for (mine, theirs) in function.params.iter().zip(&other.params) {
            if !self.session.is_subtype(&mine.ty, &theirs.ty)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether a callable reference to a function can take the expected parameters: each parameter that
    /// the function declares must accept the expected type, where a type parameter must accept it within
    /// its bounds (`L.of()` with `L : LensBuilder` does not take a `String`).
    fn reference_fits(
        &self,
        function: &FunctionSymbol<'a>,
        takes_receiver: bool,
        receiver_type: Option<&Type>,
        expected_receiver: Option<&Type>,
        expected_params: &[Type],
    ) -> Result<bool, String> {
        let substitution = match receiver_type {
            Some(ty) if function.receiver.is_none() => self.member_substitution(ty, function)?,
            _ => HashMap::new(),
        };
        let mut declared: Vec<Type> = Vec::new();
        if takes_receiver {
            declared.extend(
                function
                    .receiver
                    .iter()
                    .map(|r| substitute(r, &substitution)),
            );
        }
        declared.extend(
            function
                .params
                .iter()
                .map(|p| substitute(&p.ty, &substitution)),
        );
        let mut expected: Vec<&Type> = expected_receiver.into_iter().collect();
        expected.extend(expected_params.iter());
        for (declared, expected) in declared.iter().zip(expected) {
            let fits = match declared {
                Type::Param { id, .. } if function.type_params.contains(id) => {
                    let mut fits = true;
                    // The bounds are copied out first: a class that the check loads may add type parameters.
                    let bounds = self.session.type_param(*id).bounds.clone();
                    for bound in bounds {
                        fits &= self.session.is_subtype(expected, &bound)?;
                    }
                    fits
                }
                other => self.session.is_subtype(expected, other)?,
            };
            if !fits {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn callable_reference(
        &mut self,
        receiver: Option<&'a ast::Expr>,
        name: &str,
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        // A Java functional interface (`BiFunction<..>` of `Map.merge`) gives its method's function type, as a
        // lambda's SAM does, so an overloaded member (`Int::plus`) is chosen by it. The reference is resolved
        // against the argument's expected type (`preprocessCallableReference`). Derived from kotlinc output
        // (`builtinref15s4i16g2`: `plus(I)I`, not the first overload `plus(B)I`).
        // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/calls/stages/ArgumentCheckingProcessor.kt:preprocessCallableReference
        let expected_parts = match expected {
            Some(ty) => match function_type_parts(ty) {
                Some(parts) => Some(parts),
                None => self
                    .sam_function_type(ty)?
                    .and_then(|t| function_type_parts(&t)),
            },
            None => None,
        };
        let mut class_qualifier = None;
        // A class with written type arguments (`Pair<String, String>::first`) keeps them: its
        // members are read at those arguments, so the reference is a `KProperty1<Pair<String, String>,
        // String>`. Derived from kotlinc output (`propref15r19`); the upstream FIR source was not fetched.
        let written_arguments = match receiver {
            Some(ast::Expr::Call {
                type_arguments,
                trailing_lambda: None,
                parenthesized: false,
                ..
            }) if !type_arguments.is_empty() => Some(type_arguments),
            _ => None,
        };
        let (mut bound, receiver_type) = match receiver {
            None => (None, None),
            Some(receiver) => match self.qualifier(receiver)? {
                Qualifier::Value(value) => {
                    let ty = value.ty();
                    (Some(Box::new(value)), Some(ty))
                }
                Qualifier::Class(id) => {
                    let object = matches!(
                        self.session.class(&id)?,
                        Some(class) if matches!(class.kind, ClassKind::Object | ClassKind::Companion)
                    );
                    let ty = match self.session.class(&id)? {
                        Some(class) => Type::class(
                            id.clone(),
                            class.type_params.iter().map(|_| TypeArg::Star).collect(),
                        ),
                        None => Type::simple(id.clone()),
                    };
                    // A typealias without parameters of a generic class (`typealias P = Pair<String,
                    // String?>`) gives its arguments: `P::first` is a `KProperty1<P, String>`.
                    // Kotlin: compiler/fir/fir2ir (the reference's LHS is the expanded alias type).
                    let ty = match self.alias_qualifier_type(receiver)? {
                        Some(expanded) if expanded.class_id() == Some(&id) => expanded,
                        _ => ty,
                    };
                    let ty = match written_arguments {
                        Some(arguments) if !object => Type::class(
                            id.clone(),
                            arguments
                                .iter()
                                .map(|argument| match argument {
                                    ast::TypeArgument::Star => TypeArg::Star,
                                    ast::TypeArgument::Type { ty, .. } => {
                                        TypeArg::Type(Variance::Invariant, self.written_type(ty))
                                    }
                                })
                                .collect(),
                        ),
                        _ => ty,
                    };
                    if object {
                        // A reference through an `object` (or a companion) is bound to that object.
                        let object_type = Type::simple(id.clone());
                        let value = Expr::Object {
                            class: id.clone(),
                            companion_of: super::companion_of(self.session, &id),
                            implicit: false,
                            ty: object_type.clone(),
                            line,
                        };
                        (Some(Box::new(value)), Some(object_type))
                    } else {
                        class_qualifier = Some(id);
                        (None, Some(ty))
                    }
                }
                Qualifier::Package(_) => (None, None),
            },
        };
        // Candidates, each with whether it takes the receiver as a parameter: members of the
        // receiver type, Java statics of a class, extensions on the receiver (the most specific
        // receiver first), members of a class's companion, or top-level functions and constructors.
        let mut candidates: Vec<(Rc<FunctionSymbol<'a>>, bool)> = Vec::new();
        if let Some(ty) = &receiver_type {
            let unbound = bound.is_none();
            for member in lookup::member_functions(self.session, ty, name)? {
                if member.symbol.receiver.is_none() {
                    candidates.push((member.symbol, unbound));
                }
            }
            if let Some(class) = &class_qualifier {
                for function in lookup::static_functions(self.session, class, name)? {
                    candidates.push((function, false));
                }
            }
            if candidates.is_empty() {
                let mut extensions: Vec<Rc<FunctionSymbol<'a>>> = Vec::new();
                for scope in self.scopes.iter().rev() {
                    if let Some(found) = scope.functions.get(name) {
                        extensions.extend(found.iter().filter(|f| f.receiver.is_some()).cloned());
                    }
                }
                for kind in lookup::IMPORT_KINDS.iter().rev() {
                    let found =
                        lookup::importing_scope_callables(self.session, self.file, *kind, name)?;
                    extensions.extend(found.functions.into_iter().filter(|f| f.receiver.is_some()));
                }
                let mut accepted = Vec::new();
                for function in extensions {
                    let mut inference = super::infer::Inference::new(self.session);
                    let map = inference.fresh(&function.type_params);
                    let receiver =
                        substitute(function.receiver.as_ref().expect("an extension"), &map);
                    if inference.add_subtype(ty, &receiver)? {
                        accepted.push(function);
                    }
                }
                // The most specific receiver first: `String::trim` before `CharSequence::trim`.
                let mut ordered: Vec<Rc<FunctionSymbol<'a>>> = Vec::new();
                for function in accepted {
                    let receiver = function.receiver.clone().expect("an extension");
                    let position = ordered.iter().position(|other| {
                        let other_receiver = other.receiver.clone().expect("an extension");
                        self.session
                            .is_subtype(&receiver, &other_receiver)
                            .unwrap_or(false)
                            && !self
                                .session
                                .is_subtype(&other_receiver, &receiver)
                                .unwrap_or(false)
                    });
                    match position {
                        Some(index) => ordered.insert(index, function),
                        None => ordered.push(function),
                    }
                }
                candidates.extend(ordered.into_iter().map(|f| (f, unbound)));
            }
            if candidates.is_empty()
                && let Some(class) = &class_qualifier
                && let Some(symbol) = self.session.class(class)?
                && let Some(companion) = symbol.companion.clone()
            {
                let companion_type = Type::simple(companion.clone());
                for member in lookup::member_functions(self.session, &companion_type, name)? {
                    candidates.push((member.symbol, false));
                }
                if !candidates.is_empty() {
                    bound = Some(Box::new(Expr::Object {
                        class: companion.clone(),
                        companion_of: super::companion_of(self.session, &companion),
                        implicit: false,
                        ty: companion_type,
                        line,
                    }));
                }
            }
            // A constructor of an inner class of a class qualifier, unbound (`Outer::In` with an expected
            // `Outer.(Int) -> Outer.In`): the outer instance is the first parameter of the reference, so it
            // is a `KFunction2<Outer, Int, Outer.In>`. Derived from kotlinc output (fixture `inner15u20h`:
            // `MainKt$main$f$1` is an unbound `FunctionReferenceImpl` whose `invoke(LOuter;I)` makes the `In`).
            // The outer instance is the first of the function type's parameters, whether it is an extension
            // (`Outer.(Int) -> ..`) or a plain `(Outer, Int) -> ..` (fixture `inner15u20h`, `g` in probe `s15u20ha`).
            let unbound_parameters: Option<Vec<Type>> =
                expected_parts.as_ref().map(|(receiver, params, _)| {
                    receiver.iter().chain(params.iter()).cloned().collect()
                });
            if candidates.is_empty()
                && bound.is_none()
                && let Some(outer_id) = class_qualifier.clone()
                && let Some(all_params) = &unbound_parameters
                && let Some((_, _, expected_return)) = &expected_parts
                && let Some(inner) = self.session.class(&outer_id.nested(name))?
                && inner.is_inner
                && let Some(constructor) = inner
                    .constructors
                    .iter()
                    .filter(|c| !c.hidden_library_member())
                    .find(|c| c.params.len() + 1 == all_params.len())
                    .cloned()
            {
                let expected_receiver = &all_params[0];
                let expected_params = &all_params[1..];
                let inner_id = inner.id.clone();
                let class_type = Type::class(
                    inner_id.clone(),
                    inner
                        .type_params
                        .iter()
                        .map(|p| TypeArg::Type(Variance::Invariant, Type::param(*p)))
                        .collect(),
                );
                let mut substitution = HashMap::new();
                bind_type_parameters(&class_type, expected_return, &mut substitution);
                for (parameter, expected) in constructor.params.iter().zip(expected_params) {
                    bind_type_parameters(&parameter.ty, expected, &mut substitution);
                }
                let mut args: Vec<TypeArg> = vec![TypeArg::Type(
                    Variance::Invariant,
                    substitute(expected_receiver, &substitution),
                )];
                args.extend(
                    constructor.params.iter().map(|p| {
                        TypeArg::Type(Variance::Invariant, substitute(&p.ty, &substitution))
                    }),
                );
                args.push(TypeArg::Type(
                    Variance::Invariant,
                    substitute(&class_type, &substitution),
                ));
                let ty = Type::class(
                    ClassId::new("kotlin.reflect", format!("KFunction{}", args.len() - 1)),
                    args,
                );
                return Ok(Expr::CallableReference {
                    target: crate::fir::CallableTarget::Constructor(constructor),
                    bound: None,
                    ty,
                    line,
                    local_number: 0,
                    local_path: String::new(),
                    sam: None,
                    via_function: false,
                });
            }
            if candidates.is_empty()
                && let Some(member) = lookup::member_properties(self.session, ty, name)?
                    .into_iter()
                    .next()
            {
                // The property's type as the receiver's arguments give it (`Pair<String, ..>::first`
                // is a `String`).
                let property_type =
                    substitute(&self.property_type(&member.symbol)?, &member.substitution);
                // A property reference returns the property's type, so it does not fit an expected function
                // type whose return type it is not a subtype of. Checked for concrete class types only: a
                // type variable is fixed later by inference. Derived from kotlinc output (probe `15u35g2bbb`):
                // `twice("q", { it + it }, String::length)` with `finish: (T) -> String` gives
                // `inapplicable candidate(s): val length: Int`; the rule is not fetched at the pinned commit.
                if let Some((_, _, expected_return)) = &expected_parts
                    && is_class_without_params(&property_type)
                    && is_class_without_params(expected_return)
                    && !matches!(expected_return, Type::Class { id, .. } if *id == kotlin("Unit"))
                    && !self.session.is_subtype(&property_type, expected_return)?
                {
                    self.error(
                        line,
                        format!(
                            "inapplicable candidate(s): val {name}: {}",
                            self.describe(&property_type)
                        ),
                    );
                    return Ok(Checker::error_expr(line));
                }
                let ty = Type::class(
                    ClassId::new(
                        "kotlin.reflect",
                        if bound.is_some() {
                            "KProperty0"
                        } else {
                            "KProperty1"
                        },
                    ),
                    if bound.is_some() {
                        vec![TypeArg::Type(Variance::Out, property_type)]
                    } else {
                        vec![
                            TypeArg::Type(Variance::Invariant, ty.clone()),
                            TypeArg::Type(Variance::Out, property_type),
                        ]
                    },
                );
                return Ok(Expr::CallableReference {
                    target: crate::fir::CallableTarget::Property(member.symbol),
                    bound,
                    ty,
                    line,
                    local_number: 0,
                    local_path: String::new(),
                    sam: None,
                    via_function: false,
                });
            }
            // An extension property of the receiver's type (`User::upper`, `user::upper`), not generic:
            // its reference takes the receiver first, or is bound to it. Kotlin: compiler/fir (a property
            // reference to an extension).
            if candidates.is_empty() {
                for kind in lookup::IMPORT_KINDS.iter().rev() {
                    let found =
                        lookup::importing_scope_callables(self.session, self.file, *kind, name)?;
                    for property in found.properties {
                        let Some(receiver) = property.receiver.clone() else {
                            continue;
                        };
                        if !property.type_params.is_empty()
                            || !self.session.is_subtype(ty, &receiver)?
                        {
                            continue;
                        }
                        let property_type = self.property_type(&property)?;
                        let ty = if bound.is_some() {
                            Type::class(
                                ClassId::new("kotlin.reflect", "KProperty0"),
                                vec![TypeArg::Type(Variance::Out, property_type)],
                            )
                        } else {
                            Type::class(
                                ClassId::new("kotlin.reflect", "KProperty1"),
                                vec![
                                    TypeArg::Type(Variance::Invariant, ty.clone()),
                                    TypeArg::Type(Variance::Out, property_type),
                                ],
                            )
                        };
                        return Ok(Expr::CallableReference {
                            target: crate::fir::CallableTarget::Property(property),
                            bound,
                            ty,
                            line,
                            local_number: 0,
                            local_path: String::new(),
                            sam: None,
                            via_function: false,
                        });
                    }
                }
            }
            // A constructor of an inner class of the receiver's class is a reference bound to the receiver
            // (`o::In` for `Outer(2)::In`): the receiver is its outer instance. Derived from kotlinc output
            // (fixture `inner15u20h`: `MainKt$main$g$1` is a bound `FunctionReferenceImpl`).
            if candidates.is_empty()
                && let Some(outer) = bound.as_deref().cloned()
                && let Some(constructor) = self
                    .inner_constructors(&outer, name)?
                    .into_iter()
                    .map(|candidate| candidate.function)
                    .find(|c| match &expected_parts {
                        Some((_, params, _)) => c.params.len() == params.len(),
                        None => true,
                    })
            {
                let Some(outer_id) = outer.ty().class_id().cloned() else {
                    unreachable!("an inner class has an outer class");
                };
                let inner_id = outer_id.nested(name);
                let class_type = match self.session.class(&inner_id)? {
                    Some(class) => Type::class(
                        inner_id.clone(),
                        class
                            .type_params
                            .iter()
                            .map(|p| TypeArg::Type(Variance::Invariant, Type::param(*p)))
                            .collect(),
                    ),
                    None => Type::simple(inner_id.clone()),
                };
                let mut substitution = HashMap::new();
                if let Some((_, expected_params, expected_return)) = &expected_parts {
                    bind_type_parameters(&class_type, expected_return, &mut substitution);
                    for (parameter, expected) in constructor.params.iter().zip(expected_params) {
                        bind_type_parameters(&parameter.ty, expected, &mut substitution);
                    }
                }
                let mut args: Vec<TypeArg> = constructor
                    .params
                    .iter()
                    .map(|p| TypeArg::Type(Variance::Invariant, substitute(&p.ty, &substitution)))
                    .collect();
                let arity = args.len();
                args.push(TypeArg::Type(
                    Variance::Invariant,
                    substitute(&class_type, &substitution),
                ));
                let ty = Type::class(
                    ClassId::new("kotlin.reflect", format!("KFunction{arity}")),
                    args,
                );
                return Ok(Expr::CallableReference {
                    target: crate::fir::CallableTarget::Constructor(constructor),
                    bound: Some(Box::new(outer)),
                    ty,
                    line,
                    local_number: 0,
                    local_path: String::new(),
                    sam: None,
                    via_function: false,
                });
            }
        } else {
            for scope in self.scopes.iter().rev() {
                if let Some(found) = scope.functions.get(name) {
                    candidates.extend(found.iter().map(|f| (Rc::clone(f), f.receiver.is_some())));
                }
            }
            // `::member` inside a class refers to a member of an implicit receiver, bound to it.
            if candidates.is_empty() {
                for (_, receiver) in self.implicit_receivers() {
                    let members = lookup::member_functions(self.session, &receiver.ty, name)?;
                    if !members.is_empty() {
                        bound = Some(Box::new(self.receiver_expr(&receiver, line)));
                        candidates.extend(members.into_iter().map(|m| (m.symbol, false)));
                        break;
                    }
                }
            }
            for kind in lookup::IMPORT_KINDS.iter().rev() {
                if !candidates.is_empty() {
                    break;
                }
                // An explicit import of a member of an `object` or a companion (`import ...Uri.Companion.of`)
                // is bound to that object, as a reference through it is.
                if *kind == lookup::ImportKind::ExplicitSimple {
                    for (object, found) in
                        lookup::imported_object_members(self.session, self.file, name)?
                    {
                        if found.functions.is_empty() {
                            continue;
                        }
                        bound = Some(Box::new(Expr::Object {
                            class: object.clone(),
                            companion_of: super::companion_of(self.session, &object),
                            implicit: false,
                            ty: Type::simple(object.clone()),
                            line,
                        }));
                        candidates.extend(found.functions.into_iter().map(|f| (f, false)));
                        break;
                    }
                }
                if !candidates.is_empty() {
                    break;
                }
                let found =
                    lookup::importing_scope_callables(self.session, self.file, *kind, name)?;
                candidates.extend(found.functions.into_iter().map(|f| {
                    let extension = f.receiver.is_some();
                    (f, extension)
                }));
            }
            // A constructor of a class of the name is the reference when no function fits the expected
            // parameters without a `vararg` (`::PriorityList` takes a list, not the `vararg` values).
            let wanted = expected_parts.as_ref().map(|(_, params, _)| params.len());
            let function_fits = candidates.iter().any(|(f, _)| {
                wanted.is_none_or(|w| {
                    f.params.len() == w && f.params.iter().all(|p| p.vararg_element.is_none())
                })
            });
            if !function_fits
                && let Some(Qualifier::Class(id)) = self.qualifier_of_name(name)?
                && let Some(class) = self.session.class(&id)?
            {
                let class_type = Type::class(
                    id.clone(),
                    class
                        .type_params
                        .iter()
                        .map(|p| TypeArg::Type(Variance::Invariant, Type::param(*p)))
                        .collect(),
                );
                let constructor = class
                    .constructors
                    .iter()
                    .filter(|c| !c.hidden_library_member())
                    .find(|c| wanted.is_none_or(|w| c.params.len() == w))
                    .or_else(|| {
                        class
                            .constructors
                            .iter()
                            .filter(|c| !c.hidden_library_member())
                            .find(|c| wanted.is_some_and(|w| adapts_to(&c.params, w)))
                    })
                    .cloned();
                if let Some(constructor) = constructor {
                    // An inner class's constructor is bound to the implicit receiver of its outer class (`::In`
                    // inside `Outer` is `this::In`). Derived from kotlinc output (fixture `inner15u20h`: the
                    // reference in `Outer` gives `this` as the outer instance, as the sweep program `s15u20h` runs).
                    let bound_outer = if class.is_inner {
                        let outer_relative = id
                            .relative
                            .rsplit_once('.')
                            .map(|(outer, _)| outer.to_owned())
                            .unwrap_or_default();
                        let outer_id = ClassId::new(id.package.clone(), outer_relative);
                        let receiver = self
                            .implicit_receivers()
                            .into_iter()
                            .map(|(_, receiver)| receiver)
                            .find(|receiver| receiver.ty.class_id() == Some(&outer_id));
                        match receiver {
                            Some(receiver) => Some(Box::new(self.receiver_expr(&receiver, line))),
                            None => {
                                self.error(
                                    line,
                                    format!(
                                        "`{name}`: an inner class needs an instance of `{}` (row 15u20h)",
                                        outer_id.relative
                                    ),
                                );
                                return Ok(Checker::error_expr(line));
                            }
                        }
                    } else {
                        None
                    };
                    let used = wanted.unwrap_or(constructor.params.len());
                    // The class's type parameters are those of the expected function type, where
                    // it has them (`xs.let(::PriorityList)` with `xs: List<Weighted<T>>` is a
                    // `PriorityList<T>`), as for a generic function below.
                    let mut substitution = HashMap::new();
                    if let Some((_, expected_params, expected_return)) = &expected_parts {
                        bind_type_parameters(&class_type, expected_return, &mut substitution);
                        for (parameter, expected) in constructor.params.iter().zip(expected_params)
                        {
                            bind_type_parameters(&parameter.ty, expected, &mut substitution);
                        }
                    }
                    let mut args: Vec<TypeArg> = constructor
                        .params
                        .iter()
                        .take(used)
                        .map(|p| {
                            TypeArg::Type(Variance::Invariant, substitute(&p.ty, &substitution))
                        })
                        .collect();
                    let arity = args.len();
                    args.push(TypeArg::Type(
                        Variance::Invariant,
                        substitute(&class_type, &substitution),
                    ));
                    let ty = Type::class(
                        ClassId::new("kotlin.reflect", format!("KFunction{arity}")),
                        args,
                    );
                    return Ok(Expr::CallableReference {
                        target: crate::fir::CallableTarget::Constructor(constructor),
                        bound: bound_outer,
                        ty,
                        line,
                        local_number: 0,
                        local_path: String::new(),
                        sam: None,
                        via_function: false,
                    });
                }
            }
            // A top-level property (`::greeting`) is a `KProperty0` of its type; with no function of
            // the name, the property is the reference. Kotlin: compiler/fir (a property reference).
            if candidates.is_empty() {
                for kind in lookup::IMPORT_KINDS.iter().rev() {
                    let found =
                        lookup::importing_scope_callables(self.session, self.file, *kind, name)?;
                    if let Some(property) =
                        found.properties.into_iter().find(|p| p.receiver.is_none())
                    {
                        let property_type = self.property_type(&property)?;
                        // A `var` is a `KMutableProperty0`, invariant in its type. Kotlin: compiler/fir (a
                        // property reference to a mutable property).
                        let ty = if property.is_var {
                            Type::class(
                                ClassId::new("kotlin.reflect", "KMutableProperty0"),
                                vec![TypeArg::Type(Variance::Invariant, property_type)],
                            )
                        } else {
                            Type::class(
                                ClassId::new("kotlin.reflect", "KProperty0"),
                                vec![TypeArg::Type(Variance::Out, property_type)],
                            )
                        };
                        return Ok(Expr::CallableReference {
                            target: crate::fir::CallableTarget::Property(property),
                            bound: None,
                            ty,
                            line,
                            local_number: 0,
                            local_path: String::new(),
                            sam: None,
                            via_function: false,
                        });
                    }
                }
            }
        }
        let chosen = match &expected_parts {
            Some((expected_receiver, params, _)) => {
                let wanted = params.len() + usize::from(expected_receiver.is_some());
                let mut fitting_all = Vec::new();
                for candidate in &candidates {
                    if candidate.0.params.len() + usize::from(candidate.1) == wanted
                        && self.reference_fits(
                            &candidate.0,
                            candidate.1,
                            receiver_type.as_ref(),
                            expected_receiver.as_ref(),
                            params,
                        )?
                    {
                        fitting_all.push(candidate.clone());
                    }
                }
                // Of the fitting overloads the most specific one is chosen (`forEach(::println)` over `Int` is
                // `println(Int)`, not `println(Any?)`, which also fits). Derived from kotlinc output (probe
                // `p1`, `foreachref15u43d2`); the overload resolution is the most-specific rule of kotlinc's
                // `ConeOverloadConflictResolver`, not fetched at the pinned commit.
                let mut fitting = fitting_all.first().cloned();
                for candidate in &fitting_all {
                    let mut most_specific = true;
                    for other in &fitting_all {
                        if std::ptr::eq(candidate.0.as_ref(), other.0.as_ref()) {
                            continue;
                        }
                        if !self.params_more_specific(&candidate.0, &other.0)? {
                            most_specific = false;
                            break;
                        }
                    }
                    if most_specific {
                        fitting = Some(candidate.clone());
                        break;
                    }
                }
                fitting
                    .or_else(|| {
                        candidates
                            .iter()
                            .find(|(f, takes_receiver)| {
                                f.params.len() + usize::from(*takes_receiver) == wanted
                            })
                            .cloned()
                    })
                    .or_else(|| {
                        candidates
                            .iter()
                            .find(|(f, takes_receiver)| {
                                wanted
                                    .checked_sub(usize::from(*takes_receiver))
                                    .is_some_and(|w| adapts_to(&f.params, w))
                            })
                            .cloned()
                    })
                    .or_else(|| candidates.first().cloned())
            }
            None => candidates.first().cloned(),
        };
        let Some((function, takes_receiver)) = chosen else {
            self.error(line, format!("unresolved callable reference `{name}`"));
            return Ok(Checker::error_expr(line));
        };
        // The reference's type is the referenced function's own signature, as a `KFunctionN`; the
        // receiver's type arguments are substituted, and a receiver that is not bound comes first.
        let mut substitution = match &receiver_type {
            Some(ty) if function.receiver.is_none() => self.member_substitution(ty, &function)?,
            _ => HashMap::new(),
        };
        // A generic function's type parameters are those of the expected function type, where it
        // has them (`::enumValueOf` as `(String) -> T`).
        if let Some((_, expected_params, expected_return)) = &expected_parts {
            let function_return = self.function_return_type(&function)?;
            bind_type_parameters(&function_return, expected_return, &mut substitution);
            // An unbound extension takes its receiver as the first expected parameter.
            let mut expected_values: &[Type] = expected_params;
            if takes_receiver
                && let Some(receiver) = &function.receiver
                && let Some((first, rest)) = expected_params.split_first()
            {
                self.bind_receiver(receiver, first, &mut substitution)?;
                expected_values = rest;
            }
            for (parameter, expected) in function.params.iter().zip(expected_values) {
                bind_type_parameters(&parameter.ty, expected, &mut substitution);
            }
        }
        let mut return_type = substitute(&self.function_return_type(&function)?, &substitution);
        // A reference to a Java class's `toString()` is the member of `Any`, whose result is a
        // `String`, not a platform type (`UUID::toString` is a `KFunction1<UUID, String>`: kotlinc fixes
        // `BiDiMapping(UUID::fromString, UUID::toString)` to `BiDiMapping<String, UUID!>`).
        if matches!(function.origin, crate::symbols::Origin::Java)
            && function.name == "toString"
            && function.params.is_empty()
            && !function.flags.is_static
            && let Type::Flexible(lower, _) = &return_type
        {
            return_type = lower.as_ref().clone();
        }
        // A function reference returns the function's return type, so it does not fit an expected function
        // type whose return type it is not a subtype of (`twice("q", { it + it }, ::len)` with `finish:
        // (T) -> String` and `fun len(s: String): Int`). Checked for concrete class types of a non-generic,
        // non-extension function only; the rule is derived from kotlinc output (probe `15u35g2bbba`:
        // `inapplicable candidate(s): fun len(s: String): Int`), not fetched at the pinned commit. An extension
        // has kotlinc's list of candidates as its message: see the block before `let mut params`.
        if let Some((_, _, expected_return)) = &expected_parts
            && function.receiver.is_none()
            && function.type_params.is_empty()
            && is_class_without_params(&return_type)
            && is_class_without_params(expected_return)
            && !matches!(expected_return, Type::Class { id, .. } if *id == kotlin("Unit"))
            && !self.session.is_subtype(&return_type, expected_return)?
        {
            let mut signature = Vec::new();
            for parameter in &function.params {
                let ty = substitute(&parameter.ty, &substitution);
                signature.push(format!("{}: {}", parameter.name, self.describe(&ty)));
            }
            self.error(
                line,
                format!(
                    "inapplicable candidate(s): fun {name}({}): {}",
                    signature.join(", "),
                    self.describe(&return_type)
                ),
            );
            return Ok(Checker::error_expr(line));
        }
        // An extension reference (`String::trim` for `finish: (T) -> Int`) whose return type is a concrete class
        // that is not a subtype of the expected concrete return type: kotlinc reports every candidate of the name
        // as `none of the following candidates is applicable:`, one `fun Receiver.name(params): Ret` line each. It
        // is an error only when no candidate of the name fits (a candidate with a type-variable or non-class
        // return is assumed to fit). Derived from kotlinc output (probe `15u35g2bbbaa`: `String::trim` lists
        // `CharSequence.trim` and `String.trim` for each overload); kotlinc's candidate order is the stdlib
        // declaration order, not reproduced here. The rule is not fetched at the pinned commit.
        if let Some((_, _, expected_return)) = &expected_parts
            && function.receiver.is_some()
            && receiver_type.is_some()
            && function.type_params.is_empty()
            && is_class_without_params(&return_type)
            && is_class_without_params(expected_return)
            && !matches!(expected_return, Type::Class { id, .. } if *id == kotlin("Unit"))
            && !self.session.is_subtype(&return_type, expected_return)?
        {
            let mut fits = false;
            for (candidate, _) in &candidates {
                let ret = self.function_return_type(candidate)?;
                if !is_class_without_params(&ret)
                    || self.session.is_subtype(&ret, expected_return)?
                {
                    fits = true;
                    break;
                }
            }
            if !fits {
                let mut lines = vec!["none of the following candidates is applicable:".to_owned()];
                for (candidate, _) in &candidates {
                    let receiver = match &candidate.receiver {
                        Some(receiver) => format!("{}.", self.describe(receiver)),
                        None => String::new(),
                    };
                    let mut signature = Vec::new();
                    for parameter in &candidate.params {
                        let text = match &parameter.vararg_element {
                            Some(element) => {
                                format!("vararg {}: {}", parameter.name, self.describe(element))
                            }
                            None => format!("{}: {}", parameter.name, self.describe(&parameter.ty)),
                        };
                        signature.push(text);
                    }
                    let ret = self.function_return_type(candidate)?;
                    lines.push(format!(
                        "fun {receiver}{name}({}): {}",
                        signature.join(", "),
                        self.describe(&ret)
                    ));
                }
                self.error(line, lines.join("\n  "));
                return Ok(Checker::error_expr(line));
            }
        }
        let mut params: Vec<Type> = Vec::new();
        if takes_receiver {
            // The receiver is the type the reference names (`String::isEmpty` takes a `String`, though
            // the extension is declared on `CharSequence`), as kotlinc types it.
            match (&receiver_type, &function.receiver) {
                (Some(named), _) if !matches!(named, Type::Error) => params.push(named.clone()),
                (_, Some(receiver)) => params.push(substitute(receiver, &substitution)),
                _ => params.push(Type::Error),
            }
        }
        // A reference adapted to fewer arguments leaves the rest to their defaults.
        let used = match &expected_parts {
            Some((expected_receiver, expected_params, _)) => (expected_params.len()
                + usize::from(expected_receiver.is_some()))
            .saturating_sub(usize::from(takes_receiver))
            .min(function.params.len()),
            None => function.params.len(),
        };
        params.extend(
            function
                .params
                .iter()
                .take(used)
                .map(|p| substitute(&p.ty, &substitution)),
        );
        let ty = Type::class(
            ClassId::new("kotlin.reflect", format!("KFunction{}", params.len())),
            {
                let mut args: Vec<TypeArg> = params
                    .into_iter()
                    .map(|p| TypeArg::Type(Variance::Invariant, p))
                    .collect();
                args.push(TypeArg::Type(Variance::Invariant, return_type));
                args
            },
        );
        Ok(Expr::CallableReference {
            target: crate::fir::CallableTarget::Function(function),
            bound,
            ty,
            line,
            local_number: 0,
            local_path: String::new(),
            sam: None,
            via_function: false,
        })
    }
}

/// Binds the type parameters that `pattern` has directly to the types they stand for in `actual`, as
/// `T` in `(String) -> T` stands for the expected function type's result. A parameter that is already
/// bound keeps its binding.
fn bind_type_parameters(
    pattern: &Type,
    actual: &Type,
    substitution: &mut HashMap<TypeParamId, TypeArg>,
) {
    match pattern {
        Type::Param { id, .. } => {
            substitution
                .entry(*id)
                .or_insert_with(|| TypeArg::Type(Variance::Invariant, actual.clone()));
        }
        Type::Class { args, .. } => {
            if let Type::Class {
                args: actual_args, ..
            } = actual
            {
                for (argument, actual_argument) in args.iter().zip(actual_args) {
                    if let (TypeArg::Type(_, argument), TypeArg::Type(_, actual_argument)) =
                        (argument, actual_argument)
                    {
                        bind_type_parameters(argument, actual_argument, substitution);
                    }
                }
            }
        }
        _ => {}
    }
}

/// Whether a type is a class type whose arguments are all class types too (no type variable anywhere in it).
/// A type's text with the package of each class name removed (`kotlin.collections.List<kotlin.Int>` is
/// `List<Int>`), as kotlinc names types in its messages.
fn without_packages(text: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in text.chars() {
        if matches!(c, '<' | '>' | ',' | ' ' | '?') {
            out.push_str(word.rsplit('.').next().unwrap_or(""));
            word.clear();
            out.push(c);
        } else {
            word.push(c);
        }
    }
    out.push_str(word.rsplit('.').next().unwrap_or(""));
    out
}

fn is_class_without_params(ty: &Type) -> bool {
    match ty {
        Type::Class { args, .. } => args.iter().all(|arg| match arg {
            TypeArg::Star => true,
            TypeArg::Type(_, inner) => is_class_without_params(inner),
        }),
        _ => false,
    }
}

/// Whether a callable reference to a function with these parameters can be adapted to `wanted`
/// arguments: the parameters after them have defaults (callable reference adaptation).
fn adapts_to(params: &[crate::symbols::ValueParam], wanted: usize) -> bool {
    wanted <= params.len() && params[wanted..].iter().all(|p| p.has_default)
}

/// The smart-cast key of an expression: a local, `this`, or a stable property of a stable value
/// (through casts).
/// The type a `var` of a nullable primitive type (`Int?`, `Double?`, `Char?`, ...) is smart cast to by an
/// assignment of a non-null value of the same primitive (`x = 5`, `x = x ?: 4`), `None` for any other
/// declared or assigned type. Derived from kotlinc output (fixture `nullsmart15u12`: `aconst_null; astore;
/// iconst_5; Integer.valueOf; astore; aload; Integer.intValue`; fixture `nullsmart15u12d`: `Double.valueOf;
/// astore; aload; Double.doubleValue`).
fn assigned_int(declared: &Type, value: &Expr<'_>) -> Option<Type> {
    const PRIMITIVES: [&str; 8] = [
        "kotlin/Int",
        "kotlin/Long",
        "kotlin/Double",
        "kotlin/Float",
        "kotlin/Short",
        "kotlin/Byte",
        "kotlin/Char",
        "kotlin/Boolean",
    ];
    let primitive_id = |ty: &Type| match ty {
        Type::Class { id, nullable, .. } if PRIMITIVES.contains(&id.internal_name().as_str()) => {
            Some((id.internal_name(), *nullable))
        }
        _ => None,
    };
    let (Some((declared_id, true)), Some((value_id, false))) =
        (primitive_id(declared), primitive_id(&value.ty()))
    else {
        return None;
    };
    (declared_id == value_id).then(|| value.ty())
}

/// Whether an assignment makes a `var` of nullable type known to be `null` (`x = null`).
/// The known value of the receiver of a safe call (`Some(true)`: `null`; `Some(false)`: a `String` literal).
/// kotlinc folds such a call: a `null` value makes the whole call `null`, a literal value needs no null test
/// (`val s: String? = null; println(s?.length)` is `aconst_null`; `val t: String? = "abc"; t?.length` is
/// `aload; invokevirtual length`). Derived from kotlinc output (sweep `s07`, probes `q5a1`, `q5a1b`); the
/// bytecode rule is `RedundantNullCheckMethodTransformer.kt:transformTrivialChecks`.
fn known_safe_receiver(value: &Expr<'_>, locals: &[Local], lambda_base: usize) -> Option<bool> {
    match value {
        // A `null` literal receiver: `null?.hashCode()` is `aconst_null` (derived from kotlinc output, probe `m3`
        // of row 15u36ah2; it was refused by the stack-depth check before).
        Expr::Const {
            value: Constant::Null,
            ..
        } => Some(true),
        // A local a lambda captures is not known in the lambda's body (`known_local_null`).
        Expr::GetLocal { id, .. } if (*id as usize) >= lambda_base => {
            locals.get(*id as usize).and_then(|local| local.known_null)
        }
        _ => None,
    }
}

/// Applies `known_safe_receiver` to the call or property access on it: `null` becomes the constant `null`
/// of the call's type, a literal receiver makes the access non-safe (its type stays nullable, so `println`
/// picks the same overload).
fn fold_known_safe<'a>(expr: Expr<'a>, known: Option<bool>) -> Expr<'a> {
    // An inline call keeps its expansion (its `nop` and its `dup; checkNotNullExpressionValue; goto`), which the fold
    // does not rebuild: it is left to the null test (row 15u14a5a1).
    if matches!(&expr, Expr::Call { function, .. } if function.flags.inline) {
        return expr;
    }
    match known {
        Some(true) => {
            let line = match &expr {
                Expr::Call { line, .. } | Expr::GetProperty { line, .. } => *line,
                _ => 0,
            };
            Expr::Const {
                value: Constant::Null,
                ty: expr.ty(),
                line,
            }
        }
        Some(false) => {
            let mut expr = expr;
            if let Expr::Call { safe, ty, .. } | Expr::GetProperty { safe, ty, .. } = &mut expr {
                *safe = false;
                *ty = ty.clone().with_nullable(true);
            }
            expr
        }
        None => expr,
    }
}

/// The local read as the receiver of a safe call or safe property access (`s` in `s?.length`).
fn safe_receiver_local(expr: &Expr<'_>) -> Option<LocalId> {
    match expr {
        Expr::Call {
            safe: true,
            dispatch: Some(receiver),
            ..
        }
        | Expr::GetProperty {
            safe: true,
            dispatch: Some(receiver),
            ..
        } => match receiver.as_ref() {
            Expr::GetLocal { id, .. } => Some(*id),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a `val` initializer is `null` on every path: a `null` literal, an inline `run` or `let` (not a safe call)
/// whose lambda ends in such an expression, or an `if` whose branches both are. kotlinc's nullability analysis
/// follows the stored value through the inlined body, so `val h: String? = run { null }; h ?: "n"` is `ldc "n"`
/// as after `= null` (derived from kotlinc output, probes `h`, `v1`, `v2`, `v5`, `v7` of row 15u35a5bb). The local
/// is still stored.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt:transformTrivialChecks
fn yields_null(value: &Expr<'_>) -> bool {
    yields_on_every_path(value, |leaf| {
        matches!(
            leaf,
            Expr::Const {
                value: Constant::Null,
                ..
            }
        )
    })
}

/// Whether a `val` initializer is a `String` or `Int` literal on every path, through the same shapes as `yields_null`.
/// kotlinc folds the elvis, the `!!` and the safe call on the local to the non-null value, as after `= "x"`:
/// `val h: String? = run { "x" }; h ?: "n"` is `aload_0; println`, and so is `if (c) "a" else "b"` and
/// `run { if (c) "a" else "b" }` (derived from kotlinc output, probes `a`, `b`, `d`, `e`, `f` of row 15u35a5bba).
/// A call result of a non-null type is not known: `run { f() }` keeps `dup; ifnonnull` (probe `c`).
fn yields_non_null_literal(value: &Expr<'_>) -> bool {
    yields_on_every_path(value, |leaf| {
        matches!(
            leaf,
            Expr::Const {
                value: Constant::String(_) | Constant::Int(_),
                ..
            }
        )
    })
}

/// Whether `value` is `leaf` on every path: the leaf itself, a block ending in such, an inline `run` or `let`
/// (not a safe call) whose lambda ends in such, an `if` whose branches both are, or a `when` whose branches all are
/// (`run { when (c) { true -> "a"; else -> "b" } }`, probe `w` of row 15u35a5bbaa: kotlinc folds `h ?: "n"` to
/// `aload_1; println`, as for the `if`).
fn yields_on_every_path(value: &Expr<'_>, leaf: fn(&Expr<'_>) -> bool) -> bool {
    if leaf(value) {
        return true;
    }
    match value {
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if yields_on_every_path(last, leaf))
        }
        Expr::Call {
            function,
            args,
            safe: false,
            ..
        } if function.flags.inline
            && matches!(function.name.as_str(), "run" | "let")
            && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin") =>
        {
            matches!(args.as_slice(), [Argument::Value(Expr::Lambda(lambda))] if yields_on_every_path(&lambda.body, leaf))
        }
        Expr::If {
            then,
            otherwise: Some(otherwise),
            ..
        } => yields_on_every_path(then, leaf) && yields_on_every_path(otherwise, leaf),
        Expr::When { branches, .. } => {
            !branches.is_empty()
                && branches
                    .iter()
                    .all(|branch| yields_on_every_path(&branch.body, leaf))
        }
        _ => false,
    }
}

fn assigned_null(declared: &Type, value: &Expr<'_>) -> bool {
    declared.is_marked_nullable()
        && matches!(
            value,
            Expr::Const {
                value: Constant::Null,
                ..
            }
        )
}

pub fn flow_key(session: &Session<'_>, expr: &Expr<'_>) -> Option<FlowKey> {
    match expr {
        Expr::GetLocal { id, .. } => Some(FlowKey::Local(*id)),
        Expr::This { target, .. } => Some(FlowKey::This(target.clone())),
        Expr::TypeOp {
            operator: TypeOperator::SmartCast,
            operand,
            ..
        } => flow_key(session, operand),
        // A safe read `o?.q` is the same stable place as `o.q` (derived from kotlinc output, probe `pf` of row
        // 15u35g1acaa: `o?.q as F; o?.q as? F` reads the second `o?.q` smart cast to `F`).
        Expr::GetProperty {
            property: PropertyTarget::Property(property),
            dispatch,
            extension: None,
            ..
        } if is_stable(session, property, dispatch.as_deref()) => {
            let receiver = match dispatch {
                Some(dispatch) => flow_key(session, dispatch)?,
                None => FlowKey::This(ThisTarget::Receiver(0)),
            };
            Some(FlowKey::Member(
                Box::new(receiver),
                Rc::as_ptr(property) as usize,
            ))
        }
        _ => None,
    }
}

/// Whether smart casts apply to a property read.
// Kotlin: compiler/fir/semantics/src/org/jetbrains/kotlin/fir/resolve/dfa/DfaVariables.kt
// (`propertyStability`, `getStability`): a `val` without a delegate or custom getter that is
// private, or final, or open but read from a value of a final type; from this module only.
fn is_stable(
    session: &Session<'_>,
    property: &crate::symbols::PropertySymbol<'_>,
    dispatch: Option<&Expr<'_>>,
) -> bool {
    if property.is_var
        || property.receiver.is_some()
        || !matches!(property.origin, Origin::Source { .. })
    {
        return false;
    }
    if let Some(declaration) = property.declaration
        && (declaration.delegate.is_some()
            || declaration
                .getter
                .as_ref()
                .is_some_and(|g| g.body.is_some()))
    {
        return false;
    }
    if property.visibility == crate::symbols::Visibility::Private
        || property.modality == crate::symbols::Modality::Final
    {
        return true;
    }
    dispatch.is_some_and(|value| has_final_type(session, &value.ty()))
}

/// Whether a type's class is final (`ConeKotlinType.isFinal`).
fn has_final_type(session: &Session<'_>, ty: &Type) -> bool {
    match ty {
        Type::Flexible(lower, _) => has_final_type(session, lower),
        Type::Class { id, .. } => matches!(
            session.class(id),
            Ok(Some(class)) if class.modality == crate::symbols::Modality::Final
                && !matches!(class.kind, ClassKind::Interface)
        ),
        Type::Param { id, .. } => session
            .type_param(*id)
            .bounds
            .clone()
            .iter()
            .any(|bound| has_final_type(session, bound)),
        Type::Error => false,
    }
}

/// The value of an integer literal expression of an expected `Long` (`val x: Long = 1 + 2`, a `Long` parameter):
/// kotlinc types such an expression as an integer literal type, which takes the expected type, so its value is a
/// `Long` constant. `None` when the expected type is not `Long`, the expression is not made of unsuffixed literals
/// (`+ - * / %`, parentheses, a prefix sign), it divides by zero, or its value leaves the `Long` range.
/// Derived from kotlinc output, probes `m1` and `l1`.
pub(crate) fn long_literal_arithmetic(expr: &ast::Expr, expected: Option<&Type>) -> Option<i128> {
    let is_long = expected
        .and_then(|t| t.class_id())
        .is_some_and(|id| id.internal_name() == "kotlin/Long");
    if !is_long {
        return None;
    }
    let value = integer_literal_expression(expr)?;
    (i128::from(i64::MIN)..=i128::from(i64::MAX))
        .contains(&value)
        .then_some(value)
}

/// The value of an expression of unsuffixed integer literals and arithmetic on them, with no overflow of `i128`.
pub(crate) fn integer_literal_expression(expr: &ast::Expr) -> Option<i128> {
    match expr {
        ast::Expr::Integer { text, .. } if !text.ends_with(['L', 'u', 'U']) => {
            let clean = text.replace('_', "");
            if let Some(hex) = clean
                .strip_prefix("0x")
                .or_else(|| clean.strip_prefix("0X"))
            {
                i128::from_str_radix(hex, 16).ok()
            } else if let Some(binary) = clean
                .strip_prefix("0b")
                .or_else(|| clean.strip_prefix("0B"))
            {
                i128::from_str_radix(binary, 2).ok()
            } else {
                clean.parse().ok()
            }
        }
        ast::Expr::Parenthesized(inner) => integer_literal_expression(inner),
        ast::Expr::Prefix {
            operator, operand, ..
        } if operator == "-" => integer_literal_expression(operand).map(|value| -value),
        ast::Expr::Binary {
            operator,
            left,
            right,
            ..
        } => {
            let left = integer_literal_expression(left)?;
            let right = integer_literal_expression(right)?;
            match operator.as_str() {
                "+" => left.checked_add(right),
                "-" => left.checked_sub(right),
                "*" => left.checked_mul(right),
                "/" => left.checked_div(right),
                "%" => left.checked_rem(right),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether an `if` or `when` expression whose every result is an integer literal expression (`if (c) 1 else 2`)
/// is an integer literal type, which takes the type its context expects (`f(if (c) 1 else 2)` of a `Long`
/// parameter). Derived from kotlinc output, probe `n3`.
pub(crate) fn integer_literal_choice(expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::If {
            then,
            otherwise: Some(otherwise),
            ..
        } => integer_literal_choice_branch(then) && integer_literal_choice_branch(otherwise),
        ast::Expr::When { entries, .. } => {
            entries.iter().any(|entry| entry.conditions.is_empty())
                && entries
                    .iter()
                    .all(|entry| integer_literal_choice_branch(&entry.body))
        }
        _ => false,
    }
}

fn integer_literal_choice_branch(expr: &ast::Expr) -> bool {
    integer_literal_expression(expr).is_some() || integer_literal_choice(expr)
}

/// An integer literal, typed by its suffix and by the type its context expects.
fn integer_literal<'a>(text: &str, expected: Option<&Type>, line: u32, negative: bool) -> Expr<'a> {
    let clean = text.replace('_', "");
    let (digits, long_suffix) = match clean.strip_suffix('L') {
        Some(digits) => (digits.to_owned(), true),
        None => (clean.clone(), false),
    };
    // An unsigned literal (`5u`, `5uL`) is a `UInt` or a `ULong`, not a signed number: its value is
    // the bits of the underlying `int` or `long` (derived from kotlinc output, fixture uprint15u13f1:
    // `18000000000000000000uL` is `ULong.box-impl(-446744073709551616)`).
    let unsigned = digits.ends_with(['u', 'U']);
    let digits = digits.trim_end_matches(['u', 'U']).to_owned();
    let value: i128 = if let Some(hex) = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        i128::from_str_radix(hex, 16).unwrap_or(0)
    } else if let Some(binary) = digits
        .strip_prefix("0b")
        .or_else(|| digits.strip_prefix("0B"))
    {
        i128::from_str_radix(binary, 2).unwrap_or(0)
    } else {
        digits.parse().unwrap_or(0)
    };
    let value = if negative { -value } else { value };
    let expected_class = expected
        .and_then(|t| t.class_id())
        .map(|id| id.relative.clone());
    // A `u` literal is a `UInt` unless it is above `UInt.MAX_VALUE` or the expected type is `ULong`
    // (kotlinc's choice; derived from kotlinc output, fixtures uprint15u13f1 and umap15u13f2).
    if unsigned {
        // An unsigned literal of an expected `UByte` or `UShort` is a constant of the underlying `Byte` or `Short`.
        match expected_class.as_deref() {
            Some("UByte") if !long_suffix => {
                return Expr::Const {
                    value: Constant::Byte(value as u8 as i8),
                    ty: Type::simple(kotlin("UByte")),
                    line,
                };
            }
            Some("UShort") if !long_suffix => {
                return Expr::Const {
                    value: Constant::Short(value as u16 as i16),
                    ty: Type::simple(kotlin("UShort")),
                    line,
                };
            }
            _ => {}
        }
        let as_long = long_suffix
            || expected_class.as_deref() == Some("ULong")
            || value > i128::from(u32::MAX);
        return if as_long {
            Expr::Const {
                value: Constant::Long(value as i64),
                ty: Type::simple(kotlin("ULong")),
                line,
            }
        } else {
            Expr::Const {
                value: Constant::Int(value as u32 as i32),
                ty: Type::simple(kotlin("UInt")),
                line,
            }
        };
    }
    let (constant, name) = match expected_class.as_deref() {
        _ if long_suffix => (Constant::Long(value as i64), "Long"),
        Some("Long") => (Constant::Long(value as i64), "Long"),
        Some("Short") => (Constant::Short(value as i16), "Short"),
        Some("Byte") => (Constant::Byte(value as i8), "Byte"),
        _ if value > i128::from(i32::MAX) || value < i128::from(i32::MIN) => {
            (Constant::Long(value as i64), "Long")
        }
        _ => (Constant::Int(value as i32), "Int"),
    };
    Expr::Const {
        value: constant,
        ty: Type::simple(kotlin(name)),
        line,
    }
}

/// Replaces reads of a temporary local with an expression (an argument checked before the call).
fn replace_local<'a>(expr: Expr<'a>, id: LocalId, value: Expr<'a>) -> Expr<'a> {
    match expr {
        Expr::GetLocal { id: found, .. } if found == id => value,
        Expr::Call {
            function,
            dispatch,
            extension,
            type_args,
            args,
            safe,
            in_operator,
            ty,
            line,
            end_line,
            site,
        } => Expr::Call {
            in_operator,
            site,
            function,
            dispatch: dispatch.map(|d| Box::new(replace_local(*d, id, value.clone()))),
            extension: extension.map(|e| Box::new(replace_local(*e, id, value.clone()))),
            type_args,
            args: args
                .into_iter()
                .map(|arg| match arg {
                    Argument::Value(v) => Argument::Value(replace_local(v, id, value.clone())),
                    other => other,
                })
                .collect(),
            safe,
            ty,
            line,
            end_line,
        },
        Expr::TypeOp {
            operator,
            operand,
            target,
            ty,
            line,
        } => Expr::TypeOp {
            operator,
            operand: Box::new(replace_local(*operand, id, value)),
            target,
            ty,
            line,
        },
        other => other,
    }
}

/// The first line of an expression: the line where its leftmost receiver or callee starts.
fn leftmost_line(expr: &ast::Expr) -> u32 {
    match expr {
        ast::Expr::Member { receiver, .. } | ast::Expr::Index { receiver, .. } => {
            match leftmost_line(receiver) {
                0 => match expr {
                    ast::Expr::Member { line, .. } | ast::Expr::Index { line, .. } => *line,
                    _ => 0,
                },
                line => line,
            }
        }
        ast::Expr::Call { callee, .. } => leftmost_line(callee),
        ast::Expr::Parenthesized(inner) => leftmost_line(inner),
        other => other.line(),
    }
}

/// The type of an undeclared parameter of a lambda: `Int!` for a non-null class type of a Java SAM's lambda (its
/// parameters are platform types), otherwise the expected type. Derived from kotlinc output (probe `a` of row
/// 15u40e1aaa: `val y = it; foo(y)` checks the wrapper at the use).
fn platform_lambda_parameter(expected: Type, platform_sam: bool) -> Type {
    match expected {
        Type::Class {
            nullable: false, ..
        } if platform_sam => Type::Flexible(
            Box::new(expected.clone()),
            Box::new(expected.with_nullable(true)),
        ),
        other => other,
    }
}

/// The Boolean constants a `when` condition compares the subject with (`true`, `false`, through `||`).
fn boolean_constants(condition: &Expr<'_>, values: &mut Vec<bool>) {
    match condition {
        Expr::Or { left, right, .. } => {
            boolean_constants(left, values);
            boolean_constants(right, values);
        }
        Expr::Equality { right, .. } => {
            if let Expr::Const {
                value: Constant::Boolean(value),
                ..
            } = &**right
            {
                values.push(*value);
            }
        }
        _ => {}
    }
}
