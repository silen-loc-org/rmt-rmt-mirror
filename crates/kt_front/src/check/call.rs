//! Call resolution: candidates by tower level, applicability with inference, the most specific
//! candidate, and completion (lambdas, then the remaining type variables).
//!
//! Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/calls/tower/
//! FirTowerResolveTask.kt (levels), compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/
//! calls/ (argument mapping in FirCallArgumentsProcessor/`mapArguments`, applicability in
//! ResolutionStages.kt), and ConeOverloadConflictResolver.kt (the most specific candidate).

use std::collections::HashMap;
use std::rc::Rc;

use kt_parse::ast;

use super::infer::Inference;
use super::lookup::{self, ImportKind, Member};
use super::{Checker, ReceiverValue, TowerElement};
use crate::fir::{Argument, Expr};
use crate::fir::{LocalKind, Statement};
use crate::names::ClassId;
use crate::relations::is_nothing;
use crate::session::substitute;
use crate::symbols::{ClassKind, FunctionSymbol, Origin, Owner, ValueParam};
use crate::types::{Type, TypeArg, TypeParamId, Variance, kotlin};

/// An argument before a candidate is chosen.
#[derive(Clone)]
pub enum PreValue<'a> {
    Checked(Expr<'a>),
    /// A generic call whose type variables had no constraints of their own (`emptyMap()`): it is
    /// matched by class, then checked again against the parameter's type.
    Generic(&'a ast::Expr, Expr<'a>),
    /// An integer literal: its value, typed once the parameter is known.
    Integer(&'a ast::Expr),
    /// A lambda, with its label.
    Lambda(&'a ast::Lambda, Option<String>),
    /// A callable reference or anonymous function, checked against the parameter's type.
    Deferred(&'a ast::Expr),
}

#[derive(Clone)]
pub struct PreArg<'a> {
    pub name: Option<String>,
    pub spread: bool,
    pub value: PreValue<'a>,
    /// The lambda written after the parentheses, which goes to the last parameter.
    pub trailing: bool,
}

/// The receiver a call was written with.
#[derive(Clone)]
pub enum Explicit<'a> {
    None,
    Value { value: Expr<'a>, safe: bool },
    Super(Expr<'a>),
}

/// A candidate: the function and its receivers.
#[derive(Clone)]
pub struct Candidate<'a> {
    pub function: Rc<FunctionSymbol<'a>>,
    /// The substitution of the declaring class as seen from the dispatch receiver's type.
    pub substitution: HashMap<TypeParamId, TypeArg>,
    pub dispatch: Option<Expr<'a>>,
    pub extension: Option<Expr<'a>>,
    /// A constructor: the class type to construct (its parameters are inferred).
    pub constructor_class: Option<Type>,
    /// A SAM constructor (`Filter { ... }`): the interface type.
    pub sam: Option<Type>,
    /// The outer instance of an inner class's constructor, when the call names it (`Outer(4).In()`).
    pub outer: Option<Expr<'a>>,
    /// A call of `invoke` on a value of function type: the value is the dispatch receiver.
    pub invoke: bool,
}

/// How each parameter of a candidate gets its value.
#[derive(Clone, Debug)]
enum Mapped {
    Single(usize),
    Vararg(Vec<usize>),
    Default,
}

/// An applicable candidate with its inference.
#[derive(Clone)]
struct Applicable<'s, 'a> {
    candidate: Candidate<'a>,
    mapping: Vec<Mapped>,
    inference: Inference<'s, 'a>,
    /// The candidate's parameters with its type parameters replaced by variables.
    params: Vec<ValueParam>,
    return_type: Type,
    type_args: Vec<Type>,
    receiver: Option<Type>,
    /// How many arguments need a SAM conversion: such a candidate is less specific than one that
    /// takes the arguments as they are (ConeOverloadConflictResolver's SAM discrimination).
    sam_conversions: usize,
    /// The arguments that take a `vararg` parameter's element type (not a spread or an array).
    element_args: Vec<usize>,
    /// The variables that the receiver bounds before the arguments are checked (see `bounded_before` in the argument loop).
    bounded_before: Vec<TypeParamId>,
}

impl<'s, 'a> Checker<'s, 'a> {
    /// Checks the arguments that do not depend on the candidate.
    pub fn pre_arguments(
        &mut self,
        arguments: &'a [ast::Argument],
        trailing: Option<&'a ast::Lambda>,
    ) -> Result<Vec<PreArg<'a>>, String> {
        let mut out = Vec::with_capacity(arguments.len() + 1);
        for argument in arguments {
            out.push(PreArg {
                name: argument.name.clone(),
                spread: argument.spread,
                value: self.pre_value(&argument.value)?,
                trailing: false,
            });
        }
        if let Some(lambda) = trailing {
            out.push(PreArg {
                name: None,
                spread: false,
                value: PreValue::Lambda(lambda, lambda.label.clone()),
                trailing: true,
            });
        }
        Ok(out)
    }

    fn pre_value(&mut self, value: &'a ast::Expr) -> Result<PreValue<'a>, String> {
        Ok(match value {
            ast::Expr::Lambda(lambda) => PreValue::Lambda(lambda, lambda.label.clone()),
            ast::Expr::Labeled { label, value, .. }
                if matches!(value.as_ref(), ast::Expr::Lambda(_)) =>
            {
                // Not reached from user input: the match guard above already matched a lambda.
                let ast::Expr::Lambda(lambda) = value.as_ref() else {
                    unreachable!()
                };
                PreValue::Lambda(lambda, Some(label.clone()))
            }
            ast::Expr::Parenthesized(inner) if matches!(inner.as_ref(), ast::Expr::Lambda(_)) => {
                self.pre_value(inner)?
            }
            // An integer literal takes the type of the parameter it is passed for, unless it has the
            // `L` suffix, which makes it a `Long` (`f(2L)` does not choose `f(Int)`). An unsigned literal
            // (`7u`) has its unsigned type from its suffix, so it is checked as a value (`f(7u)` of a `UInt`).
            ast::Expr::Integer { text, .. } if !text.ends_with(['L', 'u', 'U']) => {
                PreValue::Integer(value)
            }
            // An unsigned literal without `L` (`5u`) takes the unsigned type of the parameter it is passed for:
            // a `ULong`, `UByte` or `UShort` parameter (see `unsigned_literal_fits`). It is checked as a value
            // first, as `UInt`, and checked again against the parameter.
            // Derived from kotlinc output, probe u13f1e: `show2(5u)` for `fun show2(v: ULong)` is `ldc2_w 5L`.
            ast::Expr::Integer { text, .. } if text.ends_with(['u', 'U']) => {
                let checked = self.expr(value, None)?;
                PreValue::Generic(value, checked)
            }
            ast::Expr::Prefix {
                operator, operand, ..
            } if operator == "-"
                && matches!(operand.as_ref(), ast::Expr::Integer { text, .. } if !text.ends_with('L')) =>
            {
                PreValue::Integer(value)
            }
            // An integer literal expression (`f(1 + 2)`) is an integer literal type, which takes a `Long` parameter
            // (derived from kotlinc output, probe `l1`).
            ast::Expr::Binary { .. }
                if super::expr::integer_literal_expression(value).is_some() =>
            {
                PreValue::Integer(value)
            }
            ast::Expr::If { .. } | ast::Expr::When { .. }
                if super::expr::integer_literal_choice(value) =>
            {
                PreValue::Integer(value)
            }
            ast::Expr::CallableReference { .. } | ast::Expr::AnonymousFunction(_) => {
                PreValue::Deferred(value)
            }
            other => {
                let before = self.errors.len();
                // The argument's own arguments are checked here, before its call completes: they must not take
                // the flag of the call this argument is for (`Checker::argument_call`).
                let outer_argument = std::mem::take(&mut self.argument_call);
                let checked = self.expr(other, None);
                self.argument_call = outer_argument;
                let checked = checked?;
                if self.is_unconstrained(&checked)
                    || self.is_integer_call(&checked)
                    || self.is_generic_constructor_call(&checked)
                    || self.is_bound_generic_call(other, &checked)
                    || (matches!(other, ast::Expr::Binary { .. })
                        && integer_literal_operand_call(other))
                {
                    // It is checked again with the parameter's type; the errors of this first,
                    // context-free check do not count.
                    self.errors.truncate(before);
                    PreValue::Generic(other, checked)
                } else {
                    PreValue::Checked(checked)
                }
            }
        })
    }

    /// A number for a call the checker builds: the marks of a call are keyed by it (`call_key`), so a call never
    /// shares a mark with a sibling call of the same function on the same line (`r(listOf(3), listOf(n))`).
    pub fn next_call_site(&mut self) -> u32 {
        self.call_sites += 1;
        self.call_sites
    }

    /// Records a call whose type variables were fixed without constraints.
    fn mark_unconstrained(&mut self, call: &Expr<'a>) {
        if let Some(key) = call_key(call) {
            self.unconstrained.insert(key);
        }
    }

    pub fn is_unconstrained(&self, expr: &Expr<'a>) -> bool {
        call_key(expr).is_some_and(|key| self.unconstrained.contains(&key))
    }

    /// Whether a call's type comes from integer literal arguments only (`listOf(1, 2)`).
    pub fn is_integer_call(&self, expr: &Expr<'a>) -> bool {
        call_key(expr).is_some_and(|key| self.integer_calls.contains(&key))
    }

    /// Whether a call is a constructor of a generic class (`W(x)` for `class W<T>`).
    pub fn is_generic_constructor_call(&self, expr: &Expr<'a>) -> bool {
        call_key(expr).is_some_and(|key| self.generic_constructor_calls.contains(&key))
    }

    /// Whether an argument (`written`, checked as `checked`) is a call of a generic function that its own arguments
    /// bound (see `bound_generic_call`), and not one whose variables fell back.
    pub fn is_bound_generic_call(&self, written: &ast::Expr, checked: &Expr<'a>) -> bool {
        bound_generic_call(written, checked) && !self.is_unconstrained(checked)
    }

    /// The implicit receivers in the tower, innermost first, with their depth.
    pub fn implicit_receivers(&self) -> Vec<(usize, super::Receiver)> {
        self.tower
            .iter()
            .rev()
            .enumerate()
            .filter_map(|(depth, element)| match element {
                TowerElement::Receiver(receiver) => Some((depth, receiver.clone())),
                _ => None,
            })
            .collect()
    }

    /// An implicit receiver as values to look members up on: with its smart cast, and, when it has
    /// one, with its declared type too (a smart cast keeps the declared type: an intersection).
    pub fn receiver_views(&self, receiver: &super::Receiver, line: u32) -> Vec<Expr<'a>> {
        let value = self.receiver_expr(receiver, line);
        match &value {
            Expr::This { target, ty, .. } if *ty != receiver.ty => {
                let declared = Expr::This {
                    target: target.clone(),
                    ty: receiver.ty.clone(),
                    line,
                };
                vec![value, declared]
            }
            Expr::TypeOp {
                operator: crate::fir::TypeOperator::SmartCast,
                operand,
                ..
            } if matches!(operand.as_ref(), Expr::This { .. }) => {
                let declared = operand.as_ref().clone();
                vec![value, declared]
            }
            _ => vec![value],
        }
    }

    pub fn receiver_expr(&self, receiver: &super::Receiver, line: u32) -> Expr<'a> {
        match &receiver.value {
            ReceiverValue::This(target) => {
                let narrowed = self
                    .narrowed(&super::FlowKey::This(target.clone()))
                    .filter(|ty| *ty != receiver.ty);
                match narrowed {
                    // A smart cast of `this` is a cast of the declared `this` (kotlinc casts it where it
                    // is read: `checkcast Meta` before `getEvent()` in `when (this) { is Meta -> .. }`).
                    Some(ty)
                        if matches!(
                            ty,
                            Type::Class {
                                nullable: false,
                                ..
                            }
                        ) =>
                    {
                        Expr::TypeOp {
                            operator: crate::fir::TypeOperator::SmartCast,
                            operand: Box::new(Expr::This {
                                target: target.clone(),
                                ty: receiver.ty.clone(),
                                line,
                            }),
                            target: ty.clone(),
                            ty,
                            line,
                        }
                    }
                    Some(ty) => Expr::This {
                        target: target.clone(),
                        ty,
                        line,
                    },
                    None => Expr::This {
                        target: target.clone(),
                        ty: receiver.ty.clone(),
                        line,
                    },
                }
            }
            ReceiverValue::Object(id) => Expr::Object {
                class: id.clone(),
                companion_of: super::companion_of(self.session, id),
                implicit: true,
                ty: receiver.ty.clone(),
                line,
            },
        }
    }

    /// The constructors of the inner class `name` of the outer instance `outer`, as candidates that
    /// take `outer` (`Outer(4).In()`).
    pub(super) fn inner_constructors(
        &mut self,
        outer: &Expr<'a>,
        name: &str,
    ) -> Result<Vec<Candidate<'a>>, String> {
        let Some(outer_id) = outer.ty().class_id().cloned() else {
            return Ok(Vec::new());
        };
        let Some(symbol) = self.session.class(&outer_id.nested(name))? else {
            return Ok(Vec::new());
        };
        if !symbol.is_inner {
            return Ok(Vec::new());
        }
        // The constructed type carries the class's type parameters, which the call infers (`o.Box(6)`).
        // The outer instance's type arguments are recorded on it (`Bst<Int>().Cursor()` is `Bst<Int>.Cursor`), so the
        // inner class's supertypes and members see them (row 15u42a1).
        let outer_ty = outer.ty();
        let outer_args = match &outer_ty {
            Type::Class { args, .. } => args.clone(),
            _ => Vec::new(),
        };
        let constructed = Type::class(
            symbol.id.clone(),
            symbol
                .type_params
                .iter()
                .map(|p| TypeArg::Type(Variance::Invariant, platform_param(*p, false)))
                .collect(),
        )
        .with_outer_args(outer_args);
        Ok(symbol
            .constructors
            .iter()
            .map(|constructor| Candidate {
                function: Rc::clone(constructor),
                substitution: HashMap::new(),
                dispatch: None,
                extension: None,
                constructor_class: Some(constructed.clone()),
                sam: None,
                invoke: false,
                outer: Some(outer.clone()),
            })
            .collect())
    }

    /// The outer instance of an inner class's constructor: the one the call names, or else the
    /// innermost implicit receiver of the outer class (`In()` inside `Outer`). Row 15u20.
    fn outer_instance(
        &mut self,
        candidate: &Candidate<'a>,
        line: u32,
    ) -> Result<Option<Box<Expr<'a>>>, String> {
        let Owner::Class(class) = &candidate.function.owner else {
            return Ok(None);
        };
        let Some(symbol) = self.session.class(class)? else {
            return Ok(None);
        };
        if !symbol.is_inner {
            return Ok(None);
        }
        if let Some(outer) = &candidate.outer {
            return Ok(Some(Box::new(outer.clone())));
        }
        let Some((outer_relative, _)) = class.relative.rsplit_once('.') else {
            return Ok(None);
        };
        let outer_id = ClassId::new(class.package.clone(), outer_relative);
        // The innermost implicit receiver that is the outer class or a subclass of it (`In(7)` in
        // `class Base : Outer<String>`: `Base` is the receiver, and the backend casts it to `Outer`).
        // Rule derived from kotlinc output (probes `sup`, `newsub`; kotlinc source not consulted for this row).
        let mut receiver = None;
        for (_, candidate_receiver) in self.implicit_receivers() {
            if self
                .session
                .supertype_of_class(&candidate_receiver.ty, &outer_id)?
                .is_some()
            {
                receiver = Some(candidate_receiver);
                break;
            }
        }
        match receiver {
            Some(receiver) => Ok(Some(Box::new(self.receiver_expr(&receiver, line)))),
            None => Err(format!(
                "`{}`: an inner class needs an instance of `{outer_relative}` (row 15u20)",
                candidate.function.name
            )),
        }
    }

    /// Candidates for `name(...)` in the levels of the tower, in priority order.
    fn candidate_levels(
        &mut self,
        name: &str,
        explicit: &Explicit<'a>,
        line: u32,
    ) -> Result<Vec<Vec<Candidate<'a>>>, String> {
        let mut levels: Vec<Vec<Candidate<'a>>> = Vec::new();
        let plain = |function: Rc<FunctionSymbol<'a>>| Candidate {
            function,
            substitution: HashMap::new(),
            dispatch: None,
            extension: None,
            constructor_class: None,
            sam: None,
            invoke: false,
            outer: None,
        };
        match explicit {
            Explicit::Super(value) => {
                let members = lookup::member_functions(self.session, &value.ty(), name)?;
                levels.push(
                    members
                        .into_iter()
                        .map(|member| Candidate {
                            substitution: member.substitution,
                            dispatch: Some(value.clone()),
                            ..plain(member.symbol)
                        })
                        .collect(),
                );
            }
            Explicit::Value { value, .. } => {
                let receiver_type = value.ty();
                if name == "forEach" || name == "addSuppressed" {
                    // Extensions that hide members (`@HidesMembers`) come first.
                    for kind in super::lookup::IMPORT_KINDS.iter().rev() {
                        let found = lookup::importing_scope_callables(
                            self.session,
                            self.file,
                            *kind,
                            name,
                        )?;
                        levels.push(
                            found
                                .functions
                                .into_iter()
                                .filter(|f| f.receiver.is_some() && f.origin != Origin::Java)
                                .map(|f| Candidate {
                                    extension: Some(value.clone()),
                                    ..plain(f)
                                })
                                .collect(),
                        );
                    }
                }
                let members = lookup::member_functions(self.session, &receiver_type, name)?;
                levels.push(
                    members
                        .into_iter()
                        .map(|member| Candidate {
                            substitution: member.substitution,
                            dispatch: Some(value.clone()),
                            ..plain(member.symbol)
                        })
                        .collect(),
                );
                // A smart-cast value also has its declared type's members: the smart cast is an intersection of
                // both (`(logger as Iterable<String>).toList()` then `logger.prefix()` on a `Logger`). The cast
                // type's members come first. Derived from kotlinc output, probe `h1`: a member of the declared
                // type is called on the declared local without a `checkcast`.
                if let Expr::TypeOp {
                    operator: crate::fir::TypeOperator::SmartCast,
                    operand,
                    ..
                } = value
                {
                    let declared = operand.as_ref().clone();
                    let members = lookup::member_functions(self.session, &declared.ty(), name)?;
                    levels.push(
                        members
                            .into_iter()
                            .map(|member| Candidate {
                                substitution: member.substitution,
                                dispatch: Some(declared.clone()),
                                ..plain(member.symbol)
                            })
                            .collect(),
                    );
                }
                // An inner class constructed through this instance (`Outer(4).In()`, `this.In()`).
                levels.push(self.inner_constructors(value, name)?);
                // A member property of function type: `value.property(args)`.
                let mut invokes = Vec::new();
                for member in lookup::member_properties(self.session, &receiver_type, name)? {
                    let declared = self.property_type(&member.symbol)?;
                    let ty = substitute(&declared, &member.substitution);
                    let getter = Expr::GetProperty {
                        property: crate::fir::PropertyTarget::Property(Rc::clone(&member.symbol)),
                        dispatch: Some(Box::new(value.clone())),
                        extension: None,
                        safe: false,
                        ty: ty.clone(),
                        line,
                    };
                    invokes.extend(self.invoke_candidates(getter, None)?);
                }
                levels.push(invokes);
                for index in (0..self.scopes.len()).rev() {
                    let mut found: Vec<Candidate<'a>> = self.scopes[index]
                        .functions
                        .get(name)
                        .into_iter()
                        .flatten()
                        .filter(|f| f.receiver.is_some())
                        .map(|f| Candidate {
                            extension: Some(value.clone()),
                            ..plain(Rc::clone(f))
                        })
                        .collect();
                    // A local of extension function type: `value.local(args)`.
                    if let Some(local) = self.scopes[index].values.get(name).copied()
                        && is_extension_function_type(&self.local_type(local))
                    {
                        let local_value = self.read_local(local, line);
                        found.extend(self.invoke_candidates(local_value, Some(value.clone()))?);
                    }
                    levels.push(found);
                }
                for element in self.tower.clone().iter().rev() {
                    match element {
                        TowerElement::Importing(kind) => {
                            let found = lookup::importing_scope_callables(
                                self.session,
                                self.file,
                                *kind,
                                name,
                            )?;
                            let mut level: Vec<Candidate<'a>> = found
                                .functions
                                .into_iter()
                                .filter(|f| f.receiver.is_some())
                                .map(|f| Candidate {
                                    extension: Some(value.clone()),
                                    ..plain(f)
                                })
                                .collect();
                            // Extension properties of function type.
                            for property in found
                                .properties
                                .into_iter()
                                .filter(|p| p.receiver.is_some())
                            {
                                let property_type = self.property_type(&property)?;
                                let getter = Expr::GetProperty {
                                    property: crate::fir::PropertyTarget::Property(Rc::clone(
                                        &property,
                                    )),
                                    dispatch: None,
                                    extension: Some(Box::new(value.clone())),
                                    safe: false,
                                    ty: property_type.clone(),
                                    line,
                                };
                                level.extend(self.invoke_candidates(getter, None)?);
                            }
                            levels.push(level);
                        }
                        TowerElement::Static(_) => {}
                        TowerElement::Receiver(receiver) => {
                            // Member extensions of an implicit receiver.
                            let members =
                                lookup::member_functions(self.session, &receiver.ty, name)?;
                            let dispatch = self.receiver_expr(receiver, line);
                            levels.push(
                                members
                                    .into_iter()
                                    .filter(|m| m.symbol.receiver.is_some())
                                    .map(|member| Candidate {
                                        substitution: member.substitution,
                                        dispatch: Some(dispatch.clone()),
                                        extension: Some(value.clone()),
                                        ..plain(member.symbol)
                                    })
                                    .collect(),
                            );
                        }
                    }
                }
            }
            Explicit::None => {
                // Local functions, innermost scope first, and locals of function type.
                for index in (0..self.scopes.len()).rev() {
                    let mut level: Vec<Candidate<'a>> = self.scopes[index]
                        .functions
                        .get(name)
                        .into_iter()
                        .flatten()
                        .filter(|f| f.receiver.is_none())
                        .map(|f| plain(Rc::clone(f)))
                        .collect();
                    if let Some(local) = self.scopes[index].values.get(name).copied() {
                        let value = self.read_local(local, line);
                        level.extend(self.invoke_candidates(value.clone(), None)?);
                        // A local of extension function type takes an implicit receiver.
                        if is_extension_function_type(&value.ty()) {
                            for (_, receiver) in self.implicit_receivers() {
                                let receiver = self.receiver_expr(&receiver, line);
                                level
                                    .extend(self.invoke_candidates(value.clone(), Some(receiver))?);
                            }
                        }
                    }
                    if let Some(class) = self.scopes[index].classes.get(name).cloned()
                        && let Some(symbol) = self.session.class(&class)?
                    {
                        // The class's own type parameters, which the call infers (`BD<I, O>`).
                        // A Java class's type arguments are platform types (see `platform_param`).
                        let java = matches!(symbol.origin, Origin::Java);
                        let class_type = Type::class(
                            class.clone(),
                            symbol
                                .type_params
                                .iter()
                                .map(|p| {
                                    TypeArg::Type(Variance::Invariant, platform_param(*p, java))
                                })
                                .collect(),
                        );
                        level.extend(symbol.constructors.iter().map(|c| Candidate {
                            constructor_class: Some(class_type.clone()),
                            ..plain(Rc::clone(c))
                        }));
                    }
                    levels.push(level);
                }
                let tower = self.tower.clone();
                let receivers: Vec<(usize, super::Receiver)> = self.implicit_receivers();
                for (depth, element) in tower.iter().rev().enumerate() {
                    match element {
                        TowerElement::Importing(kind) => {
                            let found = lookup::importing_scope_callables(
                                self.session,
                                self.file,
                                *kind,
                                name,
                            )?;
                            let mut level: Vec<Candidate<'a>> = found
                                .functions
                                .into_iter()
                                .filter(|f| f.receiver.is_none())
                                .map(plain)
                                .collect();
                            for property in found
                                .properties
                                .into_iter()
                                .filter(|p| p.receiver.is_none())
                            {
                                let property_type = self.property_type(&property)?;
                                let getter = Expr::GetProperty {
                                    property: crate::fir::PropertyTarget::Property(Rc::clone(
                                        &property,
                                    )),
                                    dispatch: None,
                                    extension: None,
                                    safe: false,
                                    ty: property_type.clone(),
                                    line,
                                };
                                level.extend(self.invoke_candidates(getter, None)?);
                            }
                            if *kind == ImportKind::ExplicitSimple {
                                for (object, found) in
                                    lookup::imported_object_members(self.session, self.file, name)?
                                {
                                    let receiver = Expr::Object {
                                        class: object.clone(),
                                        companion_of: super::companion_of(self.session, &object),
                                        implicit: false,
                                        ty: Type::simple(object.clone()),
                                        line,
                                    };
                                    // A static member of a Java class (`import java.net.URLDecoder.decode`)
                                    // takes no receiver.
                                    level.extend(found.functions.into_iter().map(|f| Candidate {
                                        dispatch: (!f.flags.is_static).then(|| receiver.clone()),
                                        ..plain(f)
                                    }));
                                    for property in found.properties {
                                        let property_type = self.property_type(&property)?;
                                        let is_static = property.is_static;
                                        let getter = Expr::GetProperty {
                                            property: crate::fir::PropertyTarget::Property(
                                                property,
                                            ),
                                            dispatch: (!is_static)
                                                .then(|| Box::new(receiver.clone())),
                                            extension: None,
                                            safe: false,
                                            ty: property_type,
                                            line,
                                        };
                                        level.extend(self.invoke_candidates(getter, None)?);
                                    }
                                }
                            }
                            level.extend(self.classifier_constructors(name, Some(*kind), None)?);
                            levels.push(level);
                            let invokes = self.classifier_invokes(name, Some(*kind), None, line)?;
                            levels.push(invokes);
                        }
                        TowerElement::Static(class) => {
                            let mut level: Vec<Candidate<'a>> =
                                lookup::static_functions(self.session, class, name)?
                                    .into_iter()
                                    .map(plain)
                                    .collect();
                            level.extend(self.classifier_constructors(name, None, Some(class))?);
                            levels.push(level);
                            let mut invokes =
                                self.classifier_invokes(name, None, Some(class), line)?;
                            // An enum entry or static field of the class, called with `invoke`.
                            if let Some(value) = self.static_member(class, name, line)? {
                                invokes.extend(self.invoke_candidates(value, None)?);
                            }
                            levels.push(invokes);
                        }
                        TowerElement::Receiver(receiver) => {
                            let dispatch = self.receiver_expr(receiver, line);
                            let receiver_type = dispatch.ty();
                            let members =
                                lookup::member_functions(self.session, &receiver_type, name)?;
                            let mut level: Vec<Candidate<'a>> = members
                                .into_iter()
                                .filter(|m| m.symbol.receiver.is_none())
                                .map(|member| Candidate {
                                    substitution: member.substitution,
                                    dispatch: Some(dispatch.clone()),
                                    ..plain(member.symbol)
                                })
                                .collect();
                            for member in
                                lookup::member_properties(self.session, &receiver_type, name)?
                            {
                                if member.symbol.receiver.is_some() {
                                    continue;
                                }
                                let declared = self.property_type(&member.symbol)?;
                                let ty = substitute(&declared, &member.substitution);
                                let getter = Expr::GetProperty {
                                    property: crate::fir::PropertyTarget::Property(Rc::clone(
                                        &member.symbol,
                                    )),
                                    dispatch: Some(Box::new(dispatch.clone())),
                                    extension: None,
                                    safe: false,
                                    ty,
                                    line,
                                };
                                level.extend(self.invoke_candidates(getter, None)?);
                            }
                            // A smart-cast receiver keeps the members of its declared type.
                            if let Some(declared) = self.receiver_views(receiver, line).get(1) {
                                let members =
                                    lookup::member_functions(self.session, &declared.ty(), name)?;
                                level.extend(
                                    members
                                        .into_iter()
                                        .filter(|m| m.symbol.receiver.is_none())
                                        .map(|member| Candidate {
                                            substitution: member.substitution,
                                            dispatch: Some(declared.clone()),
                                            ..plain(member.symbol)
                                        }),
                                );
                            }
                            levels.push(level);
                            // Extensions with this receiver: local, then non-local scopes and
                            // member extensions of other receivers.
                            for scope in self.scopes.iter().rev() {
                                levels.push(
                                    scope
                                        .functions
                                        .get(name)
                                        .into_iter()
                                        .flatten()
                                        .filter(|f| f.receiver.is_some())
                                        .map(|f| Candidate {
                                            extension: Some(dispatch.clone()),
                                            ..plain(Rc::clone(f))
                                        })
                                        .collect(),
                                );
                            }
                            for other in tower.iter().rev() {
                                match other {
                                    TowerElement::Importing(kind) => {
                                        let found = lookup::importing_scope_callables(
                                            self.session,
                                            self.file,
                                            *kind,
                                            name,
                                        )?;
                                        levels.push(
                                            found
                                                .functions
                                                .into_iter()
                                                .filter(|f| f.receiver.is_some())
                                                .map(|f| Candidate {
                                                    extension: Some(dispatch.clone()),
                                                    ..plain(f)
                                                })
                                                .collect(),
                                        );
                                    }
                                    TowerElement::Static(_) => {}
                                    TowerElement::Receiver(owner) => {
                                        let owner_value = self.receiver_expr(owner, line);
                                        let members = lookup::member_functions(
                                            self.session,
                                            &owner.ty,
                                            name,
                                        )?;
                                        levels.push(
                                            members
                                                .into_iter()
                                                .filter(|m| m.symbol.receiver.is_some())
                                                .map(|member| Candidate {
                                                    substitution: member.substitution,
                                                    dispatch: Some(owner_value.clone()),
                                                    extension: Some(dispatch.clone()),
                                                    ..plain(member.symbol)
                                                })
                                                .collect(),
                                        );
                                    }
                                }
                            }
                        }
                    }
                    let _ = depth;
                }
                let _ = receivers;
            }
        }
        Ok(levels)
    }

    /// The constructors (and SAM constructor) of the classifier `name`, as seen from an importing
    /// scope or the static scope of a class.
    fn classifier_constructors(
        &mut self,
        name: &str,
        kind: Option<ImportKind>,
        static_owner: Option<&ClassId>,
    ) -> Result<Vec<Candidate<'a>>, String> {
        let mut alias_sam: Option<(Vec<TypeParamId>, Type)> = None;
        let id = match (kind, static_owner) {
            (_, Some(owner)) => {
                let nested = owner.nested(name);
                if self.session.class(&nested)?.is_none() {
                    return Ok(Vec::new());
                }
                nested
            }
            (Some(kind), None) => match self.classifier_in_import_scope(name, kind)? {
                Some((id, alias_info)) => {
                    alias_sam = alias_info;
                    id
                }
                None => return Ok(Vec::new()),
            },
            (None, None) => return Ok(Vec::new()),
        };
        let Some(class) = self.session.class(&id)? else {
            return Ok(Vec::new());
        };
        let class_type = Type::class(
            id.clone(),
            class
                .type_params
                .iter()
                .map(|p| TypeArg::Type(Variance::Invariant, Type::param(*p)))
                .collect(),
        );
        if class.kind == ClassKind::Interface {
            let sam_type = match &alias_sam {
                Some((_, expanded)) => expanded.clone(),
                None => class_type,
            };
            // A SAM constructor for a functional interface.
            if let Some(sam) = self.sam_method(&sam_type)? {
                return Ok(vec![Candidate {
                    function: sam,
                    substitution: HashMap::new(),
                    dispatch: None,
                    extension: None,
                    constructor_class: None,
                    sam: Some(sam_type),
                    invoke: false,
                    outer: None,
                }]);
            }
            return Ok(Vec::new());
        }
        if matches!(
            class.kind,
            ClassKind::Object | ClassKind::Companion | ClassKind::Enum | ClassKind::EnumEntry
        ) {
            return Ok(Vec::new());
        }
        // A private constructor is seen only inside its class (and the classes nested in it): elsewhere
        // `LensGet { ... }` is the companion's `invoke`, not the private constructor.
        let inside = self.tower.iter().any(|element| {
            matches!(element, TowerElement::Static(scope)
                if scope.package == id.package
                    && (scope.relative == id.relative
                        || scope.relative.starts_with(&format!("{}$", id.relative))))
        });
        // A constructor called through a typealias with the same arguments (`ArrayList<String>()`, where
        // `typealias ArrayList<E> = java.util.ArrayList<E>`) has the alias's type abbreviated, as kotlinc
        // keeps it for the inferred type of the call.
        // A Java class's constructed type has platform type arguments (see `platform_param`). A
        // typealias's constructor keeps the alias's written arguments (`ArrayList<String>()`).
        let java = matches!(class.origin, Origin::Java) && alias_sam.is_none();
        let platform_type = Type::class(
            id.clone(),
            class
                .type_params
                .iter()
                .map(|p| TypeArg::Type(Variance::Invariant, platform_param(*p, java)))
                .collect(),
        );
        let constructed = match &alias_sam {
            Some((params, expanded)) => abbreviated_constructed(&class_type, params, expanded),
            None => platform_type,
        };
        Ok(class
            .constructors
            .iter()
            .filter(|constructor| !constructor.hidden_library_member())
            .filter(|constructor| {
                inside || constructor.visibility != crate::symbols::Visibility::Private
            })
            .map(|constructor| Candidate {
                function: Rc::clone(constructor),
                substitution: HashMap::new(),
                dispatch: None,
                extension: None,
                constructor_class: Some(constructed.clone()),
                sam: None,
                invoke: false,
                outer: None,
            })
            .collect())
    }

    /// `Name(args)` as the `invoke` operator of the object `Name` or of the companion of class
    /// `Name`.
    fn classifier_invokes(
        &mut self,
        name: &str,
        kind: Option<ImportKind>,
        static_owner: Option<&ClassId>,
        line: u32,
    ) -> Result<Vec<Candidate<'a>>, String> {
        let id = match (kind, static_owner) {
            (_, Some(owner)) => owner.nested(name),
            (Some(kind), None) => match self.classifier_in_import_scope(name, kind)? {
                Some((id, _)) => id,
                None => return Ok(Vec::new()),
            },
            (None, None) => return Ok(Vec::new()),
        };
        let Some(class) = self.session.class(&id)? else {
            return Ok(Vec::new());
        };
        let object = if matches!(class.kind, ClassKind::Object | ClassKind::Companion) {
            id.clone()
        } else if let Some(companion) = &class.companion {
            companion.clone()
        } else {
            return Ok(Vec::new());
        };
        let value = Expr::Object {
            class: object.clone(),
            companion_of: super::companion_of(self.session, &object),
            implicit: false,
            ty: Type::simple(object),
            line,
        };
        self.invoke_candidates(value, None)
    }

    /// The class named `name` in one importing scope of the file.
    fn classifier_in_import_scope(
        &self,
        name: &str,
        kind: ImportKind,
    ) -> Result<Option<ResolvedClassifier>, String> {
        let source = &self.session.module.files[self.file];
        let candidates: Vec<ClassId> = match kind {
            ImportKind::ExplicitSimple => source
                .file
                .imports
                .iter()
                .filter(|i| {
                    !i.star
                        && i.alias.as_deref().unwrap_or_else(|| {
                            i.path.last().map(String::as_str).unwrap_or_default()
                        }) == name
                })
                .filter_map(|i| {
                    let parts: Vec<ast::TypePart> = i
                        .path
                        .iter()
                        .map(|p| ast::TypePart {
                            name: p.clone(),
                            arguments: Vec::new(),
                        })
                        .collect();
                    match self
                        .session
                        .resolver
                        .classifier_in(&parts, self.file, &[], &[])
                    {
                        Ok(Some(crate::resolve::Classifier::Class(id))) => Some(id),
                        _ => None,
                    }
                })
                .collect(),
            ImportKind::Package => vec![ClassId::new(source.package(), name)],
            ImportKind::DefaultSimple => [
                "kotlin",
                "kotlin.collections",
                "kotlin.ranges",
                "kotlin.annotation",
            ]
            .iter()
            .map(|p| ClassId::new(*p, name))
            .filter(|id| self.session.classpath.is_builtin(id))
            .collect(),
            ImportKind::ExplicitStar => source
                .file
                .imports
                .iter()
                .filter(|i| i.star)
                .map(|i| ClassId::new(i.path.join("."), name))
                .collect(),
            ImportKind::DefaultStar => lookup::DEFAULT_STAR_PACKAGES
                .iter()
                .chain(["java.lang"].iter())
                .map(|p| ClassId::new(*p, name))
                .collect(),
        };
        for id in candidates {
            if self.session.module.classes.contains_key(&id)
                || self.session.classpath.has_class(&id)
            {
                return Ok(Some((id, None)));
            }
            // A typealias to a class: its constructors / SAM constructor (preserving `abbreviated`).
            if let Ok(Some(crate::resolve::Classifier::TypeAlias(package, alias))) =
                self.session.resolver.classifier_in(
                    &[ast::TypePart {
                        name: name.to_owned(),
                        arguments: Vec::new(),
                    }],
                    self.file,
                    &[],
                    &[],
                )
                && package == id.package
                && let Some((params, expanded)) =
                    self.session.typealias_sam_type(&package, &alias)?
                && let Some(target) = expanded.class_id().cloned()
            {
                return Ok(Some((target, Some((params, expanded)))));
            }
        }
        Ok(None)
    }

    /// The Kotlin-mapped collection interface whose function member a JDK function is (`Collection`
    /// for `removeIf`, `Map` for `computeIfAbsent`), if the function is declared by it or by a Java
    /// class that extends it (`ArrayList.removeIf`, `ConcurrentHashMap.merge`). A lambda given to
    /// it is a function value first. The member is matched by its JVM signature in the upstream table
    /// (`core/compiler.common.jvm/src/org/jetbrains/kotlin/builtins/jvm/JvmBuiltInsSignatures.kt`,
    /// `VISIBLE_METHOD_SIGNATURES`, `MUTABLE_METHOD_SIGNATURES`), which `JvmMappedScope.kt` reads
    /// (`getJdkMethodStatus`); `ConcurrentHashMap.reduceValues` (not in the table) is not one.
    fn mapped_functional_interface(
        &self,
        function: &FunctionSymbol<'a>,
    ) -> Result<Option<String>, String> {
        if function.origin != Origin::Java {
            return Ok(None);
        }
        let (Owner::Class(owner), Some(descriptor)) = (&function.owner, &function.jvm_descriptor)
        else {
            return Ok(None);
        };
        let (name, descriptor) = (function.name.as_str(), descriptor.as_str());
        // The owner or one of its supertypes (deep) is the mapped interface.
        let mut pending = vec![owner.clone()];
        let mut seen = std::collections::HashSet::new();
        while let Some(id) = pending.pop() {
            // A mapped supertype is stored as its Kotlin class (`kotlin/collections/MutableList`).
            let internal = crate::types::kotlin_to_java(&id)
                .map(str::to_string)
                .unwrap_or_else(|| id.internal_name());
            if super::mapped::is_listed(&internal, name, descriptor) {
                return Ok(Some(internal));
            }
            if !seen.insert(internal) {
                continue;
            }
            if let Some(class) = self.session.class(&id)? {
                pending.extend(
                    class
                        .supertypes
                        .iter()
                        .filter_map(|t| t.class_id().cloned()),
                );
            }
        }
        Ok(None)
    }

    /// The single abstract method of a functional interface (a Kotlin `fun interface`, or a Java
    /// interface with one abstract method), if the type is one.
    pub fn sam_method(&self, ty: &Type) -> Result<Option<Rc<FunctionSymbol<'a>>>, String> {
        let Some(id) = ty.class_id() else {
            return Ok(None);
        };
        let Some(class) = self.session.class(id)? else {
            return Ok(None);
        };
        if class.kind != ClassKind::Interface
            || !(class.is_fun_interface || class.origin == Origin::Java)
        {
            return Ok(None);
        }
        let mut abstract_methods = Vec::new();
        for (class_id, _) in lookup::hierarchy(self.session, ty)? {
            let Some(symbol) = self.session.class(&class_id)? else {
                continue;
            };
            for function in &symbol.functions {
                if function.modality == crate::symbols::Modality::Abstract
                    && !matches!(function.name.as_str(), "equals" | "hashCode" | "toString")
                    && !abstract_methods
                        .iter()
                        .any(|f: &Rc<FunctionSymbol<'a>>| f.name == function.name)
                {
                    abstract_methods.push(Rc::clone(function));
                }
            }
        }
        // Function-type supertypes contribute their `invoke`.
        if abstract_methods.is_empty() {
            for supertype in &class.supertypes {
                if let Some(super_id) = supertype.class_id()
                    && super_id.package == "kotlin"
                    && super_id.relative.starts_with("Function")
                    && let Some(function_class) = self.session.class(super_id)?
                {
                    abstract_methods.extend(function_class.functions.iter().cloned());
                }
            }
        }
        Ok((abstract_methods.len() == 1).then(|| abstract_methods.remove(0)))
    }

    /// The function type that a lambda for a functional interface type gets.
    pub fn sam_function_type(&self, ty: &Type) -> Result<Option<Type>, String> {
        let Some(method) = self.sam_method(ty)? else {
            return Ok(None);
        };
        let map = self.member_substitution(ty, &method)?;
        let params: Vec<Type> = method
            .params
            .iter()
            .map(|p| substitute(&p.ty, &map))
            .collect();
        let result = substitute(&method.return_type, &map);
        let receiver = method.receiver.as_ref().map(|r| substitute(r, &map));
        Ok(Some(Type::function(receiver, params, result)))
    }

    /// The substitution that a member of `owner_type`'s hierarchy is seen with.
    pub fn member_substitution(
        &self,
        owner_type: &Type,
        function: &FunctionSymbol<'a>,
    ) -> Result<HashMap<TypeParamId, TypeArg>, String> {
        let Owner::Class(declaring) = &function.owner else {
            return Ok(HashMap::new());
        };
        for (id, map) in lookup::hierarchy(self.session, owner_type)? {
            if &id == declaring {
                return Ok(map);
            }
        }
        Ok(HashMap::new())
    }

    /// The `invoke` candidates of a value of function type (or with an `invoke` operator).
    fn invoke_candidates(
        &mut self,
        value: Expr<'a>,
        extension: Option<Expr<'a>>,
    ) -> Result<Vec<Candidate<'a>>, String> {
        let ty = value.ty();
        if matches!(ty, Type::Error) {
            return Ok(Vec::new());
        }
        let members = lookup::member_functions(self.session, &ty, "invoke")?;
        Ok(members
            .into_iter()
            .filter(|m| {
                // An override is an operator if what it overrides is one.
                m.symbol.flags.operator
                    || m.symbol.flags.is_override
                    || m.symbol.origin == Origin::Builtin
            })
            .map(|member: Member<FunctionSymbol<'a>>| Candidate {
                function: member.symbol,
                substitution: member.substitution,
                dispatch: Some(value.clone()),
                extension: extension.clone(),
                constructor_class: None,
                sam: None,
                invoke: true,
                outer: None,
            })
            .collect())
    }

    /// Resolves `name(args)` with an explicit receiver or none.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_call(
        &mut self,
        name: &str,
        explicit: Explicit<'a>,
        arguments: &'a [ast::Argument],
        trailing: Option<&'a ast::Lambda>,
        type_arguments: &'a [ast::TypeArgument],
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        // kotlinc's builder inference: a `sequence { }` or `iterator { }` without a type argument or an expected type
        // takes its element type from its `yield`s (both take `suspend SequenceScope<T>.() -> Unit`). The first pass
        // checks the call; when the yields agree on one type, the second pass checks it with that type argument
        // (row 15u35f2h3, row 15h254e).
        if matches!(name, "sequence" | "iterator")
            && arguments.is_empty()
            && type_arguments.is_empty()
            && expected.is_none()
            && trailing.is_some()
            && self.builder_type_arg.is_none()
        {
            let mark = self.yield_types.len();
            let first = self.resolve_call_in_flow(
                name,
                explicit.clone(),
                arguments,
                trailing,
                type_arguments,
                expected,
                line,
            )?;
            let found: Vec<Type> = self.yield_types.split_off(mark);
            let element = match found.split_first() {
                Some((first_ty, rest))
                    if !matches!(first_ty, Type::Error) && rest.iter().all(|ty| ty == first_ty) =>
                {
                    Some(first_ty.clone())
                }
                _ => None,
            };
            let Some(element) = element else {
                return Ok(first);
            };
            if !matches!(
                &element,
                Type::Class {
                    nullable: false,
                    ..
                }
            ) {
                return Ok(first);
            }
            self.builder_type_arg = Some(element);
            let second = self.resolve_call_in_flow(
                name,
                explicit,
                arguments,
                trailing,
                type_arguments,
                expected,
                line,
            );
            self.builder_type_arg = None;
            self.yield_types.truncate(mark);
            return second;
        }
        // After `x?.`, the arguments see a stable `x` as non-null.
        let safe_receiver = match &explicit {
            Explicit::Value { value, safe: true } => super::expr::flow_key(self.session, value)
                .map(|key| (key, value.ty().with_nullable(false))),
            _ => None,
        };
        if let Some((key, ty)) = safe_receiver {
            self.flow.push(HashMap::from([(key, ty)]));
            let result = self.resolve_call_in_flow(
                name,
                explicit,
                arguments,
                trailing,
                type_arguments,
                expected,
                line,
            );
            self.flow.pop();
            return result;
        }
        self.resolve_call_in_flow(
            name,
            explicit,
            arguments,
            trailing,
            type_arguments,
            expected,
            line,
        )
    }

    /// The type arguments of a builder call written without them (`buildList { add(x) }`, `buildMap { put(k, v) }`):
    /// the element (key, value) type is the one type of the arguments of the `add`/`put` calls of the lambda, which
    /// kotlinc's builder inference takes as the constraints (row 15u40i). A lambda of other shapes (other statements,
    /// non-simple arguments) keeps the call's own inference (`None`). Mixed types are refused, not guessed.
    // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/inference/PostponedArgumentsAnalyzer.kt:analyzeLambda
    fn builder_type_args(
        &mut self,
        name: &str,
        trailing: &'a ast::Lambda,
        line: u32,
    ) -> Result<Option<Vec<Type>>, String> {
        let (method, arity) = match name {
            "buildList" => ("add", 1),
            _ => ("put", 2),
        };
        let mut columns: Vec<Vec<Type>> = vec![Vec::new(); arity];
        for statement in &trailing.body.statements {
            let ast::Statement::Expression(ast::Expr::Call {
                callee,
                type_arguments,
                arguments: calls,
                trailing_lambda: None,
                ..
            }) = statement
            else {
                return Ok(None);
            };
            let ast::Expr::Name {
                name: callee_name, ..
            } = callee.as_ref()
            else {
                return Ok(None);
            };
            if callee_name != method || !type_arguments.is_empty() || calls.len() != arity {
                return Ok(None);
            }
            if calls.iter().any(|argument| {
                argument.name.is_some()
                    || argument.spread
                    || !is_simple_builder_argument(&argument.value)
            }) {
                return Ok(None);
            }
            for (column, argument) in columns.iter_mut().zip(calls) {
                let ty = self.expr(&argument.value, None)?.ty();
                if matches!(ty, Type::Error) || is_nothing(&ty) {
                    return Ok(None);
                }
                column.push(ty);
            }
        }
        let mut found = Vec::new();
        for column in columns {
            let Some(first) = column.first() else {
                return Ok(None);
            };
            if column.iter().any(|ty| ty != first) {
                return Err(format!(
                    "line {line}: `{name}` whose calls take arguments of different types is not inferred (row 15u40i)"
                ));
            }
            found.push(first.clone());
        }
        Ok(Some(found))
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_call_in_flow(
        &mut self,
        name: &str,
        explicit: Explicit<'a>,
        arguments: &'a [ast::Argument],
        trailing: Option<&'a ast::Lambda>,
        type_arguments: &'a [ast::TypeArgument],
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        // The element type that the first pass of a `sequence { }` found (`resolve_call`), taken by this call only.
        let builder_type_arg = self.builder_type_arg.take();
        let args = self.pre_arguments(arguments, trailing)?;
        let mut explicit_type_args: Vec<Type> = type_arguments
            .iter()
            .map(|argument| match argument {
                ast::TypeArgument::Star => Type::nullable_any(),
                ast::TypeArgument::Type { ty, .. } => self.written_type(ty),
            })
            .collect();
        if let Some(element) = builder_type_arg
            && explicit_type_args.is_empty()
        {
            explicit_type_args = vec![element];
        }
        // A builder call without a type argument and without an expected type takes its type arguments from its lambda.
        if let Some(lambda) = trailing
            && type_arguments.is_empty()
            && expected.is_none()
            && matches!(
                (name, arguments.len()),
                ("buildList", 0 | 1) | ("buildMap", 0)
            )
            && let Some(found) = self.builder_type_args(name, lambda, line)?
        {
            explicit_type_args = found;
        }
        // A safe call on a class-typed receiver that is not nullable (a smart cast to its non-null type, or a non-null
        // declaration) is a plain call: kotlinc warns `UNNECESSARY_SAFE_CALL` and emits no `null` test; its type
        // stays nullable (derived from kotlinc output, probes `k2`, `c1` of row 15u36ah2). A platform type and a type
        // parameter (`OUT` may be `Any?`, fixture `letelvisgoto15s5f`) stay safe. Inside a lambda the flow of a `var`
        // that a lambda writes is not trusted (kotlinc keeps the test, fixture `safeprim15u40o`), so only a body
        // outside every lambda drops it.
        let safe_access = matches!(explicit, Explicit::Value { safe: true, .. });
        let unnecessary = self.lambda_depth == 0
            && matches!(&explicit, Explicit::Value { value, safe: true }
            if plain_class_receiver(self.session, &value.ty()));
        // A safe call sees the receiver as non-null.
        let explicit = match explicit {
            Explicit::Value { value, safe: true } => {
                let ty = value.ty().with_nullable(false);
                Explicit::Value {
                    value: retype(value, ty),
                    safe: true,
                }
            }
            other => other,
        };
        let levels = self.candidate_levels(name, &explicit, line)?;
        for level in levels {
            if level.is_empty() {
                continue;
            }
            let mut applicable = Vec::new();
            for candidate in level {
                if let Some(found) =
                    self.applicable(candidate, &args, &explicit_type_args, expected)?
                {
                    applicable.push(found);
                }
            }
            if applicable.is_empty() {
                continue;
            }
            let mut call =
                self.complete_by_lambda_results(applicable, args, expected, line, name)?;
            // A `yield(v)` of a `SequenceScope` records the type of `v` (the builder inference of `sequence { }`).
            if name == "yield"
                && let Expr::Call { function, args, .. } = &call
                && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/sequences/SequenceScope")
                && let [Argument::Value(value)] = args.as_slice()
            {
                let ty = value.ty();
                self.yield_types.push(ty);
            }
            if safe_access {
                call = make_safe(call);
                if unnecessary && let Expr::Call { safe, .. } = &mut call {
                    *safe = false;
                }
            }
            return Ok(call);
        }
        let receiver = match &explicit {
            Explicit::Value { value, .. } | Explicit::Super(value) => {
                format!(" on {}", self.describe(&value.ty()))
            }
            Explicit::None => String::new(),
        };
        // An inner class constructed through an outer instance (`Outer(4).In()`, `this.In()`) is
        // not resolved yet (row 15u20).
        let inner = match &explicit {
            Explicit::Value { value, .. } => value.ty().class_id().cloned(),
            _ => None,
        }
        .map(|outer| outer.nested(name))
        .map(|nested| self.session.class(&nested))
        .transpose()?
        .flatten()
        .is_some_and(|symbol| symbol.is_inner);
        if inner {
            self.error(
                line,
                format!(
                    "`{name}`: an inner class constructed through its outer instance is not resolved yet (row 15u20)"
                ),
            );
        } else {
            self.error(line, format!("unresolved call `{name}`{receiver}"));
        }
        // Check the deferred arguments anyway, for their own errors.
        for arg in args {
            match arg.value {
                PreValue::Lambda(lambda, _) => {
                    self.lambda(lambda, None, None)?;
                }
                PreValue::Deferred(value) | PreValue::Integer(value) => {
                    self.expr(value, None)?;
                }
                PreValue::Checked(_) | PreValue::Generic(..) => {}
            }
        }
        Ok(Checker::error_expr(line))
    }

    /// Resolves a constructor call against a class's constructors.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_constructor_call(
        &mut self,
        constructors: &[Rc<FunctionSymbol<'a>>],
        class_type: &Type,
        arguments: &'a [ast::Argument],
        trailing: Option<&'a ast::Lambda>,
        call_expected: Option<&Type>,
        explicit_type_args: &[Type],
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let args = self.pre_arguments(arguments, trailing)?;
        let mut applicable = Vec::new();
        let id = class_type.class_id().cloned();
        let java = constructors
            .iter()
            .any(|constructor| matches!(constructor.origin, Origin::Java));
        let generic = match &id {
            Some(id) => Type::class(
                id.clone(),
                self.session
                    .class(id)?
                    .map(|c| {
                        c.type_params
                            .iter()
                            .map(|p| TypeArg::Type(Variance::Invariant, platform_param(*p, java)))
                            .collect()
                    })
                    .unwrap_or_default(),
            ),
            None => class_type.clone(),
        };
        for constructor in constructors {
            let candidate = Candidate {
                function: Rc::clone(constructor),
                substitution: HashMap::new(),
                dispatch: None,
                extension: None,
                constructor_class: Some(generic.clone()),
                sam: None,
                invoke: false,
                outer: None,
            };
            // A class without type arguments takes its type from the expected type of the call.
            let expected = if class_type.args().is_empty() {
                call_expected.cloned()
            } else {
                Some(class_type.clone())
            };
            if let Some(found) =
                self.applicable(candidate, &args, explicit_type_args, expected.as_ref())?
            {
                applicable.push(found);
            }
        }
        if applicable.is_empty() {
            self.error(
                line,
                format!(
                    "no constructor of {} for these arguments",
                    self.describe(class_type)
                ),
            );
            return Ok(Checker::error_expr(line));
        }
        let chosen = self.most_specific(applicable)?;
        let expected = if class_type.args().is_empty() {
            call_expected.cloned()
        } else {
            Some(class_type.clone())
        };
        self.complete(chosen, args, expected.as_ref(), line, "<init>")
    }

    /// Calls `invoke` on a value: `value(args)`.
    pub fn resolve_invoke(
        &mut self,
        value: Expr<'a>,
        arguments: &'a [ast::Argument],
        trailing: Option<&'a ast::Lambda>,
        expected: Option<&Type>,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let args = self.pre_arguments(arguments, trailing)?;
        let candidates = self.invoke_candidates(value.clone(), None)?;
        let mut applicable = Vec::new();
        for candidate in candidates {
            if let Some(found) = self.applicable(candidate, &args, &[], expected)? {
                applicable.push(found);
            }
        }
        if applicable.is_empty() {
            // `invoke` extensions on the value.
            return self.resolve_call(
                "invoke",
                Explicit::Value { value, safe: false },
                arguments,
                trailing,
                &[],
                expected,
                line,
            );
        }
        let chosen = self.most_specific(applicable)?;
        self.complete(chosen, args, expected, line, "invoke")
    }

    /// Maps arguments to parameters and runs inference; `None` if the candidate does not apply.
    fn applicable(
        &mut self,
        candidate: Candidate<'a>,
        args: &[PreArg<'a>],
        explicit_type_args: &[Type],
        expected: Option<&Type>,
    ) -> Result<Option<Applicable<'s, 'a>>, String> {
        let function = Rc::clone(&candidate.function);
        let mut inference = Inference::new(self.session);
        // The class's type parameters, as seen from the receiver, are already substituted.
        let mut map = candidate.substitution.clone();
        let mut type_params = function.type_params.clone();
        if let Some(class_type) = &candidate.constructor_class
            && let Some(id) = class_type.class_id()
            && let Some(class) = self.session.class(id)?
        {
            type_params = class.type_params.clone();
        }
        if let Some(sam) = &candidate.sam {
            if let Some(abbrev) = sam.abbreviated() {
                type_params = abbrev
                    .args
                    .iter()
                    .filter_map(|arg| match arg {
                        TypeArg::Type(_, Type::Param { id, .. }) => Some(*id),
                        _ => None,
                    })
                    .collect();
            } else if let Some(id) = sam.class_id()
                && let Some(class) = self.session.class(id)?
            {
                type_params = class.type_params.clone();
            }
        }
        let fresh = inference.fresh(&type_params);
        if !explicit_type_args.is_empty() {
            if explicit_type_args.len() != type_params.len() {
                return Ok(None);
            }
            for (param, ty) in type_params.iter().zip(explicit_type_args) {
                if let Some(TypeArg::Type(_, var)) = fresh.get(param)
                    && !inference.add_subtype(ty, var)?
                {
                    return Ok(None);
                }
                if let Some(TypeArg::Type(_, var)) = fresh.get(param)
                    && !inference.add_subtype(var, ty)?
                {
                    return Ok(None);
                }
                // An explicit type argument is exact: its variable is fixed to it.
                if let Some(TypeArg::Type(_, Type::Param { id, .. })) = fresh.get(param) {
                    inference.fix_if_constrained(*id)?;
                }
            }
        }
        map.extend(fresh.clone());
        let mut params: Vec<ValueParam>;
        let return_type: Type;
        if let Some(sam) = &candidate.sam {
            // A SAM constructor takes the function type of the interface's method.
            let sam_type = substitute(sam, &fresh);
            let Some(function_type) = self.sam_function_type(&sam_type)? else {
                return Ok(None);
            };
            params = vec![ValueParam {
                name: "function".to_owned(),
                ty: function_type,
                vararg_element: None,
                has_default: false,
                crossinline: false,
                noinline: false,
            }];
            return_type = sam_type;
        } else {
            params = function
                .params
                .iter()
                .map(|p| ValueParam {
                    ty: substitute(&p.ty, &map),
                    vararg_element: p.vararg_element.as_ref().map(|e| substitute(e, &map)),
                    ..p.clone()
                })
                .collect();
            return_type = match &candidate.constructor_class {
                // Written type arguments (`CopyOnWriteArrayList<String>()`) are not platform types.
                Some(class_type) if !explicit_type_args.is_empty() => {
                    substitute(&without_platform_args(class_type), &map)
                }
                Some(class_type) => substitute(class_type, &map),
                None => substitute(&function.return_type, &map),
            };
        }
        let receiver = function.receiver.as_ref().map(|r| substitute(r, &map));
        // `invoke` of an extension function type with a receiver: the receiver is its first
        // parameter.
        if candidate.invoke
            && let Some(value) = &candidate.extension
        {
            if params.is_empty() || !inference.add_subtype(&value.ty(), &params[0].ty)? {
                return Ok(None);
            }
            params.remove(0);
        }
        if let (Some(receiver_type), Some(value)) = (&receiver, &candidate.extension) {
            if !inference.add_subtype(&value.ty(), receiver_type)? {
                return Ok(None);
            }
        } else if receiver.is_some() != candidate.extension.is_some() && !candidate.invoke {
            return Ok(None);
        }
        let Some(mapping) = map_arguments(&params, args, function.origin == Origin::Java) else {
            return Ok(None);
        };
        // The variables that the receiver bounds, before any argument adds its constraints.
        let bounded_before = inference.bounded_variables();
        let mut sam_conversions = 0;
        let mut element_args = Vec::new();
        for (param, mapped) in params.iter().zip(&mapping) {
            let indices: Vec<usize> = match mapped {
                Mapped::Single(index) => vec![*index],
                Mapped::Vararg(indices) => indices.clone(),
                Mapped::Default => Vec::new(),
            };
            for index in indices {
                let arg = &args[index];
                let target = match (mapped, &param.vararg_element) {
                    (Mapped::Vararg(_), Some(element))
                        if !arg.spread && !named_array_argument(arg) =>
                    {
                        element_args.push(index);
                        element.clone()
                    }
                    _ => param.ty.clone(),
                };
                let ok = match &arg.value {
                    PreValue::Generic(value, _)
                        if unsigned_literal_fits(value, &inference.apply(&target)) =>
                    {
                        true
                    }
                    PreValue::Checked(value) => {
                        let ty = value.ty();
                        if inference.add_subtype(&ty, &target)? {
                            true
                        } else if self.sam_accepts(&ty, &target)? {
                            sam_conversions += 1;
                            true
                        } else {
                            false
                        }
                    }
                    PreValue::Generic(written, provisional) => {
                        let target = inference.apply(&target);
                        match &target {
                            // A type parameter in scope (not a variable of the call) takes no
                            // value of another class: `defaulted(name, Lens(..) { default })` is
                            // not `defaulted(name, default: OUT)`. A provisional `Any` stands
                            // for a result that is a variable of the nested call.
                            Type::Param { id, .. } if inference.is_variable(&target).is_none() => {
                                let have = provisional.ty();
                                match &have {
                                    Type::Param { id: have_id, .. } => have_id == id,
                                    Type::Class { id: class, .. } => {
                                        class.internal_name() == "kotlin/Any" || is_nothing(&have)
                                    }
                                    _ => true,
                                }
                            }
                            // A generic function call against a parameter with open variables adds its type as a lower
                            // bound here, as a checked argument does, before the other arguments are completed. It comes
                            // before the integer call arm: `integer_calls` is keyed by function and line, so a sibling
                            // `listOf(3)` on the same line would mark `listOf("n")` too (`pairs(listOf("n"), listOf(3))`).
                            _ if self.is_bound_generic_call(written, provisional)
                                && inference.mentions_unfixed(&target) =>
                            {
                                inference.add_subtype(&provisional.ty(), &target)?
                            }
                            _ if self.is_integer_call(provisional) => {
                                self.integer_class_fits(&provisional.ty(), &target)?
                            }
                            _ if (self.is_generic_constructor_call(provisional)
                                || self.is_bound_generic_call(written, provisional))
                                && !inference.mentions_unfixed(&target) =>
                            {
                                self.constructor_fits(&provisional.ty(), &target)?
                            }
                            _ => self.class_fits(&provisional.ty(), &target)?,
                        }
                    }
                    PreValue::Integer(_) => integer_fits(&inference.apply(&target)),
                    PreValue::Lambda(lambda, _) => {
                        let target = inference.apply(&target);
                        if function_type_parts(&target).is_none()
                            && self.sam_method(&target)?.is_some()
                        {
                            sam_conversions += 1;
                        }
                        self.lambda_fits(lambda, &target)?
                    }
                    // A callable reference is a function, so a concrete class that is neither a function
                    // type, a SAM interface nor `Any` does not take it.
                    PreValue::Deferred(_) => {
                        let target = inference.apply(&target);
                        // A reference that a SAM interface takes is converted, as a lambda is.
                        if function_type_parts(&target).is_none()
                            && self.sam_method(&target)?.is_some()
                        {
                            sam_conversions += 1;
                        }
                        // A platform type (`String!` of a Java parameter) is checked as its class.
                        let plain = match &target {
                            Type::Flexible(lower, _) => lower.as_ref().clone(),
                            other => other.clone(),
                        };
                        !(matches!(&plain, Type::Class { id, .. } if id.internal_name() != "kotlin/Any")
                            && function_type_parts(&plain).is_none()
                            && self.sam_method(&target)?.is_none()
                            && !inference.mentions_unfixed(&plain))
                    }
                };
                if !ok {
                    return Ok(None);
                }
            }
        }
        if let Some(expected) = expected
            && !matches!(expected, Type::Error)
            && !expected.is_class(&kotlin("Unit"))
            && inference.mentions_unfixed(&return_type)
        {
            // The expected type guides inference but does not rule a candidate out.
            let mut probe = Inference::new(self.session);
            let _ = &mut probe;
            inference.add_subtype(&return_type, expected)?;
        }
        let type_args_params = type_params.clone();
        let type_args = type_args_params
            .iter()
            .map(|p| match fresh.get(p) {
                Some(TypeArg::Type(_, ty)) => ty.clone(),
                _ => Type::Error,
            })
            .collect();
        Ok(Some(Applicable {
            candidate,
            mapping,
            inference,
            params,
            return_type,
            type_args,
            receiver,
            sam_conversions,
            element_args,
            bounded_before,
        }))
    }

    /// Whether a value of type `ty` fits a functional interface parameter by SAM conversion.
    fn sam_accepts(&self, ty: &Type, target: &Type) -> Result<bool, String> {
        let Some(function_type) = self.sam_function_type(target)? else {
            return Ok(false);
        };
        let Some(id) = ty.class_id() else {
            return Ok(false);
        };
        Ok(id.package == "kotlin"
            && id.relative.starts_with("Function")
            && function_type.args().len() == ty.args().len())
    }

    /// Whether a lambda can be passed for a parameter of this type: a function type (or a
    /// functional interface, or a type variable) with a matching number of parameters.
    fn lambda_fits(&self, lambda: &ast::Lambda, target: &Type) -> Result<bool, String> {
        let target = match target {
            Type::Flexible(lower, _) => lower.as_ref(),
            other => other,
        };
        if matches!(target, Type::Param { .. } | Type::Error) {
            return Ok(true);
        }
        let function_type = match function_type_parts(target) {
            Some(parts) => Some(parts),
            None => match self.sam_function_type(target)? {
                Some(ty) => function_type_parts(&ty),
                None => None,
            },
        };
        let Some((receiver, params, _)) = function_type else {
            return Ok(target.class_id().is_some_and(|id| {
                id.package == "kotlin" && (id.relative == "Function" || id.relative == "Any")
            }));
        };
        let declared = lambda.parameters.len();
        Ok(if lambda.has_arrow {
            declared == params.len()
        } else {
            params.len() <= 1 || (receiver.is_some() && params.is_empty())
        })
    }

    /// The most specific of several applicable candidates.
    /// Completes the most specific candidate. When several apply and a lambda is passed, a
    /// candidate whose lambda results do not fit its parameter types gives way to the next one
    /// (`@OverloadResolutionByLambdaReturnType`, as for `flatMap` over `Iterable` or `Sequence`).
    fn complete_by_lambda_results(
        &mut self,
        mut applicable: Vec<Applicable<'s, 'a>>,
        args: Vec<PreArg<'a>>,
        expected: Option<&Type>,
        line: u32,
        name: &str,
    ) -> Result<Expr<'a>, String> {
        let has_lambda = args.iter().any(|a| matches!(a.value, PreValue::Lambda(..)));
        if applicable.len() < 2 || !has_lambda {
            let chosen = self.most_specific(applicable)?;
            return self.complete(chosen, args, expected, line, name);
        }
        let mut ordered = Vec::with_capacity(applicable.len());
        while !applicable.is_empty() {
            let best = self.most_specific_index(&applicable)?;
            ordered.push(applicable.remove(best));
        }
        let first = ordered[0].clone();
        for candidate in ordered {
            let errors = self.errors.len();
            let saved = std::mem::replace(&mut self.lambda_mismatch, false);
            let call = self.complete(candidate, args.clone(), expected, line, name)?;
            let mismatch = std::mem::replace(&mut self.lambda_mismatch, saved);
            if !mismatch {
                return Ok(call);
            }
            self.errors.truncate(errors);
        }
        self.complete(first, args, expected, line, name)
    }

    fn most_specific_index(&self, applicable: &[Applicable<'s, 'a>]) -> Result<usize, String> {
        let mut best = 0;
        for index in 1..applicable.len() {
            if self.more_specific(&applicable[index], &applicable[best])?
                && !self.more_specific(&applicable[best], &applicable[index])?
            {
                best = index;
            }
        }
        Ok(best)
    }

    fn most_specific(
        &self,
        mut applicable: Vec<Applicable<'s, 'a>>,
    ) -> Result<Applicable<'s, 'a>, String> {
        if applicable.len() == 1 {
            return Ok(applicable.remove(0));
        }
        let mut best = 0;
        for index in 1..applicable.len() {
            if self.more_specific(&applicable[index], &applicable[best])?
                && !self.more_specific(&applicable[best], &applicable[index])?
            {
                best = index;
            }
        }
        // Two members of one class that take the same types once the class's type arguments are substituted
        // (`f(x: T)` and `f(x: Int)` of `G<T>` called on a `G<Int>`) are ambiguous for kotlinc, which refuses the
        // call; the first one would be taken silently. Refused until a row decides it (derived from kotlinc output,
        // probe o2, row 15u40j4a2a).
        let chosen = &applicable[best];
        if applicable
            .iter()
            .enumerate()
            .any(|(index, other)| index != best && same_class_member_signature(chosen, other))
        {
            return Err(format!(
                "overload resolution ambiguity of `{}` (kotlinc refuses it too; row 15u40j4a2a)",
                applicable[best].candidate.function.name
            ));
        }
        Ok(applicable.swap_remove(best))
    }

    /// The first upper bound of a type parameter, or the type itself.
    fn upper_bound(&self, ty: &Type) -> Type {
        match ty {
            Type::Param { id, .. } => self
                .session
                .type_param(*id)
                .bounds
                .first()
                .cloned()
                .unwrap_or_else(|| ty.clone()),
            _ => ty.clone(),
        }
    }

    /// Whether `a` is at least as specific as `b`: each argument's parameter type of `a` is a
    /// subtype of `b`'s; a candidate without `vararg` or defaults wins a tie.
    fn more_specific(
        &self,
        a: &Applicable<'s, 'a>,
        b: &Applicable<'s, 'a>,
    ) -> Result<bool, String> {
        if a.sam_conversions != b.sam_conversions {
            return Ok(a.sam_conversions < b.sam_conversions);
        }
        let mut a_types = Vec::new();
        let mut b_types = Vec::new();
        // Each argument both candidates take is compared at its parameter type; an argument of a
        // `vararg` parameter at the element type (`tag("solo")` of `tag(vararg String)` is more
        // specific than `tag(Any?)`, as kotlinc picks it: row 15u48cabbaaa).
        // Whether a pair is an element pair (`vararg` of either candidate), in `element_pairs`.
        let mut element_pairs = Vec::new();
        for (index, mapped) in a.mapping.iter().enumerate() {
            for arg in mapped_args(mapped) {
                if let Some(b_index) = b.mapping.iter().position(|m| mapped_args(m).contains(&arg))
                {
                    a_types.push(argument_param_type(a, index, arg));
                    b_types.push(argument_param_type(b, b_index, arg));
                    element_pairs
                        .push(a.element_args.contains(&arg) || b.element_args.contains(&arg));
                }
            }
        }
        if let (Some(ra), Some(rb)) = (
            &a.candidate.function.receiver,
            &b.candidate.function.receiver,
        ) {
            a_types.push(ra.clone());
            b_types.push(rb.clone());
            element_pairs.push(false);
        }
        // Two type parameters at the same position compare by their upper bounds: `T.use` on
        // `Closeable?` is more specific than `T.use` on `AutoCloseable?`, which kotlinc picks.
        for (ta, tb) in a_types.iter_mut().zip(b_types.iter_mut()) {
            if matches!(ta, Type::Param { .. }) && matches!(tb, Type::Param { .. }) {
                *ta = self.upper_bound(ta);
                *tb = self.upper_bound(tb);
            }
        }
        // `a` is at least as specific as `b` when `b`'s parameters accept `a`'s, with `b`'s type
        // parameters free (ConeOverloadConflictResolver's `isMoreSpecific`).
        let mut inference = super::infer::Inference::new(self.session);
        let mut free_params = b.candidate.function.type_params.clone();
        free_params.extend(constructor_class_params(&b.candidate));
        let free = inference.fresh(&free_params);
        let mut all = true;
        let mut strict = false;
        for ((ta, tb), element) in a_types.iter().zip(&b_types).zip(&element_pairs) {
            if let (Some(ra), Some(rb)) = (integer_rank(ta), integer_rank(tb))
                && ra != rb
            {
                if ra < rb {
                    strict = true;
                    continue;
                }
                all = false;
                break;
            }
            let tb_free = substitute(tb, &free);
            if !inference.add_subtype(ta, &tb_free)? {
                all = false;
                break;
            }
            // An element pair of generic types (`(T) -> R` of `vararg` and of a non-vararg candidate)
            // is equally specific: the two type parameters differ, but neither is more specific.
            if *element && (mentions_type_param(ta) || mentions_type_param(tb)) {
                continue;
            }
            if !self.session.is_subtype(tb, ta)? {
                strict = true;
            }
        }
        if !all {
            // Two SAM conversions of a lambda whose parameter types are unrelated (`submit(Runnable)` and
            // `submit(Callable<T>)`): the one that is not generic wins, as kotlinc picks `submit(Runnable)`
            // for a lambda that returns `Unit` (`submitovl15g6by`).
            if a.sam_conversions > 0 && a_types_generic(a) != a_types_generic(b) {
                return Ok(!a_types_generic(a));
            }
            return Ok(false);
        }
        if strict {
            return Ok(true);
        }
        let uses = |x: &Applicable<'s, 'a>| {
            x.mapping
                .iter()
                .filter(|m| matches!(m, Mapped::Default | Mapped::Vararg(_)))
                .count()
        };
        let a_generic = !a.candidate.function.type_params.is_empty();
        let b_generic = !b.candidate.function.type_params.is_empty();
        if a_generic != b_generic {
            return Ok(!a_generic);
        }
        // Kotlin prefers a function whose parameters are all used to one with defaults or varargs;
        // and between a Java and a Kotlin member with the same signature, either works.
        Ok(uses(a) <= uses(b)
            && a.candidate.function.params.len() <= b.candidate.function.params.len())
    }

    /// Completes a chosen candidate: checks its lambdas and deferred arguments with the inferred
    /// parameter types, fixes the type variables, and builds the call.
    fn complete(
        &mut self,
        chosen: Applicable<'s, 'a>,
        args: Vec<PreArg<'a>>,
        expected: Option<&Type>,
        line: u32,
        name: &str,
    ) -> Result<Expr<'a>, String> {
        let argument_position = std::mem::take(&mut self.argument_call);
        let Applicable {
            candidate,
            mapping,
            mut inference,
            params,
            return_type,
            type_args,
            receiver,
            bounded_before,
            ..
        } = chosen;
        inference.set_argument_position(argument_position);
        let _ = receiver;
        // A generic call whose value arguments are all integer literals has an integer literal type: it takes the
        // `Long` (or other integer) type of the parameter it is passed for, as `listOf(1, 2)` of a `List<Long>`.
        // Kotlin: compiler/resolution.common/src/org/jetbrains/kotlin/resolve/calls/inference/components/ResultTypeResolver.kt:approximateToSuperTypeOrSelf
        // A constructor of a generic class (`W(5)` for `class W<T>`) takes its variables from the class (probe
        // `infer`), so it counts as a generic call too: its literal type is re-checked against the parameter.
        // A `null` argument of a constructor of a generic class takes the `Int?` of the parameter it is passed for
        // (`m(W(null))` for `fun m(w: W<Int?>)`, probe `p5`): the class's variable is invariant there. A generic
        // function does not (`listOf(null, null)` for a `List<Any?>` is a `List<Nothing?>`, kotlinc `Void[]`).
        let generic_function = !candidate.function.type_params.is_empty();
        let generic_constructor =
            !generic_function && !constructor_class_params(&candidate).is_empty();
        let bound_constructor = generic_constructor && !args.is_empty();
        let integer_call = (generic_function || generic_constructor)
            && !args.is_empty()
            && args.iter().all(|arg| {
                matches!(arg.value, PreValue::Integer(_))
                    || (generic_constructor
                        && matches!(
                            arg.value,
                            PreValue::Checked(Expr::Const {
                                value: crate::fir::Constant::Null,
                                ..
                            })
                        ))
            });
        // A function without a declared return type has the type of its body, which FIR resolves
        // before the call is completed, so the expected type bounds its variables before the
        // arguments are checked (`BiDiMapping({ it }, { it })` for a `BiDiMapping<String, T>`).
        // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/transformers/body/resolve/FirImplicitBodyResolve.kt:ReturnTypeCalculatorWithJump
        let inferred_return = if candidate.constructor_class.is_none()
            && candidate.sam.is_none()
            && matches!(candidate.function.return_type, Type::Error)
        {
            let inferred = self.function_return_type(&candidate.function)?;
            let map: HashMap<TypeParamId, TypeArg> = candidate
                .function
                .type_params
                .iter()
                .copied()
                .zip(
                    type_args
                        .iter()
                        .cloned()
                        .map(|t| TypeArg::Type(Variance::Invariant, t)),
                )
                .collect();
            let inferred = substitute(&substitute(&inferred, &candidate.substitution), &map);
            if let Some(expected) = expected
                && !matches!(expected, Type::Error)
                && !expected.is_class(&kotlin("Unit"))
                && inference.mentions_unfixed(&inferred)
            {
                inference.add_subtype(&inferred, expected)?;
            }
            Some(inferred)
        } else {
            None
        };
        let return_type = match &inferred_return {
            Some(inferred) => inferred.clone(),
            None => return_type,
        };
        // Integer literals and deferred arguments first, then lambdas, after fixing the variables
        // their parameter types mention.
        let mut checked: Vec<Option<Expr<'a>>> = vec![None; args.len()];
        let mut argument_fell_back = false;
        let mut steps: Vec<(usize, usize)> = Vec::new();
        for (param_index, mapped) in mapping.iter().enumerate() {
            match mapped {
                Mapped::Single(index) => steps.push((param_index, *index)),
                Mapped::Vararg(indices) => {
                    steps.extend(indices.iter().map(|&index| (param_index, index)))
                }
                Mapped::Default => {}
            }
        }
        // A nested call with an integer literal (`"a" to 1`) is checked after the siblings that have a `Long`, `Short`
        // or `Byte` type: kotlinc's integer literal type joins with them (`mapOf("a" to 1, "b" to 2L)` is a
        // `Map<String, Long>`), so the literal takes that type. The arguments keep their order in the call.
        // Derived from kotlinc output, probe `pr`; the upstream integer literal type (`ConeIntegerLiteralType`) is not read.
        // The deferred arguments fix their variables once the siblings have bounded them (`fix_if_constrained`).
        let mut late: Vec<usize> = Vec::new();
        // Only a nested call of the parameter's own class joins its literal with the siblings (`Pair<K, V>` for `to`
        // pairs: `V` takes the literal's `Long`); a bare variable (`pick(T, T)`, `listOf(E)`) does not (probes `pr`, `q3`).
        if !candidate.function.type_params.is_empty() {
            let element = |param_index: usize| match (
                &mapping[param_index],
                &params[param_index].vararg_element,
            ) {
                (Mapped::Vararg(_), Some(element)) => element.clone(),
                _ => params[param_index].ty.clone(),
            };
            let (first, deferred): (Vec<_>, Vec<_>) =
                steps.iter().copied().partition(|&(param_index, index)| {
                    !(match &args[index].value {
                        PreValue::Generic(written, value) => {
                            integer_literal_operand_call(written)
                                && same_generic_class(&element(param_index), &value.ty())
                        }
                        _ => false,
                    } && args.iter().enumerate().any(|(other, arg)| {
                        other != index && pre_value_mentions_small_integer(&arg.value)
                    }))
                });
            late = deferred.iter().map(|&(_, index)| index).collect();
            steps = first.into_iter().chain(deferred).collect();
        }
        for (param_index, index) in steps {
            let param = &params[param_index];
            let mapped = &mapping[param_index];
            let target = match (mapped, &param.vararg_element) {
                (Mapped::Vararg(_), Some(element))
                    if !args[index].spread && !named_array_argument(&args[index]) =>
                {
                    element.clone()
                }
                _ => param.ty.clone(),
            };
            match &args[index].value {
                PreValue::Checked(value) => checked[index] = Some(value.clone()),
                // A generic constructor call whose parameter type still has open variables is taken as checked, with
                // its type arguments as lower bounds of those variables (`to(k, Pair(a, b))` for `B`): it is not
                // completed against an open type.
                PreValue::Generic(_, value)
                    if self.is_generic_constructor_call(value)
                        && inference.mentions_unfixed(&inference.apply(&target)) =>
                {
                    inference.add_subtype(&value.ty(), &target)?;
                    checked[index] = Some(value.clone());
                }
                // A generic function call bound by its arguments is checked like a checked argument: its bound was
                // added when the candidate was checked (`largest(arrayOf("b", "a"))` for `Array<T>`: `T` takes the
                // `String` of the call, as kotlinc's `anewarray String`).
                PreValue::Generic(written, value)
                    if self.is_bound_generic_call(written, value)
                        && inference.mentions_unfixed(&inference.apply(&target)) =>
                {
                    checked[index] = Some(value.clone());
                }
                PreValue::Integer(value) | PreValue::Generic(value, _) => {
                    // An integer literal against a variable that another argument bounds to a type the
                    // literal does not fit adds its `Int` as a lower bound too (`listOf("a", 1)`).
                    // A variable that only an expected `out` projection bounds (`Array<out Number>` for
                    // `arrayOf(1)`) takes the literal's `Int` too, when the bound admits `Int`: the
                    // literal is then the element (`Integer[]`), not the bound (`Number[]`). Derived from
                    // kotlinc output (probe `arrayof15u35m2c`); upstream path not fetched.
                    if matches!(args[index].value, PreValue::Integer(_))
                        && let Some(variable) = inference.is_variable(&target)
                        && (inference
                            .lower_bounds(variable)
                            .iter()
                            .any(|ty| !integer_fits(ty))
                            || inference.proper_upper_bound(variable).is_some_and(|upper| {
                                // An upper bound that no integer literal type fits (`BigDecimal`, `Double`) also takes
                                // the literal's `Int` as a lower bound: the variable then fixes to `Int`, which the
                                // bound refuses, so the candidate is rejected (`val x: BigDecimal = Result.success(4)
                                // .getOrDefault(0)` is `initializer type mismatch: expected 'BigDecimal', actual 'Int'`
                                // with kotlinc; probe pa1, row 15h254b). Kotlin: compiler/resolution.common/src/org/jetbrains/
                                // kotlin/resolve/calls/inference/components/ResultTypeResolver.kt:isSuitableType (fetched at
                                // 9180ce6a7a7d3627f88b424717583f28ddca052d: upper bounds are checked against the candidate);
                                // the no-fit case itself is derived from kotlinc output.
                                let fits = |name: &str| {
                                    self.session
                                        .is_subtype(&Type::simple(kotlin(name)), &upper)
                                        .unwrap_or(false)
                                };
                                fits("Int") || !(fits("Long") || fits("Short") || fits("Byte"))
                            }))
                    {
                        inference.add_subtype(&Type::simple(kotlin("Int")), &target)?;
                    }
                    // The variables of the parameter's type that the call already constrains
                    // (by other arguments or the expected type) are fixed first.
                    let mut variables = Vec::new();
                    inference.variables_in(&inference.apply(&target), &mut variables);
                    // A nested call's variable that an earlier argument bounds from below stays open: the nested call
                    // adds its own lower bound (`mapOf("a" to 1, "b" to "x")`). A variable the receiver or the
                    // expected type bounds is fixed as before (its lambdas read it: `ranks.sortedWith(compareBy { it.level })`).
                    // A nested call that reads the outer variables (see `needs_outer_variables`) keeps the fixing.
                    let nested = matches!(
                        args[index].value,
                        PreValue::Generic(written, _) if !needs_outer_variables(written)
                    );
                    for variable in variables {
                        if nested && !late.contains(&index) && !bounded_before.contains(&variable) {
                            inference.fix_if_bounded(variable)?;
                        } else {
                            inference.fix_if_constrained(variable)?;
                        }
                    }
                    let target = inference.apply(&target);
                    // A generic call is completed against the parameter's type even when that
                    // still has open variables: they act as plain types there, which gives the
                    // inner call's variables their bounds (FIR infers both calls in one
                    // constraint system).
                    let generic = matches!(args[index].value, PreValue::Generic(..));
                    // FIR infers a nested call in the outer call's constraint system: a
                    // variable of the outer call that nothing bounds yet is inferred from the
                    // nested call (`csv(d, BiDiMapping({ it }, { it }))` makes `T` a
                    // `String` from the lambdas). The nested call is checked first with those
                    // variables open; only when that leaves its own variables unconstrained
                    // are the outer variables taken as plain types.
                    // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/inference/FirCallCompleter.kt:completeCall
                    let open = generic && inference.mentions_unfixed(&target);
                    let mut checked_value = None;
                    if open {
                        let before = self.errors.len();
                        // The context-free check marked the call unconstrained.
                        let key = match &args[index].value {
                            PreValue::Generic(_, first) => call_key(first),
                            _ => None,
                        };
                        let was_marked = key.is_some_and(|key| self.unconstrained.remove(&key));
                        let saved = std::mem::replace(&mut self.lambda_mismatch, false);
                        let loose = inference.without_unfixed(&target);
                        self.argument_call = generic;
                        let attempt = self.expr(value_ast(&args[index].value), Some(&loose));
                        self.argument_call = false;
                        let attempt = attempt?;
                        let mismatch = std::mem::replace(&mut self.lambda_mismatch, saved);
                        if self.errors.len() == before
                            && !self.is_unconstrained(&attempt)
                            && !mismatch
                        {
                            checked_value = Some(attempt);
                        } else {
                            self.errors.truncate(before);
                            if was_marked && let Some(key) = key {
                                self.unconstrained.insert(key);
                            }
                        }
                    }
                    let expected =
                        (generic || !inference.mentions_unfixed(&target)).then_some(target.clone());
                    let value = match checked_value {
                        Some(checked_value) => checked_value,
                        None => {
                            self.argument_call = generic;
                            let checked_arg = self.expr(value, expected.as_ref());
                            self.argument_call = false;
                            checked_arg?
                        }
                    };
                    // A generic argument that fell back (`emptyList()` in `"b" to emptyList()`) makes this call's type
                    // fall back too: its variable took the argument's provisional type, which the outer call checks
                    // again with its own parameter's type (`mapOf("a" to listOf("x"), "b" to emptyList())`).
                    // Derived from kotlinc output, probes `f4` and `g10` (`target/probe-15h251a`); upstream path not fetched.
                    if generic && self.is_unconstrained(&value) {
                        argument_fell_back = true;
                    }
                    inference.add_subtype(&value.ty(), &target)?;
                    checked[index] = Some(value);
                }
                PreValue::Deferred(_) | PreValue::Lambda(..) => {}
            }
        }
        // Callable references before lambdas: a reference's signature can fix a lambda's
        // parameter types (FIR analyzes postponed arguments once their inputs are ready).
        let mut pending: Vec<(usize, Type)> = Vec::new();
        // A class-typed expected type (`BD<String, T>` for `BD(::enumValueOf)`) constrains the call's
        // variables before a callable reference is resolved, which needs them.
        if let Some(expected) = expected
            && !matches!(expected, Type::Error)
            && function_type_parts(expected).is_none()
            && !expected.is_class(&kotlin("Unit"))
            && args
                .iter()
                .any(|arg| matches!(arg.value, PreValue::Deferred(_)))
            && inference.mentions_unfixed(&return_type)
        {
            inference.add_subtype(&return_type, expected)?;
            let mut variables = Vec::new();
            inference.variables_in(&return_type, &mut variables);
            for variable in variables {
                inference.fix_if_constrained(variable)?;
            }
        }
        for pass in 0..2 {
            for (param, mapped) in params.iter().zip(&mapping) {
                let indices: Vec<usize> = match mapped {
                    Mapped::Single(index) => vec![*index],
                    Mapped::Vararg(indices) => indices.clone(),
                    Mapped::Default => Vec::new(),
                };
                for index in indices {
                    let target = match (mapped, &param.vararg_element) {
                        (Mapped::Vararg(_), Some(element))
                            if !args[index].spread && !named_array_argument(&args[index]) =>
                        {
                            element.clone()
                        }
                        _ => param.ty.clone(),
                    };
                    match &args[index].value {
                        PreValue::Lambda(..) if pass == 1 => pending.push((index, target)),
                        PreValue::Deferred(value) if pass == 0 => {
                            // The variables of the input types of a callable reference are fixed
                            // first when they have bounds (`xs.let(::PriorityList)`: `T` of `let`
                            // is the receiver's type), as FIR fixes a postponed argument's inputs.
                            // Kotlin: compiler/resolution.common/src/org/jetbrains/kotlin/resolve/calls/inference/components/PostponedArgumentInputTypesResolver.kt:fixNextReadyVariableForParameterTypeIfNeeded
                            let applied = inference.apply(&target);
                            if let Some((receiver, inputs, _)) = function_type_parts(&applied) {
                                let mut variables = Vec::new();
                                if let Some(receiver) = &receiver {
                                    inference.variables_in(receiver, &mut variables);
                                }
                                for input in &inputs {
                                    inference.variables_in(input, &mut variables);
                                }
                                for variable in variables {
                                    inference.fix_if_constrained(variable)?;
                                }
                            }
                            let target = inference.apply(&target);
                            let expected =
                                (!inference.mentions_unfixed(&target)).then_some(target.clone());
                            let value = self.expr(value, expected.as_ref().or(Some(&target)))?;
                            inference.add_subtype(&value.ty(), &target)?;
                            checked[index] = Some(value);
                        }
                        _ => {}
                    }
                }
            }
        }
        // The expected type of the call constrains its result before the lambdas are checked, so a
        // lambda's result type (`R` of `(T) -> R`) is known to the lambda's body.
        if let Some(expected) = expected
            && function_type_parts(expected).is_some()
            && inference.mentions_unfixed(&return_type)
        {
            inference.add_subtype(&return_type, expected)?;
            let mut variables = Vec::new();
            inference.variables_in(&return_type, &mut variables);
            for variable in variables {
                inference.fix_if_constrained(variable)?;
            }
        }
        // A lambda whose body throws has the type `Nothing`, but its result is the variable it was checked
        // against: it gets the variable's solved type once the call is fixed.
        let mut diverging: Vec<(usize, Type)> = Vec::new();
        // A lambda whose expected result is a variable keeps its body's type until the call is fixed; the
        // variable may then take a supertype of it (a receiver's `Any` lower bound joins the body's `String`).
        let mut open_results: Vec<(usize, Type)> = Vec::new();
        let mut nullable_results: Vec<(usize, Type)> = Vec::new();
        let mut variable_lambdas: Vec<(usize, Type)> = Vec::new();
        // The parameter types written in a lambda bound the expected ones as soon as the candidate
        // is resolved, before any lambda is analyzed: FIR adds the lambda's function type (written
        // parameter types, a fresh result) as a subtype of the parameter's type when it
        // preprocesses the argument (`BiDiLens(meta, { t -> ... }, { v: T?, t: Request -> t })`
        // makes `IN` a `Request` for the first lambda).
        // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/calls/stages/ArgumentCheckingProcessor.kt:createResolvedLambdaAtom
        for (index, target) in &pending {
            let PreValue::Lambda(lambda, _) = &args[*index].value else {
                continue;
            };
            let target = inference.apply(target);
            let function_type = match function_type_parts(&target) {
                Some(_) => Some(target.clone()),
                None => self.sam_function_type(&target)?,
            };
            if let Some((_, inputs, _)) = function_type.as_ref().and_then(function_type_parts) {
                for (parameter, input) in lambda.parameters.iter().zip(&inputs) {
                    if let ast::LambdaParameter::Name {
                        ty: Some(written), ..
                    } = parameter
                    {
                        let written = self.written_type(written);
                        inference.add_subtype(input, &written)?;
                    }
                }
            }
        }
        // Lambdas whose input types are known go first; a lambda waits while its inputs depend on
        // another lambda's result (FIR postpones such arguments until their inputs are ready).
        let mut postponed_lambda = false;
        while !pending.is_empty() {
            let ready = pending
                .iter()
                .position(|(_, target)| self.lambda_inputs_ready(&inference, target))
                .unwrap_or(0);
            let (index, target) = pending.remove(ready);
            let PreValue::Lambda(lambda, label) = &args[index].value else {
                continue;
            };
            // Fix the variables of the lambda's input types.
            let target = inference.apply(&target);
            // A lambda whose target is a variable that only an upper bound constrains takes that bound's
            // inputs: `"add" to { a, b -> a + b }` against `Pair<String, (Double, Double) -> Double>` (the
            // `B` of `to` is bounded above by the function type, `Pair<out A, out B>`).
            // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/calls/stages/ArgumentCheckingProcessor.kt:createResolvedLambdaAtom
            // An equality bound (`T` of `MutableList<T>` against `MutableList<(Int) -> Int>`) is a function type the
            // same way (`mutableListOf({ it + 1 })`, probe `p3`).
            let target = match inference.is_variable(&target).and_then(|variable| {
                inference
                    .proper_upper_bound(variable)
                    .or_else(|| inference.proper_equal_bound(variable))
            }) {
                Some(bound) if function_type_parts(&bound).is_some() => bound,
                _ => target,
            };
            let function_type = match function_type_parts(&target) {
                Some(_) => Some(target.clone()),
                None => self.sam_function_type(&target)?,
            };
            if let Some(function_type) = &function_type
                && let Some((receiver, inputs, _)) = function_type_parts(function_type)
            {
                // Parameter types written in the lambda bound the expected ones:
                // `(T) -> R` fits `(P) -> R` when `P` is a subtype of `T`.
                for (parameter, input) in lambda.parameters.iter().zip(&inputs) {
                    if let ast::LambdaParameter::Name {
                        ty: Some(written), ..
                    } = parameter
                    {
                        let written = self.written_type(written);
                        inference.add_subtype(input, &written)?;
                    }
                }
                // A parameter with a written type leaves its variable free: the written type bounds it, and
                // kotlinc does not fix it before the other arguments add their constraints.
                let mut variables = Vec::new();
                if let Some(receiver) = &receiver {
                    inference.variables_in(receiver, &mut variables);
                }
                for (index, input) in inputs.iter().enumerate() {
                    let written = matches!(
                        lambda.parameters.get(index),
                        Some(ast::LambdaParameter::Name { ty: Some(_), .. })
                    );
                    if !written {
                        inference.variables_in(input, &mut variables);
                    }
                }
                for variable in variables {
                    inference.fix_with_dependents(variable)?;
                }
            }
            // The result variables with an equality bound from the expected type are fixed before the lambda is
            // checked, so that its result is that type, as kotlinc has it.
            if let Some((_, _, result)) = function_type_parts(&target) {
                let mut variables = Vec::new();
                inference.variables_in(&result, &mut variables);
                for variable in variables {
                    if inference.has_equal_bound(variable) {
                        inference.fix(variable)?;
                    }
                }
            }
            // A lambda whose expected type is a bare variable (`T` of `listOf({ 1 }, { 2 })`, a vararg
            // element) has no function type to check against: its own function type is a lower bound of
            // the variable, as an argument's type is.
            // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/calls/stages/ArgumentCheckingProcessor.kt:createResolvedLambdaAtom
            // (derived from kotlinc output: `listOf({ 1 }, { 2 })` is `List<() -> Int>`, row 15u41f2)
            // Only a lambda whose parameters are all written has a type that is known without its expected type;
            // a variable with an upper bound (`B` of `to` against an expected `Pair<_, (Int, Int) -> Int>`) is
            // left to that bound, as before.
            let written_inputs = lambda.parameters.iter().all(|parameter| {
                matches!(parameter, ast::LambdaParameter::Name { ty: Some(_), .. })
            });
            let variable_target = (function_type.is_none()
                && written_inputs
                && inference
                    .is_variable(&target)
                    .is_some_and(|variable| !inference.has_upper_bound(variable)))
            .then(|| target.clone());
            // A Java SAM's lambda has platform parameters (`Predicate<Int> { it }`): the lambda body is checked against
            // the function type, so the flag is passed on here.
            // A SAM constructor of a Java interface (`Predicate<Int> { }`) takes its method's function type.
            let platform_sam = (function_type.is_some()
                && self
                    .sam_method(&target)?
                    .is_some_and(|method| method.origin == Origin::Java))
                || (candidate.sam.is_some() && candidate.function.origin == Origin::Java);
            // A lambda checked against a bare variable (`{ it + 1 }` for `T` of `listOf`, no function type yet) that
            // fails is postponed until `T` is known (derived from kotlinc output, probes `p1`, `p5`, `n1`). Its call is
            // checked again with the parameter's type, so it counts as fallen back and its errors are dropped by that
            // re-check (`pre_value`).
            let bare_variable = function_type.is_none() && inference.is_variable(&target).is_some();
            let target = inference.apply(&function_type.unwrap_or(target));
            let label = label.clone().or_else(|| Some(name.to_owned()));
            self.lambda_result_bound =
                function_type_parts(&target).and_then(|(_, _, result)| match &result {
                    Type::Param {
                        id,
                        nullable: false,
                        ..
                    } if inference.is_variable(&result).is_some() => {
                        inference.proper_upper_bound(*id)
                    }
                    _ => None,
                });
            self.lambda_callee = Some(name.to_owned());
            self.lambda_platform_sam = platform_sam;
            let errors_before = self.errors.len();
            let lambda_expr = self.lambda(lambda, Some(&target), label);
            self.lambda_platform_sam = false;
            self.lambda_callee = None;
            self.lambda_result_bound = None;
            let lambda_expr = lambda_expr?;
            if bare_variable && self.errors.len() > errors_before {
                postponed_lambda = true;
            }
            // A lambda whose body is `Nothing` returns `Nothing`, which its type does not say until the result
            // is fixed: the result variable gets `Nothing` as a lower bound, as kotlinc has it.
            // A lambda with a parameter whose type is not written (`{ throw Exception(it) }`) waits for
            // its expected type, and a body of `Nothing` gives its result variable no bound: the variable
            // is fixed from the other arguments (`T` of `BiDiMapping({ throw Exception(it) },
            // Throwable::asString)` is `Throwable`, measured with kotlinc).
            let untyped_parameter = function_type_parts(&target)
                .is_some_and(|(_, inputs, _)| !inputs.is_empty())
                && (lambda.parameters.is_empty()
                    || lambda.parameters.iter().any(|parameter| {
                        !matches!(parameter, ast::LambdaParameter::Name { ty: Some(_), .. })
                    }));
            let nothing_result =
                matches!(&lambda_expr, Expr::Lambda(value) if is_nothing(&value.return_type));
            if !(untyped_parameter && nothing_result)
                && let Some((_, _, result)) = function_type_parts(&target)
                && let Some((_, _, lambda_result)) = function_type_parts(&lambda_expr.ty())
                && !result.is_class(&kotlin("Unit"))
                && !inference.add_subtype(
                    &if nothing_result {
                        // A `Nothing?` result (`{ null }`) is a nullable lower bound, which says nothing about the
                        // variable: its upper bound fixes it (`val s: String? by lazy { null }`, row 15u35a5).
                        let nullable = matches!(&lambda_expr, Expr::Lambda(value) if value.return_type.is_marked_nullable());
                        Type::nothing().with_nullable(nullable)
                    } else {
                        lambda_result
                    },
                    &result,
                )?
            {
                self.lambda_mismatch = true;
            }
            if let Some((_, _, result)) = function_type_parts(&target)
                && inference.mentions_unfixed(&result)
                && matches!(&lambda_expr, Expr::Lambda(value) if is_nothing(&value.return_type))
            {
                diverging.push((index, result));
            } else if let Some((_, _, result)) = function_type_parts(&target)
                && matches!(result, Type::Param { nullable: true, .. })
                && inference.is_variable(&result).is_some()
                && matches!(&lambda_expr, Expr::Lambda(value) if !nullable_type(&value.return_type))
            {
                // A lambda whose expected result is `T?` has that nullable result, whatever its
                // body's type is (`generateSequence { 7 }` is `() -> Int?`, as kotlinc types it).
                nullable_results.push((index, result));
            }
            if let Some(variable) = &variable_target {
                inference.add_subtype(&lambda_expr.ty(), variable)?;
                variable_lambdas.push((index, variable.clone()));
            }
            if let Some((_, _, result)) = function_type_parts(&target)
                && inference.is_variable(&result).is_some()
            {
                open_results.push((index, result));
            }
            checked[index] = Some(lambda_expr);
        }
        if let Some(expected) = expected
            && !matches!(expected, Type::Error)
            && !expected.is_class(&kotlin("Unit"))
        {
            inference.add_subtype(&return_type, expected)?;
        }
        inference.fix_all()?;
        // The fixed result of a lambda's variable is its erased return type: `Any` when a receiver's lower bound joins
        // the body's `String` (kotlinc's `lang_delegate$lambda$0(String)Object`). Only a reference result is taken.
        for (index, result) in open_results {
            let Some(Expr::Lambda(lambda)) = &checked[index] else {
                continue;
            };
            let fixed = inference.apply(&result);
            if fixed == lambda.return_type
                || !matches!(fixed, Type::Class { .. })
                || is_nothing(&fixed)
                || !self.session.is_subtype(&lambda.return_type, &fixed)?
            {
                continue;
            }
            let mut value = (**lambda).clone();
            if let Some((receiver, inputs, _)) = function_type_parts(&value.ty) {
                value.ty = Type::function(receiver, inputs, fixed.clone());
                value.return_type = fixed;
                checked[index] = Some(Expr::Lambda(Rc::new(value)));
            }
        }
        for (index, result) in diverging {
            let Some(Expr::Lambda(lambda)) = &checked[index] else {
                continue;
            };
            let mut value = (**lambda).clone();
            if let Some((receiver, inputs, _)) = function_type_parts(&value.ty) {
                let result = inference.apply(&result);
                value.ty = Type::function(receiver, inputs, result.clone());
                value.return_type = result;
                checked[index] = Some(Expr::Lambda(Rc::new(value)));
            }
        }
        // A lambda given for a bare variable takes the fixed function type's result when that is nullable: the
        // lambdas of `listOf({ 1 }, { null })` return `Int?` (boxed), as kotlinc types them (derived from kotlinc
        // output, row 15u41f4; a non-null result keeps the body's type, as `listOf({ 1 }, { "a" })` does).
        for (index, variable) in variable_lambdas.clone() {
            let Some(Expr::Lambda(lambda)) = &checked[index] else {
                continue;
            };
            let Some((receiver, inputs, result)) = function_type_parts(&inference.apply(&variable))
            else {
                continue;
            };
            if !nullable_type(&result) {
                continue;
            }
            let mut value = (**lambda).clone();
            if let Some((_, _, own)) = function_type_parts(&value.ty)
                && own != result
            {
                value.ty = Type::function(receiver, inputs, result.clone());
                value.return_type = result;
                checked[index] = Some(Expr::Lambda(Rc::new(value)));
            }
        }
        // The lambdas given for one variable keep their own results when those agree after the first one: the first
        // lambda always keeps its own. When the rest disagree, they return the variable's result (boxed), except that
        // integer literals in a tail of `Int` and `Long` results return `long` (`listOf({ 1 }, { 2L }, { 3L })` returns
        // `long` from all three). Derived from kotlinc output (probes in row 15u41f6: `listOf({ 1 }, { "a" }, { 2.0 })`
        // returns `Object` from its last two lambdas, `listOf({ 1 }, { 2.0 }, { 3.0 })` `double` from both); no upstream
        // rule read.
        let tail: Vec<usize> = variable_lambdas
            .iter()
            .skip(1)
            .map(|(index, _)| *index)
            .collect();
        let tail_results: Vec<Type> = tail
            .iter()
            .filter_map(|index| match &checked[*index] {
                Some(Expr::Lambda(value)) => {
                    function_type_parts(&value.ty).map(|(_, _, result)| result)
                }
                _ => None,
            })
            .collect();
        let variable_result = variable_lambdas
            .first()
            .and_then(|(_, variable)| function_type_parts(&inference.apply(variable)))
            .map(|(_, _, result)| result);
        if let Some(result) = variable_result
            && tail_results.len() > 1
            && !tail_results.windows(2).all(|pair| pair[0] == pair[1])
        {
            let int = Type::simple(kotlin("Int"));
            let long = Type::simple(kotlin("Long"));
            let widened = tail_results.iter().all(|t| *t == int || *t == long)
                && tail_results.contains(&long);
            for index in &tail {
                let Some(Expr::Lambda(lambda)) = &checked[*index] else {
                    continue;
                };
                let mut value = (**lambda).clone();
                let Some((receiver, inputs, own)) = function_type_parts(&value.ty) else {
                    continue;
                };
                if widened {
                    if own != int {
                        continue;
                    }
                    let Some(last) = lambda_last_value(&mut value.body) else {
                        continue;
                    };
                    let literal = match last {
                        Expr::Const {
                            value: crate::fir::Constant::Int(v),
                            line,
                            ..
                        } => Some((i64::from(*v), *line)),
                        _ => None,
                    };
                    let Some((v, line)) = literal else {
                        continue;
                    };
                    *last = Expr::Const {
                        value: crate::fir::Constant::Long(v),
                        ty: long.clone(),
                        line,
                    };
                    if let Expr::Block { ty, .. } = value.body.as_mut() {
                        *ty = long.clone();
                    }
                    value.ty = Type::function(receiver, inputs, long.clone());
                    value.return_type = long.clone();
                } else {
                    if own == result {
                        continue;
                    }
                    value.ty = Type::function(receiver, inputs, result.clone());
                    value.return_type = result.clone();
                }
                checked[*index] = Some(Expr::Lambda(Rc::new(value)));
            }
        }
        for (index, result) in nullable_results {
            let Some(Expr::Lambda(lambda)) = &checked[index] else {
                continue;
            };
            let result = inference.apply(&result);
            if !nullable_type(&result) {
                continue;
            }
            let mut value = (**lambda).clone();
            if let Some((receiver, inputs, _)) = function_type_parts(&value.ty) {
                value.ty = Type::function(receiver, inputs, result.clone());
                value.return_type = result;
                checked[index] = Some(Expr::Lambda(Rc::new(value)));
            }
        }
        // A variable fixed without constraints, or to an approximated intersection, is checked again.
        let fell_back = inference.fell_back()
            || inference.approximated()
            || postponed_lambda
            || argument_fell_back;
        let return_type = self
            .session
            .mark_definitely_not_null(&return_type, &|id| inference.fixed_type(id));
        let return_type = crate::session::Session::flatten_flexible(inference.apply(&return_type));
        let type_args: Vec<Type> = type_args.iter().map(|t| inference.apply(t)).collect();
        let mut call_args = Vec::with_capacity(params.len());
        for (param_index, (param, mapped)) in params.iter().zip(&mapping).enumerate() {
            call_args.push(match mapped {
                Mapped::Single(index) => {
                    let mut value = checked[*index]
                        .take()
                        .unwrap_or_else(|| Checker::error_expr(line));
                    // A lambda given for a parameter of a SAM interface (Java's `Supplier`, a `fun
                    // interface`) is converted to it: the lambda is the interface's method.
                    if let Expr::Lambda(lambda) = &value
                        && lambda.sam.is_none()
                        && param.vararg_element.is_none()
                    {
                        // A JDK member of a mapped collection (`Map.compute`) has the table's
                        // nullability for its function type (`V?`), which a Java class's own
                        // override (`ConcurrentHashMap.compute`) inherits.
                        let mapped_interface =
                            self.mapped_functional_interface(&candidate.function)?;
                        let target = inference.apply(&param.ty);
                        // Which function-type inputs the table makes nullable (`V?` of `Map.compute`).
                        let table_nullable: Vec<bool> =
                            match (&mapped_interface, &candidate.function.jvm_descriptor) {
                                (Some(interface), Some(descriptor)) => {
                                    let quals = crate::predefined::lookup(
                                        interface,
                                        &candidate.function.name,
                                        descriptor,
                                    )
                                    .and_then(|entry| entry.parameters.get(param_index).copied());
                                    let enhanced =
                                        crate::predefined::enhance_param(target.clone(), quals);
                                    match self
                                        .sam_function_type(&enhanced)?
                                        .as_ref()
                                        .and_then(function_type_parts)
                                    {
                                        Some((_, inputs, _)) => inputs
                                            .iter()
                                            .map(|input| {
                                                matches!(input, Type::Class { nullable: true, .. })
                                            })
                                            .collect(),
                                        None => Vec::new(),
                                    }
                                }
                                _ => Vec::new(),
                            };
                        // A JDK member whose predefined entry declares its function type's input not null
                        // (`Optional.ifPresent`: `Consumer<? super T>` with `NN` on `T`) keeps the input as
                        // the substituted type: no platform flexibility, so the lambda checks it on entry.
                        // Derived from kotlinc output, `optifpresent15s4i6` (`main$lambda$0` checks `s`; the
                        // same call on `Stream.forEach`, which has no entry, checks nothing).
                        // Kotlin: compiler/frontend.java/src/org/jetbrains/kotlin/load/java/predefinedEnhancementInfo.kt
                        let declared_non_null = mapped_interface.is_none()
                            && candidate.function.origin == Origin::Java
                            && matches!(
                                (&candidate.function.owner, &candidate.function.jvm_descriptor),
                                (Owner::Class(owner), Some(descriptor))
                                    if crate::predefined::lookup(
                                        &owner.internal_name(),
                                        &candidate.function.name,
                                        descriptor,
                                    )
                                    .and_then(|entry| entry.parameters.get(param_index).copied())
                                    .is_some_and(|quals| quals.contains(&crate::predefined::Qualifier::NotNullable))
                            );
                        if let Some(method) = self.sam_method(&target)?
                            && let Some(id) = target.class_id().cloned()
                        {
                            let mut converted = (**lambda).clone();
                            converted.sam = Some((id, method));
                            // A JDK member of a Kotlin-mapped collection interface, or a Java class's
                            // override of one (`MutableSet.removeIf`, `ConcurrentHashMap.computeIfAbsent`),
                            // takes the lambda as a function value that is then converted (derived
                            // from kotlinc output, `samcheck15s4i`, `mapsam15s4i5`).
                            // A Java SAM whose type has an `in` projection (`Predicate<? super T>`, `Function<?
                            // super T, ..>`, `Consumer<? super T>`) is not an indy SAM conversion for kotlinc: a
                            // non-invariant projection is an ABI hazard, so the lambda is a function value that a
                            // wrapper adapts. A `? extends` and a `? super Any` are not projections there (derived
                            // from kotlinc output, `optsam15s4i6`, `gensam15s4i6`, `anysam15s4i6`).
                            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/indy/LambdaMetafactoryArguments.kt:getLambdaMetafactoryArguments
                            let java_sam = converted.sam.as_ref().is_some_and(|(_, sam)| sam.origin == Origin::Java);
                            let in_projection = matches!(
                                match &target {
                                    Type::Flexible(lower, _) => lower.as_ref(),
                                    other => other,
                                },
                                Type::Class { args, .. }
                                    if args.iter().any(|arg| matches!(
                                        arg,
                                        TypeArg::Type(Variance::In, bound)
                                            if !is_non_null_any(bound)
                                    ))
                            );
                            let java_in_projection =
                                candidate.function.origin == Origin::Java && java_sam && in_projection;
                            // A Kotlin function's `Comparator<in T>` (`sortedWith`) takes a lambda over a primitive value
                            // class as a wrapper too (`sam_in_projection`, read by the backend, `lambda.rs`).
                            converted.sam_in_projection = java_sam && in_projection;
                            converted.sam_via_function = mapped_interface.is_some() || java_in_projection;
                            if let Some(function) = self.sam_function_type(&target)? {
                                converted.ty = function;
                            }
                            // On a Java class (`HashSet`, `ConcurrentHashMap.KeySetView`), the JDK
                            // member is the Java class's own, whose parameter types are platform
                            // types: the lambda's parameters are not checked (on `MutableSet` they
                            // are). Derived from kotlinc output (`keysetview15s4f`).
                            // The function value's parameters take the collection's element
                            // type, which is not nullable: the lambda checks them as a Kotlin
                            // lambda does (derived from kotlinc output: `MutableSet.removeIf { }`
                            // checks `it`). On a Java class (`HashSet`, `ConcurrentHashMap`'s
                            // `KeySetView`) the member is the Java class's own, whose parameters
                            // are platform types, not checked (derived from kotlinc output,
                            // `keysetview15s4f`).
                            if converted.sam_via_function
                                && let Some((fn_receiver, inputs, result)) =
                                    function_type_parts(&converted.ty)
                            {
                                let checked_receiver = mapped_interface.is_some()
                                    && candidate.dispatch.as_ref().is_some_and(|receiver| {
                                        let ty = match receiver.ty() {
                                            Type::Flexible(lower, _) => *lower,
                                            other => other,
                                        };
                                        ty.class_id().is_some_and(|id| {
                                            CHECKED_MAPPED_RECEIVERS
                                                .contains(&id.internal_name().as_str())
                                        })
                                    });
                                let java_receiver = match &candidate.dispatch {
                                    _ if checked_receiver => false,
                                    Some(receiver) => {
                                        let ty = match receiver.ty() {
                                            Type::Flexible(lower, _) => *lower,
                                            other => other,
                                        };
                                        match ty.class_id() {
                                            Some(id) => {
                                                self.session.class(id)?.is_some_and(|class| {
                                                    class.origin == crate::symbols::Origin::Java
                                                        && crate::types::java_to_kotlin(
                                                            &class.jvm_name,
                                                        )
                                                        .is_none()
                                                })
                                            }
                                            None => false,
                                        }
                                    }
                                    // A JDK member that is not a mapped one has platform parameters on any
                                    // receiver (a static Java method has none to check, `Wild.r1`).
                                    None => mapped_interface.is_none(),
                                };
                                // `Optional.ifPresent`: a Unit-valued function on an instance of a Java class
                                // checks its non-null inputs in kotlinc, while `Optional.map`, `filter` and
                                // `Stream.map` do not (derived from kotlinc output, `optifpresent15s4i6`). The rule
                                // for the Unit case is not found: refused (row 15s4i11).
                                if mapped_interface.is_none()
                                    && !declared_non_null
                                    && candidate.dispatch.is_some()
                                    && result.is_class(&kotlin("Unit"))
                                    && inputs.iter().any(|input| matches!(input, Type::Class { nullable: false, .. }))
                                {
                                    return Err(format!(
                                        "a lambda given to `{}` (a Unit-valued Java SAM on an instance) is not supported yet: its input checks are not known (row 15s4i11)",
                                        candidate.function.name
                                    ));
                                }
                                let inputs = inputs
                                    .into_iter()
                                    .enumerate()
                                    .map(|(index, input)| match input {
                                        _ if declared_non_null => input,
                                        _ if table_nullable.get(index) == Some(&true) => {
                                            input.with_nullable(true)
                                        }
                                        Type::Class { .. } | Type::Flexible(..)
                                            if !java_receiver =>
                                        {
                                            input.with_nullable(false)
                                        }
                                        Type::Class {
                                            nullable: false, ..
                                        } => Type::Flexible(
                                            Box::new(input.clone()),
                                            Box::new(input.with_nullable(true)),
                                        ),
                                        other => other,
                                    })
                                    .collect();
                                converted.ty = Type::function(fn_receiver, inputs, result);
                            }
                            value = Expr::TypeOp {
                                operator: crate::fir::TypeOperator::SmartCast,
                                operand: Box::new(Expr::Lambda(Rc::new(converted))),
                                target: target.clone(),
                                ty: target,
                                line,
                            };
                        }
                    }
                    // A callable reference given to a Java functional interface (`Thread(::run2)`,
                    // `Optional.filter("abc"::equals)`) is an indy of the interface's method. A
                    // mapped JDK member's table (`Map.merge`) takes it as a function value that a
                    // wrapper adapts, as it takes a lambda (`via_function`).
                    if is_unset_reference(&value) && param.vararg_element.is_none() {
                        let mapped = self.mapped_functional_interface(&candidate.function)?.is_some();
                        let target = inference.apply(&param.ty);
                        if let Some(id) = target.class_id().cloned()
                            && self
                                .session
                                .class(&id)?
                                .is_some_and(|class| class.origin == Origin::Java)
                            && let Some(method) = self.sam_method(&target)?
                        {
                            set_reference_sam(
                                &mut value,
                                (id, method, has_in_projection(&target)),
                                mapped,
                            );
                        }
                    }
                    if param.vararg_element.is_some() {
                        Argument::Vararg(
                            vec![(args[*index].spread || named_array_argument(&args[*index]), value)],
                            param.vararg_element.as_ref().map(|t| inference.vararg_element(t)),
                        )
                    } else {
                        Argument::Value(value)
                    }
                }
                Mapped::Vararg(indices) => Argument::Vararg(
                    indices
                        .iter()
                        .map(|index| {
                            (
                                args[*index].spread || named_array_argument(&args[*index]),
                                checked[*index]
                                    .take()
                                    .unwrap_or_else(|| Checker::error_expr(line)),
                            )
                        })
                        .collect(),
                    param.vararg_element.as_ref().map(|t| inference.vararg_element(t)),
                ),
                Mapped::Default => Argument::Default,
            });
        }
        // Named arguments out of the parameters' order are evaluated in source order, into
        // temporaries, before the call.
        // Kotlin: compiler/fir/fir2ir/src/org/jetbrains/kotlin/fir/backend/generators/CallAndReferenceGenerator.kt:applyArgumentsWithReorderingIfNeeded
        let outer = if candidate.constructor_class.is_some() {
            self.outer_instance(&candidate, line)?
        } else {
            None
        };
        // An inner class built through its outer instance takes the outer instance's type arguments (`In` built
        // in `Outer<U>` is `Outer<U>.In`), which its `Signature` and metadata write (row 15u20c1).
        // Through the outer's supertype when the outer is a subclass of the outer class (`Base` of
        // `Outer<String>` gives `Outer<String>.In`, probe `newsub`).
        let return_type = match outer.as_ref().map(|outer| outer.ty()) {
            Some(outer_ty) if return_type.outer_args().is_empty() => {
                match return_type.class_id().and_then(outer_class_of) {
                    Some(outer_id) => {
                        match self.session.supertype_of_class(&outer_ty, &outer_id)? {
                            Some(Type::Class { args, .. }) if !args.is_empty() => {
                                return_type.with_outer_args(args)
                            }
                            _ => return_type,
                        }
                    }
                    None => return_type,
                }
            }
            _ => return_type,
        };
        let mut dispatch_receiver = candidate.dispatch;
        let mut extension_receiver = candidate.extension;
        let mut frozen: Vec<Statement<'a>> = Vec::new();
        let source_params: Vec<usize> = (0..args.len())
            .filter_map(|source| {
                mapping.iter().position(|mapped| match mapped {
                    Mapped::Single(index) => *index == source,
                    Mapped::Vararg(indices) => indices.contains(&source),
                    Mapped::Default => false,
                })
            })
            .collect();
        let reordered = source_params.windows(2).any(|pair| pair[1] < pair[0]);
        let side_effects = call_args.iter().any(|arg| match arg {
            Argument::Value(value) => !no_side_effects(value),
            Argument::Vararg(..) => true,
            Argument::Default => false,
        });
        if reordered
            && side_effects
            && mapping
                .iter()
                .all(|mapped| matches!(mapped, Mapped::Single(_) | Mapped::Default))
        {
            // A platform value given for a non-null parameter is frozen as its non-null type, which
            // the store checks (fir2ir's temporary takes the argument with its implicit not-null cast).
            let mut freeze = |checker: &mut Self, value: Expr<'a>, non_null: bool| -> Expr<'a> {
                if checker.unchanging(&value) {
                    return value;
                }
                let ty = match value.ty() {
                    flexible @ Type::Flexible(..) if non_null => flexible.with_nullable(false),
                    other => other,
                };
                let id = checker.declare_local("<tmp>", ty.clone(), LocalKind::Temporary, line);
                // The temporary's load is on the argument's line (fir2ir gives it the argument's offsets).
                let value_line = match value.line() {
                    0 => line,
                    found => found,
                };
                frozen.push(Statement::Local {
                    id,
                    value: Some(value),
                    line: 0,
                });
                Expr::GetLocal {
                    id,
                    ty,
                    line: value_line,
                }
            };
            if let Some(receiver) = dispatch_receiver.take() {
                dispatch_receiver = Some(freeze(self, receiver, false));
            }
            if let Some(receiver) = extension_receiver.take() {
                extension_receiver = Some(freeze(self, receiver, false));
            }
            for &param in &source_params {
                let non_null = params.get(param).is_some_and(|declared| {
                    matches!(
                        declared.ty,
                        Type::Class {
                            nullable: false,
                            ..
                        }
                    )
                });
                if let Argument::Value(value) = &mut call_args[param] {
                    let taken = std::mem::replace(value, Checker::error_expr(line));
                    *value = freeze(self, taken, non_null);
                }
            }
        }
        let wrap = |call: Expr<'a>, frozen: Vec<Statement<'a>>| -> Expr<'a> {
            if frozen.is_empty() {
                return call;
            }
            let ty = call.ty();
            let mut statements = frozen;
            statements.push(Statement::Expr(call));
            Expr::Block {
                statements,
                ty,
                line,
                end_line: line,
            }
        };
        if candidate.constructor_class.is_some() {
            let captured = self.local_class_captured(&candidate.function.owner, line)?;
            let site = self.next_call_site();
            let call = Expr::New {
                constructor: candidate.function,
                type_args,
                args: call_args,
                ty: return_type,
                line,
                end_line: line,
                outer,
                captured,
                site,
            };
            if fell_back {
                self.mark_unconstrained(&call);
            }
            if integer_call && let Some(key) = call_key(&call) {
                self.integer_calls.insert(key);
            }
            // Only a constructor whose variables the arguments bound: an unconstrained one (`HashMap()`) keeps
            // the class check, whose type arguments are not known.
            if bound_constructor
                && !fell_back
                && let Some(key) = call_key(&call)
            {
                self.generic_constructor_calls.insert(key);
            }
            return Ok(wrap(call, frozen));
        }
        if candidate.sam.is_some() {
            // `Filter { ... }`: the lambda converted to the interface, which is its abstract method.
            let mut value = match call_args.pop() {
                Some(Argument::Value(value)) => value,
                _ => Checker::error_expr(line),
            };
            if let Expr::Lambda(lambda) = &value {
                let mut converted = (**lambda).clone();
                converted.site = self.next_call_site();
                converted.sam = self
                    .sam_method(&return_type)?
                    .and_then(|method| return_type.class_id().cloned().map(|id| (id, method)));
                // The lambda is the interface's method, so its function type is the method's.
                if let Some(function) = self.sam_function_type(&return_type)? {
                    converted.ty = function;
                }
                value = Expr::Lambda(Rc::new(converted));
            }
            let converted = Expr::TypeOp {
                operator: crate::fir::TypeOperator::SmartCast,
                operand: Box::new(value),
                target: return_type.clone(),
                ty: return_type,
                line,
            };
            // A SAM constructor whose type argument was fixed without constraints (`Listener { .. }` with no
            // expected type) is checked again with the parameter's type, as a generic call is.
            if fell_back {
                self.mark_unconstrained(&converted);
            }
            return Ok(converted);
        }
        let site = self.next_call_site();
        let call = Expr::Call {
            function: candidate.function,
            dispatch: dispatch_receiver.map(Box::new),
            extension: extension_receiver.map(Box::new),
            type_args,
            args: call_args,
            safe: false,
            in_operator: false,
            ty: return_type,
            line,
            end_line: line,
            site,
        };
        if fell_back {
            self.mark_unconstrained(&call);
        }
        if integer_call && let Some(key) = call_key(&call) {
            self.integer_calls.insert(key);
        }
        Ok(wrap(call, frozen))
    }

    /// Whether a value is the same wherever it is read (a constant, `this`, an object, a `val`).
    // Kotlin: compiler/ir/ir.tree/src/org/jetbrains/kotlin/ir/util/IrUtils.kt:isUnchanging
    fn unchanging(&self, value: &Expr<'a>) -> bool {
        match value {
            // Kotlin: compiler/ir/ir.tree/src/org/jetbrains/kotlin/ir/expressions/IrExpressions.kt:isUnchanging
            // (`IrFunctionExpression`: a lambda is never frozen into a temporary).
            Expr::Const { .. } | Expr::This { .. } | Expr::Object { .. } | Expr::Lambda(_) => true,
            Expr::GetLocal { id, .. } => !matches!(self.locals[*id as usize].kind, LocalKind::Var),
            _ => false,
        }
    }

    /// Whether the input types of a lambda for this parameter type are known: each of their type
    /// variables is fixed or has a bound.
    fn lambda_inputs_ready(&self, inference: &Inference<'s, 'a>, target: &Type) -> bool {
        let target = inference.apply(target);
        let function_type = match function_type_parts(&target) {
            Some(parts) => Some(parts),
            None => self
                .sam_function_type(&target)
                .ok()
                .flatten()
                .and_then(|ty| function_type_parts(&ty)),
        };
        let Some((receiver, inputs, _)) = function_type else {
            return true;
        };
        let mut variables = Vec::new();
        for input in receiver.iter().chain(inputs.iter()) {
            inference.variables_in(input, &mut variables);
        }
        variables
            .into_iter()
            .all(|variable| inference.has_bounds(variable))
    }

    /// Whether a value of type `have` can be passed for `want` when only the classes count (the
    /// value's own type arguments are not settled yet).
    /// Whether a call of integer literals (`listOf(1, 2)`, of `List<Int>` before its check) fits a parameter of the same
    /// class whose arguments are integer types: an `Int` argument of the literal is any integer type there. The call is
    /// then checked against the parameter, which takes that type (derived from kotlinc output and
    /// `ResultTypeResolver.kt:approximateToSuperTypeOrSelf`).
    fn integer_class_fits(&self, have: &Type, want: &Type) -> Result<bool, String> {
        if let (
            Type::Class {
                id: have_id,
                args: have_args,
                ..
            },
            Type::Class {
                id: want_id,
                args: want_args,
                ..
            },
        ) = (have, want)
            && have_id == want_id
            && have_args.len() == want_args.len()
        {
            let fits = have_args.iter().zip(want_args).all(|(h, w)| match (h, w) {
                (TypeArg::Type(_, h), TypeArg::Type(_, w)) => {
                    (h.is_class(&kotlin("Int"))
                        && ["Int", "Long", "Short", "Byte"]
                            .iter()
                            .any(|n| w.is_class(&kotlin(n))))
                        || h == w
                }
                _ => false,
            });
            if fits {
                return Ok(true);
            }
        }
        self.class_fits(have, want)
    }

    /// Whether a call of a generic class constructor or generic function, whose type arguments its arguments bound
    /// (`W("a")` of `W<String>`, `mutableMapOf("k" to "v")` of `MutableMap<String, String>`), fits a parameter
    /// (`W<String?>`, `MutableMap<String, Any?>`): its type arguments are lower bounds of the call's variables, so
    /// each one, seen in the parameter's class (`ArrayList<String>` is a `MutableList<String>`), must be a subtype
    /// of the parameter's argument (`W<String>` fits `W<CharSequence>` and `W<Any?>`, not `W<Int?>`). The call is
    /// then checked against the parameter, which takes that type. Derived from kotlinc output (fixtures
    /// `infer15u37l2ma1b`, `infer15u37l2ma1c`); upstream path not fetched.
    fn constructor_fits(&self, have: &Type, want: &Type) -> Result<bool, String> {
        if let Type::Class {
            id: want_id,
            args: want_args,
            nullable: want_nullable,
            ..
        } = want
            && !want_args.is_empty()
            && (*want_nullable || !have.is_marked_nullable())
            && let Some(Type::Class {
                args: have_args, ..
            }) = self
                .session
                .supertype_of_class(&have.clone().with_nullable(false), want_id)?
            && have_args.len() == want_args.len()
        {
            for (have_arg, want_arg) in have_args.iter().zip(want_args) {
                let fits = match (have_arg, want_arg) {
                    (TypeArg::Type(_, h), TypeArg::Type(Variance::In, w)) => {
                        self.session.is_subtype(w, h)?
                    }
                    (TypeArg::Type(_, h), TypeArg::Type(_, w)) => self.session.is_subtype(h, w)?,
                    (_, TypeArg::Star) => true,
                    _ => false,
                };
                if !fits {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        self.class_fits(have, want)
    }

    fn class_fits(&self, have: &Type, want: &Type) -> Result<bool, String> {
        // A platform type `(Mutable)Collection<*>..` takes any subtype of its upper bound, so a
        // read-only `List<Int>` fits a Java `Collection<?>` parameter. Derived from kotlinc output:
        // `Collections.frequency(listOf(1, 2), 1)` compiles.
        if let Type::Flexible(lower, upper) = want {
            return Ok(self.class_fits(have, lower)? || self.class_fits(have, upper)?);
        }
        let want = want.clone();
        let Some(id) = want.class_id() else {
            return Ok(true);
        };
        if have.is_marked_nullable() && !want.is_marked_nullable() {
            return Ok(false);
        }
        Ok(self
            .session
            .supertype_of_class(&have.clone().with_nullable(false), id)?
            .is_some())
    }

    pub fn describe(&self, ty: &Type) -> String {
        match ty {
            Type::Class {
                id, args, nullable, ..
            } => {
                let mut text = id.fq_name();
                if !args.is_empty() {
                    let parts: Vec<String> = args
                        .iter()
                        .map(|arg| match arg {
                            TypeArg::Star => "*".to_owned(),
                            TypeArg::Type(Variance::Out, ty) => {
                                format!("out {}", self.describe(ty))
                            }
                            TypeArg::Type(Variance::In, ty) => format!("in {}", self.describe(ty)),
                            TypeArg::Type(_, ty) => self.describe(ty),
                        })
                        .collect();
                    text.push_str(&format!("<{}>", parts.join(", ")));
                }
                if *nullable {
                    text.push('?');
                }
                text
            }
            Type::Param { id, nullable, .. } => {
                format!(
                    "{}{}",
                    self.session.type_param(*id).name,
                    if *nullable { "?" } else { "" }
                )
            }
            Type::Flexible(lower, _) => format!("{}!", self.describe(lower)),
            Type::Error => "<error>".to_owned(),
        }
    }
}

type ResolvedClassifier = (ClassId, Option<(Vec<TypeParamId>, Type)>);

/// The JDK classes whose lambda for a mapped member has checked parameters (`removeIf { it }` on
/// `ArrayList` checks `it`); on the other JDK classes (`Vector`, `Hashtable`, `HashSet`, `LinkedList`,
/// `ConcurrentHashMap.KeySetView`) the parameters are platform types. Derived from kotlinc output
/// (`mapsam15s4i5`); the upstream rule for this split is not located, so it is a list (see the row).
const CHECKED_MAPPED_RECEIVERS: &[&str] = &[
    "java/util/ArrayList",
    "java/util/HashMap",
    "java/util/LinkedHashMap",
    "java/util/TreeMap",
    "java/util/concurrent/ConcurrentHashMap",
];

/// Whether a type is nullable: a class or a type variable marked `?`.
fn nullable_type(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Class { nullable: true, .. } | Type::Param { nullable: true, .. }
    )
}

/// The key under which a call's marks are kept: the callee's address and the call's number (`Call::site`).
/// The number is unique to the call, so two calls of one function on one line have different keys.
fn call_key(expr: &Expr<'_>) -> Option<(usize, u32)> {
    match expr {
        Expr::Call { function, site, .. } => Some((Rc::as_ptr(function) as usize, *site)),
        Expr::New {
            constructor, site, ..
        } => Some((Rc::as_ptr(constructor) as usize, *site)),
        // A SAM constructor (`Listener { .. }`) is its lambda, converted to the interface's method, keyed by the
        // lambda's number for the conversion (`Lambda::site`).
        Expr::TypeOp {
            operator: crate::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => match operand.as_ref() {
            Expr::Lambda(lambda) => lambda
                .sam
                .as_ref()
                .map(|(_, method)| (Rc::as_ptr(method) as usize, lambda.site)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a type is a function type with a receiver (`A.(B) -> C`).
fn is_extension_function_type(ty: &Type) -> bool {
    match ty {
        Type::Flexible(lower, _) => is_extension_function_type(lower),
        Type::Class { extension, .. } => *extension,
        _ => false,
    }
}

/// The receiver, parameters and result of a function type, if the type is one.
/// The expression that gives a lambda's result: the last statement of its block body, or the body itself.
fn lambda_last_value<'a, 'b>(body: &'b mut Expr<'a>) -> Option<&'b mut Expr<'a>> {
    match body {
        Expr::Block { statements, .. } => match statements.last_mut() {
            Some(Statement::Expr(last)) => Some(last),
            _ => None,
        },
        other => Some(other),
    }
}

pub fn function_type_parts(ty: &Type) -> Option<(Option<Type>, Vec<Type>, Type)> {
    let ty = match ty {
        Type::Flexible(lower, _) => lower.as_ref(),
        other => other,
    };
    let Type::Class {
        id,
        args,
        extension,
        ..
    } = ty
    else {
        return None;
    };
    if id.package != "kotlin" || !id.relative.starts_with("Function") || id.relative == "Function" {
        return None;
    }
    let mut types: Vec<Type> = args
        .iter()
        .map(|arg| match arg {
            TypeArg::Type(_, ty) => ty.clone(),
            TypeArg::Star => Type::nullable_any(),
        })
        .collect();
    let result = types.pop()?;
    let receiver = if *extension && !types.is_empty() {
        Some(types.remove(0))
    } else {
        None
    };
    Some((receiver, types, result))
}

/// The parameter type of a candidate before its type parameters became variables.
fn original_param_type(applicable: &Applicable<'_, '_>, index: usize) -> Type {
    applicable
        .candidate
        .function
        .params
        .get(index)
        .map(|p| substitute(&p.ty, &applicable.candidate.substitution))
        .unwrap_or(Type::Error)
}

/// The type parameters of the class a constructor candidate builds (`T` of `G<T>` for `constructor(t: T)`). In the
/// specificity check they are free, as the constructor's own type parameters are for kotlinc: `constructor(i: Int)`
/// is more specific than `G(t: T)` of `G<T>` for `G<Int>(3)` (derived from kotlinc output, probe `o1`, row 15u40j4a2).
fn constructor_class_params(candidate: &Candidate<'_>) -> Vec<TypeParamId> {
    match &candidate.constructor_class {
        Some(Type::Class { args, .. }) => args
            .iter()
            .filter_map(|arg| match arg {
                TypeArg::Type(_, Type::Param { id, .. }) => Some(*id),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether two candidates are members of one class (not constructors, not extensions, not generic) with the same
/// parameter types once the class's type arguments are substituted, and at least one of them declares a parameter
/// with a class type parameter (`f(x: T)` and `f(x: Int)` of `G<T>` for `G<Int>`).
fn same_class_member_signature(a: &Applicable<'_, '_>, b: &Applicable<'_, '_>) -> bool {
    let (fa, fb) = (&a.candidate.function, &b.candidate.function);
    matches!(fa.owner, Owner::Class(_))
        && !Rc::ptr_eq(&a.candidate.function, &b.candidate.function)
        && fa.owner == fb.owner
        && fa.name == fb.name
        && a.candidate.constructor_class.is_none()
        && b.candidate.constructor_class.is_none()
        && fa.type_params.is_empty()
        && fb.type_params.is_empty()
        && fa.receiver.is_none()
        && fb.receiver.is_none()
        && fa.params.len() == fb.params.len()
        && fa
            .params
            .iter()
            .chain(&fb.params)
            .any(|p| mentions_type_param(&p.ty))
        && (0..fa.params.len())
            .all(|index| original_param_type(a, index) == original_param_type(b, index))
}

/// The arguments a mapped parameter takes.
fn mapped_args(mapped: &Mapped) -> Vec<usize> {
    match mapped {
        Mapped::Single(arg) => vec![*arg],
        Mapped::Vararg(args) => args.clone(),
        Mapped::Default => Vec::new(),
    }
}

/// Whether a type mentions a type parameter.
fn mentions_type_param(ty: &Type) -> bool {
    match ty {
        Type::Param { .. } => true,
        Type::Class { args, .. } => args.iter().any(|arg| match arg {
            TypeArg::Type(_, inner) => mentions_type_param(inner),
            TypeArg::Star => false,
        }),
        Type::Flexible(lower, upper) => mentions_type_param(lower) || mentions_type_param(upper),
        Type::Error => false,
    }
}

/// The type an argument is compared at for candidate `applicable`: the element type of a `vararg`
/// parameter for an argument that is one of its elements, else the parameter type.
fn argument_param_type(applicable: &Applicable<'_, '_>, index: usize, arg: usize) -> Type {
    match applicable.candidate.function.params.get(index) {
        Some(p) if applicable.element_args.contains(&arg) && p.vararg_element.is_some() => p
            .vararg_element
            .as_ref()
            .map(|e| substitute(e, &applicable.candidate.substitution))
            .unwrap_or(Type::Error),
        _ => original_param_type(applicable, index),
    }
}

/// The preference between integer types for an integer literal: `Int` first, then `Long`, then
/// `Short` and `Byte`. The unsigned literal (`2u`) is ordered the same way: `UInt` first (its default
/// type, so `times(UInt)` wins over `times(UByte)` for `u * 2u`), then `ULong`, then `UShort` and `UByte`.
/// Overloads that differ only in these are ordered by it.
// Derived from kotlinc output, probe `uns` (`u * 2u` with `u: UInt` calls `UInt.times(UInt)`).
fn integer_rank(ty: &Type) -> Option<u8> {
    match ty {
        Type::Class { id, .. } if id.package == "kotlin" => match id.relative.as_str() {
            "Int" | "UInt" => Some(0),
            "Long" | "ULong" => Some(1),
            "Short" | "Byte" | "UShort" | "UByte" => Some(2),
            _ => None,
        },
        _ => None,
    }
}

/// Whether an integer literal can be passed for this type.
/// Whether an unsigned literal (`5u`, given as `value`) fits the parameter type `target`: its unsigned type is
/// `ULong`, `UByte` or `UShort` (`UInt` is its type as a value, which `fits` checks by class).
fn unsigned_literal_fits(value: &ast::Expr, target: &Type) -> bool {
    matches!(value, ast::Expr::Integer { text, .. } if text.ends_with(['u', 'U']))
        && matches!(target, Type::Class { id, .. }
            if id.package == "kotlin" && matches!(id.relative.as_str(), "ULong" | "UByte" | "UShort"))
}

fn integer_fits(target: &Type) -> bool {
    let target = match target {
        Type::Flexible(lower, _) => lower.as_ref().clone(),
        other => other.clone(),
    };
    match &target {
        Type::Class { id, .. } => {
            id.package == "kotlin"
                && matches!(
                    id.relative.as_str(),
                    "Int" | "Long" | "Short" | "Byte" | "Any" | "Number" | "Comparable"
                )
                || (id.package == "java.io" && id.relative == "Serializable")
        }
        Type::Param { .. } | Type::Error => true,
        Type::Flexible(..) => true,
    }
}

/// Whether evaluating a value has no effect (a constant or a read of a local).
// Kotlin: compiler/ir/ir.tree/src/org/jetbrains/kotlin/ir/expressions/IrExpressions.kt:hasNoSideEffects
// (`isUnchanging`: a lambda, a constant, a `val` or `this`; a `var` read is `IrGetValue` too).
fn no_side_effects(value: &Expr<'_>) -> bool {
    matches!(
        value,
        Expr::Const { .. } | Expr::GetLocal { .. } | Expr::This { .. } | Expr::Lambda(_)
    )
}

/// A named argument of a `vararg` parameter that is an array (`extra = arrayOf("p", "q")`) is the array itself, not one
/// element: its type is the parameter's array type, and it is passed as a spread (derived from kotlinc output, fixture
/// vararg15u35i: `describe$default(.., arrayOf(..), ..)`, the array is not copied).
fn named_array_argument(arg: &PreArg<'_>) -> bool {
    arg.name.is_some()
        && !arg.spread
        && match &arg.value {
            PreValue::Checked(value) | PreValue::Generic(_, value) => {
                // A primitive array (`IntArray` for `vararg xs: Int`) is the parameter itself too (row 15u35i1,
                // kotlinc: `newarray int` passed as the `int[]` of `clampAll$default`).
                matches!(value.ty(), Type::Class { id, .. } if matches!(
                    id.internal_name().as_str(),
                    "kotlin/Array" | "kotlin/IntArray" | "kotlin/LongArray" | "kotlin/ShortArray"
                        | "kotlin/ByteArray" | "kotlin/CharArray" | "kotlin/BooleanArray"
                        | "kotlin/FloatArray" | "kotlin/DoubleArray"
                ))
            }
            _ => false,
        }
}

/// Maps arguments to parameters: positional ones in order (a `vararg` takes all that follow),
/// named ones by name (a named argument in its own position lets positional ones follow), the
/// trailing lambda to the last parameter, and the rest to their defaults.
fn map_arguments(params: &[ValueParam], args: &[PreArg<'_>], java: bool) -> Option<Vec<Mapped>> {
    let mut mapping: Vec<Option<Mapped>> = vec![None; params.len()];
    let mut position = 0;
    let mut out_of_place = false;
    for (index, arg) in args.iter().enumerate() {
        if arg.trailing {
            let last = params.len().checked_sub(1)?;
            if mapping[last].is_some() {
                return None;
            }
            mapping[last] = Some(Mapped::Single(index));
            continue;
        }
        if let Some(name) = &arg.name {
            if java {
                return None;
            }
            let param = params.iter().position(|p| &p.name == name)?;
            if mapping[param].is_some() {
                return None;
            }
            // A spread argument only matches a `vararg` parameter (row 15u48cabbaa).
            if arg.spread && params[param].vararg_element.is_none() {
                return None;
            }
            mapping[param] = Some(if params[param].vararg_element.is_some() {
                Mapped::Vararg(vec![index])
            } else {
                Mapped::Single(index)
            });
            if param == position && !out_of_place {
                position += 1;
            } else {
                out_of_place = true;
            }
            continue;
        }
        if out_of_place {
            return None;
        }
        while position < params.len()
            && mapping[position].is_some()
            && !matches!(mapping[position], Some(Mapped::Vararg(_)))
        {
            position += 1;
        }
        if position >= params.len() {
            return None;
        }
        if params[position].vararg_element.is_some() {
            match &mut mapping[position] {
                Some(Mapped::Vararg(indices)) => indices.push(index),
                slot => *slot = Some(Mapped::Vararg(vec![index])),
            }
            continue;
        }
        // Kotlin: spread operator; a spread argument only matches a `vararg` parameter (row 15u48cabbaa).
        if arg.spread {
            return None;
        }
        mapping[position] = Some(Mapped::Single(index));
        position += 1;
    }
    let mut out = Vec::with_capacity(params.len());
    for (param, mapped) in params.iter().zip(mapping) {
        match mapped {
            Some(mapped) => out.push(mapped),
            None if param.vararg_element.is_some() => out.push(Mapped::Vararg(Vec::new())),
            None if param.has_default => out.push(Mapped::Default),
            None => return None,
        }
    }
    Some(out)
}

/// The expression with another type (a non-null view of a safe call's receiver).
pub fn retype<'a>(expr: Expr<'a>, ty: Type) -> Expr<'a> {
    if expr.ty() == ty {
        return expr;
    }
    match expr {
        Expr::GetLocal { id, line, .. } => Expr::GetLocal { id, ty, line },
        Expr::This { target, line, .. } => Expr::This { target, ty, line },
        other => {
            let line = 0;
            Expr::TypeOp {
                operator: crate::fir::TypeOperator::SmartCast,
                target: ty.clone(),
                ty,
                operand: Box::new(other),
                line,
            }
        }
    }
}

/// Marks a call as a safe call (`?.`): its type becomes nullable.
pub fn make_safe(call: Expr<'_>) -> Expr<'_> {
    match call {
        Expr::Call {
            function,
            dispatch,
            extension,
            type_args,
            args,
            ty,
            line,
            end_line,
            site,
            ..
        } => Expr::Call {
            function,
            dispatch,
            extension,
            type_args,
            args,
            safe: true,
            in_operator: false,
            ty: if is_nothing(&ty) {
                ty
            } else {
                ty.with_nullable(true)
            },
            line,
            end_line,
            site,
        },
        other => other,
    }
}

/// Whether a written nested call reads the variables of the outer call before it is checked: a call with no
/// argument (`emptyList()`) is typed by them alone, and a call with a lambda (`LensSet { .. }`, `f(g { })`) has
/// lambda parameters that read them. The outer call fixes those variables first, as before.
/// Derived from kotlinc output (`listOf(listOf(1), emptyList())` is `List<List<Int>>`, sweep `c40`).
fn needs_outer_variables(value: &ast::Expr) -> bool {
    match value {
        ast::Expr::Call {
            arguments,
            trailing_lambda,
            ..
        } => {
            (arguments.is_empty() && trailing_lambda.is_none())
                || trailing_lambda.is_some()
                || arguments.iter().any(|argument| {
                    matches!(argument.value, ast::Expr::Lambda(_))
                        || needs_outer_variables(&argument.value)
                })
        }
        ast::Expr::Parenthesized(inner) => needs_outer_variables(inner),
        _ => false,
    }
}

/// The expression of an argument that is checked against its parameter's type.
fn value_ast<'a>(value: &PreValue<'a>) -> &'a ast::Expr {
    match value {
        PreValue::Integer(value) | PreValue::Generic(value, _) | PreValue::Deferred(value) => value,
        // Not reached from user input: only a generic argument (`PreValue::Generic`) is re-checked, and the caller (`open` above) passes only those.
        PreValue::Lambda(..) | PreValue::Checked(_) => unreachable!("not a re-checked argument"),
    }
}

/// Whether an argument is a call of a generic function that its own arguments bind: `mutableMapOf("k" to "v")`,
/// `box("z")`, `arrayListOf("s")`. Its type arguments are lower bounds of the function's variables, so it is checked
/// again against the parameter's type, as kotlinc does; `val m: MutableMap<String, Any?> = mutableMapOf("a" to "b")`
/// takes `Any?` the same way. Derived from kotlinc output (probes and fixture `infer15u37l2ma1c`); upstream path not
/// fetched. Left to the other rules: a lambda or callable reference argument (`getOrElse(1, { "" })`), an integer
/// literal argument, which joins its siblings (`mapOf("a" to 1, "b" to 2L)` is a `Map<String, Long>`), and an
/// all-`null` argument list (`listOf(null, null)` stays a `List<Nothing?>`, fixture `voidvararg15u40a`).
fn bound_generic_call(written: &ast::Expr, checked: &Expr<'_>) -> bool {
    let Expr::Call { function, .. } = checked else {
        return false;
    };
    if function.type_params.is_empty() {
        return false;
    }
    let arguments: Vec<&ast::Expr> = match written {
        ast::Expr::Call {
            arguments,
            trailing_lambda: None,
            ..
        } => arguments.iter().map(|argument| &argument.value).collect(),
        ast::Expr::Binary {
            operator,
            left,
            right,
            ..
        } if operator.chars().all(char::is_alphabetic) && operator != "in" => {
            vec![left.as_ref(), right.as_ref()]
        }
        _ => return false,
    };
    !arguments.is_empty()
        && arguments.iter().all(|argument| {
            !matches!(
                argument,
                ast::Expr::Lambda(_)
                    | ast::Expr::CallableReference { .. }
                    | ast::Expr::AnonymousFunction(_)
            ) && !has_integer_literal(argument)
        })
        && arguments
            .iter()
            .any(|argument| !matches!(argument, ast::Expr::Null { .. }))
}

/// Whether an argument's own call or infix arguments, at any depth, include an integer literal (`arrayOf(3, 11)` in
/// `largest(arrayOf(3, 11))`, `2L` in `"b" to 2L`): such an argument is typed with its siblings, not re-checked.
fn has_integer_literal(value: &ast::Expr) -> bool {
    match value {
        ast::Expr::Integer { .. } => true,
        ast::Expr::Call { arguments, .. } => arguments
            .iter()
            .any(|argument| has_integer_literal(&argument.value)),
        ast::Expr::Binary { left, right, .. } => {
            has_integer_literal(left) || has_integer_literal(right)
        }
        _ => false,
    }
}

/// Whether a call or an infix call (`"a" to 1`) has an unsuffixed integer literal as a direct argument. Such a
/// literal is an integer literal type in kotlinc, which takes the `Long` a sibling argument gives its variable
/// (`mapOf("a" to 1, "b" to 2L)`). Derived from kotlinc output, probe `pr`.
fn integer_literal_operand_call(value: &ast::Expr) -> bool {
    let literal = |expr: &ast::Expr| matches!(expr, ast::Expr::Integer { text, .. } if !text.ends_with(['L', 'u', 'U']));
    match value {
        ast::Expr::Binary {
            operator,
            left,
            right,
            ..
        } => {
            operator.chars().all(char::is_alphabetic)
                && operator != "in"
                && (literal(left) || literal(right))
        }
        ast::Expr::Call { arguments, .. } => arguments.iter().any(|arg| literal(&arg.value)),
        _ => false,
    }
}

/// Whether a parameter type and an argument's type are the same generic class (`Pair<K, V>` and `Pair<String, Int>`).
fn same_generic_class(target: &Type, ty: &Type) -> bool {
    matches!(
        (target, ty),
        (Type::Class { id: left, args, .. }, Type::Class { id: right, .. })
            if left == right && !args.is_empty()
    )
}

/// Whether an argument's type is, or has as a type argument, a `Long`, `Short` or `Byte`.
fn pre_value_mentions_small_integer(value: &PreValue<'_>) -> bool {
    match value {
        PreValue::Checked(expr) | PreValue::Generic(_, expr) => {
            fn mentions(ty: &Type) -> bool {
                match ty {
                    Type::Class { id, .. } if id.package == "kotlin" => {
                        matches!(id.relative.as_str(), "Long" | "Short" | "Byte")
                            || ty.args().iter().any(|arg| match arg {
                                TypeArg::Type(_, inner) => mentions(inner),
                                TypeArg::Star => false,
                            })
                    }
                    Type::Class { .. } => ty.args().iter().any(|arg| match arg {
                        TypeArg::Type(_, inner) => mentions(inner),
                        TypeArg::Star => false,
                    }),
                    _ => false,
                }
            }
            mentions(&expr.ty())
        }
        PreValue::Integer(_) | PreValue::Lambda(..) | PreValue::Deferred(_) => false,
    }
}

/// The class type of a constructor called through a typealias, abbreviated with the alias, when the
/// alias's expansion passes its own parameters in order (`typealias ArrayList<E> = java.util.ArrayList<E>`).
fn abbreviated_constructed(class_type: &Type, params: &[TypeParamId], expanded: &Type) -> Type {
    let identity = expanded.args().len() == params.len()
        && expanded.args().iter().zip(params).all(|(arg, param)| {
            matches!(arg, TypeArg::Type(Variance::Invariant, ty) if *ty == Type::param(*param))
        });
    let (Some(abbrev), true) = (expanded.abbreviated(), identity) else {
        return class_type.clone();
    };
    let mut constructed = class_type.clone();
    if let Type::Class { meta, .. } = &mut constructed {
        meta.set_abbreviated(Some(crate::types::TypeAbbrev {
            id: abbrev.id.clone(),
            args: class_type.args().to_vec(),
            nullable: false,
        }));
    }
    constructed
}

/// A class's type parameter as a constructor's type argument. A Java class's argument is a platform
/// type (`AtomicReference<V>` is read as `AtomicReference<V!>`), so `AtomicReference(false)` is
/// `AtomicReference<Boolean!>`, as kotlinc has it (the metadata writes it with `PlatformType`).
fn platform_param(id: TypeParamId, java: bool) -> Type {
    let param = Type::param(id);
    if java {
        Type::Flexible(Box::new(param.clone()), Box::new(param.with_nullable(true)))
    } else {
        param
    }
}

/// A class type whose arguments are not platform types (a flexible argument is its lower bound).
fn without_platform_args(ty: &Type) -> Type {
    match ty {
        Type::Class {
            id,
            args,
            nullable,
            extension,
            meta,
        } => Type::Class {
            id: id.clone(),
            args: args
                .iter()
                .map(|arg| match arg {
                    TypeArg::Type(variance, Type::Flexible(lower, _)) => {
                        TypeArg::Type(*variance, lower.as_ref().clone())
                    }
                    other => other.clone(),
                })
                .collect(),
            nullable: *nullable,
            extension: *extension,
            meta: meta.clone(),
        },
        other => other.clone(),
    }
}

/// Whether a candidate is generic (its function has type parameters).
fn a_types_generic(candidate: &Applicable<'_, '_>) -> bool {
    !candidate.candidate.function.type_params.is_empty()
}

/// Whether a value is a callable reference that is not yet given a Java SAM, possibly under a smart cast.
fn is_unset_reference(value: &Expr<'_>) -> bool {
    match value {
        Expr::CallableReference { sam, .. } => sam.is_none(),
        Expr::TypeOp {
            operator: crate::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => is_unset_reference(operand),
        _ => false,
    }
}

/// Gives a callable reference (under a smart cast) the Java functional interface it is converted to.
fn set_reference_sam<'a>(
    value: &mut Expr<'a>,
    sam: (crate::names::ClassId, Rc<FunctionSymbol<'a>>, bool),
    via: bool,
) {
    match value {
        Expr::CallableReference {
            sam: slot,
            via_function,
            ..
        } => {
            *slot = Some(sam);
            *via_function = via;
        }
        Expr::TypeOp {
            operator: crate::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => set_reference_sam(operand, sam, via),
        _ => {}
    }
}

/// Whether a type is `Any` (nullable or not): a `? super Any` of a Java SAM type is not a projection for
/// kotlinc (`Optional<Any>.map` and `Optional<Any?>.map` are indy SAM conversions; `Optional<String?>.map`
/// is not), derived from kotlinc output, `gensam15s4i6e`, `gensam15s4i6f`.
fn is_non_null_any(ty: &Type) -> bool {
    match ty {
        Type::Flexible(lower, _) => is_non_null_any(lower),
        Type::Class { id, .. } => *id == kotlin("Any"),
        _ => false,
    }
}

/// Whether a Java functional interface type has an `in` projection that is not `Any`
/// (`Predicate<? super T>`). The projection rule is the one of a lambda's SAM conversion (the `java_in_projection`
/// of the lambda branch in `complete`); a callable reference is then lowered only when its parameters are `Any?`
/// (`lambda.rs:java_sam_reference`).
fn has_in_projection(ty: &Type) -> bool {
    let ty = match ty {
        Type::Flexible(lower, _) => lower.as_ref(),
        other => other,
    };
    matches!(ty, Type::Class { args, .. }
    if args.iter().any(|arg| matches!(
        arg,
        TypeArg::Type(Variance::In, bound) if !is_non_null_any(bound)
    )))
}

/// A simple argument of a builder call's `add`/`put` (row 15u40i): a literal, a name, or a call of simple arguments
/// (checking one creates no lambda or local).
fn is_simple_builder_argument(expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::Integer { .. }
        | ast::Expr::Real { .. }
        | ast::Expr::Char { .. }
        | ast::Expr::Boolean { .. }
        | ast::Expr::Null { .. }
        | ast::Expr::Name { .. } => true,
        ast::Expr::String { parts, .. } => parts
            .iter()
            .all(|part| matches!(part, ast::StringPart::Text(_))),
        ast::Expr::Call {
            callee,
            arguments,
            trailing_lambda: None,
            ..
        } => {
            matches!(callee.as_ref(), ast::Expr::Name { .. })
                && arguments.iter().all(|argument| {
                    argument.name.is_none()
                        && !argument.spread
                        && is_simple_builder_argument(&argument.value)
                })
        }
        _ => false,
    }
}

/// The outer class of an inner class id (`Outer` for `Outer.In`), `None` for a top-level class.
fn outer_class_of(class: &ClassId) -> Option<ClassId> {
    let (outer, _) = class.relative.rsplit_once('.')?;
    Some(ClassId::new(class.package.clone(), outer))
}

/// Whether a receiver type is a class that is not a value class: a safe call on it is a plain call when it is not
/// nullable (`UNNECESSARY_SAFE_CALL`). A value class keeps its test: its smart-cast receiver is not unboxed in the
/// plain call's lowering yet (`s15u39c8a1`, `first`: `t!!` then `t?.let { }` on a `kotlin.Result`).
pub(super) fn plain_class_receiver(session: &crate::session::Session<'_>, ty: &Type) -> bool {
    let Type::Class {
        id,
        nullable: false,
        ..
    } = ty
    else {
        return false;
    };
    !is_nothing(ty)
        && crate::symbols::library_value_class(&id.internal_name()).is_none()
        && session
            .class(id)
            .ok()
            .flatten()
            .is_some_and(|class| !class.is_value)
}
