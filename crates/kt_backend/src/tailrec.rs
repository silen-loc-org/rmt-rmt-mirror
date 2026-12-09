//! `tailrec` functions. A call of the function in tail position is lowered as kotlinc does: its
//! arguments go to temporaries in parameter order, the temporaries are stored into the parameters,
//! and the method jumps to its start (kotlinc's `TailrecLowering`; the start is the loop head that
//! wraps the body).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/TailrecLowering.kt:lowerTailRecursionCalls
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/TailRecursionCallsCollector.kt:collectTailRecursionCalls

use std::collections::HashSet;

use kt_front::fir::{Argument, Expr, Statement};
use kt_front::symbols::FunctionSymbol;

/// The loop head, the parameters' slots with their descriptors, and the result descriptor of a tail call.
pub type TailPlan = (usize, Vec<(u16, String)>, String);

/// The state of a `tailrec` function's body while it is lowered.
#[derive(Debug, Clone, Default)]
pub struct TailRec {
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
}

impl TailRec {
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
    };
    collector.expr(body, true)?;
    Ok(collector.found)
}

struct Collector<'s, 'a> {
    symbol: &'s FunctionSymbol<'a>,
    return_key: Option<u32>,
    found: HashSet<usize>,
    in_lambda: bool,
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
            match statement {
                Statement::Expr(value) => self.expr(value, tail && index == last)?,
                Statement::Local { value, .. } => self.optional(value.as_ref())?,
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
                            "a call of a `tailrec` function inside a lambda is not lowered yet (row 15u14b7)"
                                .to_owned(),
                        );
                    }
                    if tail {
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
            Expr::IncDec { target, .. } => self.expr(target, false),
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

/// A tail call (kotlinc's `genTailCall`): each argument goes to a temporary, in parameter order, the
/// temporaries are stored into the parameters in that order, and the method jumps to the head. The
/// call stands for its result, which the jump never delivers.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/TailrecLowering.kt:genTailCall
pub fn tail_call<'a>(
    code: &mut crate::code::Code<'a>,
    facades: &crate::module::Module<'a>,
    expr: &Expr<'a>,
    (head, slots, return_descriptor): TailPlan,
) -> Result<String, String> {
    let Expr::Call {
        extension, args, ..
    } = expr
    else {
        return Err("a tail call is not a call (row 15u14b7)".to_owned());
    };
    let mut values: Vec<&Expr<'a>> = Vec::new();
    values.extend(extension.as_deref());
    for argument in args {
        match argument {
            Argument::Value(value) => values.push(value),
            _ => return Err(
                "a tail call with a default or vararg argument is not lowered yet (row 15u14b7)"
                    .to_owned(),
            ),
        }
    }
    if values.len() != slots.len() {
        return Err(
            "a tail call with a different number of arguments is not lowered yet (row 15u14b7)"
                .to_owned(),
        );
    }
    // The temporaries are the block's locals: their slots are free after the jump.
    let saved = code.save_slots();
    let mut descriptors: Vec<String> = Vec::new();
    let mut temporaries: Vec<u16> = Vec::new();
    for (value, (_, parameter)) in values.iter().zip(&slots) {
        let descriptor = crate::code::expression(code, facades, value)?;
        let same = descriptor == *parameter
            || (descriptor.starts_with(['L', '[']) && parameter.starts_with(['L', '[']));
        if !same {
            return Err(format!(
                "a tail call argument of {descriptor} for a parameter of {parameter} is not lowered yet (row 15u14b7)"
            ));
        }
        // A single argument is stored into its parameter at once: kotlinc's temporary, stored and
        // loaded with nothing in between, is removed (`TemporaryVariablesEliminationTransformer`).
        if values.len() == 1 {
            break;
        }
        let slot = code.temporary(&descriptor);
        code.insn(kt_asm::tree::Insn::Var(
            crate::code::store_opcode(&descriptor),
            i32::from(slot),
        ));
        temporaries.push(slot);
        descriptors.push(descriptor);
    }
    if values.len() == 1 {
        let (parameter, descriptor) = &slots[0];
        code.insn(kt_asm::tree::Insn::Var(
            crate::code::store_opcode(descriptor),
            i32::from(*parameter),
        ));
    } else {
        for ((temporary, descriptor), (parameter, _)) in
            temporaries.iter().zip(&descriptors).zip(&slots)
        {
            code.insn(kt_asm::tree::Insn::Var(
                crate::code::load_opcode(descriptor),
                i32::from(*temporary),
            ));
            code.insn(kt_asm::tree::Insn::Var(
                crate::code::store_opcode(descriptor),
                i32::from(*parameter),
            ));
        }
        code.free_temporaries(saved);
    }
    code.insn(kt_asm::tree::Insn::Jump(kt_asm::opcodes::GOTO, head));
    if let Some(tail) = code.tailrec.as_mut() {
        tail.lowered += 1;
    }
    Ok(return_descriptor)
}
