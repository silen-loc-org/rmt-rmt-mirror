use super::*;

/// Reloads the values spilled under an inline call once its value (`result`) is on the stack: with
/// one value under a one-slot result, the value is loaded and swapped under it; otherwise the result
/// waits in the slot after the spilled values while they are reloaded.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/FixStackMethodTransformer.kt:transformAfterInlineCallMarker
/// The offset of each spilled value from the node's `maxLocals`, bottom first.
pub(super) fn spill_offsets_of(spills: &[(u16, Kind)]) -> Vec<u16> {
    let mut total = 0u16;
    spills
        .iter()
        .map(|(_, kind)| {
            let at = total;
            total += if kind.wide() { 2 } else { 1 };
            at
        })
        .collect()
}

pub(super) fn reload_spills(
    code: &mut Code<'_>,
    spills: &[(u16, Kind)],
    result: &str,
    top_level: bool,
) {
    if spills.is_empty() {
        return;
    }
    let node_spill = !top_level && code.body_depth > 0 && code.body_stack_bases.last() == Some(&0);
    let width: u16 = spills
        .iter()
        .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
        .sum();
    if node_spill && let Some(last) = code.node_spills_live.last_mut() {
        *last = last.saturating_sub(width);
    }
    let live = code.node_spills_live.last().copied().unwrap_or(0);
    let offsets: Vec<u16> = spill_offsets_of(spills)
        .into_iter()
        .map(|offset| offset + live)
        .collect();
    let load = |code: &mut Code<'_>, descriptor: &str, slot: u16| {
        if top_level {
            let index = code.insn_count();
            code.load(descriptor, 0);
            code.spill_sites.push((index, slot));
        } else {
            let index = code.insn_count();
            code.load(descriptor, slot);
            if node_spill && let Some(at) = spills.iter().position(|(s, _)| *s == slot) {
                code.inner_spills
                    .push((index, offsets[at] | crate::code::EXPAND_SPILL));
            }
        }
    };
    let store = |code: &mut Code<'_>, descriptor: &str, slot: u16| {
        if top_level {
            let index = code.insn_count();
            code.store(descriptor, 0);
            code.spill_sites.push((index, slot));
        } else {
            code.store(descriptor, slot);
        }
    };
    if result == "V" {
        for (slot, kind) in spills {
            load(code, kind.descriptor(), *slot);
        }
        return;
    }
    // kotlinc's temporary-value elimination turns only `astore tmp; aload x; aload tmp` into
    // `aload x; swap`: a reference under a reference result.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:optimizeTemporaryVals
    if let [(slot, kind)] = spills
        && matches!(kind, Kind::A)
        && matches!(result.as_bytes().first(), Some(b'L' | b'['))
    {
        load(code, kind.descriptor(), *slot);
        code.op(op::SWAP);
        return;
    }
    let after = spills
        .iter()
        .map(|(slot, kind)| slot + if kind.wide() { 2 } else { 1 })
        .max()
        .unwrap_or(0);
    let descriptor = Kind::of_descriptor(result).map_or(OBJECT, Kind::descriptor);
    // Inside an inlined lambda body, the result's slot is a slot of the lambda's node, numbered with
    // the body's spills: `createReturnValueVariable` takes the first slot above the live handles.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/LocalVariablesManager.kt:createReturnValueVariable
    let placeholder = !top_level && code.body_depth > 0;
    let result_slot = if top_level {
        after
    } else {
        code.result_temporary(descriptor)
    };
    let index = code.insn_count();
    store(code, descriptor, result_slot);
    // `createReturnValueVariable`: the first slot above the live handles, this spill's included.
    let result_offset = if node_spill { live + width } else { 0 };
    if placeholder {
        code.inner_spills.push((index, result_offset));
    }
    for (slot, kind) in spills {
        load(code, kind.descriptor(), *slot);
    }
    let index = code.insn_count();
    load(code, descriptor, result_slot);
    if placeholder {
        code.inner_spills.push((index, result_offset));
    }
}

/// Whether the value being evaluated is an extension receiver (`x.apply { }`), not a value argument.
/// Whether the body passes the parameter in this slot straight to a lambda (`with`'s receiver), so
/// the lambda's parameter takes the slot of the parameter's temporary. A parameter the body reads
/// itself (`require`'s `value`) keeps its temporary: kotlinc stores it in the first slot after the
/// argument's expansion, whose slots are free again (derived from kotlinc output).
pub(super) fn feeds_lambda(code: &CodeNode, slot: u32) -> bool {
    code.insns.windows(2).any(|pair| {
        matches!(&pair[0], Insn::Var(op::ALOAD, s) if *s as u32 == slot)
            && matches!(&pair[1], Insn::Method(op::INVOKEINTERFACE, owner, name, _, _)
                if owner.starts_with("kotlin/jvm/functions/Function") && name == "invoke")
    })
}

/// Whether a body hands the function value in `slot` to an anonymous object it makes (`new C; dup;
/// aload slot; invokespecial C.<init>`), whose copy takes the lambda (`copy_captured_lambdas`).
pub(super) fn handed_to_object(code: &CodeNode, slot: u32) -> bool {
    code.insns.iter().enumerate().any(|(index, insn)| {
        matches!(insn, Insn::Var(op::ALOAD, s) if *s as u32 == slot)
            && code.insns[index + 1..]
                .iter()
                .find(|next| !matches!(next, Insn::Var(..) | Insn::Label(_)))
                .is_some_and(|next| {
                    matches!(next, Insn::Method(op::INVOKESPECIAL, owner, name, _, _)
                        if name == "<init>" && is_anonymous(owner))
                })
    })
}

pub(super) fn receiver_like_argument(receiver: Option<&Expr<'_>>) -> bool {
    receiver.is_some()
}

/// The load or store instruction of a local of a primitive descriptor, if it is one.
pub(super) fn primitive_var_opcode(descriptor: &str, load: bool) -> Option<i32> {
    Some(match (descriptor, load) {
        ("I" | "Z" | "C" | "B" | "S", true) => op::ILOAD,
        ("I" | "Z" | "C" | "B" | "S", false) => op::ISTORE,
        ("J", true) => op::LLOAD,
        ("J", false) => op::LSTORE,
        ("F", true) => op::FLOAD,
        ("F", false) => op::FSTORE,
        ("D", true) => op::DLOAD,
        ("D", false) => op::DSTORE,
        _ => return None,
    })
}

/// Whether kotlinc splices the body's `InlineMarker.finallyStart(1)` or `finallyEnd(1)` call at
/// `index` (the `iconst_1` and the call), which is left out of the caller's code.
pub(super) fn is_finally_marker(insns: &[Insn], index: usize) -> bool {
    matches!(
        (insns.get(index), insns.get(index + 1)),
        (
            Some(Insn::Op(op::ICONST_1)),
            Some(Insn::Method(op::INVOKESTATIC, owner, name, descriptor, _)),
        ) if owner == "kotlin/jvm/internal/InlineMarker"
            && (name == "finallyStart" || name == "finallyEnd")
            && descriptor == "(I)V"
    )
}

/// The bytecode of the body's `finally` block after the lambda at `index`: the first copy that follows it (the normal
/// path's), between its `finallyStart(1)` and `finallyEnd(1)` calls, without them. A non-local `return` out of the
/// lambda copies this block again (`unwind_finally`). A block with a label or a jump is refused: its copy would need
/// its labels and branches remapped (row 15h243b1).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genInlineCall
pub(super) fn library_finally_block(
    insns: &[Insn],
    handlers: &[kt_asm::tree::TryCatchNode],
    index: usize,
) -> Result<Vec<Insn>, String> {
    let is_start = |at: usize| {
        is_finally_marker(insns, at)
            && matches!(insns.get(at + 1), Some(Insn::Method(_, _, name, _, _)) if name == "finallyStart")
    };
    let Some(start) = (index..insns.len()).find(|at| is_start(*at)) else {
        return Err(
            "a `finally` of a library body (`use`) has no copy after the lambda (row 15h243b1)"
                .to_owned(),
        );
    };
    let Some(end) = (start + 2..insns.len()).find(|at| is_finally_marker(insns, *at)) else {
        return Err(
            "a `finally` of a library body (`use`) has no `finallyEnd` (row 15h243b1)".to_owned(),
        );
    };
    // The labels of the block that only mark its line numbers are left out: the copy has no lines of its own.
    // A label that a jump or a handler names is a branch, which is not lowered yet.
    let mut targets: HashSet<usize> = HashSet::new();
    for handler in handlers {
        targets.extend([handler.start, handler.end, handler.handler]);
    }
    for insn in insns {
        match insn {
            Insn::Jump(_, label) => {
                targets.insert(*label);
            }
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                targets.insert(*default);
                targets.extend(labels.iter().copied());
            }
            _ => {}
        }
    }
    let block = &insns[start + 2..end];
    let branched = block.iter().any(|insn| match insn {
        Insn::Label(label) => targets.contains(label),
        Insn::Jump(..) | Insn::TableSwitch { .. } | Insn::LookupSwitch { .. } => true,
        _ => false,
    });
    if branched {
        return Err(
            "a `finally` of a library body (`use`) with a branch is not lowered yet (row 15h243b1)"
                .to_owned(),
        );
    }
    Ok(block
        .iter()
        .filter(|insn| !matches!(insn, Insn::Label(_)))
        .cloned()
        .collect())
}

/// Whether kotlinc empties the operand stack before inlining a body: the body has exception
/// handlers or a backward jump.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:requiresEmptyStackOnEntry
pub(super) fn requires_empty_stack(code: &CodeNode) -> bool {
    if !code.handlers.is_empty() {
        return true;
    }
    let mut seen: HashSet<usize> = HashSet::new();
    for insn in &code.insns {
        match insn {
            Insn::Label(label) => {
                seen.insert(*label);
            }
            Insn::Jump(_, target) if seen.contains(target) => return true,
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } if seen.contains(default) || labels.iter().any(|label| seen.contains(label)) => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// The operand stack of the caller at the end of its code, or `None` when it is not known or holds an
/// object whose constructor has not run yet (a `new` waiting for its arguments).
pub(super) fn caller_stack(code: &Code<'_>) -> Option<Vec<Kind>> {
    let mut stack: Vec<Kind> = Vec::new();
    // Whether each value is an object that is not initialized yet.
    let mut fresh: Vec<bool> = Vec::new();
    let mut at_label: HashMap<usize, Vec<Kind>> = HashMap::new();
    let mut fresh_at: HashMap<usize, Vec<bool>> = HashMap::new();
    for handler in &code.handlers {
        at_label.insert(handler.handler, vec![Kind::A]);
        fresh_at.insert(handler.handler, vec![false]);
    }
    let mut reachable = true;
    for insn in code.insns() {
        if let Insn::Label(label) = insn {
            // A label that no jump before it reaches stays dead code (after a `goto`): only a
            // recorded jump revives the code after it (derived from kotlinc output, `pvd15s5d`: a
            // dead label after the `goto` of an inlined `mapNotNull` body reset the stack).
            if !reachable && let Some(recorded) = at_label.get(label).cloned() {
                stack = recorded;
                fresh = fresh_at
                    .get(label)
                    .cloned()
                    .unwrap_or_else(|| vec![false; stack.len()]);
                reachable = true;
            }
            continue;
        }
        if !reachable {
            continue;
        }
        // A constructor call initializes the copy of its receiver that `dup` left under it.
        let initializes = match insn {
            Insn::Method(op::INVOKESPECIAL, _, name, descriptor, _) if name == "<init>" => {
                let arguments = signature(descriptor).0.len();
                stack
                    .len()
                    .checked_sub(arguments + 1)
                    .and_then(|index| fresh.get(index).copied())
                    .unwrap_or(false)
            }
            _ => false,
        };
        let duplicated = fresh.last().copied().unwrap_or(false);
        simulate(insn, &mut stack, &mut at_label, &mut reachable).ok()?;
        fresh.truncate(stack.len());
        fresh.resize(stack.len(), false);
        match insn {
            Insn::Type(op::NEW, _) => {
                if let Some(last) = fresh.last_mut() {
                    *last = true;
                }
            }
            Insn::Op(op::DUP) => {
                if let Some(last) = fresh.last_mut() {
                    *last = duplicated;
                }
            }
            _ => {}
        }
        if initializes && let Some(index) = fresh.iter().rposition(|fresh| *fresh) {
            fresh[index] = false;
        }
        match insn {
            Insn::Jump(_, label) => {
                fresh_at.entry(*label).or_insert_with(|| fresh.clone());
            }
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                for label in labels.iter().chain(std::iter::once(default)) {
                    fresh_at.entry(*label).or_insert_with(|| fresh.clone());
                }
            }
            _ => {}
        }
    }
    if fresh.iter().any(|fresh| *fresh) {
        return None;
    }
    Some(stack)
}

/// Whether a library body loads its receiver's slot and returns the value (the receiver is one of the
/// values that the body returns).
pub(super) fn returns_receiver(code: &CodeNode, receiver_slot: Option<u32>) -> bool {
    let Some(slot) = receiver_slot else {
        return false;
    };
    code.insns.windows(2).any(|pair| {
        matches!(pair[0], Insn::Var(op::ALOAD, loaded) if loaded as u32 == slot)
            && matches!(pair[1], Insn::Op(op::ARETURN))
    }) || code.insns.windows(3).any(|triple| {
        matches!(triple[0], Insn::Var(op::ALOAD, loaded) if loaded as u32 == slot)
            && matches!(triple[1], Insn::Label(_))
            && matches!(triple[2], Insn::Op(op::ARETURN))
    }) || code.insns.windows(2).any(|pair| {
        // `takeIf`: `aload this; goto end` to the `areturn` that the other path's `null` reaches.
        matches!(pair[0], Insn::Var(op::ALOAD, loaded) if loaded as u32 == slot)
            && matches!(&pair[1], Insn::Jump(op::GOTO, target) if returns_at(code, *target))
    })
}

/// Whether the code at a label is the `areturn` of the method (after other labels only).
pub(super) fn returns_at(code: &CodeNode, label: usize) -> bool {
    code.insns
        .iter()
        .position(|insn| matches!(insn, Insn::Label(found) if *found == label))
        .and_then(|start| {
            code.insns[start..]
                .iter()
                .find(|insn| !matches!(insn, Insn::Label(_)))
        })
        .is_some_and(|insn| matches!(insn, Insn::Op(op::ARETURN)))
}

/// A local of the library method, in the caller: its name, its slot, and its range.
pub(super) fn inlined_local(
    local: &LocalVariableNode,
    start: usize,
    end: usize,
    new_slot: &impl Fn(u32) -> u16,
    depth: usize,
) -> LocalVariableNode {
    LocalVariableNode {
        name: inlined_name(&local.name, depth),
        descriptor: local.descriptor.clone(),
        signature: local.signature.clone(),
        start,
        end,
        index: i32::from(new_slot(local.index as u32)),
    }
}

/// The closing brace of a `Unit` lambda whose body ends with a `try` statement (not a value).
/// Whether a `Unit` lambda's body ends with an assignment (`run { d = 5 }`): kotlinc writes one `nop` after the
/// body and none more before the return of the expansion (experiment, probe `c1m`).
pub(super) fn lambda_ends_with_assignment(lambda: &Lambda<'_>) -> bool {
    matches!(&*lambda.body, Expr::Block { statements, .. }
        if matches!(statements.last(), Some(Statement::Expr(Expr::SetLocal { .. } | Expr::SetProperty { .. })))
            || matches!(statements.last(), Some(Statement::Expr(value)) if is_array_set(value)))
}

/// An array store (`a[i] = v`), or the explicit `a.set(i, v)` of a primitive or object array: the same call to the
/// array's `set`, which kotlinc ends a `Unit` lambda with as an assignment (derived from kotlinc output, probes
/// `qe` and `qj`: `run { a[0] = 3 }` and `run { a.set(0, 3) }` both have one `nop`).
fn is_array_set(value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, dispatch: Some(receiver), .. }
        if function.name == "set"
            && matches!(receiver.ty(), Type::Class { id, .. }
                if matches!(id.internal_name().as_str(),
                    "kotlin/Array" | "kotlin/IntArray" | "kotlin/LongArray" | "kotlin/ShortArray"
                    | "kotlin/ByteArray" | "kotlin/CharArray" | "kotlin/DoubleArray" | "kotlin/FloatArray"
                    | "kotlin/BooleanArray")))
}

pub(super) fn lambda_unit_end(lambda: &Lambda<'_>) -> Option<u32> {
    if !is_unit_result(lambda) {
        return None;
    }
    match &*lambda.body {
        Expr::Block { end_line, .. } if *end_line != 0 => Some(*end_line),
        _ => None,
    }
}

/// Whether a lambda's value is the result of a call or a constructor call.
/// The closing `}` line of a multi-line braced `if`/`when`/`try` expression at the end of a
/// lambda body (kotlinc emits an inner `nop` on this line inside the lambda's scope).
pub(super) fn lambda_closing_brace_line(lambda: &Lambda<'_>) -> Option<u32> {
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    let inner = match last {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => operand.as_ref(),
        other => other,
    };
    match inner {
        Expr::When { end_line, .. } | Expr::Try { end_line, .. } => Some(*end_line),
        Expr::If {
            otherwise: Some(otherwise),
            ..
        } => match otherwise.as_ref() {
            Expr::Block { end_line, .. } => Some(*end_line),
            _ => None,
        },
        _ => None,
    }
}

/// The line where a lambda's value ends when the value is a call of an inline function with a
/// lambda (`y.let { .. }`), whose expansion leaves the line to the return.
pub(super) fn lambda_inline_value_end(lambda: &Lambda<'_>) -> Option<u32> {
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    match last {
        // A safe call (`x?.let { }`) writes its line again at its jump over the null path, so the
        // lambda's return has no line of its own (derived from kotlinc output).
        Expr::Call {
            function,
            args,
            line,
            safe: false,
            ..
        } if function.flags.inline => match args.last() {
            Some(Argument::Value(Expr::Lambda(inner))) => match &*inner.body {
                Expr::Block { end_line, .. } if *end_line != 0 => Some(*end_line),
                _ => Some(*line),
            },
            _ => None,
        },
        _ => None,
    }
}

/// The last line of a lambda's value that is a call of an inline function without lambda
/// arguments (`it.trim()`).
pub(super) fn lambda_inline_call_value_end(lambda: &Lambda<'_>) -> Option<u32> {
    // A callable reference inlined as a lambda has no lines.
    if lambda.from_reference {
        return None;
    }
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    match last {
        Expr::Call {
            function,
            args,
            line,
            end_line,
            ..
        } if function.flags.inline
            && !args
                .iter()
                .any(|argument| matches!(argument, Argument::Value(Expr::Lambda(_)))) =>
        {
            Some(if *end_line != 0 { *end_line } else { *line })
        }
        // `Char.code` is an inline getter whose expansion is the receiver alone (`map { it.code }`): kotlinc
        // ends the lambda with the same `nop` as for an inline call without lambdas (derived from kotlinc
        // output, probe `a2` of row 15u43e; the upstream source was not fetched).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            line,
            ..
        } if symbol.name == "code" && code::descriptor(&receiver.ty()).is_ok_and(|d| d == "C") => {
            Some(*line)
        }
        _ => None,
    }
}

/// The last line of a lambda's value that is a call of an inline function with a lambda argument
/// (`x.split(",").filter { }`, `run { }`).
pub(super) fn lambda_inline_value_end_with_lambdas(lambda: &Lambda<'_>) -> Option<u32> {
    if lambda.from_reference {
        return None;
    }
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    match last {
        Expr::Call {
            function,
            args,
            line,
            end_line,
            ..
        } if function.flags.inline
            && args.iter().any(|argument| {
                matches!(
                    argument,
                    Argument::Value(Expr::Lambda(_) | Expr::CallableReference { .. })
                )
            }) =>
        {
            Some(if *end_line != 0 { *end_line } else { *line })
        }
        _ => None,
    }
}

/// The last line of a lambda's value that is a call of a function that is not inline (or a
/// constructor call) spanning lines (`let { xs.joinToString(\n ..) }`).
pub(super) fn lambda_call_value_end(lambda: &Lambda<'_>) -> Option<u32> {
    let last = match &*lambda.body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => return None,
        },
        other => other,
    };
    match last {
        Expr::Call {
            function,
            line,
            end_line,
            ..
        } if !function.flags.inline && *end_line != 0 && end_line != line => Some(*end_line),
        // An operator call (`listOf(..) +\n child.lines(..)`) ends where its last operand ends
        // (derived from kotlinc output: the `nop` of `flatMap { (k, v) -> .. + .. }` is on it).
        Expr::Call { function, line, .. }
            if !function.flags.inline
                && function.flags.operator
                && code::expr_last_line(last) > *line =>
        {
            Some(code::expr_last_line(last))
        }
        // An infix call (`it.first() to it.map {\n..\n}`) ends where its last operand ends, as an
        // operator call does (derived from kotlinc output, `pvd15s5d`: the `nop` is on the `}` line).
        Expr::Call { function, line, .. }
            if !function.flags.inline
                && function.flags.infix
                && code::expr_last_line(last) > *line =>
        {
            Some(code::expr_last_line(last))
        }
        Expr::New { line, end_line, .. } if *end_line != 0 && end_line != line => Some(*end_line),
        // A SAM constructor (`Callable { .. }`), possibly upcast to the lambda's return type, is an
        // `invokedynamic` that ends where its body's closing brace is, on a `nop` (derived from kotlinc
        // output, `inv15s1a6`: `map { Callable { .. } }`).
        Expr::Lambda(_) | Expr::TypeOp { .. } if sam_constructor_end(last).is_some() => {
            sam_constructor_end(last)
        }
        // A comparison ends where its right operand ends (derived from kotlinc output, `letelvis15s4`).
        Expr::Comparison { left, right, .. } => {
            let last = code::expr_last_line(right);
            (last > code::expr_start_line(left)).then_some(last)
        }
        // An equality ends where its right operand ends, as a comparison does (derived from kotlinc
        // output, `allnop15s8a`: `all { name -> name == other\n.trim() }` has its `nop` on the `.trim()` line).
        Expr::Equality { left, right, .. } => {
            let last = code::expr_last_line(right);
            (last > code::expr_start_line(left)).then_some(last)
        }
        _ => None,
    }
}

/// The closing-brace line of a SAM constructor's lambda (`Callable { .. }`), seen through an upcast
/// of the value; `None` for any other value.
pub(super) fn sam_constructor_end(value: &Expr<'_>) -> Option<u32> {
    let inner = match value {
        Expr::TypeOp { operand, .. } => operand.as_ref(),
        other => other,
    };
    match inner {
        Expr::Lambda(lambda) if lambda.sam.is_some() => match &*lambda.body {
            Expr::Block { line, end_line, .. } if *end_line != 0 && end_line != line => {
                Some(*end_line)
            }
            _ => None,
        },
        _ => None,
    }
}

/// The first executable source line of a lambda's body (for deciding whether an `@InlineOnly`
/// lambda starts on the same line as its call and therefore gets a fake SMAP line).
pub(super) fn lambda_first_line(lambda: &Lambda<'_>) -> u32 {
    match &*lambda.body {
        // The components of a destructured parameter (`{ (a, b) -> .. }`, a value of line 0) have
        // no line of their own: the lambda's first line entry is its body's first statement.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
        // (`firstLine`, the first `LineNumberNode` of the lambda's node).
        Expr::Block {
            statements, line, ..
        } => match statements.iter().find(|statement| {
            !matches!(
                statement,
                Statement::Destructuring {
                    value: Expr::GetLocal { line: 0, .. },
                    ..
                }
            )
        }) {
            Some(Statement::Expr(expr)) => expr.line(),
            Some(Statement::Local { value: Some(v), .. }) => v.line(),
            Some(
                Statement::While { line, .. }
                | Statement::DoWhile { line, .. }
                | Statement::For { line, .. },
            ) => *line,
            _ => *line,
        },
        other => other.line(),
    }
}

pub(super) fn lambda_ends_with_call(lambda: &Lambda<'_>) -> bool {
    let value = match lambda.body.as_ref() {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(value)) => value,
            _ => return false,
        },
        other => other,
    };
    // A lambda literal is an `invokedynamic` call too (derived from kotlinc output:
    // `ServerFilters$ValidateRequestTracingHeaders`, `.let { { part -> .. } }`).
    matches!(
        value,
        Expr::Call { .. } | Expr::New { .. } | Expr::Lambda { .. }
    )
}

/// Whether a lambda's body throws, so that its value is never pushed.
pub(super) fn lambda_diverges(lambda: &Lambda<'_>) -> bool {
    code::is_nothing(&lambda.body.ty())
}

/// Whether a lambda's body ends with a call of a function returning `Nothing` (`{ fail("always") }`), which kotlinc
/// follows with `KotlinNothingValueException` (see `code::nothing_value_exception`).
pub(super) fn lambda_ends_with_nothing(lambda: &Lambda<'_>) -> bool {
    lambda_diverges(lambda)
        && match &*lambda.body {
            Expr::Block { statements, .. } => {
                matches!(statements.last(), Some(Statement::Expr(last)) if code::ends_with_nothing_exception(last))
            }
            body => code::ends_with_nothing_exception(body),
        }
}

/// Whether a lambda's body ends with an inline call of a function returning `Nothing` whose body is a library
/// inline body (`getOrThrow()` of a `Result<Nothing>`). Its code gets kotlinc's `KotlinNothingValueException` unless it
/// throws; `lambda_ends_with_nothing` leaves these out, as `error(..)`'s body throws itself.
pub(super) fn lambda_ends_with_inline_nothing(lambda: &Lambda<'_>) -> bool {
    let inline_call = |expr: &Expr<'_>| {
        matches!(expr, Expr::Call { function, .. } if function.flags.inline && function.flags.body_class.is_some())
            && code::is_nothing(&expr.ty())
    };
    lambda_diverges(lambda)
        && match &*lambda.body {
            Expr::Block { statements, .. } => {
                matches!(statements.last(), Some(Statement::Expr(last)) if inline_call(last))
            }
            body => inline_call(body),
        }
}

/// Whether a lambda's body ends with a `throw` or with an inline call of a function returning `Nothing`
/// (`error("no")`), so that the code after its `invoke` is dead. Such a body gets no `KotlinNothingValueException`;
/// kotlinc writes the call's line again at the handler of the library's `try` (derived from kotlinc output,
/// sweep `s15u22d`: `runCatching { error("no") }`, `line 2: 0` after the lambda's `line 2: 11`).
pub(super) fn lambda_ends_with_throw(lambda: &Lambda<'_>) -> bool {
    // A `Nothing` statement before the last one (`{ error("no"); 5 }`) makes the rest dead code, which kotlinc
    // does not write: the lambda's end is unreachable, as after a `throw` (derived from kotlinc output,
    // `runCatching { error("no"); 5 }`: `line 12: 0` after `line 12: 11`, offset 0).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline (the call's
    // end label and line are written unconditionally; the offset 0 is the label of unreachable code)
    if let Expr::Block { statements, .. } = &*lambda.body
        && statements[..statements.len().saturating_sub(1)]
            .iter()
            .any(|statement| matches!(statement, Statement::Expr(e) if code::is_nothing(&e.ty())))
    {
        return true;
    }
    // A non-local `return` ends the lambda too (`runCatching { return 3 }`: `line 17: 0` after `line 17: 7`, offset 0).
    let throws = |last: &Expr<'_>| {
        matches!(last, Expr::Throw { .. } | Expr::Return { .. })
            || (matches!(last, Expr::Call { .. }) && code::is_nothing(&last.ty()))
    };
    // A `try` whose body ends in a throw (`try { error(..) } finally { .. }` as the lambda's last expression)
    // is the same shape: kotlinc writes the call's line at the library's handler (derived from kotlinc output,
    // sweep `s15u38z`: `runCatching { try { error("inner") } finally { .. } }`, `line 5: 0` after the finally's
    // handler; probe `p2`, `try { error("inner") } catch (e: IllegalStateException) { throw e }`, `line 2: 0`).
    let ends = |last: &Expr<'_>| {
        throws(last)
            || matches!(last, Expr::Try { body, .. } if match &**body {
                Expr::Block { statements, .. } => {
                    matches!(statements.last(), Some(Statement::Expr(inner)) if throws(inner))
                }
                inner => throws(inner),
            })
    };
    lambda_diverges(lambda)
        && match &*lambda.body {
            Expr::Block { statements, .. } => {
                matches!(statements.last(), Some(Statement::Expr(last)) if ends(last))
            }
            body => ends(body),
        }
}

/// The virtual lines of a library expansion: each run of consecutive source lines of the library's
/// file that its code uses gets consecutive virtual lines, from the file's next free line. Returns
/// the virtual line of each line of the class's line table, and the virtual line of each source line.
pub(super) fn line_runs(
    facades: &Module<'_>,
    file: usize,
    call_line: u32,
    library: &LibraryMethod,
    upto: Option<usize>,
    done: &HashMap<u32, u32>,
    start: usize,
) -> Result<LineMap, String> {
    if library.smap.is_absent() {
        if !done.is_empty() {
            return Ok(LineMap {
                lines_by_label: HashMap::new(),
                virt_of_line: HashMap::new(),
            });
        }
        return fake_lines(facades, file, call_line, library);
    }
    let position: HashMap<usize, usize> = library
        .code
        .insns
        .iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Label(label) => Some((*label, index)),
            _ => None,
        })
        .collect();
    let mut lines_by_label = HashMap::new();
    let mut virt_of_line: HashMap<u32, u32> = HashMap::new();
    for (label, output) in &library.code.lines {
        lines_by_label.insert(*label, *output);
        if virt_of_line.contains_key(output) || done.contains_key(output) {
            continue;
        }
        if let (Some(upto), Some(at)) = (upto, position.get(label))
            && *at >= upto
        {
            continue;
        }
        let (file_id, input) = library
            .smap
            .map(*output)
            .ok_or_else(|| format!("line {output} of a library method is not mapped"))?;
        let (name, facade) = library.smap.file(file_id)?;
        let source = facades.source_id(file, name, facade);
        let virt = facades.map_inline_line(file, source, input, call_line, start);
        virt_of_line.insert(*output, virt);
    }
    Ok(LineMap {
        lines_by_label,
        virt_of_line,
    })
}

/// The lines of a library method without a source map: kotlinc maps all of them to one line of its
/// fake file, `kotlin/jvm/internal/FakeKt`, which comes after the file's lines and is the same line
/// for every expansion of the file.
/// The virtual line of the `fake.kt` line 1, which an inlined lambda's marker of an `@InlineOnly` body is on:
/// it is registered in the source map on first use.
pub(super) fn fake_line(facades: &Module<'_>, file: usize, call_line: u32) -> u32 {
    let source = facades.source_id(file, "fake.kt", "kotlin/jvm/internal/FakeKt");
    // A marker's line is in the source map's own section only: it has no call-site entry (`KotlinDebug`).
    let _ = call_line;
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SMAPBuilder.kt:SourceMapper.mapSyntheticLineNumber
    facades.map_inline_line(file, source, 1, 0, 0)
}

pub(super) fn fake_lines(
    facades: &Module<'_>,
    file: usize,
    call_line: u32,
    library: &LibraryMethod,
) -> Result<LineMap, String> {
    let source = facades.source_id(file, "fake.kt", "kotlin/jvm/internal/FakeKt");
    let known = facades
        .ranges(file)
        .iter()
        .find(|range| range.file == source)
        .map(|range| range.virt);
    let (virt, runs) = match known {
        Some(virt) => (virt, Vec::new()),
        None => {
            let virt = facades.next_line(file);
            (
                virt,
                vec![LineRun {
                    source,
                    first: 1,
                    count: 1,
                    virt,
                }],
            )
        }
    };
    facades.commit_runs(file, call_line, &runs);
    Ok(LineMap {
        lines_by_label: library
            .code
            .lines
            .iter()
            .map(|(label, output)| (*label, *output))
            .collect(),
        virt_of_line: library
            .code
            .lines
            .iter()
            .map(|(_, output)| (*output, virt))
            .collect(),
    })
}

/// Whether an inline `let` or `also` receiver is a platform `Int!`/`Long!` value that kotlinc keeps as its wrapper.
pub(super) fn index0_receiver_is_platform_wrapper(
    function: &FunctionSymbol,
    value: &Expr<'_>,
) -> bool {
    function.flags.inline
        && matches!(function.name.as_str(), "let" | "also")
        && matches!(value.ty(), Type::Flexible(..))
        && code::descriptor(&value.ty()).is_ok_and(|d| d == "I" || d == "J")
}

/// Whether an inline `let`/`also` on a platform `Int!`/`Long!` receiver is one of the shapes measured identical with
/// kotlinc (fixture `platlet15r35aq12`, probes in `target/probe/grid`): a call receiver, with `let` whose body is one
/// `it op const` or a template with one `it`, and `also` with an empty body. Other shapes are refused: kotlinc adds a
/// `checkNotNull` on the parameter when it is read twice or passed as an argument, and returns it bare differently.
pub(super) fn platform_wrapper_shape_is_identical(
    function: &FunctionSymbol,
    receiver: Option<&Expr<'_>>,
    last: Option<&Passed<'_, '_>>,
    call_discarded: bool,
) -> bool {
    let Some(Expr::Call { .. }) = receiver else {
        return false;
    };
    let Some(Passed::Lambda(lambda)) = last else {
        return false;
    };
    let body: &Expr = match lambda.body.as_ref() {
        Expr::Block { statements, .. } if statements.len() == 1 => match &statements[0] {
            Statement::Expr(value) => value,
            _ => return false,
        },
        other => other,
    };
    match function.name.as_str() {
        "let" => {
            let Some(&parameter) = lambda.parameters.first() else {
                return false;
            };
            let is_it = |expr: &Expr| matches!(expr, Expr::GetLocal { id, .. } if *id == parameter);
            match body {
                Expr::Call {
                    function: operator,
                    dispatch: Some(dispatch),
                    args,
                    ..
                } => {
                    matches!(operator.name.as_str(), "plus" | "minus" | "times")
                        && is_it(dispatch)
                        && matches!(args.as_slice(), [Argument::Value(Expr::Const { .. })])
                }
                Expr::Template { parts, .. } => {
                    parts.iter().filter(|part| is_it(part)).count() == 1
                        && parts
                            .iter()
                            .all(|part| is_it(part) || matches!(part, Expr::Const { .. }))
                }
                _ => false,
            }
        }
        "also" => {
            call_discarded
                && matches!(body, Expr::Block { statements, .. } if statements.is_empty())
        }
        _ => false,
    }
}

/// Inlines a lambda literal whose parameter is on the stack: its parameter is stored in a slot, and
/// the body runs with the marker `$i$a` of the call. The value of the body is boxed unless the
/// library unboxes it right after the call, which is then left out. Returns how many of the following
/// instructions of the library method that unboxing consumed.
pub(super) fn inline_lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    callee: &str,
    below: &[Kind],
    following: &[Insn],
    hints: LambdaHints<'_>,
) -> Result<usize, String> {
    // The lambda's body is lowered by a codegen of its own, outside the caller's condition.
    let inside_condition = std::mem::take(&mut code.inside_condition);
    let anchor = code.lambda_anchor.take();
    // Its type operators are lowered with a builder of its own, which leaves the caller's position.
    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LowerUtils.kt:IrBuildingTransformer.visitFunction
    let type_op_line = code.type_op_line;
    let also_block = std::mem::take(&mut code.lambda_also);
    // Its classes are created when the call expands it, after the classes of the enclosing body
    // (`InnerClasses` order, `lib.rs:referenced_nested`).
    let consumed = facades.inline_expansion(|| {
        code.lambda_also = also_block;
        inline_lambda_body(code, facades, lambda, callee, below, following, hints)
    });
    code.inside_condition = inside_condition;
    code.lambda_anchor = anchor;
    code.type_op_line = type_op_line;
    code.lambda_also = false;
    consumed
}

#[allow(clippy::too_many_arguments)]
/// A top-level inlined lambda whose body returns from the enclosing function (`?: return null`) keeps its
/// spilled values' slots after it (kotlinc keeps the `map` destination in its slot, so the next top-level
/// spill starts above it, `getorelse15u48dca`): the spill base moves past them for the rest of the method.
/// A body without such a return (`spill15g7b`) frees them. Only inside a library inline (`code.library_depth > 0`).
// Derived from kotlinc output (`getorelse15u48dca`, `spill15g7b`); no upstream rule is cited.
pub(super) fn keep_top_level_spills(
    code: &mut Code<'_>,
    spills: &[(u16, Kind)],
    spilled_from: usize,
) {
    if code.library_depth > 0 && code.returns_since(spilled_from) {
        code.spill_depth += spills
            .iter()
            .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
            .sum::<u16>();
    }
}

pub(super) fn inline_lambda_body<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    callee: &str,
    below: &[Kind],
    following: &[Insn],
    hints: LambdaHints<'_>,
) -> Result<usize, String> {
    let LambdaHints {
        invoke_line,
        source,
        param_sources: hints_param_sources,
        expected,
        alias,
        box_in_scope,
        erased_return,
        accumulator,
        call_line,
        fake_line,
        inline_only,
        extension,
        body_start,
        body_same_line,
        reused,
        declared_result,
        erased_join,
    } = hints;
    // The initializer's own `Unit` inline call is this lambda's expansion when it is the first one lowered
    // (`stored_unit_call`, read here so that the body's lambdas do not take it).
    let stored_unit = std::mem::take(&mut code.stored_unit_call);
    // An inline `let` on a callable reference: its parameter is cast to `KFunction` when stored (`lambda_reflect_receiver`).
    let reflect_receiver = std::mem::take(&mut code.lambda_reflect_receiver);
    let platform_selector = std::mem::take(&mut code.platform_selector);
    let platform_entry = std::mem::take(&mut code.platform_entry_selector);
    let (parameters, return_type) = lambda::function_types(&lambda.ty)?;
    // The one value of a lambda with a receiver is its receiver, which the body reads as `this`;
    // otherwise each parameter of the lambda is a value of the call.
    let receiver = lambda.receiver.is_some();
    let lambda_parameters: Vec<kt_front::fir::LocalId> = if receiver {
        if !lambda.parameters.is_empty() || parameters.len() != 1 {
            return Err("a lambda with a receiver and other parameters in a library inline function is not lowered yet".to_owned());
        }
        Vec::new()
    } else {
        if lambda.parameters.len() != parameters.len() {
            return Err("a lambda whose parameters do not match its function type in a library inline function is not lowered yet".to_owned());
        }
        lambda.parameters.clone()
    };
    // A platform `Int!`/`Long!` parameter of an inline lambda (the receiver of `let`/`also`, `it` of `compareBy` in a Java
    // generic's argument) is the lambda's wrapper: kotlinc stores it as `Integer` and reads it with `intValue` at each use
    // (derived from kotlinc output, platlet15r35aq12, probe pqjava15u19aa).
    let descriptors = parameters
        .iter()
        .enumerate()
        .map(|(index, ty)| match code::descriptor(ty) {
            Ok(d) if index == 0 && matches!(ty, Type::Flexible(..)) && (d == "I" || d == "J") => {
                Ok(crate::lambda::boxed(&d))
            }
            other => other,
        })
        .collect::<Result<Vec<_>, _>>()?;
    // A primitive receiver is lowered only for `run` (its receiver goes straight into the lambda's slot, see
    // `primitive_let_receiver`); other inline functions with a primitive receiver are refused (row 15u22c6).
    if descriptors.iter().any(|d| !d.starts_with('L'))
        && lambda.receiver.is_some()
        && !matches!(callee, "run" | "with" | "apply")
    {
        return Err(
            "a primitive receiver of an inlined lambda is not lowered yet (row 15u22c6)".to_owned(),
        );
    }
    // A lambda that throws has no value: its result is the call's type when its own type is `Nothing`.
    let diverges = lambda_diverges(lambda);
    let result = match expected {
        Some(expected) if diverges && code::is_nothing(&return_type) => expected.to_owned(),
        _ => code::descriptor(&return_type)?,
    };
    let unit = result == "V"
        || matches!(&return_type, Type::Class { id, .. } if id.internal_name() == "kotlin/Unit");
    let scope = code.open_scope();
    // The slots that the spills of a nested inlined lambda keep end with the outermost inlined lambda.
    let reserved_before = code.reserved.len();
    // The arguments are on the stack in order, so the last one is stored first and takes the lower slot
    // (`fold { acc, s -> }`: `s` is slot 7, `acc` slot 8, as kotlinc numbers them).
    // An unused parameter (`_`) is popped, with no slot nor local (derived from kotlinc output:
    // `fold { acc, _ -> }` numbers `acc` and the marker as if `_` were not there).
    let unused: Vec<bool> = (0..descriptors.len())
        .map(|index| {
            alias.is_none()
                && lambda_parameters
                    .get(index)
                    .is_some_and(|id| code.names.get(id).is_some_and(|name| name == "_"))
        })
        .collect();
    let parameter_slots: Vec<u16> = match alias {
        Some(slot) => vec![slot],
        None => {
            let mut slots: Vec<u16> = descriptors
                .iter()
                .enumerate()
                .rev()
                .map(|(index, descriptor)| {
                    // kotlinc's inliner numbers an unused `_` as a slot too; the method's unused-slot removal
                    // drops it unless a later local uses that number (derived from kotlinc output, probes
                    // `target/probe-15u46bc/p1/P1..P5`: `getOrElse(f()) { _ -> 5L }` is marker slot 3 when a later call stores slot 2).
                    if unused[index] {
                        code.temporary(descriptor)
                    } else if let Some(Some(slot)) = reused.get(index) {
                        *slot
                    } else {
                        code.temporary(descriptor)
                    }
                })
                .collect();
            slots.reverse();
            slots
        }
    };
    code.lambda_parameters_end = parameter_slots
        .iter()
        .zip(&descriptors)
        .filter(|(slot, _)| **slot != u16::MAX)
        .map(|(slot, descriptor)| {
            slot + if matches!(descriptor.as_str(), "J" | "D") {
                2
            } else {
                1
            }
        })
        .max()
        .unwrap_or(0);
    // The values under the lambda are spilled while its body runs, the top first. A top-level lambda's
    // spill slots are set when the method ends, after all its markers (`Code::finish`); in an inlined
    // lambda they take the slots after the parameters, the top first, and the marker comes after
    // them (derived from kotlinc output: `Cookie.attributes`).
    // A lambda in the body of a user inline function is numbered as in the function's copy, which the
    // inliner renumbers by first appearance: a stored value below the lambda takes its slot before the
    // marker (`main`'s `all<Mode>()`, fixture `enumvals15r35ao`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:MethodInliner.doInline
    let top_level = code.marker_scope.is_empty() && code.user_inline_depth == 0;
    // A copy of an inline function's lambda (`$$inlined$`) is regenerated with its marker first;
    // its scope is the function's (`MainKt$parse`), with no lambda number.
    let in_user_lambda = code.marker_scope.last().is_some_and(|scope| {
        scope
            .rsplit('$')
            .next()
            .is_some_and(|tail| !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()))
    });
    // The marker follows the values below the lambda in a user inline body, as in the copy (see above).
    // A lambda passed by name from a user inline function is numbered by its user call, and its marker comes
    // before the values below it (derived from kotlinc output, probe `a`: `$i$a$-pick` in slot 10, the spilled
    // list in slot 11).
    let by_name_lambda = code
        .by_name_lambdas
        .contains_key(&(std::ptr::from_ref(lambda) as usize));
    // A lambda the body calls again (the second selector copy of `sortedBy`'s comparator) keeps its first copy's
    // marker slot, and its spilled values go past that slot, with the marker stored after them. Derived from
    // kotlinc output, row 15u35g2bcaaa: `astore 5` (spill), `iconst_0; istore 4` (marker), LVT `$i$a$-sortedBy` in 4.
    let repeated_marker = if by_name_lambda || top_level || below.is_empty() {
        None
    } else {
        code.lambda_marker_slots
            .get(&(std::ptr::from_ref(lambda) as usize))
            .copied()
    };
    let marker_first = if by_name_lambda {
        true
    } else if repeated_marker.is_some() {
        false
    } else if code.user_inline_depth > 0 && code.marker_scope.is_empty() {
        below.is_empty()
    } else {
        top_level || below.is_empty() || !in_user_lambda
    };
    let mut marker_slot = 0;
    if marker_first {
        marker_slot = code.marker_temporary();
        code.note_marker(marker_slot);
    }
    // The slot of each value under the lambda, from the bottom of the stack up: a top-level lambda's
    // and a marker-first one's are numbered from the bottom up, and in an inlined lambda the top
    // value takes the first free slot.
    // The first copy's marker slot is taken while the values are spilled (the marker itself is stored after them).
    if let Some(slot) = repeated_marker
        && !marker_first
    {
        code.pass_slot(slot);
    }
    let mut slots: Vec<u16> = vec![0; below.len()];
    let placeholder = !top_level && code.body_depth > 0;
    let mut offset = code.spill_depth;
    if top_level {
        for (index, kind) in below.iter().enumerate() {
            slots[index] = offset;
            offset += if kind.wide() { 2 } else { 1 };
        }
    } else if placeholder {
        // Numbered on the lambda's node by `renumber_lambda_bodies`: the slots here take nothing from
        // the frame (the body's locals skip none), and are used only if the body keeps its numbers.
        let mut at = code.next_slot();
        let order: Vec<usize> = if marker_first || repeated_marker.is_some() {
            (0..below.len()).collect()
        } else {
            (0..below.len()).rev().collect()
        };
        for index in order {
            slots[index] = at;
            at += if below[index].wide() { 2 } else { 1 };
        }
    } else if marker_first || repeated_marker.is_some() {
        for (index, kind) in below.iter().enumerate() {
            slots[index] = code.spill_temporary(kind.descriptor());
        }
    } else {
        for (index, kind) in below.iter().enumerate().rev() {
            slots[index] = code.spill_temporary(kind.descriptor());
        }
    }
    // The values from the bottom of the stack up; they are stored top first, and reloaded bottom first.
    let spills: Vec<(u16, Kind)> = slots.into_iter().zip(below.iter().copied()).collect();
    // The offset of each value from the node's `maxLocals`, bottom first, and the width of them all.
    let mut spill_offsets: Vec<u16> = Vec::with_capacity(below.len());
    // Above the spills of `expand` that are live in the node (`LocalVariablesManager`).
    let mut spill_total = code.node_spills_live.last().copied().unwrap_or(0);
    for kind in below.iter() {
        spill_offsets.push(spill_total);
        spill_total += if kind.wide() { 2 } else { 1 };
    }
    if !marker_first {
        marker_slot = match repeated_marker {
            Some(slot) => {
                if let Some(at) = code.reserved.iter().rposition(|&taken| taken == slot) {
                    code.reserved.remove(at);
                }
                slot
            }
            None => code.marker_temporary(),
        };
        code.note_marker(marker_slot);
    }
    if alias.is_none() {
        // The values are on the stack in order, so the last parameter is the top of the stack.
        for (index, descriptor) in descriptors.iter().enumerate().rev() {
            // An unused reference parameter of a copy is not on the stack (its load is left out).
            if code
                .elide_unused_reference
                .get(index)
                .copied()
                .unwrap_or(false)
                && unused[index]
            {
                continue;
            }
            // A primitive parameter arrives boxed, and is unboxed into its slot (an array is a reference).
            if !descriptor.starts_with(['L', '[']) {
                // A primitive that reached the lambda unboxed (the receiver of `x.let { }` on an `Int`)
                // is stored as it is.
                let unboxed = caller_stack(code)
                    .and_then(|stack| stack.last().copied())
                    .is_some_and(|kind| kind != Kind::A);
                if !unboxed {
                    // A boxed value class (`Duration?`) read by a lambda parameter of the class is unboxed with
                    // its `unbox-impl`, not as a `Number` (derived from kotlinc output: `req.maxAge?.let { age > it }`).
                    match parameters.get(index) {
                        Some(kt_front::types::Type::Class {
                            id,
                            nullable: false,
                            ..
                        }) if crate::code::value_class_underlying(id).as_deref()
                            == Some(descriptor.as_str()) =>
                        {
                            // The erased element is cast to the class first (`checkcast ULong; unbox-impl()J`, as
                            // kotlinc reads it from `map { it.toULong() }.sumOf { it.toLong() }`; derived from kotlinc output).
                            code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
                            code.insn(Insn::Method(
                                op::INVOKEVIRTUAL,
                                id.internal_name(),
                                "unbox-impl".to_owned(),
                                format!("(){descriptor}"),
                                false,
                            ));
                        }
                        _ => {
                            crate::lambda::unbox_result(code, descriptor)?;
                        }
                    }
                }
                if unused[index] {
                    // The plain load of the argument goes with it (see below).
                    // The boxing of the argument goes first, then its load; a value that is not a load is popped.
                    code.drop_unused_box();
                    if !code.drop_last_plain_load() {
                        code.op(if matches!(descriptor.as_str(), "J" | "D") {
                            op::POP2
                        } else {
                            op::POP
                        });
                    }
                } else {
                    code.store(descriptor, parameter_slots[index]);
                }
                continue;
            }
            // The element of an array that is the source has its class (`forEach` of a `String[]`).
            let element_of_source = descriptors.len() == 1
                && source
                    .and_then(|source| source.strip_prefix('['))
                    .is_some_and(|element| element == descriptor.as_str());
            let known = (descriptors.len() == 1 && source == Some(descriptor.as_str()))
                || element_of_source
                || hints_param_sources.get(index).and_then(|s| s.as_deref())
                    == Some(descriptor.as_str());
            // A module value class with a reference underlying read by a lambda parameter from an erased element
            // (`xs.forEach { }` over `List<Sku>`): the element is cast to the class and unboxed, as kotlinc does
            // (`checkcast Sku; unbox-impl()Ljava/lang/String;`, derived from kotlinc output, probe `e10a`).
            // A non-null `kotlin.Result` element is stored boxed, so a lambda parameter of `Result` reads it with
            // `checkcast kotlin/Result; unbox-impl` (derived from kotlinc output, `listOf(r).map { it.getOrDefault("d") }`
            // and `count { it.isFailure }`; row 15u39c5a, 15u39c5b).
            // A `kotlin.Result` parameter whose value is not known to be unboxed (a `fold` accumulator is, its initial
            // value is stored unboxed) is read from an erased element, so it is unboxed here.
            if !known
                && parameters.get(index).is_some_and(|parameter| {
                    code::is_module_value_class(parameter) || code::is_non_null_result(parameter)
                })
                && let Some(kt_front::types::Type::Class {
                    id,
                    nullable: false,
                    ..
                }) = parameters.get(index)
                && crate::code::value_class_underlying(id).as_deref() == Some(descriptor.as_str())
                && descriptor.starts_with('L')
            {
                code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    id.internal_name(),
                    "unbox-impl".to_owned(),
                    format!("(){descriptor}"),
                    false,
                ));
            } else if !known
                && let Some(kt_front::types::Type::Class {
                    id, nullable: true, ..
                }) = parameters.get(index)
                && crate::code::value_class_underlying(id).as_deref() == Some(descriptor.as_str())
                && descriptor.starts_with('L')
            {
                // A nullable value class over a reference (`Word?`, underlying `String?`) read from an erased element
                // is cast to the class and unboxed null-safely: `checkcast Word; dup; ifnull; unbox-impl; goto; pop;
                // aconst_null` (derived from kotlinc output, probe `n2`, `listOf<Word?>(..).map { it }`).
                crate::class::nullable_unbox(code, &id.internal_name(), descriptor);
            } else if reflect_receiver && index == 0 && !known && descriptor == OBJECT {
                // The reference's value is cast to its declared `KFunction` before the store (derived from kotlinc
                // output, `::makeAdder.let { }`: `getstatic; checkcast KFunction; astore`, probe `15u35g2a`).
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    "kotlin/reflect/KFunction".to_owned(),
                ));
            } else if descriptor != OBJECT && !known {
                // An array is cast by its descriptor, a class by its name.
                let class = if descriptor.starts_with('[') {
                    descriptor.clone()
                } else {
                    descriptor[1..descriptor.len() - 1].to_owned()
                };
                code.insn(Insn::Type(op::CHECKCAST, class));
            }
            // An unused parameter (`_`) is cast all the same, then popped.
            // kotlinc emits no load of it either (`{ _ -> 5L }` with a local or temporary index, probes
            // `target/probe-15u45aba/{e,h,kb}`): the plain load that pushed it goes.
            if unused[index] {
                if !code.drop_last_plain_load() {
                    code.op(op::POP);
                }
                continue;
            }
            code.store(descriptor, parameter_slots[index]);
        }
    }
    // The fake line of the lambda is before the values under it are spilled.
    if !spills.is_empty()
        && let Some(virt) = fake_line
    {
        code.line_forced(virt);
    }
    let spilled_from = code.insn_count();
    for (at, (slot, kind)) in spills.iter().enumerate().rev() {
        if top_level {
            let index = code.insn_count();
            code.store(kind.descriptor(), 0);
            code.spill_sites.push((index, *slot));
        } else {
            let index = code.insn_count();
            code.store(kind.descriptor(), *slot);
            code.inner_spills.push((index, spill_offsets[at]));
        }
    }
    // A zero-parameter `@InlineOnly` body with no receiver (`run { }`) starts with a `nop` on the call's
    // line, before its own line (kotlinc writes `nop` at offset 0 then the body's line at offset 1).
    // Derived from kotlinc output (`probe3`: `b1`, `b2`, and `Mem(run { })`; `also`/`let` have none;
    // `runCatching { }`, whose `try` runs `Result.Companion` before the `invoke`, has none either).
    let call_marked = std::mem::take(&mut code.marked_call_line);
    if inline_only
        && body_start
        && body_same_line
        && lambda_parameters.is_empty()
        && !receiver
        && !extension
        && below.is_empty()
        && spills.is_empty()
        && alias.is_none()
        && !call_marked
    {
        if let Some(line) = call_line {
            raw_line(code, line);
        }
        code.op(op::NOP);
    }
    let parameter_start = code.here();
    if spills.is_empty()
        && let Some(virt) = fake_line
    {
        code.line_forced(virt);
    }
    code.push_int(0);
    code.store("I", marker_slot);
    let marker_start = code.here();
    // A lambda that the body calls twice (`minOf`'s selector) keeps its marker's name in both copies.
    let lambda_key = std::ptr::from_ref(lambda) as usize;
    // A lambda of a user inline function's parameter passed by name is numbered by that call's marker, and named
    // after the user function (`$i$a$-pick-MainKt$main$1` for `xs.map(f)` in `pick`; derived from kotlinc output, probe `a`).
    let by_name = code.by_name_lambdas.get(&lambda_key).cloned();
    let marker_suffix = match code.lambda_markers.get(&lambda_key) {
        Some(suffix) => suffix.clone(),
        None => {
            let (suffix, _) = match &by_name {
                Some((pending, _)) => code.number_marker(pending),
                None => code.next_marker_for(lambda.local_number),
            };
            code.lambda_markers.insert(lambda_key, suffix.clone());
            if lambda.from_reference {
                code.reference_markers.push(lambda_key);
            }
            suffix
        }
    };
    let marker_callee = by_name.map_or_else(|| callee.to_owned(), |(_, user)| user);
    let marker = format!("$i$a$-{marker_callee}-{marker_suffix}");
    // The marker's variable is declared first, so that it ends before the parameter, as kotlinc's
    // table lists them.
    code.name_local(&marker, "I", marker_slot, marker_start);
    code.lambda_marker_slots
        .entry(std::ptr::from_ref(lambda) as usize)
        .or_insert(marker_slot);
    let outer_receiver = code.receiver;
    let outer_receiver_key = code.receiver_key;
    // A lambda inlined inside another inlined lambda is numbered in that lambda's scope
    // (`match$lambda$0$1`), as kotlinc names the lambdas it inlines.
    // A lambda the body calls again (`minByOrNull`'s selector, called for the first element and in the loop) is
    // numbered once: the second copy reuses the first one's name. Derived from kotlinc output, probe `pb` of row
    // 15u35g2bcaa (`listOf(3, 1).minByOrNull { it }`, then `mapValues { l.sortedBy { } }` is `$lambda$1`, not `$lambda$2`).
    let base = if let Some(base) = code.lambda_bases.get(&lambda_key) {
        base.clone()
    } else {
        let base = if let Some((outer, count)) = code.lambda_scope.last_mut() {
            *count += 1;
            format!("{outer}${}", *count - 1)
        } else if code.is_lambda && !code.suspend_state {
            let index = code.next_lambda_index(facades);
            format!("{}${index}", code.function_name)
        } else {
            let index = code.next_lambda_index(facades);
            // A member of a value class names its lambdas after its `-impl` JVM name (`doubled_impl$lambda$0`).
            let method = code
                .value_member_lambda_base
                .clone()
                .unwrap_or_else(|| code.function_name.clone());
            format!("{method}$lambda${index}")
        };
        code.lambda_bases.insert(lambda_key, base.clone());
        base
    };
    if receiver {
        code.name_local(
            // kotlinc escapes every `$` of the enclosing lambda/function base name as `_u24`.
            &format!("$this${}", base.replace('$', "_u24")),
            &descriptors[0],
            parameter_slots[0],
            parameter_start,
        );
        code.outer_receivers
            .push((outer_receiver, outer_receiver_key));
        code.receiver = Some(parameter_slots[0]);
        code.receiver_key = Some(lambda.key);
    } else {
        // A parameter of a lambda inlined in an expansion of an inline function is named with its `$iv`s.
        // A lambda passed by name is the caller's: its parameters are named by the caller's frame (`it`), with no `$iv`.
        let caller_names = code.frames.last().map(|frame| frame.names.clone());
        for id in &lambda_parameters {
            if by_name_lambda {
                if let Some(name) = caller_names
                    .as_ref()
                    .and_then(|names| names.get(id))
                    .cloned()
                {
                    code.names.insert(*id, name);
                }
                continue;
            }
            if let Some(name) = code.names.get(id).cloned() {
                code.names
                    .insert(*id, format!("{name}{}", "$iv".repeat(code.frames.len())));
            }
        }
        for (index, id) in lambda_parameters.iter().enumerate() {
            if unused.get(index).copied().unwrap_or(false) {
                continue;
            }
            code.declare_at(
                *id,
                &descriptors[index],
                parameter_slots[index],
                parameter_start,
            );
            // A value class over a primitive that is the platform element of a `Map.keys` receiver (see
            // `platform_keys_receiver`): its reads are checked (`Code::platform_value_locals`).
            if platform_selector
                && index == 0
                && matches!(parameters.first(), Some(kt_front::types::Type::Class { id: class_id, nullable: false, .. })
                    if crate::code::value_class_underlying(class_id).as_deref() == Some(descriptors[0].as_str()))
            {
                code.platform_value_locals.insert(*id);
            }
            // The entry of a Java map's `entries` (`platform_entries_receiver`) is a platform value.
            if platform_entry && index == 0 {
                code.platform_entry_locals.insert(*id);
            }
        }
    }
    let outer_reference = std::mem::replace(&mut code.in_reference, lambda.from_reference);
    let outer_local = code.marker_local.take();
    code.marker_scope
        .push(marker_suffix.trim_end_matches("$iv").to_owned());
    code.lambda_scope.push((base, 0));
    // The receiver of a lambda is named after the inline function that takes it (`$this_run`).
    let outer_callee = receiver.then(|| std::mem::replace(&mut code.callee, callee.to_owned()));
    let returns_before = code.returns;
    // A `return@label` of the lambda jumps to the end of its value; a `Unit` lambda's, past the
    // `nop` its body ends with (below).
    let lambda_return = code.new_label();
    let lambda_result = if unit {
        "V".to_owned()
    } else {
        code::descriptor(&lambda.return_type).unwrap_or_else(|_| OBJECT.to_owned())
    };
    code.lambda_returns.push((
        lambda.key,
        lambda_return,
        lambda_result,
        false,
        code.try_frames.len(),
    ));
    let body_start = code.here();
    let body_base = code.next_slot();
    code.body_depth += 1;
    let stack_base = caller_stack(code).map_or(usize::MAX, |stack| stack.len());
    code.body_stack_bases.push(stack_base);
    code.inline_body_slots.push(body_base);
    code.node_spills_live.push(0);
    facades.begin_lambda_scope(code.file);
    code.inline_lambda_depth += 1;
    // A lambda passed by name keeps its lines: they are the caller's, and map to themselves (derived from kotlinc
    // output, probe `a`: `line 4: 102` and no source entry for the body's line 4).
    let outer_body_lines = if by_name_lambda {
        code.body_lines.take()
    } else {
        None
    };
    let pushed = lambda_value(code, facades, lambda, declared_result.as_deref());
    if by_name_lambda {
        code.body_lines = outer_body_lines;
    }
    let loop_tail = std::mem::take(&mut code.loop_tail_unit);
    code.inline_lambda_depth -= 1;
    let start = *code
        .smap_start
        .get_or_insert_with(|| facades.ranges(code.file).len());
    facades.end_lambda_scope(code.file, start, code.line_entries_mut());
    code.body_depth -= 1;
    code.body_stack_bases.pop();
    code.inline_body_slots.pop();
    code.node_spills_live.pop();
    let body_end = code.here();
    code.renumber_regions
        .push((body_start, body_end, body_base));
    let mut unit_return = None;
    if let Some((_, _, _, true, _)) = code.lambda_returns.pop() {
        if unit {
            unit_return = Some(lambda_return);
        } else {
            code.mark(lambda_return);
        }
    }
    // A lambda body that returns from the function does not add the lambda's own end `nop`, as kotlinc has it.
    // One that returns only on a branch (`forEach { if (c) return it }`) ends as any other body
    // (derived from kotlinc output).
    let branch_returns = code.returns != returns_before && !diverges;
    let returns = code.returns != returns_before && diverges;
    if let Some(outer) = outer_callee {
        code.callee = outer;
    }
    code.lambda_scope.pop();
    code.marker_scope.pop();
    code.marker_local = outer_local;
    code.in_reference = outer_reference;
    if receiver {
        code.outer_receivers.pop();
        code.receiver_key = outer_receiver_key;
    }
    code.receiver = outer_receiver;
    let pushed = pushed?;
    // A body that is a call of a function returning `Nothing` (`fail("always")`) is discarded and followed by kotlinc's
    // `KotlinNothingValueException`, which ends the path, so the code after the inlined call is dead (derived from
    // kotlinc output, sweep `d12` line 63: `runCatching<Nothing> { fail(..) }` is `invokestatic fail; pop; new
    // KotlinNothingValueException; dup; invokespecial; athrow`, then the handler).
    // An inline body that returns a `Nothing` value (the lambda's `getOrThrow()` of a `Result<Nothing>`) is followed by
    // the exception too, unless its code throws (derived from kotlinc output, probe `n1` of row 15h246b3: `runCatching {
    // runCatching { throw e }.getOrThrow() }`: `throwOnFailure; new KotlinNothingValueException; athrow`, then the handler).
    let nothing_body = lambda_ends_with_nothing(lambda)
        || (lambda_ends_with_inline_nothing(lambda) && !code::ends_with_athrow(code));
    if nothing_body {
        code::discard(code, &pushed);
        code::nothing_value_exception(code);
    }
    let pushed = if diverges && (pushed == "V" || nothing_body) {
        result.clone()
    } else {
        pushed
    };
    let mut result_temp: Option<(u16, String)> = None;
    // Whether the lambda leaves a value on the stack (a `Unit` lambda whose value the library
    // pops leaves none).
    let mut leaves_value = true;
    let mut deferred_unit = false;
    let mut dropped_unit = false;
    // A stored `Unit` inline call's two `nop`s, whose `Unit` is marked with the call's line before it.
    let mut stored_nops = false;
    let consumed = if unit {
        // A `Unit` lambda's value is dropped. The library pops the `Unit` that its call returns,
        // and otherwise the `Unit` object is pushed.
        let lambda_end = match &*lambda.body {
            Expr::Block { end_line, .. } => Some(*end_line),
            _ => None,
        };
        // A value coerced to `Unit` (`forEach { x -> ys.map { .. } }`, `apply { xs.fold(..) }`) is
        // dropped with no line: the line an expansion wrote after it is the lambda's return's, which
        // marks it again (derived from kotlinc output).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
        if (!inline_only || pushed == "V")
            && std::mem::take(&mut code.line_after_expansion)
            && let Some(last) = code.last_line()
        {
            code.drop_line_at_end(last);
            code.line_reset_at = Some(code.line_count());
        }
        let popped_value = match pushed.as_str() {
            "V" => code.last_real_is_pop(),
            // The `Unit` object a body ends with (`{ }`) is not pushed and popped: kotlinc's
            // pop-backward propagation drops the pair.
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/PopBackwardPropagationTransformer.kt:transform
            "Lkotlin/Unit;" if code.drop_last_unit_push() => {
                dropped_unit = true;
                true
            }
            "J" | "D" => {
                code.op(op::POP2);
                true
            }
            // A discarded constant that ends the body (`"x".also { null }`, `{ 5 }`) is pushed and popped by kotlinc,
            // and its pop-backward propagation makes the push a `nop` (derived from kotlinc output, probe `a6`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/PopBackwardPropagationTransformer.kt:combineWithPop
            _ if code.nop_last_pure_constant() => true,
            _ => {
                code.op(op::POP);
                true
            }
        };
        // A `Unit` inline call stored in a local (`val r = run { Unit }`): its body's `nop` and a second one
        // on the call's line come before the `Unit` that the store takes (derived from kotlinc output, probes
        // `r19q5b1`, `p3`: `iconst_0; istore_1; nop; nop; getstatic Unit; astore_0`).
        if inline_only
            && (dropped_unit || pushed == "V")
            && !returns
            && stored_unit
            && !matches!(following.first(), Some(Insn::Op(op::POP)))
        {
            // A body that ends with an assignment (`val u = run { x = 3 }`, `with(c) { n = 3 }`, `run { a[0] = 3 }`)
            // has one `nop` only, after its locals end, as its discarded form does (derived from kotlinc output,
            // probes `qk`, `qf`, `ql`; the `Unit` is still marked with the call's line before it).
            let assignment = lambda_ends_with_assignment(lambda)
                && lambda_unit_end(lambda).is_none_or(|end| Some(end) == call_line);
            if let Some(line) = lambda_end.or(call_line) {
                raw_line(code, line);
            }
            if assignment {
                let body_end = code.scope_body_end();
                code.close_lambda_scope(scope, body_end, parameter_start);
                code.op(op::NOP);
            } else {
                code.op(op::NOP);
                // The body's locals end before the second `nop`, as kotlinc's do.
                let body_end = code.scope_body_end();
                code.close_lambda_scope(scope, body_end, parameter_start);
                if let Some(line) = call_line {
                    raw_line(code, line);
                }
                code.op(op::NOP);
            }
            stored_nops = true;
            code.stored_unit_pushed = true;
        } else if inline_only
            && dropped_unit
            && !returns
            && matches!(following.first(), Some(Insn::Op(op::POP)))
        {
            // The pair `getstatic Unit; pop` becomes a `nop` on the lambda's line.
            if let Some(line) = lambda_end.or(call_line) {
                raw_line(code, line);
            }
            code.op(op::NOP);
        } else if inline_only {
            if !returns {
                if popped_value {
                    // A multi-line `@InlineOnly` `Unit` lambda whose body ended in `pop` (e.g.
                    // `apply { fn(this) }` spanning lines) emits a `nop` on its closing `}` line;
                    // a single-line one (`apply { fn(this) }`) emits no `nop`.
                    // A body whose last statement is an inline call without lambdas (`it[k] = v`, the inline
                    // `set`) resets kotlinc's mark, so the lambda's end `nop` is written on its line too
                    // (derived from kotlinc output, probes `p1` `b`, `c`, `g` and fixture `also15u48ba`).
                    if let Some(end_line) = lambda_end
                        && (Some(end_line) != call_line
                            || (lambda_inline_call_value_end(lambda).is_some()
                                && matches!(following.first(), Some(Insn::Op(op::POP)))
                                && code.line_reset_at == Some(code.line_count())))
                    {
                        raw_line(code, end_line);
                        code.op(op::NOP);
                    }
                } else {
                    // A void call (`println(this)`) inside `@InlineOnly` `apply`/`also` emits one
                    // `nop` on the closing `}` (or call) line, with no follow-up `unit_nop_pending`.
                    // A `Unit` the library keeps (`use { it.mark(1) }` stores it) emits none.
                    // kotlinc's mark is deduplicated: a body that ends on the closing line after a
                    // plain call (`also { g(1) }`) emits no `nop`; an inline call (`println`) resets it.
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
                    if matches!(following.first(), Some(Insn::Op(op::POP))) {
                        let line = lambda_end.or(call_line);
                        if line.is_none_or(|line| {
                            code.line_reset_at == Some(code.line_count())
                                || code.last_line() != Some(line)
                        }) {
                            if let Some(line) = line {
                                raw_line(code, line);
                            }
                            code.op(op::NOP);
                        }
                    }
                }
            }
        } else if pushed == "V" || popped_value {
            // The lambda's return is marked on its closing line (kotlinc's mark is deduplicated, and
            // an inline call in the body resets it), on a `nop`; the library's line follows on a
            // `nop` of its own (`unit_nop_pending`).
            // A body that returns ends its scope before the `nop`, which follows the scope's end.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
            // After a branch's `return` the mark is not reset: the return marked its line
            // (`forEach { if (pick(it)) return it }` on one line has no `nop`).
            // Such a lambda's end is in the lines of the body it is written in (a source inline
            // function's, mapped).
            // In a copy of a library class, the body's lines are the copy's virtual lines (`line_map`), and
            // so is its end (derived from kotlinc output: `observable`'s copy, `}` on line 75).
            let in_copy = code.line_map.is_some();
            let end = lambda_end.or(call_line).map(|line| {
                if branch_returns || in_copy {
                    code.map_line(line)
                } else {
                    line
                }
            });
            // A reference inlined as a lambda (`forEach(::println)`) writes no end `nop` of its own: kotlinc has one
            // `nop` on the loop's line, which the library's pending `nop` gives (derived from kotlinc output, probe `a1`).
            if !returns
                && !lambda.from_reference
                && let Some(line) = end
                && ((code.line_reset_at == Some(code.line_count()) && !branch_returns)
                    || code.last_line() != Some(line))
            {
                raw_line(code, line);
                code.op(op::NOP);
            }
            code.unit_nop_pending = !returns;
        }
        // The `return@label`s jump past the body's last `nop`, to what the library does after the
        // `invoke` (kotlinc's `endLabel` follows the lambda's final return).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
        if let Some(label) = unit_return {
            code.mark(label);
        }
        let popped = matches!(following.first(), Some(Insn::Op(op::POP)));
        // A `Unit` lambda whose value is discarded, returned straight after its `invoke` (`let`), leaves
        // no value: kotlinc does not load the `Unit`.
        let discarded_unit = code.lambda_discarded
            && is_unit_result(lambda)
            && matches!(following.first(), Some(Insn::Op(op::ARETURN)));
        let popped = popped || discarded_unit;
        // Only a lambda with a receiver whose value is popped is measured (`buildString { for .. }`, `apply { while .. }`);
        // `run { for .. }` as a statement and a returned value are not (probes `p6`, `p7`): refused.
        if loop_tail && (!popped || lambda.receiver.is_none()) {
            return Err(
                "a lambda whose last statement is a loop, and whose value is used, is not lowered yet (rows 15u35f2, 15u35f3)"
                    .to_owned(),
            );
        }
        leaves_value = !popped;
        // The body's locals end where the `Unit` value is pushed (`use { it.mark(1) }`), before it.
        if !discarded_unit {
            let body_end = code.scope_body_end();
            code.close_lambda_scope(scope, body_end, parameter_start);
            if top_level {
                keep_top_level_spills(code, &spills, spilled_from);
            } else if !placeholder && code.library_depth > 0 {
                for (slot, kind) in &spills {
                    code.reserve_spilled(*slot, if kind.wide() { 2 } else { 1 });
                }
            }
        }
        // Over one spilled value, the `Unit` value is pushed after its reload (a constant needs no
        // temporary nor `swap`).
        deferred_unit = !popped && spills.len() == 1 && result_temp.is_none();
        if !popped && !deferred_unit {
            if stored_nops && let Some(line) = call_line {
                raw_line(code, line);
            }
            code.insn(Insn::Field(
                op::GETSTATIC,
                "kotlin/Unit".to_owned(),
                "INSTANCE".to_owned(),
                "Lkotlin/Unit;".to_owned(),
            ));
        }
        // A discarded `Unit` returned straight after `invoke` leaves two `nop`s on the call's line
        // (the body's end and the return), as kotlinc writes them; its locals end after them.
        if discarded_unit {
            // A body that ends with a `try` statement ends on the lambda's closing `}` line, not the
            // call's (`with(x) { try { .. } catch .. finally { .. } }`, derived from kotlinc output,
            // `handlelines15s7h`).
            // A body that ends with an assignment has its locals end before its one `nop` (derived from
            // kotlinc output, probes `c6`, `c1a`: `$i$a$-run` is `iload; iadd; istore` only).
            // A multi-line body ends on its closing `}` line: its `nop` is inside the locals, and the call's
            // line gets the second one after them (derived from kotlinc output, probes `h2`, `h2b`).
            let assignment = lambda_ends_with_assignment(lambda)
                && lambda_unit_end(lambda).is_none_or(|end| Some(end) == call_line);
            if assignment {
                let body_end = code.scope_body_end();
                code.close_lambda_scope(scope, body_end, parameter_start);
            }
            if let Some(line) = lambda_unit_end(lambda).or(call_line) {
                raw_line(code, line);
            }
            code.op(op::NOP);
            // The locals end before the second `nop`, which has the call's line again, and the return
            // (`goto`) too.
            if !assignment {
                let body_end = code.scope_body_end();
                code.close_lambda_scope(scope, body_end, parameter_start);
                if let Some(line) = call_line {
                    raw_line(code, line);
                }
                code.op(op::NOP);
            }
            code.trailing_unit_line = call_line;
        }
        if top_level {
            code.reserved.truncate(reserved_before);
        }
        if returns {
            if let Some(line) = invoke_line {
                raw_line(code, line);
            }
            code.op(op::NOP);
        }
        usize::from(popped)
    } else if pushed == "V" && code.lambda_discarded {
        // A value-less body whose value is discarded (`run { x++ }` as a statement): no value is loaded, as kotlinc
        // has none, and the statement pops none (row 15r44c).
        code.no_value_expansion = true;
        // The body's locals end where its value would be (before the lambda's `nop`), as kotlinc's do.
        let body_end = code.scope_body_end();
        code.close_lambda_scope(scope, body_end, parameter_start);
        0
    } else {
        // A reference of another type (a generic getter's `Object`) is cast to the result. A primitive
        // result read from an `Object` (`let`'s `R` is `Int`, `it.second`) is unboxed through `Number`, as
        // kotlinc has it (derived from kotlinc output, `pairsafe15s1k`: `getSecond; checkcast Number; intValue`).
        // The erasure may be a bound (`Comparable` of `T : Comparable<T>`, row 15u37l2m, probe `pr`).
        if pushed.starts_with('L') && matches!(result.as_str(), "I" | "Z" | "C" | "J" | "D" | "F") {
            crate::lambda::unbox_result(code, &result)?;
        } else if declared_result.as_deref() != Some(pushed.as_str()) {
            crate::lambda::checkcast_result(code, &pushed, &result)?;
        }
        // The library's cast of an erased return, written after the lambda's scope (see `cast_in_scope` below).
        let mut deferred_cast: Option<(u32, Insn)> = None;
        let mut consumed = match unboxing(&result, following) {
            Some(()) => 2,
            None => 0,
        };
        // A primitive value that a copy of a library class returns is boxed in the lambda's scope, as
        // kotlinc's table of the copy ends the body after the box.
        // An erased return (`erased_return`) is boxed even when the call is expected as the primitive.
        // The library reads an erased return's value as a reference when it casts it (`minOf`'s `checkcast
        // Comparable`); a body that returns it as it is (`let`) gets the primitive.
        // An erased return that is stored in an `Object` local (`reduce`'s accumulator) is boxed too.
        let accumulated = erased_return
            && accumulator
            && matches!(following.first(), Some(Insn::Var(op::ASTORE, _)));
        let read_erased = erased_return
            && matches!(following.first(), Some(Insn::Type(op::CHECKCAST, _)))
            || accumulated;
        if accumulated && !result.starts_with('L') {
            code.lambda_erased_box = true;
        }
        let boxes = consumed == 0
            && !result.starts_with('L')
            && (expected != Some(result.as_str()) || read_erased);
        // A `kotlin.Result` value passed to the generic `T` of `Result.constructor-impl` is boxed by its
        // `box-impl` first (`runCatching { h() }` is a `Result<Result<Int>>`: kotlinc writes `invokestatic
        // Result.box-impl` before the outer `constructor-impl`). The same lambda's value returned as `R`
        // (`run { h() }`) is not boxed. Derived from kotlinc output (probes `target/s22/m3.kt`, `m7.kt`).
        // A `Result` value that `map` adds to its destination list is boxed too (`listOf(s).map { tokenize(it) }`:
        // `Result.box-impl; aload; swap; Collection.add`; derived from kotlinc output, probe `rm`, row 15u39c6).
        let into_generic = matches!(
            following.first(),
            Some(Insn::Method(op::INVOKESTATIC, owner, name, _, _))
                if owner == "kotlin/Result" && name == "constructor-impl"
        ) || following.iter().take(4).any(|insn| {
            matches!(insn, Insn::Method(op::INVOKEINTERFACE, _, name, desc, _)
                if name == "add" && desc == "(Ljava/lang/Object;)Z")
        });
        // A module value class with a reference underlying returned as `R` (`map { it }` over `List<Sku>`, `let { it }`)
        // is boxed by its `box-impl` where the value leaves the lambda as an `Object` (derived from kotlinc output,
        // probe `e10a`: `aload; box-impl; astore` for `let`, `box-impl; invokeinterface add` for `map`).
        let value_result = consumed == 0
            && result.starts_with('L')
            && code::is_module_value_class(&return_type)
            && matches!(&return_type, Type::Class { id, .. }
                if code::value_class_underlying(id).as_deref() == Some(result.as_str()));
        // The `Result` of a `fold` whose `onSuccess` is a function value is boxed where it joins that value (`box-impl`).
        let erased_join_box = erased_join
            && consumed == 0
            && result == "Ljava/lang/Object;"
            && code::is_non_null_result(&return_type);
        let boxes = boxes
            || value_result
            || erased_join_box
            || consumed == 0
                && into_generic
                && result == "Ljava/lang/Object;"
                && matches!(&return_type, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Result");
        // A value class result is boxed by its `box-impl`, as kotlinc boxes it (`map { it.toUInt() }`).
        if boxes && box_in_scope {
            code::box_checked(code, &result, &return_type);
        }
        // The library's cast of the `invoke` result (`checkcast Iterable` of `flatMap`'s transform) is
        // in the lambda's scope, before the library marks its line again (derived from kotlinc output:
        // the lambda's locals of `flatMap { it.split(..) }` end after the cast).
        let mut cast_in_scope = false;
        if consumed == 0
            && !inline_only
            && result.starts_with(['L', '['])
            && let Some(cast @ Insn::Type(op::CHECKCAST, _)) = following.first()
        {
            // An `@InlineOnly` expansion's optional end `nop` right before the cast is dropped: its
            // line goes to the cast, as kotlinc's locals of the expansion end before that line
            // (derived from kotlinc output: `.run { .. map { } }` as a `flatMap` lambda's value).
            code.drop_expansion_end_nop();
            // A cast to the class the lambda's value already has is left out (`associate { k to v }`
            // returns a `Pair`, and kotlinc has no `checkcast Pair`; derived from kotlinc output,
            // `safechain15s4`).
            let same_class = matches!(cast, Insn::Type(_, class) if pushed == format!("L{class};"));
            if !same_class {
                // An erased return read as a reference (`maxByOrNull`'s `R`: `checkcast Comparable`) is cast after
                // the lambda's scope ends, on the library's line of the `invoke`, as kotlinc writes it: the cast
                // is the first instruction after the scope (derived from kotlinc output, fixture `maxby15u45b4a`:
                // `line 19: 70` at the `checkcast`, the inlined `it` ends at 70).
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
                match invoke_line {
                    Some(line) if read_erased => deferred_cast = Some((line, cast.clone())),
                    _ => code.insn(cast.clone()),
                }
                cast_in_scope = true;
            }
            consumed = 1;
        }
        // When an `@InlineOnly` lambda's value ends with a multi-line braced `if`/`when`/`try`,
        // kotlinc emits a `nop` on that expression's closing `}` line inside the lambda's scope.
        // The lambda's return is on the line where its value ends, written again after an inline
        // call (whose expansion leaves no last line), and becomes a `nop` that the cleanup keeps
        // when nothing else is on that line (`MethodInliner.processReturns`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
        code.lambda_return_line = false;
        code.lambda_value_nop = false;
        if inline_only {
            if let Some(end_line) = lambda_closing_brace_line(lambda) {
                code.line(end_line);
                code.op(op::NOP);
            } else if let Some(end_line) = lambda_inline_value_end(lambda) {
                // The inner call's line written after its expansion marks nothing when the return
                // follows at once: kotlinc's next mark is the return's.
                let value_line = match &*lambda.body {
                    Expr::Block { statements, .. } => match statements.last() {
                        Some(Statement::Expr(value)) => value.line(),
                        _ => 0,
                    },
                    other => other.line(),
                };
                if value_line != 0 && value_line != end_line {
                    code.drop_line_at_end(value_line);
                }
                raw_line(code, end_line);
                code.optional_nop();
                code.lambda_return_line = true;
            } else if let Some(end_line) = lambda_inline_call_value_end(lambda)
                && !code.ends_with_nop()
                && (code.line_reset_at == Some(code.line_count()) || code.line_is_at_end())
            {
                // A value that is an inline call without lambdas (`it.trim()`) left no last line:
                // the lambda's `return` marks its line again, on a `nop` in the lambda's scope
                // (derived from kotlinc output); a cast result has its line written already.
                if !code.line_is_at_end() {
                    raw_line(code, end_line);
                }
                code.optional_nop();
                code.lambda_return_line = true;
                code.lambda_value_nop = true;
            } else if let Some(end_line) = lambda_call_value_end(lambda)
                && code.last_line() != Some(end_line)
            {
                // A value that is a call spanning lines returns on its last line, unless that line
                // is marked last already (kotlinc's return mark is deduplicated).
                raw_line(code, end_line);
                code.optional_nop();
            }
        } else if let Some(end_line) = lambda_closing_brace_line(lambda) {
            // A value that is a multi-line braced `when`/`if`/`try` ends on its closing `}` line, with
            // a `nop`, in a body with locals of its own too (`flatMap { when (h) { .. } }`).
            code.line(end_line);
            code.op(op::NOP);
        } else if let Some(end_line) = lambda_call_value_end(lambda)
            && code.last_line() != Some(end_line)
        {
            // A value that is a call spanning lines returns on its last line, in a function's body too
            // (`fold { r, n -> r.f(\n n,\n g\n) }`), on a `nop`.
            raw_line(code, end_line);
            code.optional_nop();
        } else if let Some(end_line) = lambda_inline_value_end_with_lambdas(lambda)
            && (cast_in_scope || !matches!(following.first(), Some(Insn::Op(op::POP))))
            && (code.line_reset_at == Some(code.line_count())
                || code.last_line() != Some(end_line)
                || code.line_is_at_end())
        {
            // A value that is an inline call with lambdas (`flatMap { x.split(..).filter { } }`)
            // returns on its last line after the library's cast of the result, on a `nop`: the
            // expansion's own `nop` is before the cast (derived from kotlinc output). With no cast
            // (`map { x -> ys.map { .. } }`), the return's `nop` follows the expansion's.
            raw_line(code, end_line);
            code.optional_nop();
        } else if let Some(end_line) = lambda_inline_value_end_with_lambdas(lambda)
            && consumed == 0
            && code.line_reset_at == Some(code.line_count())
        {
            // A value that is an inline call with lambdas (`mapValues { it.value.map { .. } }`) left
            // no last line: the lambda's `return` marks the value's line again, on a `nop` after the
            // expansion's own (derived from kotlinc output: `WebFormKt.formParametersFrom`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
            raw_line(code, end_line);
            code.optional_nop();
        } else if let Some(end_line) = lambda_inline_call_value_end(lambda) {
            // A lambda of a function with a body of its own whose value is an inline call without
            // lambdas (`map { it.trim() }`) returns on the value's last line: the expansion reset
            // kotlinc's last line, so the return marks it again, on a `nop` (`processReturns`).
            if !code.ends_with_nop()
                && (code.line_reset_at == Some(code.line_count())
                    || code.last_line() != Some(end_line)
                    || code.line_is_at_end())
            {
                // In a copy of a library's method the value's line is the copy's mapped line (`4132`).
                // A lambda literal written in a user inline body (`getOrPut { mutableListOf() }` in `Bus.subscribe`, copied
                // into `main`: `line 16`, not the body's raw `line 5`) maps through the body's lines, as its own line does.
                // Derived from kotlinc output: probes p5, p6 (`P5Kt` main), sweep `a31` (`line 22` extra entries).
                let mapped = if code.line_map.is_some() || code.body_lines.is_some() {
                    code.map_line(end_line)
                } else {
                    end_line
                };
                raw_line(code, mapped);
                code.optional_nop();
            }
        }
        let body_end = code.scope_body_end();
        code.close_lambda_scope(scope, body_end, parameter_start);
        if let Some((line, cast)) = deferred_cast.take() {
            raw_line(code, line);
            code.insn(cast);
        }
        if top_level {
            keep_top_level_spills(code, &spills, spilled_from);
        } else if !placeholder && code.library_depth > 0 {
            for (slot, kind) in &spills {
                code.reserve_spilled(*slot, if kind.wide() { 2 } else { 1 });
            }
        }
        if boxes && !box_in_scope {
            code::box_checked(code, &result, &return_type);
        }
        // The result is kept in a slot while the spilled values are reloaded, as kotlinc restores
        // the stack (`restoreStackWithReturnValue`); only a reference over one value becomes a
        // `swap` (the temporary-value elimination's `astore t; aload x; aload t`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/StackTransformationUtils.kt:restoreStackWithReturnValue
        let result_reference = (if boxes {
            crate::lambda::boxed(&result)
        } else {
            result.clone()
        })
        .starts_with(['L', '[']);
        // A primitive spilled value (`iload x`) is no such pattern either (derived from kotlinc output,
        // `ParserKt.parseStatus`: `astore 8; iload 7; aload 8`).
        let spilled_reference = spills.iter().all(|(_, kind)| matches!(kind, Kind::A));
        if spills.len() >= 2 || (!spills.is_empty() && (!result_reference || !spilled_reference)) {
            let descriptor = if boxes {
                crate::lambda::boxed(&result)
            } else {
                result.clone()
            };
            let slot = if top_level {
                let width: u16 = code.spill_depth
                    + spills
                        .iter()
                        .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
                        .sum::<u16>();
                let index = code.insn_count();
                code.store(&descriptor, 0);
                code.spill_sites.push((index, width));
                width
            } else {
                let end = spills
                    .iter()
                    .map(|(slot, kind)| slot + if kind.wide() { 2 } else { 1 })
                    .max()
                    .unwrap_or(0)
                    .max(marker_slot + 1);
                let index = code.insn_count();
                code.store(&descriptor, end);
                if placeholder {
                    // `createReturnValueVariable`: the first slot above the live spill handles of the node.
                    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/LocalVariablesManager.kt:createReturnValueVariable
                    code.inner_spills.push((index, spill_total));
                }
                end
            };
            result_temp = Some((slot, descriptor));
        }
        consumed
    };
    // With one spilled value the result is on top, and the value goes back under it with a `swap`. With
    // more, the result is kept in a temporary while the values are reloaded, as kotlinc does.
    for (at, (slot, kind)) in spills.iter().enumerate() {
        if top_level {
            let index = code.insn_count();
            code.load(kind.descriptor(), 0);
            code.spill_sites.push((index, *slot));
        } else {
            let index = code.insn_count();
            code.load(kind.descriptor(), *slot);
            code.inner_spills.push((index, spill_offsets[at]));
        }
        if result_temp.is_none() && leaves_value && !deferred_unit {
            code.op(op::SWAP);
        }
    }
    if deferred_unit {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "kotlin/Unit".to_owned(),
            "INSTANCE".to_owned(),
            "Lkotlin/Unit;".to_owned(),
        ));
    }
    if let Some((slot, descriptor)) = result_temp {
        if top_level {
            let index = code.insn_count();
            code.load(&descriptor, 0);
            let width: u16 = code.spill_depth
                + spills
                    .iter()
                    .map(|(_, kind)| if kind.wide() { 2 } else { 1 })
                    .sum::<u16>();
            code.spill_sites.push((index, width));
        } else {
            let index = code.insn_count();
            code.load(&descriptor, slot);
            if placeholder {
                code.inner_spills.push((index, spill_total));
            }
        }
    }
    Ok(consumed)
}
