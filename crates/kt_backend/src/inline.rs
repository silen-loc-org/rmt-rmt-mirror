//! Calls of functions declared `inline`, as kotlinc expands them: the body of the function is
//! lowered at the call, its lambda parameters stand for the lambda literals, and each call of such
//! a parameter is the lambda's body in the caller's locals, between two `nop`s. The expansion has
//! marker locals (`$i$f$name`, `$i$a$-name-Owner$caller$n`) that kotlinc declares, and its lines map
//! to virtual lines recorded in the source map of the file.

use std::collections::HashMap;
use std::rc::Rc;

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::Insn;
use kt_front::fir::{Argument, Capture, Expr, Lambda, LocalId, Statement};
use kt_front::symbols::FunctionSymbol;
use kt_front::types::Type;

use crate::code::{self, Code, block_statements, expression};
use crate::module::Module;

/// Expands a call of an inline function. Only lambda literals are passed for its parameters, and
/// the result is the value of the body (`V` for `Unit`).
pub fn expand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    callee: &FunctionSymbol<'a>,
    receiver: Option<&Expr<'a>>,
    type_args: &[Type],
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    expand_with(
        code, facades, callee, receiver, false, type_args, args, call_line,
    )
}

/// An expansion of an extension inline function on `receiver`, which its body reads as its receiver.
pub fn expand_extension<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    callee: &FunctionSymbol<'a>,
    receiver: &Expr<'a>,
    type_args: &[Type],
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    expand_with(
        code,
        facades,
        callee,
        Some(receiver),
        true,
        type_args,
        args,
        call_line,
    )
}

#[allow(clippy::too_many_arguments)]
fn expand_with<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    callee: &FunctionSymbol<'a>,
    receiver: Option<&Expr<'a>>,
    extension: bool,
    type_args: &[Type],
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    // The call's value is taken as the same module value class (`takeS(id(s))`), see `inline_value_sink`.
    let sink_value = std::mem::take(&mut code.inline_value_sink);
    let sink_object = std::mem::take(&mut code.inline_object_sink);
    let result_primitive = std::mem::take(&mut code.inline_result_primitive);
    // The expansion is an array constructor's `init` (`Array(3, ::ti2)`): it writes no line at its end, as a
    // library `@InlineOnly` one does (see `Code::array_init_library_call`).
    let array_init_call = std::mem::take(&mut code.array_init_library_call);
    // Set by the refusal block below: each value argument of the body is boxed at its store (`box-impl`).
    let mut store_boxed = false;
    let body = facades
        .inline(callee)
        .ok_or_else(|| format!("{}: not an inline function", callee.name))?;
    // A value class of the module given to a type parameter of the inlined body is not boxed yet: the body
    // passed the underlying value where kotlinc boxes it (`twice(Sku("a")) { .. }` with `inline fun <T>
    // twice(t: T, f: (T) -> T)`: a `ClassCastException`; derived from kotlinc output), so it is refused
    // (row 15u39e10a), as `library::expand` does for a library call.
    if !callee.type_params.is_empty() {
        let mentions = crate::library::mentions_module_value_class;
        // A value argument given directly to a type parameter is kept as its underlying value (lowered below); a
        // lambda is inlined, so its function type's mention of the class is not a value of the call.
        let unboxed = |index: usize, value: &Expr<'_>| {
            callee
                .params
                .get(index)
                .and_then(|parameter| code::inline_unboxed_underlying(parameter, value))
                .is_some()
        };
        let in_args = args
            .iter()
            .enumerate()
            .any(|(index, argument)| match argument {
                Argument::Value(Expr::Lambda(_)) => false,
                Argument::Value(value) => {
                    mentions(&value.ty())
                        && !unboxed(index, value)
                        && !code::is_primitive_value_class(&value.ty())
                }
                _ => false,
            });
        let any_unboxed = args.iter().enumerate().any(
            |(index, argument)| matches!(argument, Argument::Value(value) if unboxed(index, value)),
        );
        // A body that returns an `Object` other than the type parameter (`wrap(t) { it }: Any`) boxes the value
        // inside the body, which is not lowered (row 15u39e10b).
        let unboxed_result_only = any_unboxed
            && !matches!(callee.return_type, Type::Param { .. })
            && code::descriptor(&callee.return_type).is_ok_and(|d| d == "Ljava/lang/Object;");
        // kotlinc boxes such a value at the argument store when the body returns it (`id(t) = t`: `t$iv` is an
        // `Object`; `pick(a, b, c)`: `a$iv` is boxed, `b$iv` not). The rule is not measured, so it is refused.
        let returned_unboxed = args
            .iter()
            .enumerate()
            .any(|(index, argument)| match argument {
                Argument::Value(value) => {
                    unboxed(index, value)
                        && body
                            .parameters
                            .get(index)
                            .is_some_and(|id| returns_local(&body.body, &[*id]))
                }
                _ => false,
            });
        // kotlinc keeps each value argument unboxed when the body returns it and the call's value is taken as the
        // same class (`takeS(id(s))`, `val x: Sku = pick(a, b, f)`; derived from kotlinc output, probes `a1`, `a3`,
        // `b1`, `b3`, `d1`, `d3`, `e1`, `e3`). A reified `T` is refused (`castOr`: the fallback is boxed at the
        // store, then `checkcast`, row 15u39e10b1), and so is an `Object` consumer (`println(id(s))`: boxed at the
        // store, row 15u39e10b2).
        let returns_all = args
            .iter()
            .enumerate()
            .all(|(index, argument)| match argument {
                Argument::Value(value) if unboxed(index, value) => body
                    .parameters
                    .get(index)
                    .is_some_and(|id| returns_local(&body.body, &[*id])),
                _ => true,
            });
        // A primitive underlying returned from a branch (`pick(q, ..)` over `Qty`) is boxed in the body's `if` by
        // the erasure here (`Integer.valueOf` on each branch, where kotlinc keeps `iload`): refused (row 15u39e10b3).
        let primitive_branch = args
            .iter()
            .enumerate()
            .any(|(index, argument)| match argument {
                Argument::Value(value) => callee
                    .params
                    .get(index)
                    .and_then(|parameter| code::inline_unboxed_underlying(parameter, value))
                    .is_some_and(|d| !d.starts_with('L')),
                _ => false,
            })
            && inline_tail(&body.body).is_some_and(|tail| !matches!(tail, Expr::GetLocal { .. }));
        let reified_returned = returned_unboxed
            && callee
                .type_params
                .iter()
                .any(|id| code::type_param_reified(*id));
        // kotlinc boxes each value argument at its store when the call's value is an `Object` (`println(id(s))`:
        // `box-impl; astore`, both arguments of `pick`), and a reified `castOr` boxes its fallback whatever the
        // consumer, then reads the join with `checkcast; unbox-impl` for a value-class sink (derived from kotlinc
        // output, probes `a2`, `b2`, `c1`, `c2`, `c3`).
        let kept_value = sink_value && returns_all && !primitive_branch && !reified_returned;
        let kept_object = sink_object && returns_all;
        let kept = !returned_unboxed || kept_value || kept_object;
        store_boxed = returned_unboxed && kept_object;
        // Each refused shape names its row: a receiver (15u39e10d), a value the body returns (15u39e10b1, 15u39e10b2),
        // a body that returns `Any` (15u39e10e), and any other shape (a primitive underlying, a type argument) (15u39e10c).
        let row = if receiver.is_some_and(|r| mentions(&r.ty())) {
            "15u39e10d"
        } else if reified_returned && !kept {
            "15u39e10b1"
        } else if returned_unboxed && !kept && primitive_branch {
            "15u39e10b3"
        } else if returned_unboxed && !kept {
            "15u39e10b2"
        } else if unboxed_result_only {
            "15u39e10e"
        } else {
            "15u39e10c"
        };
        // A type argument alone is not refused: a reified `T` is its class (`is T` is `instanceof Qty`, fixture
        // `vcinline15u39e10c`), and a `T` that moves no value needs no box.
        if receiver.is_some_and(|r| mentions(&r.ty()))
            || in_args
            || unboxed_result_only
            || (returned_unboxed && !kept)
        {
            return Err(format!(
                "{}: an inline call over a value class of the module is not boxed yet (row {row})",
                callee.name
            ));
        }
    }
    facades.note_generated(callee);
    // The receiver of an `@InlineOnly` library call writes no call line at its end: kotlinc writes
    // it after the library body stores the receiver (`loadMetaResource<T>(..).reader()`: the line is
    // at the `getstatic Charsets.UTF_8` after `astore_1`; derived from kotlinc output).
    let defer_call_line = std::mem::take(&mut code.defer_call_line);
    // A receiver is evaluated first, into a temporary: a member's `this` reads it, and an extension's receiver
    // is read through its key, as kotlinc has them.
    // The expansion's slots, the receiver's and the arguments' included, are free again once it ends.
    let scope = code.open_scope();
    let receiver_slot = match receiver {
        Some(receiver) => {
            let mut descriptor = expression(code, facades, receiver)?;
            // An extension's receiver of a subclass is cast to the receiver's declared class and kept
            // as it (`Header` for a `BiDiLensSpec` receiver), as a value argument is.
            if extension
                && let Some(declared) = callee.receiver.as_ref()
                && let Ok(wanted) = code::descriptor(declared)
                && wanted.starts_with('L')
                && wanted != "Ljava/lang/Object;"
                && descriptor.starts_with('L')
                && wanted != descriptor
            {
                code::checkcast_parameter(code, receiver, &descriptor, declared)?;
                descriptor = wanted;
            }
            // A receiver of a type parameter is stored as its erasure: `$this$idt$iv` is `Ljava/lang/Object;`
            // for `fun <T> T.idt()` on a `List`, where the caller's class would be wrong (derived from kotlinc
            // output, probe `y8`; row 15u21a4).
            // A receiver declared as `Any?` (`fun Any?.isOf()`) is kept as `Object` too: kotlinc's local is the
            // declared receiver type, not the argument's (`$this$isOf$iv` in sweep `s15u48c`).
            if extension
                && let Some(declared) = callee.receiver.as_ref()
                && code::descriptor(declared).is_ok_and(|wanted| wanted == "Ljava/lang/Object;")
                && descriptor.starts_with('L')
            {
                descriptor = "Ljava/lang/Object;".to_owned();
            }
            // A primitive receiver of an `Any?` extension (`1.isA<String>()`) is boxed before it is stored, as kotlinc
            // passes the receiver as its declared type: `iconst_1; Integer.valueOf; astore_1` (derived from kotlinc
            // output, probe `isa`, fixture `reifiedchain15u24`).
            if extension
                && let Some(declared) = callee.receiver.as_ref()
                && code::descriptor(declared).is_ok_and(|wanted| wanted == "Ljava/lang/Object;")
                && !descriptor.starts_with(['L', '['])
            {
                crate::lambda::box_value(code, &descriptor);
                descriptor = "Ljava/lang/Object;".to_owned();
            }
            // An `Array<IntArray>` receiver of an inline `Array<out T>` extension is cast to its erasure first
            // (derived from kotlinc output, `sweep y08`: `cells.any { row -> v in row }` is `checkcast [Object;`,
            // as `Array<String>` is not: `Array<String>.any` reads the field with no cast).
            if extension
                && descriptor.starts_with("[[")
                && let Some(declared) = callee.receiver.as_ref()
                && code::descriptor(declared).is_ok_and(|wanted| wanted == "[Ljava/lang/Object;")
            {
                code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
                descriptor = "[Ljava/lang/Object;".to_owned();
            }
            // A member's receiver of a subclass (`E.Rt(3).fold(..)` of `sealed class E`) is cast to the declaring class and
            // stored as it, as an extension's receiver is: the member's `this` reads that local (derived from kotlinc
            // output, probe `c1` of row 15h251d: `new E$Rt; ..; checkcast E; astore_0`).
            if !extension && let kt_front::symbols::Owner::Class(declaring) = &callee.owner {
                let wanted = declaring.internal_name();
                if descriptor.starts_with('L')
                    && descriptor != format!("L{wanted};")
                    && descriptor != "Ljava/lang/Object;"
                {
                    code.insn(Insn::Type(op::CHECKCAST, wanted.clone()));
                    descriptor = format!("L{wanted};");
                }
            }
            let slot = code.temporary(&descriptor);
            code.store(&descriptor, slot);
            // A receiver that is itself an inline call ends with a `nop`, and the expansion it feeds starts with one,
            // as kotlinc marks the boundary (`library/expand_call.rs`, `receiver_is_inline_call`; derived from kotlinc
            // output, probe `rc`: `astore_2; nop; iconst_0; istore_3` for `filterIs<R>().filterIs<R>()`).
            if let Expr::Call { function, .. } = receiver
                && function.flags.inline
                && function.name != "enumValues"
                && !crate::library::is_inline_only(facades, function)
            {
                // The receiver's own line entry (its expansion end, on this line) moves to the `nop`.
                code.line_at_return(call_line);
                code.optional_nop();
            }
            Some((slot, descriptor, code.here()))
        }
        None => None,
    };
    // The locals of an expansion inside another one are renamed once more, as kotlinc renames the
    // locals of the inlined bytecode: `this_$iv`, then `this_$iv$iv`.
    let iv = "$iv".repeat(code.frames.len() + 1);
    let mut params = HashMap::new();
    let mut values = Vec::new();
    let mut reused: Vec<(LocalId, u16, String)> = Vec::new();
    // Whether an argument wrote a line of its own, after which the call's line is on a `nop` before the
    // body, as kotlinc writes it (`StringBiDiMappings.locale`).
    let mut moved = false;
    // The virtual lines of the body, made at the first defaulted argument (`$default`'s first line).
    let mut early_lines: Option<crate::code::BodyLines> = None;
    if code.frames.is_empty() {
        code.outer_ranges_start = facades.ranges(code.file).len();
    }
    for (index, (argument, id)) in args.iter().zip(&body.parameters).enumerate() {
        // A `noinline` lambda is a value of the call, not an inlined body (kotlinc stores its object in a local).
        let noinline = callee
            .params
            .get(index)
            .is_some_and(|parameter| parameter.noinline);
        match argument {
            Argument::Value(Expr::Lambda(_)) if noinline => {
                let parameter = callee
                    .params
                    .get(index)
                    .ok_or_else(|| format!("{}: an argument has no parameter", callee.name))?;
                let descriptor = code::parameter_descriptor(parameter)?;
                let saved_call_line = code.current_call_line;
                if call_line != 0 {
                    code.current_call_line = Some(call_line);
                }
                let pushed = code::push_argument(code, facades, callee, index, argument);
                code.current_call_line = saved_call_line;
                pushed?;
                let slot = code.temporary(&descriptor);
                code.store(&descriptor, slot);
                values.push((
                    *id,
                    slot,
                    descriptor.clone(),
                    format!("{}{iv}", parameter.name),
                ));
            }
            // A bound property reference of a local (`c::code`) passed to an inline function is inlined as the
            // lambda that reads the property, as kotlinc inlines the reference's body (no class for it).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
            Argument::Value(Expr::CallableReference {
                target: kt_front::fir::CallableTarget::Property(property),
                bound: Some(receiver),
                line,
                ..
            }) if !noinline
                && matches!(receiver.as_ref(), Expr::GetLocal { .. })
                && crate::reference::is_bound_member_property(property) =>
            {
                let lambda = crate::library::bound_property_lambda(property, receiver, *line)?;
                crate::reference::number_inlined_reference(code, facades);
                let pending = code.pending_marker();
                params.insert(*id, (pending, Rc::new(lambda)));
                let _ = code.next_lambda_index(facades);
            }
            Argument::Value(Expr::Lambda(lambda)) => {
                // The lambda counter of the function numbers the inlined lambdas too, from one.
                let pending = code.pending_marker();
                params.insert(*id, (pending, Rc::clone(lambda)));
                let _ = code.next_lambda_index(facades);
            }
            // An unbound function reference passed to an inline function is inlined as the lambda that calls it, as the
            // library path does (`library::expand_call`); kotlinc inlines the reference's body, with no class for it.
            Argument::Value(Expr::CallableReference {
                target: kt_front::fir::CallableTarget::Function(function),
                bound: None,
                ty,
                line,
                ..
            }) if !noinline => {
                let lambda = crate::library::reference_lambda(function, false, None, ty, *line)?;
                for (index, id) in lambda.parameters.iter().enumerate() {
                    code.names.insert(*id, format!("p{index}"));
                }
                let pending = code.pending_marker();
                params.insert(*id, (pending, Rc::new(lambda)));
                let _ = code.next_lambda_index(facades);
            }
            // A local given for a function-typed parameter that is inlined (`match` passed on) is
            // read from its own slot: kotlinc's `genOrGetLocal` remaps the parameter to it, with no
            // temporary and no `match$iv` local.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
            Argument::Value(Expr::GetLocal { id: local, .. })
                if !noinline
                    && *local != code::STACKED
                    && code.slots.contains_key(local)
                    && !code.shared_locals.contains(local)
                    && callee.params.get(index).is_some_and(|parameter| {
                        crate::lambda::is_function_type(&parameter.ty)
                    }) =>
            {
                let (slot, descriptor) = code.slot_of(*local)?;
                reused.push((*id, slot, descriptor));
            }
            Argument::Value(value) => {
                // A value argument is evaluated once, into a temporary of the call, which the body reads.
                let parameter = callee
                    .params
                    .get(index)
                    .ok_or_else(|| format!("{}: an argument has no parameter", callee.name))?;
                // A module value class given to a type parameter of the body stays its underlying value (kotlinc
                // inlines the substituted body, see `inline_unboxed_underlying`).
                let unboxed = code::inline_unboxed_underlying(parameter, value);
                // A reified type parameter is erased in the copy, so a value class over a primitive given to it is an
                // `Object` local, boxed at its store (`register(Id(10))`: `box-impl; astore`; derived from kotlinc
                // output, probe `p33`).
                let reified_parameter = matches!(&parameter.ty, Type::Param { id, .. } if code::type_param_reified(*id));
                let primitive_unboxed = unboxed.as_deref().is_some_and(|d| !d.starts_with('L'));
                let boxed_store =
                    unboxed.is_some() && (store_boxed || (reified_parameter && primitive_unboxed));
                let descriptor = match &unboxed {
                    Some(_) if boxed_store => String::new(),
                    Some(underlying) => underlying.clone(),
                    None => code::parameter_descriptor(parameter)?,
                };
                code.inline_unboxed_argument = unboxed.is_some();
                // A reference on a line of its own has that line (its instance is read there).
                if let Expr::CallableReference { line, .. } = value
                    && *line != 0
                    && *line != call_line
                {
                    code.line(*line);
                    moved = true;
                }
                let saved_call_line = code.current_call_line;
                if call_line != 0 {
                    code.current_call_line = Some(call_line);
                }
                let pushed = code::push_argument(code, facades, callee, index, argument);
                code.current_call_line = saved_call_line;
                pushed?;
                // A value class boxed at its store is an `Object` local (`t$iv` is `Object` in kotlinc's LocalVariableTable,
                // derived from kotlinc output, probe `a2`); its box is written by `box_for` at the store.
                let descriptor = match &unboxed {
                    Some(underlying) if boxed_store => {
                        code::box_for(code, underlying, &value.ty());
                        "Ljava/lang/Object;".to_owned()
                    }
                    _ => descriptor,
                };
                // A primitive given to a type parameter that the body only passes on as the receiver of its lambda
                // (`withRecv(3) { this + 1 }`) is an `int` local: kotlinc's box at the store is removed by its
                // `RedundantBoxingMethodTransformer`, and the copies read the `int` (probe `y`, row 15u21a5a).
                let unboxed_primitive = if unboxed.is_none()
                    && !noinline
                    && matches!(&parameter.ty, Type::Param { .. })
                    && receiver_only_use(
                        &body.parameters,
                        &body.body,
                        args,
                        index,
                        result_primitive,
                    ) {
                    code.drop_box()
                } else {
                    None
                };
                let wide_box = unboxed_primitive
                    .as_deref()
                    .is_some_and(|kind| kind == "J" || kind == "D");
                let descriptor = unboxed_primitive.unwrap_or(descriptor);
                // A wide primitive is boxed in kotlinc's one-slot local until the optimizer unboxes it, which widens
                // the slot and moves the slots above it up (`wide_box_shift`): the slot is allocated one wide.
                let slot = code.temporary(if wide_box {
                    "Ljava/lang/Object;"
                } else {
                    &descriptor
                });
                code.store(&descriptor, slot);
                if wide_box {
                    code.wide_boxes.push(slot);
                }
                values.push((
                    *id,
                    slot,
                    descriptor.clone(),
                    format!("{}{iv}", parameter.name),
                ));
            }
            Argument::Default => {
                // A call with a defaulted argument inlines the function's `$default` method, whose code starts
                // on the declaration's line, at the mask check that precedes the first default value (the
                // check is folded away), after the `nop` that starts every inlined body.
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:inlineCall
                if early_lines.is_none() {
                    let (_, _, source) = callee_source(code, facades, callee);
                    let range_call_line = code
                        .frames
                        .first()
                        .map_or(call_line, |frame| frame.call_line);
                    let lines = crate::code::BodyLines::new(
                        facades.line_counter(code.file),
                        source,
                        range_call_line,
                    )
                    .with_committed(facades.ranges(code.file), code.outer_ranges_start);
                    let outer_map = code.line_map.take();
                    let outer_lines = code.body_lines.replace(lines);
                    if let Some(declaration) = callee.declaration {
                        code.optional_nop();
                        code.line(declaration.line);
                    }
                    early_lines = std::mem::replace(&mut code.body_lines, outer_lines);
                    code.line_map = outer_map;
                }
                // A defaulted parameter's value is evaluated into a temporary of the call, as a value argument is.
                let default = body
                    .defaults
                    .get(index)
                    .and_then(Option::as_ref)
                    .ok_or_else(|| format!("{}: a default argument has no value", callee.name))?;
                let parameter = callee
                    .params
                    .get(index)
                    .ok_or_else(|| format!("{}: an argument has no parameter", callee.name))?;
                let descriptor = code::parameter_descriptor(parameter)?;
                let pushed = expression(code, facades, default)?;
                if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L'))
                {
                    return Err(format!(
                        "{}: a default value does not have the type of its parameter",
                        callee.name
                    ));
                }
                let slot = code.temporary(&descriptor);
                code.store(&descriptor, slot);
                values.push((
                    *id,
                    slot,
                    descriptor.clone(),
                    format!("{}{iv}", parameter.name),
                ));
            }
            _ => {
                return Err(format!(
                    "{}: arguments of an inline function other than lambdas are not lowered yet",
                    callee.name
                ));
            }
        }
    }
    let (callee_owner, callee_file, source) = callee_source(code, facades, callee);
    // The source map records the call that the outermost expansion is made at.
    let range_call_line = code
        .frames
        .first()
        .map_or(call_line, |frame| frame.call_line);
    let counter = facades.line_counter(code.file);
    // A type argument that is a type parameter of the caller's expansion is the call's own argument.
    let resolved: Vec<Type> = type_args
        .iter()
        .map(|ty| code::substitute_reified(ty, &code.reified))
        .collect();
    let outer_reified = std::mem::replace(
        &mut code.reified,
        callee.type_params.iter().copied().zip(resolved).collect(),
    );
    if moved && call_line != 0 {
        code.line(call_line);
        code.op(op::NOP);
    }
    let slot = code.temporary("I");
    let marker_start = code.here();
    code.push_int(0);
    code.store("I", slot);
    let start = code.here();
    // The expansion's variables are the scopes from here, the marker first (its range splits around a return's copies).
    let open_base = code.open.len();
    code.name_local(&format!("$i$f${}", body.name), "I", slot, start);
    if let Some((slot, descriptor, stored)) = &receiver_slot {
        if extension && early_lines.is_some() {
            // The `$default` method's receiver is named for it (`$this$enum_u24default`), from its
            // store: the inlined `$default` code starts there.
            code.name_local(
                &format!(
                    "$this${}{iv}",
                    format!("{}$default", callee.name).replace('$', "_u24")
                ),
                descriptor,
                *slot,
                *stored,
            );
        } else if extension {
            code.name_local(
                &format!("$this${}{iv}", callee.name),
                descriptor,
                *slot,
                marker_start,
            );
        } else {
            code.name_local(&format!("this_{iv}"), descriptor, *slot, marker_start);
        }
    }
    // A value argument's local is named after its parameter, `x$iv`, from the marker to the end.
    for (_, slot, descriptor, name) in &values {
        code.name_local(name, descriptor, *slot, marker_start);
    }
    let callee_descriptor = code::function_descriptor(callee)?;
    let defaulted = early_lines.is_some();
    code.expansions += 1;
    let outer_ordinal = std::mem::take(&mut code.reference_ordinal);
    let return_label = code.new_label();
    let return_descriptor = callee_descriptor
        .rfind(')')
        .map_or_else(String::new, |close| {
            callee_descriptor[close + 1..].to_owned()
        });
    code.frames.push(crate::code::Frame {
        return_key: body.return_key,
        return_label,
        return_descriptor,
        return_generic: matches!(callee.return_type, Type::Param { .. }),
        returned_value: None,
        try_depth: code.try_frames.len(),
        open_base,
        slots: std::mem::take(&mut code.slots),
        names: std::mem::take(&mut code.names),
        types: std::mem::take(&mut code.types),
        shared_locals: std::mem::take(&mut code.shared_locals),
        // A call with a defaulted argument expands the function's `$default` method, whose copies are named so.
        callee: std::mem::replace(&mut code.callee, body.name.clone()),
        callee_defaulted: std::mem::replace(
            &mut code.callee_defaulted,
            args.iter()
                .any(|argument| matches!(argument, Argument::Default)),
        ),
        callee_descriptor: std::mem::replace(&mut code.callee_descriptor, callee_descriptor),
        callee_owner: std::mem::replace(&mut code.callee_owner, callee_owner),
        callee_file: std::mem::replace(&mut code.callee_file, callee_file),
        call_line,
        inline_this: std::mem::replace(
            &mut code.inline_this,
            receiver_slot
                .as_ref()
                .filter(|_| !extension)
                .map(|(slot, descriptor, _)| (*slot, descriptor.clone())),
        ),
        line_map: code.line_map.take(),
        body_lines: code.body_lines.replace(early_lines.unwrap_or_else(|| {
            crate::code::BodyLines::new(counter, source, range_call_line)
                .with_committed(facades.ranges(code.file), code.outer_ranges_start)
        })),
        params: std::mem::replace(&mut code.params, params),
        // Rule derived from kotlinc output (no upstream source cited): `AcceptingKt$preferred$1$1$iv`
        // inside `val selected = when ..` keeps the inline function's name, not `selected`.
        marker_local: code.marker_local.take(),
    });
    code.set_names(&body.locals);
    let value_names: Vec<String> = values.iter().map(|(_, _, _, name)| name.clone()).collect();
    for (id, slot, descriptor, _) in values {
        code.slots.insert(id, (slot, descriptor));
    }
    for (id, slot, descriptor) in reused {
        code.slots.insert(id, (slot, descriptor));
    }
    let expansions = code.expansions;
    if let (true, Some(key), Some((slot, descriptor, _))) =
        (extension, body.receiver_key, &receiver_slot)
    {
        code.inline_receivers
            .insert(key, (*slot, descriptor.clone()));
        if matches!(callee.receiver, Some(kt_front::types::Type::Param { .. })) {
            code.generic_inline_receivers.insert(key);
        }
    }
    // The body is a declaration of its own: no call of the caller is around its lambdas.
    let anchor = code.lambda_anchor.take();
    // The `$default` method's own line and the copied function's first line are two entries, even
    // of the same line (derived from kotlinc output: `Header.enum()` writes its line at the default
    // value and again at the body).
    if defaulted && !matches!(body.body, Expr::Block { .. }) {
        let first = code.map_line(body.body.line());
        code.line_forced(first);
    }
    code.user_inline_depth += 1;
    let value = inline_body(code, facades, body);
    code.user_inline_depth -= 1;
    code.lambda_anchor = anchor;
    let mut value = value?;
    // A generic body whose tail is a `try` with a `return` in it: the `return`s jump to the expansion's end with
    // their value, which keeps its own type (`returned_value`), so the tail's `V` is that value (probes `p9`, `p11`).
    if value == "V"
        && let Some(returned) = code
            .frames
            .last()
            .and_then(|frame| frame.returned_value.clone())
    {
        value = returned;
    }
    // A type parameter returned by the body whose argument is a value class kept unboxed (`pick(Sku(..), ..)`)
    // is the underlying value: the body's `if` is typed `Object` by the erasure, but its value is the `String`.
    if value == "Ljava/lang/Object;"
        && !store_boxed
        && let Type::Param { id: returned, .. } = &callee.return_type
        && let Some(underlying) =
            callee
                .params
                .iter()
                .zip(args)
                .find_map(|(parameter, argument)| match (&parameter.ty, argument) {
                    (Type::Param { id, .. }, Argument::Value(v)) if id == returned => {
                        code::inline_unboxed_underlying(parameter, v)
                    }
                    _ => None,
                })
    {
        value = underlying;
    }
    // The body's value is coerced to the function's return type inside the body, as the function's
    // own bytecode does (`LensBuilder.required$default` returns `Lens`, `composite` a `BiDiLens`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/PromisedValue.kt:materializeAt
    // A type parameter's value is already the type argument's (a reified `T`).
    if let Some(frame) = code.frames.last()
        && matches!(&body.return_type, Type::Class { .. })
        && value.starts_with('L')
        && frame.return_descriptor.starts_with('L')
        && frame.return_descriptor != value
        && frame.return_descriptor != "Ljava/lang/Object;"
    {
        let wanted = frame.return_descriptor.clone();
        code.insn(Insn::Type(
            op::CHECKCAST,
            wanted[1..wanted.len() - 1].to_owned(),
        ));
        value = wanted;
    }
    // The body's `return` becomes `nop; goto end` (`processReturns`): a return on a line of its
    // own (the closing line of an expression body spanning lines, `= wrap(\n..\n)`) keeps its
    // line on the `nop`.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
    if !matches!(body.body, Expr::Block { .. })
        && value != "V"
        && !code::is_nothing(&body.body.ty())
        && !callee
            .params
            .iter()
            .any(|parameter| crate::lambda::is_function_type(&parameter.ty) && !parameter.noinline)
    {
        let before = code.line_count();
        let mut own_nop = false;
        match &body.body {
            // A source inline call spanning lines (`BiDiMapping(\n..\n)`, the companion's `invoke`)
            // returns on its closing line, as the function's own method does.
            Expr::Call {
                function,
                line,
                end_line,
                ..
            } if facades.inline(function).is_some() && *end_line != 0 && *end_line != *line => {
                code.line(*end_line);
            }
            // A `T::class` value (`Reflection.getOrCreateKotlinClass`) returns on its own line: its
            // expression has no line of its own, so the body's line starts at the `nop`.
            // Derived from kotlinc output: `reifiedkc15r35aq3` (`kc<String>()`), `inline fun f() = String::class`.
            // `T::class.java` and calls have no such `nop`.
            Expr::ClassLiteral {
                bound: None, line, ..
            } => {
                code.line(*line);
                code.optional_nop();
                own_nop = true;
            }
            _ => code::closing_line_of(code, &body.body),
        }
        if !own_nop && code.line_count() != before {
            code.optional_nop();
        }
    }
    code.mark(return_label);
    // The receiver's and the values' locals are listed after the body's locals, as kotlinc lists them.
    let mut moved: Vec<String> = value_names;
    if let (false, Some(_)) = (extension, &receiver_slot) {
        moved.insert(0, format!("this_{iv}"));
    }
    let (after, before): (Vec<_>, Vec<_>) = std::mem::take(&mut code.open)
        .into_iter()
        .partition(|local| moved.contains(&local.name));
    code.open = before;
    code.open.extend(after);
    if let (true, Some(key)) = (extension, body.receiver_key) {
        code.inline_receivers.remove(&key);
    }
    // The end of an expansion with a lambda parameter is a `nop` on the body's last line; one with a nested
    // expansion has the `nop` too. One without either has none, and the value is read again on the line of
    // the call.
    let with_lambda = callee
        .params
        .iter()
        .any(|parameter| crate::lambda::is_function_type(&parameter.ty) && !parameter.noinline);
    let nested = code.expansions != expansions;
    // A value body ends with its `nop` only when its last expression is a lambda's call: a body that ends with
    // another operation does not, as kotlinc has it.
    let unit = matches!(&body.return_type, kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Unit");
    let tail = inline_tail(&body.body);
    // A user inline function with a lambda parameter whose body is a `when` ends with the same `nop` on the
    // body's closing line, before the return (`inline fun <T, R> O<T>.map(f: (T) -> R) = when (this) { .. }`
    // called in a `return`, Kotlin's `Parser.run` in sweep `e38`). An `if` body (`if (this is S) .. else ..`) has none.
    // Derived from kotlinc output: probe `p2` (`m1`, `m6`, `n3` have the `nop`, `m2` and `m5` do not).
    // A `when` of a type parameter the call substitutes by `Unit` is a `Unit` value with no `nop` at its end (probe `b4`).
    let ends_with_when = with_lambda
        && matches!(body.body, Expr::When { .. })
        && unit_when_value(code, body, &body.body).is_none();
    let ends_with_lambda = unit || tail_is_lambda_call(&body.body) || ends_with_when;
    let ends_with_inline = tail
        .is_some_and(|tail| matches!(tail, Expr::Call { function, .. } if function.flags.inline));
    // A `Unit` body without a lambda parameter ends with the same `nop`, on its closing line; the call's
    // line is not written again after it (derived from kotlinc output: `fun cond(x: Int) { println(x) }`
    // called as a statement, probes `m7`, `r11`, `m5`, `m6`, `m8`, `r14`).
    let unit_nop = !with_lambda && unit && ends_with_lambda;
    if (with_lambda || unit) && ends_with_lambda {
        // A `when` body's `nop` is on the `when`'s closing line (`}`), not the function's first line.
        let closing = match &body.body {
            Expr::When { end_line, .. } if ends_with_when => *end_line,
            // A block body that ends with `return f()` (a lambda call) writes its `nop` on the `return`'s line, not
            // the closing brace's (derived from kotlinc output, probes `p5` and `p7`: `ldc; nop; areturn` with the
            // `nop` at the `return`'s output line; a `return x` or `val r = f(); return r` has no `nop`).
            Expr::Block { statements, .. }
                if !unit && ends_with_lambda && tail_is_lambda_call(&body.body) =>
            {
                match statements.last() {
                    Some(Statement::Expr(Expr::Return { line, .. })) => *line,
                    _ => body.end_line,
                }
            }
            _ => body.end_line,
        };
        let end_line = code.map_line(closing);
        code.line_end_nop(end_line);
        // A lambda with a nested inline call with jumps, whose value is cast after a `null` merge, ends with a
        // second `nop` (`g2 { p.pick(bindings) }`): kotlinc writes no line before that cast.
        // Derived from kotlinc output: `runinl15s1i` (function `v4`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
        if nested && code.cast_of_null_merge() {
            code.drop_lines_before_last_cast();
            code.op(op::NOP);
        }
    } else if nested && (ends_with_lambda || ends_with_inline) {
        code.op(op::NOP);
    }
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
    code.line_reset_at = Some(code.line_count());
    let frame = code
        .frames
        .pop()
        .expect("the frame of the expansion is pushed");
    code.slots = frame.slots;
    code.names = frame.names;
    code.types = frame.types;
    code.shared_locals = frame.shared_locals;
    code.callee = frame.callee;
    code.callee_defaulted = frame.callee_defaulted;
    code.callee_descriptor = frame.callee_descriptor;
    code.callee_owner = frame.callee_owner;
    code.callee_file = frame.callee_file;
    code.marker_local = frame.marker_local;
    code.inline_this = frame.inline_this;
    code.line_map = frame.line_map;
    if let Some(body) = std::mem::replace(&mut code.body_lines, frame.body_lines) {
        facades.commit_runs(code.file, body.call_line, &body.into_runs());
    }
    for name in std::mem::take(&mut code.inlined_names) {
        facades.note_inlined_reference(&code.owner, &name);
    }
    // A reified type argument's class is named by the caller's code (its `ldc`/`checkcast` are the caller's
    // substitution), so the caller lists its `InnerClasses` entry (derived from kotlinc output, probe `inner2`:
    // `nameOf<Outer.In>()` lists `Outer$In` in the caller's class).
    for name in std::mem::take(&mut code.reified_names) {
        facades.note_source_reference(&code.owner, &name);
    }
    code.params = frame.params;
    code.reified = outer_reified;
    code.reference_ordinal = outer_ordinal;
    if !with_lambda && !defer_call_line && !unit_nop && !array_init_call {
        code.line_again(call_line);
    }
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
    code.source_reset_at = (with_lambda && !unit).then(|| code.line_count());
    let end = code.here();
    code.close_scope(scope, end);
    Ok(value)
}

/// The class that an inline function's code is in, its file, and the id of that file in the
/// caller's source map.
fn callee_source(
    code: &Code<'_>,
    facades: &Module<'_>,
    callee: &FunctionSymbol<'_>,
) -> (String, usize, u32) {
    let callee_owner = match &callee.owner {
        kt_front::symbols::Owner::Class(declaring) => declaring.internal_name(),
        _ => match &callee.origin {
            kt_front::symbols::Origin::Source { file } => facades.facade_of(*file).to_owned(),
            _ => code.owner.clone(),
        },
    };
    let callee_file = match &callee.origin {
        kt_front::symbols::Origin::Source { file } => *file,
        _ => code.file,
    };
    // A callee of another class than the one being lowered (a member of a class, or a top-level function of
    // another facade of the same file) is a source of its own in that class's source map, as kotlinc has it.
    // Derived from kotlinc output: probe `smapcross15u41i5b2` (`Box.get` inlines `MainKt.guard`: `+ 2 main.kt MainKt`).
    let source = if callee_owner != code.owner {
        let name = facades.file_name(callee_file);
        facades.source_id(code.file, &name, &callee_owner)
    } else {
        1
    };
    (callee_owner, callee_file, source)
}

/// The platform check of an inlined body's value returned for a non-null type: `dup; ldc "getName(...)";
/// checkNotNullExpressionValue`, as the function's own method checks it (`facade.rs`).
/// Derived from kotlinc output (probe `p2`: `inline fun <reified E : Any> nameOf(): String = E::class.java.name`
/// inlined at `nameOf<Logout>()` is `invokevirtual getName; dup; ldc "getName(...)"; checkNotNullExpressionValue; astore_0`).
fn check_platform_value(code: &mut Code<'_>, value: &Expr<'_>, pushed: &str, return_type: &Type) {
    if !(pushed.starts_with('L') || pushed.starts_with('['))
        || !matches!(return_type, Type::Class { .. })
        || code::is_nullable(return_type)
        || code::is_nothing(&value.ty())
    {
        return;
    }
    let Some(text) = code::platform_text(value) else {
        return;
    };
    code.op(op::DUP);
    code.insn(Insn::Ldc(Constant::String(text)));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "checkNotNullExpressionValue".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
        false,
    ));
}

/// The body of an inline function: its statements, and for a value its last expression.
fn inline_body<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &crate::module::InlineBody<'a>,
) -> Result<String, String> {
    let Expr::Block { statements, .. } = &body.body else {
        // A call on a constructor call of an earlier line (`BiDiLensSpec(..)\n.required(..)`) starts
        // with the constructor's line: kotlinc marks the call's line after its receiver, so the
        // call's line takes its virtual line after the receiver's (`422,5:111`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFunctionAccess
        let receiver_first = matches!(&body.body, Expr::Call { dispatch, extension, line, .. }
        if dispatch.as_deref().or(extension.as_deref()).is_some_and(|receiver| {
            matches!(receiver, Expr::New { .. }) && receiver.line() != 0 && receiver.line() < *line
        }));
        // A `T::class` value has no line of its own: its line starts at the `nop` after it.
        if !receiver_first && !is_class_value(&body.body) {
            code.line(body.body.line());
        }
        code.lambda_tail = tail_is_lambda_call(&body.body);
        let descriptor = match unit_when_value(code, body, &body.body) {
            Some(lowered) => expression(code, facades, &lowered),
            None => expression(code, facades, &body.body),
        };
        code.lambda_tail = false;
        if let Ok(pushed) = &descriptor {
            check_platform_value(code, &body.body, pushed, &body.return_type);
        }
        return descriptor;
    };
    let unit = matches!(&body.return_type, kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Unit");
    if unit {
        block_statements(code, facades, statements)?;
        return Ok("V".to_owned());
    }
    // A last `return` of the body is its value, as the expansion's value is left on the stack.
    let explicit_return = matches!(
        statements.last(),
        Some(Statement::Expr(Expr::Return { value: Some(_), .. }))
    );
    if ends_unreachable(statements) {
        return lower_unreachable_end(code, facades, statements);
    }
    let value = match statements.split_last() {
        Some((
            Statement::Expr(Expr::Return {
                value: Some(value), ..
            }),
            rest,
        )) => (value.as_ref(), rest),
        Some((Statement::Expr(value), rest)) => (value, rest),
        _ => {
            return Err(
                "an inline function that returns a value needs a value as its last statement"
                    .to_owned(),
            );
        }
    };
    let (value, rest) = value;
    block_statements(code, facades, rest)?;
    // A `T::class` value returns on its own line, after its `nop` (`inline_body`'s expression form).
    let class_value = is_class_value(value);
    if !class_value {
        code.line(value.line());
    }
    code.lambda_tail = tail_is_lambda_call(&body.body);
    let descriptor = match unit_when_value(code, body, value) {
        Some(lowered) => expression(code, facades, &lowered),
        None => expression(code, facades, value),
    };
    code.lambda_tail = false;
    if let Ok(pushed) = &descriptor {
        check_platform_value(code, value, pushed, &body.return_type);
    }
    if class_value && descriptor.is_ok() {
        code.line(value.line());
        code.optional_nop();
    }
    // A `return` of the body is `nop; goto end` (`processReturns`); the `goto` to the end is elided
    // when it is the last instruction, and the `nop` stays before the join (`return when (T::class) {..}`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
    // A `when` value's `nop` is on the `when`'s closing line, as the lambda's `when` body has it.
    if explicit_return
        && descriptor.is_ok()
        && let Expr::When { end_line, .. } = value
        && *end_line != 0
    {
        let end = code.map_line(*end_line);
        code.line_end_nop(end);
    }
    descriptor
}

/// Whether the body's last statement never completes: a `while (true)` (checked for a `break` after it is lowered),
/// or a `throw`. Such a body has no value of its own; its `return`s carry the value.
fn ends_unreachable(statements: &[Statement<'_>]) -> bool {
    match statements.last() {
        Some(Statement::Expr(Expr::Throw { .. })) => true,
        Some(Statement::While { condition, .. }) => matches!(
            condition,
            Expr::Const {
                value: kt_front::fir::Constant::Boolean(true),
                ..
            }
        ),
        _ => false,
    }
}

/// A body whose end is unreachable (`ends_unreachable`): its statements are lowered, and the value of the expansion
/// is the value of its `return`s, which jump to the expansion's end with it (`Frame::return_label`, as kotlinc's
/// `processReturns` has them). A generic body's value is the type of the `return`s' value (`Frame::returned_value`).
/// Derived from kotlinc output: probes `a` (`loopy`, `println(loopy())`) and `b` (`retry`, generic).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
fn lower_unreachable_end<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    statements: &[Statement<'a>],
) -> Result<String, String> {
    let loop_key = match statements.last() {
        Some(Statement::While { loop_key, .. }) => Some(*loop_key),
        _ => None,
    };
    let returns = code.returns;
    // The `goto`s of the returns to the expansion's end are kept when the body tests a condition (see
    // `Code::keep_gotos_if_branched`).
    let end = code
        .frames
        .last()
        .expect("an inline body is lowered inside its expansion's frame")
        .return_label;
    let start = code.insn_count();
    block_statements(code, facades, statements)?;
    code.keep_gotos_if_branched(start, end);
    if let Some(key) = loop_key {
        let (_, break_label) = code.loop_labels(key)?;
        if code.jumps_to(break_label) {
            return Err(
                "an inline function that returns a value needs a value as its last statement"
                    .to_owned(),
            );
        }
    }
    if code.returns == returns {
        return Err(
            "an inline function that returns a value needs a value as its last statement"
                .to_owned(),
        );
    }
    let frame = code
        .frames
        .last()
        .expect("an inline body is lowered inside its expansion's frame");
    Ok(frame
        .returned_value
        .clone()
        .unwrap_or_else(|| frame.return_descriptor.clone()))
}

/// A `when` value of a type parameter that the call substitutes by `Unit` (`fun <T> pick(..): T = when (c) { .. }`
/// called with `Unit` lambdas): each branch's `void` call pushes the `Unit` object, as the expansion's value is typed
/// `Unit`. Derived from kotlinc output, probes `b4` (`val u = pick(..)`) and `b1v1` (a statement).
fn unit_when_value<'a>(
    code: &Code<'a>,
    body: &crate::module::InlineBody<'a>,
    value: &Expr<'a>,
) -> Option<Expr<'a>> {
    if !matches!(value, Expr::When { .. })
        || !matches!(&body.return_type, kt_front::types::Type::Param { .. })
    {
        return None;
    }
    let unit = code::substitute_reified(&body.return_type, &code.reified);
    if !matches!(&unit, kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")
    {
        return None;
    }
    let mut lowered = value.clone();
    if let Expr::When { ty, .. } = &mut lowered {
        *ty = unit;
    }
    Some(lowered)
}

/// A `T::class` value: a `KClass` through `Reflection.getOrCreateKotlinClass`, not a `T::class.java`.
fn is_class_value(value: &Expr<'_>) -> bool {
    matches!(value, Expr::ClassLiteral { bound: None, .. })
}

/// The suffix of an inline lambda's marker, numbered once per lambda (`Code::lambda_markers`).
fn lambda_marker(
    code: &mut Code<'_>,
    lambda_key: usize,
    pending: &crate::code::PendingMarker,
) -> String {
    if let Some(suffix) = code.lambda_markers.get(&lambda_key) {
        return suffix.clone();
    }
    let (suffix, _) = code.number_marker(pending);
    code.lambda_markers.insert(lambda_key, suffix.clone());
    suffix
}

/// A call of a lambda parameter of the inline function being expanded: the lambda's body in the
/// caller's frame, with its marker local, and two `nop`s, the second on the line of the call.
pub fn invoke_lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    pending: crate::code::PendingMarker,
    lambda: &Lambda<'a>,
    args: &[Argument<'a>],
    invoke_line: u32,
) -> Result<String, String> {
    if !matches!(&lambda.ty, kt_front::types::Type::Class { id, .. } if id.relative.starts_with("Function"))
    {
        return Err("a lambda that is not a function type is not lowered yet".to_owned());
    }
    // An argument lambda that captures a local of its caller, inlined in a lambda's body (the copy of a reified
    // function's lambda, `subscribe<Logout> { online.remove(it.user) }`), needs a field of the copy that is not
    // written yet: the local's id is read as the copy's own (row 15u37i).
    // A copy of an inline function takes the locals that its lambda parameter's lambda captures, as fields
    // (`$online$inlined`, reference.rs:build_lambda_class); any other lambda body does not, and is refused.
    if code.is_lambda
        && lambda.captures.iter().any(|capture| {
            matches!(capture, Capture::Local { id, .. } if !code.captured_fields.contains_key(id))
        })
    {
        return Err(
            "a lambda that captures a local, inlined in a lambda body, is not lowered yet (row 15u37i)".to_owned(),
        );
    }
    let call_virtual = code.map_line(invoke_line);
    let tail = std::mem::take(&mut code.lambda_tail);
    // A lambda called in a method's top level takes its number after its arguments (below); one called in a loop or
    // another lambda's body takes it before them, as `match(qr.range, by(o))` in `forEach` (`accepting15s8b`).
    let lambda_key = std::ptr::from_ref(lambda) as usize;
    // The call is at the top level when the lambda was inlined at the top level and no lambda body or marker local
    // encloses the call (`Code::pending_marker`); the callee's own frame does not count.
    let call_top = pending.top && code.marker_scope.is_empty() && code.marker_local.is_none();
    let early_suffix = (!call_top).then(|| lambda_marker(code, lambda_key, &pending));
    // The arguments are read in the inline function's frame, and stored in the lambda's parameters' slots
    // before the lambda's marker, as kotlinc stores them.
    let mut stored_arguments: Vec<(LocalId, String, u16, usize)> = Vec::new();
    // The receiver of a lambda with a receiver is its first argument: it is evaluated and stored before the
    // lambda's marker, as kotlinc stores it (`fun String.app(f: String.() -> Unit) { f() }`: `aload_0; astore_2`
    // then the lambda's `iconst_0; istore_3`; derived from kotlinc output).
    let mut receiver_slot: Option<(u16, String, usize)> = None;
    if lambda.receiver.is_some() {
        let (first, _) = args
            .split_first()
            .ok_or_else(|| "a lambda with a receiver takes its receiver first".to_owned())?;
        let Argument::Value(value) = first else {
            return Err("a receiver of an inlined lambda must be a value".to_owned());
        };
        let mut descriptor = expression(code, facades, value)?;
        // The receiver of a lambda of a generic receiver (`T.() -> Unit` with `T := List<Int>`) is named and
        // declared with the lambda's receiver class, while its value is the copy's erased `this`: kotlinc stores
        // it with no `checkcast` (derived from kotlinc output, probe `p1`: `$this$main$lambda$0` is `Ljava/util/List;`).
        if descriptor == "Ljava/lang/Object;"
            && let Some(ty) = lambda.receiver.as_ref()
            && let Ok(wanted) = code::descriptor(ty)
            && wanted.starts_with('L')
        {
            descriptor = wanted;
        }
        let slot = code.temporary(&descriptor);
        code.store(&descriptor, slot);
        receiver_slot = Some((slot, descriptor, code.here()));
    }
    let scope = code.open_scope();
    if lambda.receiver.is_none() {
        let (parameter_types, _) = crate::lambda::function_types(&lambda.ty)?;
        // Every argument is evaluated onto the operand stack first, and stays there while the later
        // arguments are lowered: an inline call among them spills the earlier ones (as `lambda::invoke`
        // does for a function value's arguments). They are stored into the parameters' slots afterwards,
        // the last argument first (derived from kotlinc output: `match(qr.range, by(o))` keeps `qr.range`
        // on the stack while `by` runs, then stores `o` before `r`).
        let operands_before = code.operands.len();
        let mut evaluated: Vec<(usize, String)> = Vec::new();
        for (index, argument) in args.iter().enumerate().take(lambda.parameters.len()) {
            let Argument::Value(value) = argument else {
                code.operands.truncate(operands_before);
                return Err(
                    "a default or vararg argument of a lambda is not lowered yet".to_owned(),
                );
            };
            let mut descriptor = match expression(code, facades, value) {
                Ok(descriptor) => descriptor,
                Err(error) => {
                    code.operands.truncate(operands_before);
                    return Err(error);
                }
            };
            // A value of a type parameter (`Object`) given to a lambda parameter of a primitive type (`it: Double`
            // when `T := Double`) is unboxed as it is pushed, `checkcast Number; doubleValue` (derived from kotlinc
            // output, probe `inv`: an inline `f(x)` with `f: (T) -> R`, `T := Double`).
            if descriptor == "Ljava/lang/Object;"
                && let Some(wanted) = parameter_types.get(index)
                && let Ok(wanted) = code::descriptor(wanted)
                && wanted.len() == 1
                && wanted != "V"
            {
                descriptor = crate::lambda::unbox_result(code, &wanted)?;
            }
            code.operands.push(descriptor.clone());
            evaluated.push((index, descriptor));
        }
        code.operands.truncate(operands_before);
        let slots: Vec<u16> = evaluated
            .iter()
            .map(|(_, descriptor)| code.temporary(descriptor))
            .collect();
        for ((index, mut descriptor), slot) in evaluated.into_iter().zip(slots).rev() {
            // A generic argument is cast to the lambda's parameter type when it is stored, as kotlinc casts it.
            if descriptor == "Ljava/lang/Object;"
                && let Some(wanted) = parameter_types.get(index)
                && let Ok(wanted) = code::descriptor(wanted)
                && wanted.starts_with('L')
                && wanted != "Ljava/lang/Object;"
            {
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    wanted[1..wanted.len() - 1].to_owned(),
                ));
                descriptor = wanted;
            } else if let Some(wanted) = parameter_types.get(index).and_then(|ty| match ty {
                // A reified parameter's class is its type argument's (`if (e is E) l(e)`, `E := Logout`).
                Type::Param { id, .. } => code
                    .reified
                    .iter()
                    .find(|(param, _)| param == id)
                    .and_then(|(_, argument)| code::descriptor(argument).ok()),
                _ => code::descriptor(ty).ok(),
            }) && wanted.starts_with('L')
                && wanted != "Ljava/lang/Object;"
                && descriptor.starts_with('L')
                && descriptor != wanted
            {
                // A value of a superclass stored into a parameter of its subclass (a smart cast of `e` by `if (e is E)`,
                // `e: Event` for `Logout`) is cast to the parameter's class (derived from kotlinc output, probe `m6`:
                // `aload_1; checkcast Logout; astore_2`).
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    wanted[1..wanted.len() - 1].to_owned(),
                ));
                descriptor = wanted;
            }
            code.store(&descriptor, slot);
            let start = code.here();
            stored_arguments.push((lambda.parameters[index], descriptor, slot, start));
        }
        stored_arguments.reverse();
    }
    // In a copy, the captured locals of the lambda are its fields: the copy's own locals are numbered in the
    // inline function's ids, which those of the caller share, so the copy's slots of these ids are hidden while
    // the lambda's body is lowered (derived from kotlinc output, `subscribecap15u37i`).
    let hidden: Vec<(LocalId, (u16, String))> = if code.is_lambda && code.frames.is_empty() {
        lambda
            .captures
            .iter()
            .filter_map(|capture| match capture {
                Capture::Local { id, .. } if code.captured_fields.contains_key(id) => Some(*id),
                _ => None,
            })
            .filter_map(|id| code.slots.remove(&id).map(|slot| (id, slot)))
            .collect()
    } else {
        Vec::new()
    };
    code.swap_with_caller();
    // The lambda's body is a declaration of its own: no call is around its lambdas.
    let anchor = code.lambda_anchor.take();
    // The values under the lambda's call are spilled, the top first, while its body runs. Their slots are
    // offsets that `Code::finish` numbers after the method's locals, as kotlinc's `FixStackMethodTransformer`
    // does, so the spill takes no slot while the body's locals are numbered.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/FixStackMethodTransformer.kt:transform
    let below = code.operands.clone();
    // The marker of a top-level call is numbered after the arguments, so that an inline lambda among them
    // (`g(f(x))`: `f` is `$1`, `g` is `$2`) takes its number first (derived from kotlinc output, probe `p1`).
    // A lambda that the body calls twice keeps its marker's name in both copies, as the library path does.
    let marker_suffix = match early_suffix {
        Some(suffix) => suffix,
        None => lambda_marker(code, lambda_key, &pending),
    };
    let marker = format!("$i$a$-{}-{marker_suffix}", code.callee);
    // The marker's slot comes before the spill slots, which are numbered from the bottom of the stack up
    // and stored from the top (derived from kotlinc output: `whensubj15s1`: marker 23, `match` 24, `r` 25).
    let slot = code.marker_temporary();
    let width = |descriptor: &String| {
        if matches!(descriptor.as_str(), "J" | "D") {
            2u16
        } else {
            1
        }
    };
    // The spill slots are offsets, numbered from the bottom of the stack up.
    let mut offset = 0u16;
    let slots: Vec<u16> = below
        .iter()
        .map(|descriptor| {
            let slot = offset;
            offset += width(descriptor);
            slot
        })
        .collect();
    let spill_width = offset;
    // Stored from the top of the stack down.
    let spills: Vec<(u16, String)> = slots
        .into_iter()
        .zip(below.iter())
        .rev()
        .map(|(slot, descriptor)| (slot, descriptor.clone()))
        .collect();
    for (slot, descriptor) in &spills {
        let index = code.insn_count();
        code.store(descriptor, 0);
        code.spill_sites.push((index, *slot));
    }
    let parameter_start = code.here();
    code.note_marker(slot);
    code.push_int(0);
    code.store("I", slot);
    let start = code.here();
    code.name_local(&marker, "I", slot, start);
    // The receiver of a lambda with a receiver is bound for the lambda's `this` (stored before its marker, see above).
    let receiver = lambda.receiver.is_some();
    if let Some((slot, descriptor, start)) = receiver_slot {
        // The lambda's receiver is named for the lambda, `$this$<function>$lambda$<n>` (kotlinc's LVT of the copy:
        // `$this$main_u24lambda_u240` for the first lambda of `main`, whose marker is `$i$a$-app-...$main$1`). Derived
        // from kotlinc output for a lambda of a top-level function; other lambdas are refused (row 15u21a3).
        // The number is the lambda's source-order ordinal in the function (`lambda_ordinal`, counted over every lambda
        // of it, `map`'s included: `$lambda$1` for the second lambda of `main`, whose marker is `$pct$2`); the marker's
        // number is the fallback.
        // In a lambda's body (row 15u21a5), the lambda's method is `function_name` and the number is the lambda's
        // ordinal in that body, inline lambdas included: `$this$main$lambda$0$0` (probe `q1`), `$this$main$lambda$0$1`
        // after a `map` lambda (probe `q3`). Derived from kotlinc output.
        let ordinal = lambda.lambda_ordinal.or_else(|| {
            (!code.is_lambda).then_some(())?;
            marker_suffix
                .rsplit('$')
                .next()
                .and_then(|tail| tail.parse::<u32>().ok())
                .filter(|number| *number >= 1)
                .map(|number| number - 1)
        });
        match ordinal {
            Some(ordinal)
                if code.lambda_scope.is_empty() && code.is_lambda && !code.suspend_state =>
            {
                let base = format!("{}${}", code.function_name, ordinal);
                code.name_local(
                    &format!("$this${}", base.replace('$', "_u24")),
                    &descriptor,
                    slot,
                    start,
                );
            }
            Some(ordinal) if code.lambda_scope.is_empty() => {
                // In a member of a value class the method is its `-impl` JVM name, with `_` (`doubled_impl$lambda$0`;
                // derived from kotlinc output, probe `target/probe-15u39e7/p2`).
                let method = code
                    .value_member_lambda_base
                    .clone()
                    .unwrap_or_else(|| code.function_name.clone());
                let base = format!("{method}$lambda${ordinal}");
                code.name_local(
                    &format!("$this${}", base.replace('$', "_u24")),
                    &descriptor,
                    slot,
                    start,
                );
            }
            _ => {
                return Err(
                    "a receiver lambda called in an inline function body inside a lambda is not lowered yet (row 15u21a5)"
                        .to_owned(),
                );
            }
        }
        code.inline_receivers.insert(lambda.key, (slot, descriptor));
    }
    for (id, descriptor, slot, _) in &stored_arguments {
        code.declare_at(*id, descriptor, *slot, parameter_start);
    }
    let outer_local = code.marker_local.take();
    // The lambda's body numbers its markers within the lambda's name without the `$iv` of its inlining.
    code.marker_scope
        .push(marker_suffix.trim_end_matches("$iv").to_owned());
    let (_, lambda_return) = crate::lambda::function_types(&lambda.ty)?;
    let unit = matches!(&lambda_return, kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Unit");
    // In a copy of an inline function's lambda, the body's lines are the caller's: they map through the copy's
    // caller lines while the body is lowered.
    let copied = code.copied_lines.is_some();
    if copied {
        std::mem::swap(&mut code.body_lines, &mut code.copied_lines);
    }
    // A `return@label` of the lambda leaves its body with its value, to the end of the body (as the library's
    // inlined lambdas do, `library::inline_lambda_body`). Its descriptor is the lambda's result.
    let lambda_label = code.new_label();
    let lambda_result = if unit {
        "V".to_owned()
    } else {
        code::descriptor(&lambda_return).unwrap_or_else(|_| "Ljava/lang/Object;".to_owned())
    };
    code.lambda_returns.push((
        lambda.key,
        lambda_label,
        lambda_result.clone(),
        false,
        code.try_frames.len(),
    ));
    let value = if unit {
        lower_discarded(code, facades, &lambda.body).map(|()| "V".to_owned())
    } else {
        lower_value(code, facades, &lambda.body)
    };
    let (_, _, _, returned_to, _) = code
        .lambda_returns
        .pop()
        .expect("the lambda's return target is pushed");
    // The end line of a copy's lambda with no value maps through the body's lines while they are swapped in, as
    // its first line does (derived from kotlinc output, sweep `s15u37i`: `line 23: 49`, where line 17 maps to 23).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SourceMapper.kt:mapLineNumber
    let lambda_end = match lambda.body.as_ref() {
        Expr::Block { end_line, .. } => *end_line,
        _ => lambda.line,
    };
    let end_virt =
        (copied && value.as_ref().is_ok_and(|v| v == "V")).then(|| code.map_line(lambda_end));
    if copied {
        std::mem::swap(&mut code.body_lines, &mut code.copied_lines);
    }
    code.marker_scope.pop();
    code.marker_local = outer_local;
    let mut value = value?;
    // A lambda whose Kotlin return type is primitive (`{ it.second }` with `Int`) unboxes its value inside
    // its own body: kotlinc's `it` local covers the unboxing (`getSecond; checkcast Number; intValue`), so
    // the scope ends after it. Derived from kotlinc output (fixture lamunbox15s1f); no upstream line cited.
    if !unit && value == "Ljava/lang/Object;" {
        let wanted = code::descriptor(&lambda_return)?;
        if matches!(wanted.as_str(), "I" | "Z" | "C" | "J" | "D" | "F") {
            value = crate::lambda::unbox_result(code, &wanted)?;
        } else if wanted.starts_with('L') && wanted != "Ljava/lang/Object;" {
            // A class return type (`{ it.first }` returning `String`) casts the erased value inside
            // the body, as the lambda's function materializes its return value at its type
            // (derived from kotlinc output: `prefname15s1e`, `lamcast15s1e`).
            code.insn(Insn::Type(
                op::CHECKCAST,
                wanted[1..wanted.len() - 1].to_owned(),
            ));
            value = wanted;
        }
    }
    if returned_to {
        // A `return@label` of a `Unit` lambda of a user inline function is not lowered yet (row 15u35h3).
        if unit {
            return Err(format!(
                "a return@label of an inlined Unit lambda of {} is not lowered yet (row 15u35h3, line {})",
                code.callee, lambda.line
            ));
        }
        if value != lambda_result {
            return Err(format!(
                "a return@label of an inlined lambda of {lambda_result} with a value of {value} is not lowered yet (row 15u35h3, line {})",
                lambda.line
            ));
        }
        code.mark(lambda_label);
    }
    if receiver {
        code.inline_receivers.remove(&lambda.key);
    }
    if value != "V" {
        // A value lambda whose last expression is an inline call (`"abc".uppercase()`) ends with a `nop` on its
        // end line, before the value is stored or passed on (derived from kotlinc output, sweep `a21`: `withLogger`
        // `log(action())` writes `line 7; nop; astore_1`; probe `v1`, `show2 { "q".uppercase() }`).
        let value_ends_inline = inline_tail(&lambda.body).is_some_and(
            |tail| matches!(tail, Expr::Call { function, .. } if function.flags.inline),
        );
        if !returned_to && value_ends_inline && !copied {
            code.line_forced(end_virt.unwrap_or(lambda_end));
            code.op(op::NOP);
        }
        let middle = code.here();
        code.close_lambda_scope(scope, middle, parameter_start);
        // The call's line is written after the spilled values are reloaded, as kotlinc has it.
        if spills.is_empty() && !tail {
            code.line_forced(call_virtual);
        }
        // One spilled reference under a reference result: the value is reloaded under the result with a
        // `swap`, and no temporary holds the result (kotlinc's `restoreStackWithReturnValue`, as
        // `library::reload_spills` does).
        let swap_back = spills.len() == 1
            && value.starts_with(['L', '['])
            && spills[0].1.starts_with(['L', '[']);
        if swap_back {
            let (slot, descriptor) = &spills[0];
            let index = code.insn_count();
            code.load(descriptor, 0);
            code.spill_sites.push((index, *slot));
            code.op(op::SWAP);
            if !tail {
                code.line_forced(call_virtual);
            }
        } else if !spills.is_empty() {
            // The result is kept in the slot after the spilled values while they are reloaded.
            let result_slot = spill_width;
            let index = code.insn_count();
            code.store(&value, 0);
            code.spill_sites.push((index, result_slot));
            for (slot, descriptor) in spills.iter().rev() {
                let index = code.insn_count();
                code.load(descriptor, 0);
                code.spill_sites.push((index, *slot));
            }
            let index = code.insn_count();
            code.load(&value, 0);
            code.spill_sites.push((index, result_slot));
            if !tail {
                code.line_forced(call_virtual);
            }
        }
        code.swap_with_caller();
        code.slots.extend(hidden);
        code.lambda_anchor = anchor;
        return Ok(value);
    }
    // A lambda with a `return@label` ends at its value, which the jumps reach: kotlinc writes no `nop` there
    // (derived from kotlinc output, `inlinelabel15u35h3`).
    // A lambda whose body value is discarded (`{ online.remove(it.user) }` for a `Unit` lambda) has no `nop` on
    // its end line. A copy of an inline function's lambda (`copied`) has none on the call's line, and on its end
    // line only when its last expression is an inline call (`println`, an `@InlineOnly` expansion): a call of a
    // function of the program ends the copy's `invoke` with no `nop` (`ledger.on(it)`). Derived from kotlinc
    // output: probes `p3`, `p5` (copies 1-4), `p4` (`m7`, a plain expansion with a discarded value), sweep `a31`.
    // An increment as the tail (`{ counter++ }`, row 15u35h) has an `Int` value that the `Unit` lambda discards, and
    // kotlinc still writes the end `nop`: `iload; iconst_1; iadd; putfield; nop; nop` (probes `pinc`, `pmix` f1/f4).
    let increment_tail = matches!(
        inline_tail(&lambda.body),
        Some(Expr::IncDec { .. } | Expr::SafeIncDec { .. })
    );
    let discarded = !unit_body(&lambda.body) && !increment_tail;
    let ends_inline = inline_tail(&lambda.body)
        .is_some_and(|tail| matches!(tail, Expr::Call { function, .. } if function.flags.inline))
        || tail_is_lambda_call(&lambda.body);
    // A lambda whose last expression calls a function of the program (`{ it.show("a") }`, `{ top(it) }`) has no
    // `nop` on its end line: the enclosing body's `nop` (`return this` after the call) is the only one.
    // Derived from kotlinc output: probes `v1`, `v10`, `v11` (one `nop`, on the `return` line), against `v7`,
    // `v5` (`println`, a library call, two `nop`s).
    let program_tail = inline_tail(&lambda.body).is_some_and(|tail| {
        matches!(tail, Expr::Call { function, .. }
            if matches!(function.origin, kt_front::symbols::Origin::Source { .. }))
    });
    if !returned_to && !discarded && (!copied || ends_inline) && !program_tail {
        code.line_forced(end_virt.unwrap_or(lambda_end));
        code.op(op::NOP);
    }
    let middle = code.here();
    code.close_lambda_scope(scope, middle, parameter_start);
    code.line_forced(call_virtual);
    if !returned_to && !copied {
        code.op(op::NOP);
    }
    code.swap_with_caller();
    code.slots.extend(hidden);
    code.lambda_anchor = anchor;
    Ok(value)
}

/// The last expression of an inline body: the value that it returns.
pub(crate) fn inline_tail<'b, 'a>(body: &'b Expr<'a>) -> Option<&'b Expr<'a>> {
    match body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(Expr::Return {
                value: Some(value), ..
            })) => Some(value.as_ref()),
            Some(Statement::Expr(value)) => Some(value),
            _ => None,
        },
        other => Some(other),
    }
}

/// Whether an inline body's value is one of the locals (the parameter itself, or a branch of an `if` or a `return`).
fn returns_local(expr: &Expr<'_>, locals: &[LocalId]) -> bool {
    match expr {
        Expr::GetLocal { id, .. } => locals.contains(id),
        Expr::If {
            then,
            otherwise: Some(otherwise),
            ..
        } => returns_local(then, locals) || returns_local(otherwise, locals),
        Expr::Return {
            value: Some(value), ..
        } => returns_local(value, locals),
        Expr::Block { .. } => inline_tail(expr).is_some_and(|tail| returns_local(tail, locals)),
        _ => false,
    }
}

/// Whether a value is a call of a user inline function whose value is a primitive (`Int`, `Long`, ...): the value is
/// consumed as the primitive where its consumer is primitive (`inline_result_primitive`, row 15u21a5aa).
pub(crate) fn is_primitive_inline_call(value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, .. } if function.flags.inline)
        && code::descriptor(&value.ty())
            .is_ok_and(|d| matches!(d.as_str(), "Z" | "C" | "B" | "S" | "I" | "J" | "F" | "D"))
}

/// Whether the value parameter `index` of an inline body is used only as the receiver of the lambda the body calls
/// with it, and the lambda argument is inlined. The body's statements before its value are such calls
/// (`x.block(); return x`, `x.block(); return x.block()`), and its value is either the lambda's result
/// (`fun <T, R> withRecv(x: T, block: T.() -> R): R = x.block()`) or `x` itself, which keeps the primitive only when the
/// call's value is a primitive local (`result_primitive`: `val b = both(6) { .. }`; an `Object` consumer boxes it at
/// the store, measured with `val o: Any = both(7) { .. }` and `println(o)`, row 15u21a5aa). Derived from kotlinc
/// output (probes `y`, `n`, `a`, `c1`, `c3`), and `RedundantBoxingInterpreter`: a box is removed when its uses are
/// only unboxings and stores/loads (`PERMITTED_OPERATIONS_OPCODES`), and a call of the value marks it dirty.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingInterpreter.kt:processOperationWithBoxedValue
fn receiver_only_use(
    parameters: &[LocalId],
    body: &Expr<'_>,
    args: &[Argument<'_>],
    index: usize,
    result_primitive: bool,
) -> bool {
    let Some(&param) = parameters.get(index) else {
        return false;
    };
    let is_receiver_call = |expr: &Expr<'_>| {
        matches!(expr, Expr::Call { function, dispatch: Some(dispatch), extension: Some(extension), args: call_args, .. }
            if function.name == "invoke"
                && call_args.is_empty()
                && matches!(extension.as_ref(), Expr::GetLocal { id, .. } if *id == param)
                && matches!(dispatch.as_ref(), Expr::GetLocal { id, .. }
                    if parameters.iter().zip(args).any(|(lambda, argument)| lambda == id
                        && matches!(argument, Argument::Value(Expr::Lambda(_))))))
    };
    let Some(tail) = inline_tail(body) else {
        return false;
    };
    if let Expr::Block { statements, .. } = body {
        let before = &statements[..statements.len().saturating_sub(1)];
        if !before
            .iter()
            .all(|statement| matches!(statement, Statement::Expr(expr) if is_receiver_call(expr)))
        {
            return false;
        }
    }
    match tail {
        Expr::GetLocal { id, .. } => *id == param && result_primitive,
        other => is_receiver_call(other),
    }
}

/// Whether the last expression of an inline body is a call of a lambda parameter.
fn tail_is_lambda_call(body: &Expr<'_>) -> bool {
    matches!(inline_tail(body), Some(Expr::Call { function, dispatch: Some(dispatch), .. })
        if function.name == "invoke" && matches!(dispatch.as_ref(), Expr::GetLocal { .. }))
}

/// The value of a lambda's body, which stays on the stack: its last expression, after its statements.
fn lower_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &Expr<'a>,
) -> Result<String, String> {
    match body {
        Expr::Block { statements, .. } => {
            let Some((Statement::Expr(value), rest)) = statements.split_last() else {
                return Err(
                    "a lambda that returns a value needs a value as its last statement".to_owned(),
                );
            };
            // The statements before the value are the body's: their `println` resets mark the next line too.
            let saved = std::mem::replace(&mut code.in_inline_lambda_body, true);
            let lowered = block_statements(code, facades, rest);
            code.in_inline_lambda_body = saved;
            lowered?;
            code.line(value.line());
            expression(code, facades, value)
        }
        other => {
            code.line(other.line());
            expression(code, facades, other)
        }
    }
}

/// The body of a lambda whose value is discarded: its statements, or its expression and its value.
/// Whether a lambda's body has the `Unit` type, so that its value is not discarded by the lambda's `Unit` result.
fn unit_body(body: &Expr<'_>) -> bool {
    matches!(body.ty(), kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")
}

fn lower_discarded<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &Expr<'a>,
) -> Result<(), String> {
    match body {
        Expr::Block { statements, .. } => {
            let saved = std::mem::replace(&mut code.in_inline_lambda_body, true);
            let lowered = block_statements(code, facades, statements);
            code.in_inline_lambda_body = saved;
            lowered
        }
        other => {
            code.line(other.line());
            // The value is discarded as a statement's is: a Java generic result is popped as its `Object`, with no
            // check and no unboxing (`also { it.put(1, s) }` over a `Long` map; kotlinc `invokevirtual put; pop`,
            // derived from kotlinc output, probe of row 15u48bab).
            code.statement_call = matches!(other, Expr::Call { .. });
            code.discarded_java_call = std::ptr::from_ref(other) as usize;
            let descriptor = expression(code, facades, other);
            code.statement_call = false;
            code.discarded_java_call = 0;
            let descriptor = descriptor?;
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
