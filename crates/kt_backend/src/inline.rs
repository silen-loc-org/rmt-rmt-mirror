//! Calls of functions declared `inline`, as kotlinc expands them: the body of the function is
//! lowered at the call, its lambda parameters stand for the lambda literals, and each call of such
//! a parameter is the lambda's body in the caller's locals, between two `nop`s. The expansion has
//! marker locals (`$i$f$name`, `$i$a$-name-Owner$caller$n`) that kotlinc declares, and its lines map
//! to virtual lines recorded in the source map of the file.

use std::collections::HashMap;
use std::rc::Rc;

use kt_asm::opcodes as op;
use kt_asm::tree::Insn;
use kt_front::fir::{Argument, Expr, Lambda, Statement};
use kt_front::symbols::FunctionSymbol;
use kt_front::types::Type;

use crate::code::{self, Code, expression, statement};
use crate::module::Module;

/// Expands a call of an inline function. Only lambda literals are passed for its parameters, and
/// the result is the value of the body (`V` for `Unit`).
pub fn expand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    callee: &FunctionSymbol<'a>,
    type_args: &[Type],
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    let body = facades
        .inline(callee)
        .ok_or_else(|| format!("{}: not an inline function", callee.name))?;
    let mut params = HashMap::new();
    let mut values = Vec::new();
    for (index, (argument, id)) in args.iter().zip(&body.parameters).enumerate() {
        match argument {
            Argument::Value(Expr::Lambda(lambda)) => {
                // The lambda counter of the function numbers the inlined lambdas too, from one.
                params.insert(*id, (code.lambda_count + 1, Rc::clone(lambda)));
                code.lambda_count += 1;
            }
            Argument::Value(_) => {
                // A value argument is evaluated once, into a temporary of the call, which the body reads.
                let parameter = callee
                    .params
                    .get(index)
                    .ok_or_else(|| format!("{}: an argument has no parameter", callee.name))?;
                let descriptor = code::parameter_descriptor(parameter)?;
                code::push_argument(code, facades, callee, index, argument)?;
                let slot = code.temporary(&descriptor);
                code.store(&descriptor, slot);
                values.push((*id, slot, descriptor));
            }
            _ => {
                return Err(format!(
                    "{}: arguments of an inline function other than lambdas are not lowered yet",
                    callee.name
                ));
            }
        }
    }
    let virt = facades.expand(code.file, body, call_line);
    let outer_reified = std::mem::replace(
        &mut code.reified,
        callee
            .type_params
            .iter()
            .copied()
            .zip(type_args.iter().cloned())
            .collect(),
    );
    let scope = code.open_scope();
    let slot = code.temporary("I");
    code.push_int(0);
    code.store("I", slot);
    let start = code.here();
    code.name_local(&format!("$i$f${}", body.name), "I", slot, start);
    code.frames.push(crate::code::Frame {
        slots: std::mem::take(&mut code.slots),
        names: std::mem::take(&mut code.names),
        callee: std::mem::replace(&mut code.callee, body.name.clone()),
        line_map: code.line_map.replace((body.first_line, virt)),
        params: std::mem::replace(&mut code.params, params),
    });
    code.set_names(&body.locals);
    for (id, slot, descriptor) in values {
        code.slots.insert(id, (slot, descriptor));
    }
    let value = inline_body(code, facades, body)?;
    let end_line = code.map_line(body.end_line);
    code.line_forced(end_line);
    code.op(op::NOP);
    let frame = code
        .frames
        .pop()
        .expect("the frame of the expansion is pushed");
    code.slots = frame.slots;
    code.names = frame.names;
    code.callee = frame.callee;
    code.line_map = frame.line_map;
    code.params = frame.params;
    code.reified = outer_reified;
    let end = code.here();
    code.close_scope(scope, end);
    Ok(value)
}

/// The body of an inline function: its statements, and for a value its last expression.
fn inline_body<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &crate::module::InlineBody<'a>,
) -> Result<String, String> {
    let Expr::Block { statements, .. } = &body.body else {
        return expression(code, facades, &body.body);
    };
    let unit = matches!(&body.return_type, kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Unit");
    if unit {
        for statement_ in statements {
            statement(code, facades, statement_)?;
        }
        return Ok("V".to_owned());
    }
    let Some((Statement::Expr(value), rest)) = statements.split_last() else {
        return Err(
            "an inline function that returns a value needs a value as its last statement"
                .to_owned(),
        );
    };
    for statement_ in rest {
        statement(code, facades, statement_)?;
    }
    code.line(value.line());
    let descriptor = expression(code, facades, value)?;
    Ok(descriptor)
}

/// A call of a lambda parameter of the inline function being expanded: the lambda's body in the
/// caller's frame, with its marker local, and two `nop`s, the second on the line of the call.
pub fn invoke_lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    number: u32,
    lambda: &Lambda<'a>,
    args: &[Argument<'a>],
    invoke_line: u32,
) -> Result<String, String> {
    if !matches!(&lambda.ty, kt_front::types::Type::Class { id, .. } if id.relative.starts_with("Function"))
    {
        return Err("a lambda that is not a function type is not lowered yet".to_owned());
    }
    let call_virtual = code.map_line(invoke_line);
    let marker = format!(
        "$i$a$-{}-{}${}${}",
        code.callee,
        code.owner.rsplit('/').next().unwrap_or_default(),
        code.function_name,
        number
    );
    code.swap_with_caller();
    let scope = code.open_scope();
    let slot = code.temporary("I");
    code.push_int(0);
    code.store("I", slot);
    let start = code.here();
    code.name_local(&marker, "I", slot, start);
    // The receiver of a lambda with a receiver is its first argument, bound for the lambda's `this`.
    let (receiver, args) = if lambda.receiver.is_some() {
        let (first, rest) = args
            .split_first()
            .ok_or_else(|| "a lambda with a receiver takes its receiver first".to_owned())?;
        let Argument::Value(value) = first else {
            return Err("a receiver of an inlined lambda must be a value".to_owned());
        };
        let descriptor = expression(code, facades, value)?;
        let slot = code.temporary(&descriptor);
        code.store(&descriptor, slot);
        code.inline_receivers.insert(lambda.key, (slot, descriptor));
        (true, rest)
    } else {
        (false, args)
    };
    for (argument, id) in args.iter().zip(&lambda.parameters) {
        let Argument::Value(value) = argument else {
            return Err("a default or vararg argument of a lambda is not lowered yet".to_owned());
        };
        let descriptor = expression(code, facades, value)?;
        let slot = code.next_slot();
        code.store(&descriptor, slot);
        let start = code.here();
        code.declare(*id, &descriptor, start, false);
    }
    lower_discarded(code, facades, &lambda.body)?;
    if receiver {
        code.inline_receivers.remove(&lambda.key);
    }
    let lambda_end = match lambda.body.as_ref() {
        Expr::Block { end_line, .. } => *end_line,
        _ => lambda.line,
    };
    code.line_forced(lambda_end);
    code.op(op::NOP);
    let middle = code.here();
    code.close_scope(scope, middle);
    code.line_forced(call_virtual);
    code.op(op::NOP);
    code.swap_with_caller();
    Ok("V".to_owned())
}

/// The body of a lambda whose value is discarded: its statements, or its expression and its value.
fn lower_discarded<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &Expr<'a>,
) -> Result<(), String> {
    match body {
        Expr::Block { statements, .. } => {
            for statement_ in statements {
                statement(code, facades, statement_)?;
            }
            Ok(())
        }
        other => {
            code.line(other.line());
            let descriptor = expression(code, facades, other)?;
            match descriptor.as_str() {
                "V" => {}
                "J" | "D" => code.op(op::POP2),
                _ => code.op(op::POP),
            }
            let _ = code::descriptor;
            Ok(())
        }
    }
}

#[allow(dead_code)]
fn unused(_: Insn) {}
