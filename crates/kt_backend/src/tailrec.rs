//! `tailrec` functions. A call of the function in tail position is lowered as kotlinc does: its
//! arguments go to temporaries in parameter order, the temporaries are stored into the parameters,
//! and the method jumps to its start (kotlinc's `TailrecLowering`; the start is the loop head that
//! wraps the body).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/TailrecLowering.kt:lowerTailRecursionCalls
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/TailRecursionCallsCollector.kt:collectTailRecursionCalls

use std::collections::HashSet;

use kt_front::fir::{Argument, Expr, Statement};
use kt_front::symbols::{FunctionSymbol, Owner};
use kt_front::types::Type;

/// The loop head, the parameters' slots with their descriptors, and the result descriptor of a tail call.
pub type TailPlan = (usize, Vec<(u16, String)>, String);

/// The state of a `tailrec` function's body while it is lowered.
#[derive(Clone, Default)]
pub struct TailRec<'a> {
    /// The label of the loop head, the start of the body.
    pub head: usize,
    /// The addresses of the tail calls (`Expr::Call` nodes) of the body.
    pub calls: HashSet<usize>,
    /// The slots of the parameters in the order of the call's arguments (the extension receiver
    /// first), with their descriptors.
    pub slots: Vec<(u16, String)>,
    /// The descriptor of the function's result, which a tail call stands for.
    pub return_descriptor: String,
    /// The tail calls lowered so far, checked against `calls` at the end of the method.
    pub lowered: usize,
    /// The labels of the loop's `break` `goto`s to the end of the body (kotlinc keeps them).
    pub breaks: Vec<usize>,
    /// The function's value parameters (`LocalId`s) and their default values, by parameter.
    pub parameters: Vec<kt_front::fir::LocalId>,
    pub defaults: Vec<Option<Expr<'a>>>,
    /// The function is a member: its dispatch receiver is copied, and a call with default arguments
    /// may be an override's (kotlinc's `KT-4285` rule, not modelled).
    pub member: bool,
}

impl TailRec<'_> {
    /// The address of a call node, as the key of `calls`.
    pub fn key(expr: &Expr<'_>) -> usize {
        expr as *const Expr<'_> as usize
    }
}

/// The tail calls of a `tailrec` function's body that call the function itself: the call nodes in
/// tail position. A call in tail position is the value of the function's `return` (the returned value
/// of a `return` of the function, of its last statement, of the branches of an `if` or `when` in
/// tail position). Calls inside `try` are not tail calls (as kotlinc's collector has it). A call of
/// the function inside a lambda is refused, as its tail position depends on the lambda's kind.
pub fn tail_calls(
    body: &Expr<'_>,
    symbol: &FunctionSymbol<'_>,
    return_key: Option<u32>,
) -> Result<HashSet<usize>, String> {
    let mut collector = Collector {
        symbol,
        return_key,
        found: HashSet::new(),
        in_lambda: false,
        unit: symbol
            .return_type
            .is_class(&kt_front::types::kotlin("Unit")),
    };
    collector.expr(body, true)?;
    Ok(collector.found)
}

struct Collector<'s, 'a> {
    symbol: &'s FunctionSymbol<'a>,
    return_key: Option<u32>,
    found: HashSet<usize>,
    in_lambda: bool,
    /// The function returns `Unit`: a statement followed by a `return` of the function is a tail
    /// statement too (kotlinc's `TailRecursionCallsCollector`, `isUnitReturn`).
    unit: bool,
}

impl Collector<'_, '_> {
    fn is_self(&self, function: &FunctionSymbol<'_>) -> bool {
        function.name == self.symbol.name
            && function.owner == self.symbol.owner
            && function.receiver == self.symbol.receiver
            && function.params.len() == self.symbol.params.len()
            && function
                .params
                .iter()
                .zip(&self.symbol.params)
                .all(|(a, b)| a.ty == b.ty)
    }

    /// Whether a call's dispatch receiver is the function's own `this` (or none).
    fn same_dispatch(&self, dispatch: Option<&Expr<'_>>) -> bool {
        match dispatch {
            None => true,
            Some(Expr::This {
                target: kt_front::fir::ThisTarget::Class(class),
                ..
            }) => matches!(&self.symbol.owner, Owner::Class(owner) if owner == class),
            Some(Expr::Object { class, .. }) => {
                matches!(&self.symbol.owner, Owner::Class(owner) if owner == class)
            }
            Some(_) => false,
        }
    }

    fn optional(&mut self, value: Option<&Expr<'_>>) -> Result<(), String> {
        match value {
            Some(value) => self.expr(value, false),
            None => Ok(()),
        }
    }

    fn argument(&mut self, argument: &Argument<'_>) -> Result<(), String> {
        match argument {
            Argument::Value(value) => self.expr(value, false),
            Argument::Vararg(elements, _) => {
                for (_, element) in elements {
                    self.expr(element, false)?;
                }
                Ok(())
            }
            Argument::Default => Ok(()),
        }
    }

    fn statements(&mut self, statements: &[Statement<'_>], tail: bool) -> Result<(), String> {
        let last = statements.len().saturating_sub(1);
        for (index, statement) in statements.iter().enumerate() {
            // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/TailRecursionCallsCollector.kt:visitStatementContainer
            let before_return = self.unit
                && matches!(statements.get(index + 1), Some(Statement::Expr(Expr::Return { target, value: None, .. }))
                    if Some(*target) == self.return_key);
            match statement {
                Statement::Expr(value) => {
                    self.expr(value, (tail && index == last) || before_return)?
                }
                Statement::Local { value, .. } => self.optional(value.as_ref())?,
                Statement::DelegatedGetter { .. }
                | Statement::DelegatedSetter { .. }
                | Statement::LocalClass => {}
                Statement::Destructuring {
                    value, components, ..
                } => {
                    self.expr(value, false)?;
                    for (_, component) in components {
                        self.expr(component, false)?;
                    }
                }
                Statement::While {
                    condition, body, ..
                } => {
                    self.expr(condition, false)?;
                    self.expr(body, false)?;
                }
                Statement::DoWhile {
                    body, condition, ..
                } => {
                    self.expr(body, false)?;
                    self.expr(condition, false)?;
                }
                Statement::For {
                    destructured,
                    iterable,
                    body,
                    ..
                } => {
                    self.expr(iterable, false)?;
                    for (_, component) in destructured {
                        self.expr(component, false)?;
                    }
                    self.expr(body, false)?;
                }
                // A local function is a function of its own: its calls are not tail calls here.
                Statement::Function { .. } => {}
            }
        }
        Ok(())
    }

    fn expr(&mut self, expr: &Expr<'_>, tail: bool) -> Result<(), String> {
        match expr {
            Expr::Const { .. }
            | Expr::Object { .. }
            | Expr::EnumEntry { .. }
            | Expr::Break { .. }
            | Expr::Continue { .. }
            | Expr::GetLocal { .. }
            | Expr::This { .. }
            | Expr::Super { .. }
            | Expr::AnonymousObject { .. } => Ok(()),
            // Kotlin: TailRecursionCallsCollector.kt:visitTry — no tail call inside `try`.
            Expr::Try { .. } => Ok(()),
            Expr::Template { parts, .. } => {
                for part in parts {
                    self.expr(part, false)?;
                }
                Ok(())
            }
            Expr::SetLocal { value, .. } => self.expr(value, false),
            Expr::Call {
                function,
                dispatch,
                extension,
                args,
                ..
            } => {
                self.optional(dispatch.as_deref())?;
                self.optional(extension.as_deref())?;
                for argument in args {
                    self.argument(argument)?;
                }
                if self.is_self(function) {
                    if self.in_lambda {
                        return Err(
                            "a call of a `tailrec` function inside a lambda is not lowered yet (row 15u14b7d)"
                                .to_owned(),
                        );
                    }
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/TailRecursionCallsCollector.kt:visitCall
                    // (`hasSameDispatchReceiver`): a tail call may not change the dispatch receiver, so a call on
                    // another receiver is an ordinary call (derived from kotlinc output: `e.other(n - 1, this)` is
                    // compiled as `invokevirtual`).
                    if tail && self.same_dispatch(dispatch.as_deref()) {
                        self.found.insert(TailRec::key(expr));
                    }
                }
                Ok(())
            }
            Expr::New { args, .. } => {
                for argument in args {
                    self.argument(argument)?;
                }
                Ok(())
            }
            Expr::GetProperty {
                dispatch,
                extension,
                ..
            } => {
                self.optional(dispatch.as_deref())?;
                self.optional(extension.as_deref())
            }
            Expr::IsInitialized { dispatch, .. } => self.optional(dispatch.as_deref()),
            Expr::SetProperty {
                dispatch,
                extension,
                value,
                ..
            } => {
                self.optional(dispatch.as_deref())?;
                self.optional(extension.as_deref())?;
                self.expr(value, false)
            }
            Expr::SafeCompound {
                receiver, value, ..
            } => {
                self.expr(receiver, false)?;
                self.expr(value, false)
            }
            Expr::ProvideDelegate { delegate, .. } => self.expr(delegate, false),
            Expr::TypeOp { operand, .. } | Expr::NotNull { operand, .. } => {
                self.expr(operand, false)
            }
            Expr::Elvis { left, right, .. }
            | Expr::Equality { left, right, .. }
            | Expr::Comparison { left, right, .. }
            | Expr::And { left, right, .. }
            | Expr::Or { left, right, .. } => {
                self.expr(left, false)?;
                self.expr(right, false)
            }
            Expr::If {
                condition,
                then,
                otherwise,
                ..
            } => {
                self.expr(condition, false)?;
                self.expr(then, tail)?;
                self.optional_tail(otherwise.as_deref(), tail)
            }
            Expr::When {
                subject, branches, ..
            } => {
                if let Some((_, value)) = subject {
                    self.expr(value, false)?;
                }
                for branch in branches {
                    for condition in &branch.conditions {
                        self.expr(condition, false)?;
                    }
                    self.expr(&branch.body, tail)?;
                }
                Ok(())
            }
            Expr::Throw { value, .. } => self.expr(value, false),
            Expr::Return { target, value, .. } => {
                let own = Some(*target) == self.return_key;
                match value {
                    Some(value) => self.expr(value, own),
                    None => Ok(()),
                }
            }
            Expr::Block { statements, .. } => self.statements(statements, tail),
            Expr::Lambda(lambda) => {
                let outer = self.in_lambda;
                self.in_lambda = true;
                let result = self.expr(&lambda.body, false);
                self.in_lambda = outer;
                result
            }
            Expr::CallableReference { bound, .. } | Expr::ClassLiteral { bound, .. } => {
                self.optional(bound.as_deref())
            }
            Expr::IncDec { target, .. } | Expr::SafeIncDec { target, .. } => {
                self.expr(target, false)
            }
        }
    }

    fn optional_tail(&mut self, value: Option<&Expr<'_>>, tail: bool) -> Result<(), String> {
        match value {
            Some(value) => self.expr(value, tail),
            None => Ok(()),
        }
    }
}

/// The plan of a tail call that `expr` is: the loop head, the parameters' slots and the result
/// descriptor, if `expr` is one of the body's tail calls.
pub fn planned(code: &crate::code::Code<'_>, expr: &Expr<'_>) -> Option<TailPlan> {
    let tail = code.tailrec.as_ref()?;
    tail.calls.contains(&TailRec::key(expr)).then(|| {
        (
            tail.head,
            tail.slots.clone(),
            tail.return_descriptor.clone(),
        )
    })
}

/// A constant expression, as kotlinc folds it: a literal, or arithmetic on literals.
fn constant_expr(value: &Expr<'_>) -> bool {
    match value {
        Expr::Const { .. } => true,
        Expr::Call {
            function,
            dispatch,
            extension,
            args,
            ..
        } => {
            matches!(
                function.name.as_str(),
                "plus" | "minus" | "times" | "div" | "rem" | "unaryMinus"
            ) && dispatch
                .as_deref()
                .into_iter()
                .chain(extension.as_deref())
                .all(constant_expr)
                && args.iter().all(
                    |argument| matches!(argument, Argument::Value(value) if constant_expr(value)),
                )
        }
        _ => false,
    }
}

/// A conversion of a constant (`(1 + 2).toLong()`): kotlinc folds it into a constant, which is not lowered
/// yet (row 15u14b7g2; a conversion of a value that is not constant is lowered as kotlinc does, `tl`).
fn folded_conversion(value: &Expr<'_>) -> bool {
    let Expr::Call {
        function,
        dispatch,
        extension,
        args,
        ..
    } = value
    else {
        return false;
    };
    function.name.starts_with("to")
        && args.is_empty()
        && dispatch
            .as_deref()
            .or(extension.as_deref())
            .is_some_and(constant_expr)
}

/// The value of one argument of a tail call: an expression, or the elements of a `vararg`, whose array
/// is built as kotlinc's block builds it.
#[derive(Clone, Copy)]
enum Value<'b, 'a> {
    Expr(&'b Expr<'a>),
    Vararg(&'b [(bool, Expr<'a>)], Option<&'b Type>),
}

impl Value<'_, '_> {
    /// A constant: kotlinc stores it straight, without a temporary (derived from kotlinc output).
    fn is_const(&self) -> bool {
        matches!(self, Value::Expr(Expr::Const { .. }))
    }
}

/// One argument of a tail call: an explicit value or a default value, with the slot of its parameter
/// (the receivers first).
struct Item<'b, 'a> {
    value: Value<'b, 'a>,
    slot: usize,
    default: bool,
}

/// A tail call (kotlinc's `genTailCall`): the arguments and the default values are computed in order
/// (the explicit ones first, then the defaults), each in a temporary, the temporaries are stored into the
/// parameters in that order, and the method jumps to the head. A default value is computed with the
/// parameters it refers to read from their temporaries (`VariableRemapper`). The call stands for its
/// result, which the jump never delivers.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/TailrecLowering.kt:genTailCall
pub fn tail_call<'a>(
    code: &mut crate::code::Code<'a>,
    facades: &crate::module::Module<'a>,
    expr: &Expr<'a>,
    (head, slots, return_descriptor): TailPlan,
) -> Result<String, String> {
    let Expr::Call {
        function,
        dispatch,
        extension,
        args,
        ..
    } = expr
    else {
        return Err("a tail call is not a call (row 15u14b7)".to_owned());
    };
    let (parameters, defaults, member) = {
        let tail = code
            .tailrec
            .as_ref()
            .ok_or_else(|| "a tail call outside a `tailrec` body (row 15u14b7)".to_owned())?;
        (tail.parameters.clone(), tail.defaults.clone(), tail.member)
    };
    let receiver_values: Vec<&Expr<'a>> = dispatch
        .as_deref()
        .into_iter()
        .chain(extension.as_deref())
        .collect();
    let receivers = receiver_values.len();
    if args.len() != parameters.len() || receivers + args.len() != slots.len() {
        return Err(
            "a tail call with a different number of arguments is not lowered yet (row 15u14b7)"
                .to_owned(),
        );
    }
    let mut items: Vec<Item<'_, 'a>> = Vec::new();
    for (slot, value) in receiver_values.iter().enumerate() {
        items.push(Item {
            value: Value::Expr(value),
            slot,
            default: false,
        });
    }
    for (index, argument) in args.iter().enumerate() {
        match argument {
            Argument::Value(value) => items.push(Item {
                value: Value::Expr(value),
                slot: receivers + index,
                default: false,
            }),
            Argument::Vararg(elements, element) => items.push(Item {
                value: Value::Vararg(elements, element.as_ref()),
                slot: receivers + index,
                default: false,
            }),
            Argument::Default => {}
        }
    }
    for (index, argument) in args.iter().enumerate() {
        if let Argument::Default = argument {
            // A `vararg` left to its default is the empty array (kotlinc's default value of a `vararg`).
            if function
                .params
                .get(index)
                .is_some_and(|parameter| parameter.vararg_element.is_some())
            {
                items.push(Item {
                    value: Value::Vararg(&[], None),
                    slot: receivers + index,
                    default: true,
                });
                continue;
            }
            let Some(Some(value)) = defaults.get(index) else {
                return Err(
                    "a tail call with a default argument that has no value is not lowered yet (row 15u14b7h)"
                        .to_owned(),
                );
            };
            items.push(Item {
                value: Value::Expr(value),
                slot: receivers + index,
                default: true,
            });
        }
    }
    if member && items.iter().any(|item| item.default) {
        return Err(
            "a tail call of a `tailrec` member with a default argument is not lowered yet (row 15u14b7h2)"
                .to_owned(),
        );
    }
    if items
        .iter()
        .any(|item| matches!(item.value, Value::Expr(value) if folded_conversion(value)))
    {
        return Err(
            "a tail call with a conversion of a constant, which kotlinc folds, is not lowered yet (row 15u14b7g2)"
                .to_owned(),
        );
    }
    let non_const = items.iter().filter(|item| !item.value.is_const()).count();
    if receivers > 0
        && items
            .iter()
            .any(|item| item.default && !item.value.is_const())
    {
        return Err(
            "a tail call with a non-constant default of a function with a receiver is not lowered yet (row 15u14b7h3)"
                .to_owned(),
        );
    }
    // A constant value is not a temporary, so a default that reads a parameter of a constant value would read
    // the parameter, not the value kotlinc substitutes (`e2`, `e1`: measured): refused, row 15u14b7h.
    if let Some(first) = items.iter().position(|item| item.value.is_const())
        && items[first..]
            .iter()
            .any(|item| item.default && !item.value.is_const())
    {
        return Err(
            "a tail call with a non-constant default after a constant argument is not lowered yet (row 15u14b7h4)"
                .to_owned(),
        );
    }
    // kotlinc's temporaries (derived from kotlinc output, `mid` and `constFirst`): a value that is not a
    // constant is a temporary when there are two or more such values, or when a constant is stored into
    // a parameter before it (the store would change what the value reads).
    let temporary_of: Vec<bool> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            !item.value.is_const()
                && (non_const >= 2 || items[..index].iter().any(|before| before.value.is_const()))
        })
        .collect();
    let saved = code.save_slots();
    // The values that are temporaries, in order.
    let mut temporaries: Vec<Option<(u16, String)>> = vec![None; items.len()];
    for (index, item) in items.iter().enumerate() {
        if !temporary_of[index] {
            continue;
        }
        let (_, parameter) = &slots[item.slot];
        let temp = match item.value {
            Value::Expr(value) => {
                // The parameters that already hold a temporary (an explicit value or an earlier default) are read
                // from it while a default is computed (derived from kotlinc output, `d1`).
                let mut restore: Vec<(kt_front::fir::LocalId, (u16, String))> = Vec::new();
                if item.default {
                    for (other, temp) in items.iter().zip(&temporaries) {
                        if let Some(temp) = temp
                            && other.slot >= receivers
                        {
                            let id = parameters[other.slot - receivers];
                            restore.push((id, code.slot_of(id)?));
                            code.alias(id, temp.0, &temp.1);
                        }
                    }
                }
                let descriptor = crate::code::expression(code, facades, value)?;
                check_same(&descriptor, parameter)?;
                for (id, (slot, descriptor)) in restore {
                    code.alias(id, slot, &descriptor);
                }
                let slot = code.temporary(&descriptor);
                code.insn(kt_asm::tree::Insn::Var(
                    crate::code::store_opcode(&descriptor),
                    i32::from(slot),
                ));
                (slot, descriptor)
            }
            // The array's temporary is declared before the array's own (kotlinc's block: the argument's slot
            // first, then the `newarray` temporary inside it).
            Value::Vararg(elements, element) => {
                let slot = code.temporary(parameter);
                vararg_value(code, facades, function, elements, element)?;
                code.insn(kt_asm::tree::Insn::Var(
                    crate::code::store_opcode(parameter),
                    i32::from(slot),
                ));
                (slot, parameter.clone())
            }
        };
        temporaries[index] = Some(temp);
    }
    // The stores into the parameters, in the same order. A value that is not a temporary is evaluated here.
    for (index, item) in items.iter().enumerate() {
        let (parameter, descriptor) = &slots[item.slot];
        match &temporaries[index] {
            Some((slot, value)) => {
                check_same(value, descriptor)?;
                code.insn(kt_asm::tree::Insn::Var(
                    crate::code::load_opcode(value),
                    i32::from(*slot),
                ));
            }
            None => match item.value {
                Value::Expr(value) => {
                    let value = crate::code::expression(code, facades, value)?;
                    check_same(&value, descriptor)?;
                }
                Value::Vararg(elements, element) => {
                    vararg_value(code, facades, function, elements, element)?;
                }
            },
        }
        code.insn(kt_asm::tree::Insn::Var(
            crate::code::store_opcode(descriptor),
            i32::from(*parameter),
        ));
    }
    if temporaries.iter().any(Option::is_some)
        || items
            .iter()
            .any(|item| matches!(item.value, Value::Vararg(..)))
    {
        code.free_temporaries(saved);
    }
    code.insn(kt_asm::tree::Insn::Jump(kt_asm::opcodes::GOTO, head));
    if let Some(tail) = code.tailrec.as_mut() {
        tail.lowered += 1;
    }
    Ok(return_descriptor)
}

/// The array of a `vararg` argument of a tail call, on the stack. Its elements are plain values of the
/// element's descriptor (a spread or a converted element is refused, row 15u14b7f).
fn vararg_value<'a>(
    code: &mut crate::code::Code<'a>,
    facades: &crate::module::Module<'a>,
    function: &FunctionSymbol<'a>,
    elements: &[(bool, Expr<'a>)],
    element: Option<&Type>,
) -> Result<(), String> {
    if elements.iter().any(|(spread, _)| *spread) {
        return Err(
            "a tail call with a spread vararg argument is not lowered yet (row 15u14b7f)"
                .to_owned(),
        );
    }
    crate::code::vararg_array(code, facades, function, elements, element)
}

/// A value of the same descriptor as its parameter, or a reference for a reference (the other descriptors
/// need a conversion, which is refused).
fn check_same(descriptor: &str, parameter: &str) -> Result<(), String> {
    let same = descriptor == parameter
        || (descriptor.starts_with(['L', '[']) && parameter.starts_with(['L', '[']));
    if same {
        Ok(())
    } else {
        Err(format!(
            "a tail call argument of {descriptor} for a parameter of {parameter} is not lowered yet (row 15u14b7g)"
        ))
    }
}
