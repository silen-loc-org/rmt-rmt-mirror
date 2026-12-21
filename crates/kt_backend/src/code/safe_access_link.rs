use super::*;

/// Whether the lambda argument of the inline call `plain` reads the place `receiver` reads.
pub(super) fn lambda_rereads_receiver(plain: &Expr<'_>, receiver: &Expr<'_>) -> bool {
    match plain {
        Expr::Call { args, .. } => args.iter().any(|arg| {
            matches!(arg, Argument::Value(Expr::Lambda(lambda)) if reads_again(&lambda.body, receiver))
        }),
        _ => true,
    }
}

/// Whether a lambda body reads the place `receiver` reads (`same_place`) anywhere. A body shape this
/// walk does not know counts as a read, so no gap is added for it.
/// Derived from kotlinc output (probes `q1` and `q6` of row 15u43aaaa): a receiver read again in the
/// body keeps its temporary as a used slot, so the elvis left as an argument takes no gap.
pub(super) fn reads_again(body: &Expr<'_>, receiver: &Expr<'_>) -> bool {
    if same_place(body, receiver) {
        return true;
    }
    let any_opt = |e: &Option<Box<Expr<'_>>>| e.as_ref().is_some_and(|e| reads_again(e, receiver));
    match body {
        Expr::Const { .. } | Expr::GetLocal { .. } | Expr::This { .. } => false,
        Expr::GetProperty {
            dispatch,
            extension,
            ..
        } => any_opt(dispatch) || any_opt(extension),
        Expr::Call {
            dispatch,
            extension,
            args,
            ..
        } => {
            any_opt(dispatch)
                || any_opt(extension)
                || args.iter().any(|arg| match arg {
                    Argument::Value(e) => reads_again(e, receiver),
                    Argument::Vararg(items, _) => {
                        items.iter().any(|(_, e)| reads_again(e, receiver))
                    }
                    Argument::Default => false,
                })
        }
        Expr::Template { parts, .. } => parts.iter().any(|e| reads_again(e, receiver)),
        // A lambda body of several statements (`{ val x = ..; x }`): each statement is read in turn.
        Expr::Block { statements, .. } => statements.iter().any(|statement| match statement {
            kt_front::fir::Statement::Expr(e) => reads_again(e, receiver),
            kt_front::fir::Statement::Local { value: Some(e), .. } => reads_again(e, receiver),
            kt_front::fir::Statement::Local { value: None, .. } => false,
            _ => true,
        }),
        _ => true,
    }
}

/// Whether an inline lambda's body returns from the function that holds it (`{ return it }`).
pub(super) fn returns_out_of(lambda: &kt_front::fir::Lambda<'_>) -> bool {
    let out =
        |expr: &Expr<'_>| matches!(expr, Expr::Return { target, .. } if *target != lambda.key);
    match lambda.body.as_ref() {
        expr @ Expr::Return { .. } => out(expr),
        Expr::Block { statements, .. } => statements.iter().any(
            |statement| matches!(statement, kt_front::fir::Statement::Expr(expr) if out(expr)),
        ),
        _ => false,
    }
}

/// Whether a branch was emitted before the next instruction (an `if` expression, a `return` in an `if`, a loop).
/// Derived from kotlinc output (row 15u47a): with a branch before it, a `let { return it }` receiver is stored.
pub(super) fn has_earlier_jump(code: &Code<'_>) -> bool {
    code.insns.iter().any(|insn| {
        matches!(
            insn,
            Insn::Jump(..) | Insn::TableSwitch { .. } | Insn::LookupSwitch { .. }
        )
    })
}

/// Whether a safe-call receiver is a link of a chain (a safe call or safe read, through smart casts).
/// Whether a safe call is a non-inline call on the value of a safe call of a non-inline function that returns a
/// primitive (`a?.area()?.toInt()` with `area(): Double`): the link before it can leave its value raw.
pub(super) fn primitive_link_receiver(expr: &Expr<'_>) -> bool {
    let Expr::Call {
        function,
        dispatch,
        extension,
        ..
    } = expr
    else {
        return false;
    };
    if function.flags.inline {
        return false;
    }
    let mut receiver = extension.as_deref().or(dispatch.as_deref());
    while let Some(Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    }) = receiver
    {
        receiver = Some(operand);
    }
    let Some(Expr::Call {
        function: inner,
        safe: true,
        ..
    }) = receiver
    else {
        return false;
    };
    !inner.flags.inline
        && descriptor(&inner.return_type)
            .is_ok_and(|d| matches!(d.as_str(), "Z" | "C" | "B" | "S" | "I" | "J" | "F" | "D"))
}

pub(super) fn is_chain_link(receiver: &Expr<'_>) -> bool {
    let mut link = receiver;
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = link
    {
        link = operand;
    }
    matches!(
        link,
        Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
    )
}

/// Whether a statement is a safe call on a `String.plus` link (`p?.plus("b")?.length`).
pub(super) fn string_plus_chain_statement(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Call {
            safe: true,
            dispatch,
            extension,
            ..
        }
        | Expr::GetProperty {
            safe: true,
            dispatch,
            extension,
            ..
        } => {
            let receiver = extension.as_deref().or(dispatch.as_deref());
            receiver.is_some_and(string_plus_link)
        }
        _ => false,
    }
}

/// Whether a safe-call receiver is a safe `String.plus` (`p?.plus("a")` of `p?.plus("a")?.uppercase()`), through smart casts.
pub(super) fn string_plus_link(receiver: &Expr<'_>) -> bool {
    let mut link = receiver;
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = link
    {
        link = operand;
    }
    matches!(link, Expr::Call { safe: true, function, extension, args, .. }
        if on_dispatch_string_plus(function, args, extension.is_some()))
}

/// Whether a safe read is the underlying property of a value class over a primitive, of a chain link (`e?.id?.seq`):
/// the link before it leaves its value raw. Derived from kotlinc output (`s15u39e10a2b1n`).
pub(super) fn raw_underlying_read(
    property: &kt_front::fir::PropertyTarget<'_>,
    receiver: &Expr<'_>,
) -> bool {
    let kt_front::fir::PropertyTarget::Property(symbol) = property else {
        return false;
    };
    let Owner::Class(class) = &symbol.owner else {
        return false;
    };
    symbol.constructor_parameter.is_some()
        && is_chain_link(receiver)
        && is_module_value_class(&receiver.ty())
        && value_class_underlying(class)
            .is_some_and(|underlying| !underlying.starts_with('L') && !underlying.starts_with('['))
}

/// Whether a safe read is the underlying property of a value class over a reference (`it?.raw` of `Email?`
/// over `String`), a plain receiver and not a chain link: its value is the receiver's own (`null` stays `null`).
pub(super) fn raw_reference_read(
    property: &kt_front::fir::PropertyTarget<'_>,
    receiver: &Expr<'_>,
) -> bool {
    let kt_front::fir::PropertyTarget::Property(symbol) = property else {
        return false;
    };
    let Owner::Class(class) = &symbol.owner else {
        return false;
    };
    symbol.constructor_parameter.is_some()
        && !is_chain_link(receiver)
        && matches!(receiver.ty(), Type::Class { id, .. } if id == *class)
        && value_class_underlying(class).is_some_and(|underlying| underlying.starts_with('L'))
}

pub(super) fn safe_access_link<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    smart: Option<Type>,
    fallback: Option<&Expr<'a>>,
    access_line: u32,
    access: impl FnOnce(Expr<'a>) -> Expr<'a>,
) -> Result<String, String> {
    // The safe access is a block whose temporary holds the receiver: its declaration marks the
    // line where the receiver starts, before the receiver is computed.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    // A link of a chain (`a?.b?.c`) jumps to the null exit of the whole chain, and leaves its value for
    // the next link, as kotlinc folds the chain.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt
    let quiet_tail = std::mem::take(&mut code.quiet_tail);
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt
    // (derived from kotlinc output, probe `e?.id?.seq`: the inner link's value is never boxed, the underlying read takes it raw).
    let raw_consumer = std::mem::take(&mut code.raw_chain_consumer);
    let primitive_consumer = std::mem::take(&mut code.primitive_chain_consumer);
    let raw_out = std::mem::take(&mut code.raw_link_out);
    let chain_null = code.chain_null.take();
    let chain_builder = std::mem::take(&mut code.chain_builder);
    let chain_elvis = std::mem::take(&mut code.chain_elvis);
    let inline_access = std::mem::take(&mut code.safe_inline_access);
    let let_return = std::mem::take(&mut code.safe_let_return);
    let builder_access = std::mem::take(&mut code.safe_builder_access);
    // The left side of an elvis statement is discarded, and its right side runs on the null path.
    let discarding = std::mem::take(&mut code.safe_discard) && fallback.is_some();
    let elvis_cast = std::mem::take(&mut code.safe_elvis_cast);
    let elvis_init = std::mem::take(&mut code.local_elvis);
    let elvis_right = std::mem::take(&mut code.elvis_right_access);
    let dropping = std::mem::take(&mut code.safe_drop) && fallback.is_none();
    let receiver_start = expr_start_line(receiver);
    // A safe access on a line of its own (`r.header("h")\n?.let { }`): the line entries between the
    // receiver's temporary's store and its loads keep kotlinc from folding the temporary into `dup`s
    // (`TemporaryVariablesEliminationTransformer`), so the receiver is stored, tested and read again
    // on their lines, and the null path pushes `null` itself (derived from kotlinc output).
    // The receiver's line: its own (a call's name), else where it starts.
    // A link of a chain reads the temporary of the link before it, whose expression starts where
    // the chain starts (derived from kotlinc output).
    let receiver_is_link = {
        let mut link = receiver;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = link
        {
            link = operand;
        }
        matches!(
            link,
            Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
        )
    };
    let receiver_line = if receiver.line() != 0 && !(receiver_is_link && receiver_start != 0) {
        receiver.line()
    } else {
        receiver_start
    };
    let multiline = chain_null.is_none()
        && !discarding
        && access_line != 0
        && receiver_line != 0
        && access_line != receiver_line
        && !code.in_reference
        && code.frames.is_empty();
    // A local that is the receiver of a link before a `String.plus` with its temporary is tested and read
    // again, as in a multiline chain: the null label has a predecessor that is not rewritable, so
    // `simplifyKnownSafeCallPatterns` rewrites none of its jumps (derived from kotlinc output, `safechain15s4b`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:simplifyKnownSafeCallPatterns
    let local_receiver = (multiline || chain_builder) && matches!(receiver, Expr::GetLocal { .. });
    // With an elvis, its value is stored in a temporary of its own too, tested and read again.
    // A value that is never null needs no temporary of the elvis.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
    let fused = std::mem::take(&mut code.safe_fused);
    // A `String.plus` with an elvis keeps its value in the elvis's temporary, tested and read again
    // (derived from kotlinc output, probes `e1`, `e2`, `e4`: `astore_1; aload_1; ifnull; aload_1; goto`).
    let builder_elvis = builder_access && fallback.is_some();
    // A link after a `String.plus` link keeps its value in the elvis's temporary too (`p?.plus("a")?.uppercase() ?: "none"`:
    // `astore_1` for the link's value, `astore_2` for the elvis's; derived from kotlinc output, probe `e12`).
    let plus_chain_elvis = fallback.is_some() && !discarding && string_plus_link(receiver);
    let plus_elvis = builder_elvis || plus_chain_elvis;
    // A `String.plus` elvis on lines of its own is not byte-identical yet (probe `e8`: kotlinc's `line 2: 0` for the
    // receiver's line at offset 0 is missing): refused until lowered (row 15u36ah4a).
    if plus_elvis && multiline {
        return Err(
            "a `String.plus` elvis on lines of its own is not lowered yet (row 15u36ah4a)"
                .to_owned(),
        );
    }
    let elvis_temporary =
        (multiline && !local_receiver && fallback.is_some() && !fused) || (plus_elvis && !fused);
    // The receiver is a link of a chain (`a()?.b\n?.let { }`), whose temporaries all stay.
    let chain_receiver = {
        let mut link = receiver;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = link
        {
            link = operand;
        }
        matches!(
            link,
            Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
        )
    };
    let multiline_chain = multiline && !local_receiver && chain_receiver;
    if multiline && !local_receiver && (fallback.is_none() || multiline_chain) {
        // The access's line, then the receiver's, both at the receiver's first instruction. A
        // chain keeps the line of its start before them (derived from kotlinc output).
        let access_mapped = code.map_line(access_line);
        let start_mapped = code.map_line(receiver_start);
        if multiline_chain {
            while code.line_is_at_end() {
                code.lines.pop();
            }
            // The folded chain is a `when` on the first link's line whose condition is the `&&`s
            // of the links' tests, each on its link's line, outermost first: the first link's line,
            // the last's, the ones before it down to the second, then the start (derived from
            // kotlinc output: `header(..)\n?.trim()\n?.takeIf { }\n?.substringAfter(' ')` has
            // 126, 128, 127, 125).
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt:foldSafeCall
            // With an elvis, the folded `when` is the elvis's, on the line where the chain starts.
            let links = chain_link_lines(receiver);
            let first = links
                .last()
                .copied()
                .filter(|line| *line != 0 && fallback.is_none());
            let first_mapped = first.map_or(start_mapped, |line| code.map_line(line));
            code.raw_line(first_mapped);
            code.raw_line(access_mapped);
            for line in links.iter().take(links.len().saturating_sub(1)) {
                if *line != 0 {
                    let mapped = code.map_line(*line);
                    code.raw_line(mapped);
                }
            }
            code.raw_line(start_mapped);
        } else if code.line_is_at_end() && code.last_line() == Some(start_mapped) {
            code.lines.pop();
        }
        if !multiline_chain {
            code.raw_line(access_mapped);
            code.raw_line(start_mapped);
        }
    } else if multiline && local_receiver {
        code.line(access_line);
    } else if receiver_start != 0 {
        code.line(receiver_start);
    }
    let null = chain_null.unwrap_or_else(|| code.new_label());
    // The receiver of a link is the previous link with a smart cast to its non-null type.
    let mut link = receiver;
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = link
    {
        link = operand;
    }
    let chained = matches!(
        link,
        Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
    );
    if chained {
        code.chain_null = Some(null);
        code.chain_elvis = fallback.is_some();
    }
    // The receiver of a safe call on an inline call's value (`fold { }?.joinToString()`) is stored in a
    // temporary, allocated before the receiver's expansion, that is tested and read again; the null path
    // then pushes `null` itself (kotlinc's `astore; aload; ifnull; aload; ..; aconst_null`). An `@InlineOnly`
    // value (`takeIf`, `let`) is not stored: kotlinc tests it with `dup; ifnull` (measured on fixture
    // `unitlet15s8a`, `e1`, `e6`; derived from kotlinc output).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt
    // A `String.plus` of a link's value (`s?.trim()?.plus("a")`) keeps the link's temporary: its access
    // starts with `new StringBuilder`, not with the `aload` that `isRewritableSafeCallPart` requires.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:isRewritableSafeCallPart
    // A `String.plus` receiver that is a `val` or a parameter is read in place; any other receiver (a `var`, a call's
    // value) gets a temporary, which the builder keeps (derived from kotlinc output: `var t = p; t = t?.plus("y")`
    // stores `t` in a temporary, `val a = p; a?.plus("y")` and `p?.plus("y")` do not, `k1` stores a call's value).
    let builder_in_place = builder_access && val_local_receiver(code, receiver);
    // A `String.plus` link inside a safe-call chain whose receiver is not a `val` is a link with a temporary of its
    // own, which is not lowered yet (`p?.trim()?.plus("a")?.uppercase()` is a VerifyError at the base commit; row 15u36ah3).
    if builder_access && chain_null.is_some() && !builder_in_place {
        return Err(
            "a `String.plus` in the middle of a safe-call chain is not lowered yet (row 15u36ah3)"
                .to_owned(),
        );
    }
    let temporary_receiver = chain_null.is_none()
        && (!discarding || builder_access)
        && ((fallback.is_none()
            && matches!(link, Expr::Call { function, .. }
                if function.flags.inline && !crate::library::is_inline_only(facades, function)))
            || (multiline && !local_receiver)
            || (builder_access && chained)
            || (builder_access && !builder_in_place)
            // A `String.plus` link is a `when` of its own in kotlinc's IR, so the next link of the chain stores its value
            // (derived from kotlinc output, probe `e4`: `astore_1; aload_1; ifnull; aload_1; getstatic Locale.ROOT; toUpperCase`).
            || (chained && string_plus_link(receiver))
            // Derived from kotlinc output (probes of row 15u47a: `if (n < 0) return 0L; memo[n]?.let { return it }`
            // stores the receiver; without the jump or without the `return`, it is `dup`ed).
            || (let_return && has_earlier_jump(code)));
    // A chain whose last link keeps its temporary (a link on a line of its own) keeps every link's:
    // kotlinc folds a chain's `aload; ifnull; aload` into `dup`s only when every link matches, and
    // the line entries of that link keep it from matching. The folded chain's temporaries are taken
    // in the order the links run (derived from kotlinc output: `cookie(..)?.value\n?.let { }`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:isRewritableSafeCallPart
    let inner_temp = chain_null.is_some() && code.chain_temps;
    let outer_chain_temp = temporary_receiver && chained && multiline && !local_receiver;
    // A link's temporary is taken before its receiver is computed, unless the receiver is a link
    // itself, whose own temporary comes first.
    let late_slot = chained && (inner_temp || outer_chain_temp);
    // The folded chain declares each link's temporary in the condition of the link before it,
    // after that link's receiver is tested and before its access (`{ val t1 = a; t1 != null } &&
    // { val t2 = t1.let { }; t2 != null }`), and an elvis's temporary after the last link's test:
    // a variable takes its slot before its initializer is lowered.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt:foldSafeCall
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    let grant_link_temp = std::mem::take(&mut code.link_temp_request);
    // Every link that keeps its temporary asks the link before it, so that `t2` of
    // `getOrNull(1)?.split(",")\n?.filter { }` comes before `split`'s `vararg` array (derived from
    // kotlinc output, `safechain15s4`).
    let temporary_slot = ((temporary_receiver || inner_temp) && !late_slot)
        .then(|| code.temporary("Ljava/lang/Object;"));
    // A link folded into `dup`s still declares its temporary where kotlinc does, and the slot stays
    // until the chain ends: kotlinc removes the unused slot afterwards, which moves only the slots
    // of values above it that are used (`split`'s `vararg` array under `map`'s frame,
    // `safechaininline15s3a`). The first link's is taken before its receiver.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    // So does a single safe call: a local declared after it in an inlined lambda takes the unused
    // slot, which the lambda's renumbering then moves past the slots used before it
    // (`elvisretslot15s4a`, `DefaultCookieStorage.retrieve`).
    let folded_link = temporary_slot.is_none() && !late_slot;
    if folded_link && !chained && !(inline_access && matches!(receiver, Expr::GetLocal { .. })) {
        code.temporary("Ljava/lang/Object;");
    }
    let request_link_temp = late_slot || (folded_link && chained);
    let chain_temps = code.chain_temps;
    if chained {
        code.chain_temps = inner_temp || outer_chain_temp;
    }
    code.link_temp_request = request_link_temp;
    code.initializer_expansion =
        matches!(link, Expr::Call { function, .. } if function.flags.inline);
    code.chain_builder = builder_access && chained && temporary_receiver;
    // The smart cast of a safe call's receiver (`pm[k]?.value`, the `Pct?` of an erased call smart cast to `Pct`) is not
    // unboxed before the null test: the call's box is tested, and the access unboxes it (derived from kotlinc output,
    // probe q2 of row 15u40f2a).
    let receiver_call = match receiver {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } if matches!(operand.as_ref(), Expr::Call { .. })
            && is_boxed_nullable_primitive(&operand.ty()) =>
        {
            operand.as_ref()
        }
        // A nullable value class over a reference read from an erased call (`m[k]?.s` of a `Map<String, Name?>`) is
        // unboxed null-safely by kotlinc before its own null test: not lowered yet (row 15u40f2b).
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } if matches!(operand.as_ref(), Expr::Call { .. })
            && is_module_value_class(&operand.ty())
            && matches!(operand.ty(), Type::Class { nullable: true, .. }) =>
        {
            return Err(format!(
                "line {}: a safe read of a nullable value class over a reference from an erased call is not lowered yet (row 15u40f2b)",
                receiver.line()
            ));
        }
        other => other,
    };
    code.raw_link_out = (raw_consumer || primitive_consumer) && is_chain_link(receiver);
    let receiver_descriptor = expression(code, facades, receiver_call);
    code.raw_link_out = false;
    code.chain_builder = false;
    code.initializer_expansion = false;
    code.link_temp_request = false;
    let granted = code.link_temp_granted.take();
    // The receiver's expression frees its temporaries, the granted one too: it stays taken.
    if let Some(slot) = granted
        && code.next_slot <= slot
    {
        code.next_slot = slot.saturating_add(1);
    }
    code.chain_temps = chain_temps;
    if inner_temp && matches!(link, Expr::Call { function, .. } if function.flags.inline) {
        code.chain_from_inline = true;
    }
    let temporary_slot = temporary_slot
        .or(granted.filter(|_| late_slot))
        .or_else(|| late_slot.then(|| code.temporary("Ljava/lang/Object;")));
    code.chain_null = None;
    let mut receiver_descriptor = receiver_descriptor?;
    // An erased generic call as the receiver (`m[0]?.let { }` of a `Map<Int, Int>`) is cast to its type before
    // it is stored or tested, as an erased result is cast before the paths join (derived from kotlinc output,
    // probes `s1`, `q1`: `invokeinterface Map.get; checkcast Integer; dup; ifnull`).
    if receiver_descriptor == "Ljava/lang/Object;"
        && matches!(receiver_call, Expr::Call { .. })
        && let Ok(wanted) = descriptor(&receiver_call.ty())
        && wanted.starts_with('L')
        && wanted != receiver_descriptor
    {
        code.insn(Insn::Type(op::CHECKCAST, class_constant_name(&wanted)));
        receiver_descriptor = wanted;
    }
    let end = code.new_label();
    // The receiver read from a link's temporary is on the line where the chain starts, which the
    // access's inline call compares with its own line (`receiver_before`: the call's line, then a
    // `nop`, after the receiver's store; derived from kotlinc output, `safechain15s4`).
    let link_receiver = chained && (inner_temp || multiline_chain) && temporary_slot.is_some();
    let stacked = Expr::GetLocal {
        id: STACKED,
        ty: smart.clone().unwrap_or_else(|| receiver.ty()),
        line: if link_receiver {
            receiver_line
        } else {
            receiver.line()
        },
    };
    let plain = access(stacked);
    // An inline call with markers marks its own line, after its receiver's store, on a `nop`
    // (derived from kotlinc output, `safechain15s4`).
    let marks_own_line = matches!(&plain, Expr::Call { function, .. }
        if function.flags.inline
            && function.flags.body_class.is_some()
            && !crate::library::is_inline_only(facades, function));
    // A link of a chain whose temporary stays marks the lines of its test as a safe access on a
    // line of its own does (derived from kotlinc output).
    let link_marks = inner_temp
        && temporary_slot.is_some()
        && access_line != 0
        && receiver_line != 0
        && access_line != receiver_line
        && !code.in_reference
        && code.frames.is_empty();
    let marks = multiline || link_marks;
    if let Some(slot) = temporary_slot {
        // The temporary's initializer marks its line before its value is coerced: a line written
        // after an inline call's result cast (`firstOrNull { }` to `Cookie`) moves to the cast.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        if inner_temp
            && code.line_is_at_end()
            && matches!(code.insns.last(), Some(Insn::Label(_)))
            && let Some(cast) = code
                .insns
                .iter()
                .rposition(|insn| !matches!(insn, Insn::Label(_)))
            && matches!(code.insns[cast], Insn::Type(op::CHECKCAST, _))
            && let Some((_, line)) = code.lines.pop()
        {
            let label = code.new_label();
            code.insns.insert(cast, Insn::Label(label));
            code.lines.push((label, line));
        }
        // An elvis receiver's temporary is stored on the elvis's first line, before the access's line
        // is written again for the test (derived from kotlinc output: `(a()\n?: b())?.c` stores the
        // join value on line 8 and tests it on line 9).
        let mut elvis_link = receiver;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = elvis_link
        {
            elvis_link = operand;
        }
        if marks && matches!(elvis_link, Expr::Elvis { .. }) && receiver_line != 0 {
            let start = code.map_line(receiver_line);
            code.raw_line(start);
        }
        code.store(&receiver_descriptor, slot);
        if marks {
            code.line(access_line);
        }
        code.load(&receiver_descriptor, slot);
        code.insn(Insn::Jump(op::IFNULL, null));
        // An `@InlineOnly` access without arguments (`?.trim()`) takes the receiver's load into its
        // body (`InplaceArgumentsMethodTransformer`): the call's line stays before it, on a `nop`,
        // and the load keeps its own line (derived from kotlinc output: `HeaderKt.bearerToken`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InplaceArgumentsMethodTransformer.kt:transformCall
        let in_place_access = marks
            && matches!(&plain, Expr::Call { function, args, .. }
                if function.flags.inline
                    && function.flags.body_class.is_some()
                    && crate::library::is_inline_only(facades, function)
                    && args.is_empty());
        if in_place_access {
            let access_mapped = code.map_line(access_line);
            code.line_forced(access_mapped);
            code.op(op::NOP);
            code.call_line_marked = true;
        }
        // The temporary's load of an inline receiver (`it.p.takeIf { }?.let { }`) is on the line where the
        // receiver starts, not on the call's line (derived from kotlinc output, `takelet15s5d`: `line 4`
        // at the `aload` of the unboxed `let` parameter).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        if marks {
            let inline_receiver = matches!(link, Expr::Call { function, .. } if function.flags.inline)
                && receiver_start != 0;
            code.line(if inline_receiver {
                receiver_start
            } else {
                receiver_line
            });
        }
        // A `String.plus` access builds its `StringBuilder` before it reads the temporary, so the read
        // is its first part's (`new StringBuilder; dup; <init>; aload t; append`).
        if builder_access {
            code.stacked_temp = Some((slot, receiver_descriptor.clone()));
        } else {
            code.load(&receiver_descriptor, slot);
        }
        // The access marks its own line at its first instruction; an extension call whose receiver
        // is cast to its parameter's type marks it after the cast (`?.joinToString("/")` of a
        // `List`; derived from kotlinc output).
        let cast_extension_receiver = matches!(&plain, Expr::Call { function, extension: Some(_), .. }
            if !function.flags.inline
                && function.receiver.as_ref().and_then(|ty| descriptor(ty).ok())
                    .is_some_and(|wanted| wanted.starts_with('L') && wanted != receiver_descriptor));
        // An inline call without a lambda literal (`?.let(lookup)`) stores the receiver in its
        // parameter first, unmarked; its body marks the line (derived from kotlinc output).
        let stored_receiver = matches!(&plain, Expr::Call { function, args, .. }
            if function.flags.inline
                && function.flags.body_class.is_some()
                && !args.iter().any(|a| matches!(a, Argument::Value(Expr::Lambda(_)))));
        // An inline call with markers on a chain's temporary marks its line itself (above).
        let marked_by_call = (link_marks || multiline_chain) && marks_own_line;
        if marks && !cast_extension_receiver && !stored_receiver && !marked_by_call {
            code.line(access_line);
            // An inline call with a lambda whose body stores its receiver (`?.takeIf { }`) moves
            // that line past the store, as kotlinc marks a call after its arguments (derived from
            // kotlinc output: `HeaderKt.bearerToken`).
            code.stacked_call_line = matches!(&plain, Expr::Call { function, args, .. }
                if function.flags.inline
                    && function.flags.body_class.is_some()
                    && args.iter().any(|a| matches!(a, Argument::Value(Expr::Lambda(_)))));
        }
    } else if builder_in_place {
        // A `val` or parameter receiver of `String.plus` is tested in place, and the access reads it again after
        // its `StringBuilder` is made: `aload; ifnull; new StringBuilder; dup; <init>; aload; append` (derived from
        // kotlinc output, probes `g1`, `g8`, `k7`; no temporary).
        let Expr::GetLocal { id, .. } = receiver else {
            return Err("a `String.plus` receiver in place is a local (row 15u36ah)".to_owned());
        };
        let Some((slot, _)) = code.slots.get(id).cloned() else {
            return Err(
                "a `String.plus` of this local is not lowered yet (row 15u36ah)".to_owned(),
            );
        };
        code.insn(Insn::Jump(op::IFNULL, null));
        code.stacked_temp = Some((slot, receiver_descriptor.clone()));
    } else if local_receiver {
        // A local is tested and read again, on the access's and the receiver's lines.
        if builder_access {
            // A `var` local in a `String.plus` chain is copied to a temporary by kotlinc (`aload; astore t`), which
            // is not lowered yet (row 15u36ah).
            return Err(
                "a `String.plus` chain on a `var` local is not lowered yet (row 15u36ah)"
                    .to_owned(),
            );
        }
        code.insn(Insn::Jump(op::IFNULL, null));
        code.line(receiver_line);
        expression(code, facades, receiver)?;
        if !marks_own_line {
            code.line(access_line);
        }
    } else {
        // The line written after an inline call's result cast (`find { }` to `Pair`) is at the cast,
        // where the expansion ends (derived from kotlinc output, `findsafe15s4`).
        if matches!(link, Expr::Call { function, .. } if function.flags.inline) {
            move_line_before_cast(code);
        }
        // The test of a link's value after an inline call's expansion (`?.let { }?.groupValues`)
        // marks the line again, which kotlinc forgot after inlining: the `!= null` of the folded
        // condition is at the link's offsets (derived from kotlinc output, `ResponseCacheExtKt`).
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt:irValNotNull
        // A plain access (a non-inline call or a property) after an inline receiver's expansion is marked here too,
        // before the `dup`: kotlinc's mark is the access's line, not the null path's (derived from kotlinc output,
        // probe `c` of row 15u35d2ab: `counts.maxByOrNull { it.value }?.key` writes `line 5: 167` at the `dup`).
        let plain_access_mark =
            !chained && !matches!(&plain, Expr::Call { function, .. } if function.flags.inline);
        if (chained || plain_access_mark)
            && access_line != 0
            && code.line_reset_at == Some(code.line_count())
        {
            let mapped = code.map_line(access_line);
            code.line_mark(mapped);
        }
        // The value of a link of a chain is a non-null reference when its declared type is a non-null value class over
        // one: only the receiver's own test is kept (derived from kotlinc output, row 15u39e10i9b2a).
        // A raw receiver (the underlying value of a link read by an underlying read) is non-null as its box is.
        let raw_receiver = raw_consumer && is_chain_link(receiver);
        if primitive_consumer && chained && !receiver_descriptor.starts_with('L') {
            // A primitive link value is never null: its call is not tested (kotlinc's `dup; ifnull` of the outer
            // link is the inner link's own test).
        } else if !(chained
            && (receiver_descriptor.starts_with('L') || raw_receiver)
            && declared_non_null_value_link(link))
        {
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNULL, null));
        }
    }
    // A smart cast of the receiver to a primitive (`Long?` to `Long`) is unboxed once it is not null.
    // A value class smart cast keeps the box (its access unboxes it, row 15u40k1c).
    if let Some(target) = &smart
        && receiver_descriptor.starts_with('L')
        && let Ok(wanted) = descriptor(target)
        && !wanted.starts_with('L')
        && !matches!(target, Type::Class { id, nullable: false, .. } if value_class_underlying(id).is_some())
    {
        // A platform `Int!`/`Long!` receiver is a wrapper of a call (its `null` test is the only check):
        // kotlinc reads it with the wrapper's accessor, no `checkcast` (derived from kotlinc output,
        // probe `safe_ai` of row 15r35aq15).
        receiver_descriptor = if platform_wrapper_primitive(receiver).is_some()
            || matches!(receiver, Expr::GetLocal { id, .. }
                if matches!(code.types.get(id), Some(Type::Flexible(..))))
        {
            unbox_primitive_wrapper(code, &wanted);
            wanted.clone()
        } else if unbox_wrapper_receiver(code, receiver_descriptor.clone(), target, &wanted)
            == wanted
        {
            // A boxed receiver of its own wrapper (a captured `var acc: Int?` smart cast to `Int` in an inlined lambda)
            // is read with the wrapper's accessor, no `checkcast Number` (derived from kotlinc output, probe
            // `safeprim15u40o`: `aload_1; dup; ifnull; invokevirtual Integer.intValue`).
            wanted.clone()
        } else {
            crate::lambda::unbox_result(code, &wanted)?
        };
    }
    // A nullable `kotlin.Result` receiver is its box where it is stacked, whatever its slot says (`Object`): the
    // descriptor says so, and the inline member of `Result` unboxes it (row 15u39c1a, derived from kotlinc output).
    if receiver_descriptor == "Ljava/lang/Object;" && is_boxed_nullable_result(code, receiver) {
        receiver_descriptor = "Lkotlin/Result;".to_owned();
    }
    code.stacked = Some(receiver_descriptor);
    // An inline call that is a link of a chain keeps its parameters' slots while the chain goes on
    // (`header?.takeIf { }?.let(::Decision)`: the `let` takes the slots after `takeIf`'s).
    // A link whose value goes to a temporary of its own frees them (the next link's temporary
    // takes the first one).
    if chain_null.is_some() && !(inner_temp && temporary_slot.is_some()) {
        code.inline_only_argument = true;
    }
    if grant_link_temp {
        code.link_temp_granted = Some(code.temporary("Ljava/lang/Object;"));
    }
    let elvis_slot = elvis_temporary.then(|| code.temporary("Ljava/lang/Object;"));
    // The receiver of an inline `let` read from the temporary is stored in the `let`'s own
    // parameter first, whose slot stays taken under the lambda's parameter (kotlinc's temporary
    // elimination drops the store, and the unused slot goes unless a later local takes it).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    if (multiline || inner_temp) && temporary_slot.is_some() && !local_receiver {
        code.chain_from_inline = true;
    }
    if chained && !local_receiver && chain_starts_inline(receiver) {
        code.chain_from_inline = true;
    }
    // An inline `let` link on a safe call of an argument-less inline call (`s?.trim()?.let { }`) takes
    // its `it` one slot after the free one, as the chain starts with an inline value: kotlinc stores the
    // receiver temporaries before the lambda's parameter and removes them without renumbering
    // (derived from kotlinc `-Xno-optimize` output, `safelet15s4bs`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    if chained
        && !local_receiver
        && matches!(&plain, Expr::Call { function, .. } if function.flags.inline)
        && matches!(unwrap_smart_cast(receiver), Expr::Call { safe: true, function, args, .. } if function.flags.inline && args.is_empty())
    {
        code.chain_from_inline = true;
    }
    // The value of an elvis statement's left call is discarded (kotlinc pushes nothing for it).
    code.statement_call = discarding && matches!(plain, Expr::Call { .. });
    let closed_before = code.closed.len();
    // The receiver link reads a local directly (`header?.toLongOrNull()`), not a call's value.
    // Derived from kotlinc output (`letlongslot15s7`: `header` is a parameter; `request.header(..)?.toLongOrNull()`
    // keeps its frame (`URLConnectionHttpClient.invoke`), see `expand_call`).
    let local_link = {
        let mut inner = receiver;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = inner
        {
            inner = operand;
        }
        chained
            && matches!(inner, Expr::Call { dispatch, extension, .. }
                if [dispatch, extension].iter().any(|r| matches!(r.as_deref(), Some(Expr::GetLocal { .. }))))
    };
    let outer_local_link = STACKED_LOCAL_LINK.with(|flag| flag.replace(local_link));
    // A `takeIf` link of a chain keeps the copy of its receiver in its slot after the call, as kotlinc
    // does (derived from kotlinc output: `?.takeIf { }?.let { }` has `$this$takeIf` in slot 6 while the
    // `let`'s `it` takes slot 7, `trimchain15s5d`).
    code.keep_receiver_copy = chained
        && matches!(&plain, Expr::Call { function, args, .. }
            if function.flags.inline
                && function.name == "takeIf"
                && args.iter().any(|a| matches!(a, Argument::Value(Expr::Lambda(_)))));
    code.chain_statement_link = chain_null.is_some() && !chain_elvis;
    let mut inner_receiver = receiver;
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = inner_receiver
    {
        inner_receiver = operand;
    }
    // A `T`-returning receiver call on its own receiver (`takeIf`) takes no gap (as the receiver of `let` does in
    // `expand_call`), so only a receiver whose return type is not its receiver's `T` (`maxByOrNull`) counts.
    // A link of a chain (`s?.let { }?.let { }`) keeps no gap for its receiver's inline call (derived from kotlinc
    // output, fixture `tri15g6hs`).
    // An in-place `let`-like access (`b?.let { }`, `p.name?.let { }`, as an argument, a `return`, a statement, or a
    // local's elvis-initializer left side `val n = p.name?.let { } ?: 0`): kotlinc stores the receiver in a temporary
    // before the lambda's parameter, and temporary elimination folds that store into `dup`s, leaving a gap slot below
    // the inlined body. An elvis on the left keeps a second one (its own temporary), for a local initializer only: the
    // elvis left as an argument or `return` value takes them too unless the body reads the receiver again
    // (`lambda_rereads_receiver`, row 15u43aaaa). `drop_unused_gaps` drops each
    // one that no instruction or table entry of the method uses. A parameter receiver keeps none (`tor15s7c`). A local
    // initializer keeps the one gap that `library::expand` reserves (probes `letgap15u44a1a`). The right side of an
    // elvis keeps none (`elvis_right_expression`, fixture `letelvis15s4`). Derived from kotlinc output, probes
    // `q1`, `q2` (`localRecv`, `paramRecv`), `q4`/`q5` (platform receivers), fixture `letshape15u43aaa`.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    // (derived from kotlinc output: probes `lead15u43aa`, `p3`, `p4`, `A`-`D`, sweep `a07`, fixture `mapnull15u43a`).
    let in_place_let = chain_null.is_none()
        && !multiline
        && !chained
        && !elvis_right
        && (fallback.is_none() || elvis_init || !lambda_rereads_receiver(&plain, inner_receiver))
        && temporary_slot.is_none()
        && !matches!(inner_receiver, Expr::GetLocal { id, .. }
            if code.slots.get(id).is_some_and(|(slot, _)| *slot < code.parameter_end))
        && matches!(&plain, Expr::Call { function, .. }
            if function.flags.inline
                && crate::library::is_inline_only(facades, function)
                && matches!((&function.return_type, &function.receiver),
                    (Type::Param { id: returned, .. }, receiver)
                        if !matches!(receiver, Some(Type::Param { id, .. }) if id == returned)));
    if in_place_let && !code.local_initializer && !code.println_argument_call {
        code.reserve_gap();
        if fallback.is_some() {
            code.reserve_gap();
        }
    }
    code.stacked_inline_receiver = !chained
        && matches!(inner_receiver, Expr::Call { function, .. }
        if function.flags.inline
            && !matches!((&function.return_type, &function.receiver),
                (Type::Param { id: returned, .. }, Some(Type::Param { id, .. })) if id == returned))
        && matches!(&plain, Expr::Call { function, .. } if function.flags.inline);
    let result = expression(code, facades, &plain);
    code.stacked_inline_receiver = false;
    code.chain_statement_link = false;
    code.keep_receiver_copy = false;
    STACKED_LOCAL_LINK.with(|flag| flag.set(outer_local_link));
    // The first slot of the access's inlined lambda frame (the `let`'s parameter), if it has one.
    let lambda_frame_start = code.closed[closed_before.min(code.closed.len())..]
        .iter()
        .filter_map(|node| u16::try_from(node.index).ok())
        .min();
    if chain_null.is_none() {
        code.chain_from_inline = false;
    }
    code.statement_call = false;
    code.inline_only_argument = false;
    // The let's body ends in an inline call with no lambda (`it.uppercase()`); a nested `let { }` tail has none
    // (`lambdas15g9n`, `Compression.apply`).
    let left_let_inline_tail = fallback.is_some()
        && matches!(&plain, Expr::Call { args, .. } if args.iter().any(|a| {
            matches!(a, Argument::Value(Expr::Lambda(lambda))
                if matches!(crate::inline::inline_tail(&lambda.body), Some(Expr::Call { function, args: inner, .. })
                    if function.flags.inline && !inner.iter().any(|b| matches!(b, Argument::Value(Expr::Lambda(_))))))
        }));
    let mut result = result?;
    if code.stacked.take().is_some() {
        return Err("a safe access does not use its receiver".to_owned());
    }
    // An erased generic result (`List<String>.get`) is cast to its type before the paths join.
    if result == "Ljava/lang/Object;"
        && let Ok(wanted) = descriptor(&plain.ty())
        && (wanted.starts_with('L') || wanted.starts_with('['))
        && wanted != result
    {
        code.insn(Insn::Type(op::CHECKCAST, class_constant_name(&wanted)));
        result = wanted;
    }
    // An erased property of a type parameter (`Pair<String, Int>.second`) read as a primitive in an elvis
    // is unboxed from `Number`, as kotlinc does it on the not-null path (derived from kotlinc output,
    // `safeunbox15s1g`).
    if result == "Ljava/lang/Object;"
        && fallback.is_some()
        && let Ok(wanted) = descriptor(&plain.ty())
        && matches!(wanted.as_str(), "I" | "J" | "D" | "F" | "Z" | "C")
        && matches!(&plain, Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(symbol), .. } if matches!(symbol.ty, Type::Param { .. }))
    {
        result = crate::lambda::unbox_result(code, &wanted)?;
    }
    if chain_null.is_some() && result != "V" {
        // A link of a chain over a nullable value class of a reference (`it?.email?.let { }`) passes its underlying value
        // on, not a box: kotlinc keeps the `getEmail` result in a `String?` temporary (probe `p15`, row 15u39e10i9b3).
        // A value class over a primitive is boxed by its `box-impl` (`e?.id` of `EventId` over `Long`), not by the
        // wrapper (derived from kotlinc output, probe `p40`).
        // A link whose consumer is an underlying read of its value class keeps the primitive raw (`e?.id?.seq`: no `box-impl`,
        // `unbox-impl`, derived from kotlinc output, `s15u39e10a2b1n`).
        let raw_value = raw_out
            && !result.starts_with('L')
            && (matches!(plain.ty(), Type::Class { id, .. } if value_class_underlying(&id).as_deref() == Some(result.as_str()))
                // A call's primitive result, read by a call on its boxed value (`a?.area()?.toInt()`): kept raw.
                || (matches!(plain, Expr::Call { .. })
                    && matches!(plain.ty(), Type::Class { nullable: true, .. })
                    && !is_module_value_class(&plain.ty())));
        let result = if raw_value || nullable_reference_value_class(&plain.ty(), &result) {
            result
        } else {
            box_for(code, &result, &plain.ty())
        };
        // The next link's temporary is stored on this link's line, written again after an inline
        // call's expansion (derived from kotlinc output).
        // After a plain call the line is the current one already: kotlinc's mark is deduplicated.
        if link_marks && !code.line_is_at_end() {
            let access_mapped = code.map_line(access_line);
            code.line_mark(access_mapped);
            code.line_after_expansion = false;
        }
        return Ok(result);
    }
    if result == "V" {
        // A safe access of a `Unit` result leaves no value on either path.
        // After an inline call's expansion kotlinc has forgotten its line: the null path's `null`
        // (popped, then a `nop`) marks the safe call's line again (derived from kotlinc output:
        // `h?.forEach { }` has `pop; nop` on the call's line).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
        let null_line = (!discarding
            && code.line_reset_at == Some(code.line_count())
            && matches!(&plain, Expr::Call { function, .. }
                if function.flags.inline && function.flags.body_class.is_some()))
        .then_some(if receiver_start != 0 {
            receiver_start
        } else {
            access_line
        })
        .filter(|line| *line != 0);
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        if let Some(line) = null_line {
            let mapped = code.map_line(line);
            code.raw_line(mapped);
        }
        code.op(op::POP);
        if null_line.is_some() {
            code.op(op::NOP);
        }
        if discarding && let Some(fallback) = fallback {
            // The elvis is a statement: its right side runs when the receiver is null, and its value
            // is discarded.
            if fallback.line() != 0 {
                code.line(fallback.line());
            }
            let right = elvis_right_expression(code, facades, fallback)?;
            discard(code, &right);
        }
        code.mark(end);
        return Ok("V".to_owned());
    }
    let inline_call_line = match &plain {
        Expr::Call {
            function,
            args,
            line,
            ..
        } if function.flags.inline
            && function.flags.body_class.is_some()
            && args.iter().any(|a| {
                matches!(
                    a,
                    Argument::Value(Expr::Lambda(_) | Expr::CallableReference { .. })
                )
            }) =>
        {
            Some(*line)
        }
        _ => None,
    };
    let Some(fallback) = fallback else {
        // A safe inline call that is a statement (`s?.let { println(it) }`): its value is popped on the
        // not-null path, and the null path only pops the receiver, with no `null` pushed for a discard.
        // Derived from kotlinc output (probe `p6`, `f`: `dup; ifnull L; ..; length; pop; goto E; L: pop; nop; E:`).
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt
        // A `Unit` lambda result is not pushed at all, as before (`v3` of fixture `takeletslot15s8s`).
        if dropping && chain_null.is_none() && !chained && !is_nothing(&plain.ty()) {
            // Derived from kotlinc output (probes `fa`, `fc`, `fe`, `ff`, `fi`, `fm` of row 15u43j1a, fixture
            // `discardlet15u43j1`): the not-null path pops the value with no line of its own, then `goto` and
            // the null path's `pop` carry the call's line; a `Unit` lambda writes its end `nop` on the call's
            // line before the `goto`. A `nop` after the expansion's value is written after its `pop` (`fc`), and
            // a box of the value is dropped with the `nop` after it (`fe`, `fi`).
            let access_mapped = code.map_line(access_line);
            // A not-null path that returns (`s?.let { return it.length }`) has no `goto`, and its null path no `nop`.
            // (`lreturn`, `freturn`, `dreturn` too: `memo[n]?.let { return it }` of a `Long` memo, derived from kotlinc
            // output, row 15u47a.)
            let returns = matches!(
                code.insns
                    .iter()
                    .rev()
                    .find(|insn| !matches!(insn, Insn::Label(_))),
                Some(Insn::Op(
                    op::IRETURN
                        | op::LRETURN
                        | op::FRETURN
                        | op::DRETURN
                        | op::ARETURN
                        | op::RETURN
                ))
            );
            // A lambda whose last expression is an `@InlineOnly` call (`{ println(it) }`) ends with the `nop` of that
            // expansion, which kotlinc writes before the `goto` of a `Unit` value; a plain call (`{ drop(it) }`) does not.
            let tail_inline = matches!(&plain, Expr::Call { args, .. } if args.iter().any(|a| {
                matches!(a, Argument::Value(Expr::Lambda(lambda))
                    if matches!(crate::inline::inline_tail(&lambda.body), Some(Expr::Call { function, .. }) if function.flags.inline))
            }));
            let unit_plain = result == "Lkotlin/Unit;" && !tail_inline;
            let expansion_end = code.trailing_labels();
            // The expansion boxes the lambda's value (its `R` is erased); kotlinc pops the primitive.
            if result == "Lkotlin/Unit;" {
                // A `Unit` lambda's value is `Unit.INSTANCE`, which nothing uses: it is dropped, and the expansion's
                // end `nop` is written on the call's line.
                if let Some(at) = code
                    .insns
                    .iter()
                    .rposition(|insn| !matches!(insn, Insn::Label(_)))
                    && matches!(&code.insns[at], Insn::Field(_, owner, name, _) if owner == "kotlin/Unit" && name == "INSTANCE")
                {
                    code.insns.remove(at);
                }
                if tail_inline {
                    code.scoped_nop();
                }
            } else {
                let stripped = code.strip_trailing_nop();
                let popped = code.drop_box().unwrap_or_else(|| result.clone());
                if code.line_is_at_end() {
                    code.lines.pop();
                }
                discard(code, &popped);
                if stripped && popped.starts_with('L') {
                    code.raw_line(access_mapped);
                    code.scoped_nop_over(&expansion_end);
                }
            }
            // After a return the `goto` is dead, and its line and the null path's are written unvisited (offset 0), as
            // kotlinc has them (derived from kotlinc output: `early` of fixture `discardlet15u43j1`, `line 10: 0` twice).
            // A stored receiver's null path has no code of its own (it jumps to the next statement), so no line either
            // (derived from kotlinc output, row 15u47a: `memo[n]?.let { return it }` after a branch).
            if returns {
                if temporary_slot.is_none() {
                    code.line_unvisited(access_line);
                    code.keep_last_line();
                    if let Some(&(label, _)) = code.lines.last() {
                        code.unvisited_lines.insert(label);
                    }
                }
            } else if !unit_plain {
                code.raw_line(access_mapped);
            }
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(null);
            if temporary_slot.is_none() && !local_receiver && !builder_in_place {
                if returns {
                    code.line_unvisited(access_line);
                    code.keep_last_line();
                    if let Some(&(label, _)) = code.lines.last() {
                        code.unvisited_lines.insert(label);
                    }
                } else {
                    code.raw_line(access_mapped);
                }
                code.op(op::POP);
                // The null path's `nop` is written when the next statement starts on another line (`fa` of
                // row 15u43j1a: `s?.let { it.length }; return 1` on one line has none; derived from kotlinc output).
                let next_line_differs = code
                    .next_statement_line
                    .is_none_or(|next| code.map_line(next) != access_mapped);
                if !returns && next_line_differs && !quiet_tail {
                    code.op(op::NOP);
                }
            }
            code.mark(end);
            return Ok("V".to_owned());
        }
        // A nullable value class over a reference (`o?.email` of `Email?` over `String`) is its underlying value on
        // both paths: kotlinc has `getEmail; goto` with `aconst_null` on the null path and no `box-impl`, the
        // value is boxed where a consumer wants the box (`show(o): Email? = o?.email` is `areturn` of `String`;
        // derived from kotlinc output, probe `p9`, row 15u39e10i9b2).
        // A value class over a primitive is boxed by its `box-impl` (`e?.id` of `EventId` over `Long`), not by the
        // wrapper (derived from kotlinc output, probe `p40`).
        let result =
            if result.starts_with('L') && nullable_reference_value_class(&plain.ty(), &result) {
                result
            } else {
                box_for(code, &result, &plain.ty())
            };
        // The inline call's line is written again after its expansion, at the jump over the null
        // path, even when it is the last line (`this?.let { it.trim() }`; derived from kotlinc output).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
        let mut moved_mark = None;
        if let Some(line) = inline_call_line
            && !code.line_is_at_end()
            && std::mem::take(&mut code.lambda_return_line)
            && code.ends_with_nop()
        {
            code.line_after_expansion = false;
            code.line_again(line);
        } else if inline_call_line.is_none()
            && access_line != 0
            && (code.line_is_at_end() || code.line_is_before_end_cast())
        {
            // The line an expansion wrote again after its value (a plain `@InlineOnly` call such as
            // `?.trim()`) is written after the `goto` instead, where kotlinc's mark is the null path's
            // `pop` (derived from kotlinc output: `h(x)?.trim() == "*"`). A source inline call's
            // line, written again before its result's `checkcast` (`p?.pick(..)`), moves the same way:
            // kotlinc forgets the line after an inline call and writes it at the next marked element.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
            let mapped = code.map_line(access_line);
            if code.last_line() == Some(mapped) {
                code.lines.pop();
                moved_mark = Some(mapped);
            }
        }
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        if let Some(mapped) = moved_mark {
            code.line_forced(mapped);
        }
        // A chain's null path is on the first link's line (the folded `when`'s), and the join on
        // the access's.
        if multiline_chain {
            let first = chain_link_lines(receiver)
                .last()
                .copied()
                .filter(|line| *line != 0)
                .unwrap_or(receiver_start);
            let first = code.map_line(first);
            code.raw_line(first);
        } else if let Some(line) = inline_call_line {
            code.raw_line(line);
        } else if code.line_reset_at == Some(code.line_count()) && !builder_access {
            // (A `String.plus` is an intrinsic `StringBuilder`, not an expansion: it writes no line again.)
            // The `null` of the null path marks its line (`visitConst`), new after the access's
            // inline expansion (`?.replace(regex, "")`; derived from kotlinc output). An access on
            // a line of its own has the folded `when`'s line, the access's (`h(n)\n?.lowercase()`).
            let start = code.map_line(if multiline {
                access_line
            } else {
                receiver_start
            });
            code.raw_line(start);
        }
        if temporary_slot.is_none() && !local_receiver && !builder_in_place {
            code.op(op::POP);
        }
        code.op(op::ACONST_NULL);
        code.mark(end);
        if multiline_chain {
            let access = code.map_line(access_line);
            code.raw_line(access);
        }
        return Ok(result);
    };
    if let Some(slot) = elvis_slot {
        // The elvis's temporary is declared on the line where the elvis starts, after the access's
        // line written again; its test jumps to the right side, as the receiver's does.
        // A value class over a primitive is boxed by its `box-impl` (`e?.id` of `EventId` over `Long`), not by the
        // wrapper (derived from kotlinc output, probe `p40`).
        let result = box_for(code, &result, &plain.ty());
        let access_mapped = code.map_line(access_line);
        let start_mapped = code.map_line(receiver_start);
        // The access's line is written again only when kotlinc forgot it (after an inline call's
        // expansion); after a plain call it is the current line already.
        // A `String.plus` elvis on one line is not marked again after an inline receiver's expansion (derived from
        // kotlinc output, probes `e13`, `e9`: no entry at its `astore`).
        if !code.line_is_at_end()
            && (code.line_reset_at == Some(code.line_count())
                || code.last_line() != Some(access_mapped))
            && (!plus_elvis || multiline)
        {
            code.raw_line(access_mapped);
        }
        // A `String.plus` elvis on one line writes no entry for its start (derived from kotlinc output, probes `e1`, `e13`);
        // on lines of its own, the start is marked where the last line entry is not the start's.
        if plus_elvis {
            if multiline {
                code.line_mark(start_mapped);
            }
        } else {
            code.raw_line(start_mapped);
        }
        code.line_after_expansion = false;
        code.store(&result, slot);
        if discarding && builder_access {
            // A `String.plus` elvis statement: the value is tested and dropped, kotlinc's optimized shape is
            // `load t; ifnonnull end; <right, dropped>; end`. A constant right side has no code, so the test is
            // `load t; ifnull end` (derived from kotlinc output, probes `e3`, `e5`).
            code.load(&result, slot);
            if matches!(fallback, Expr::Const { .. }) {
                code.insn(Insn::Jump(op::IFNULL, end));
                code.mark(null);
                code.mark(end);
                return Ok("V".to_owned());
            }
            code.insn(Insn::Jump(op::IFNONNULL, end));
            code.mark(null);
            if fallback.line() != 0 {
                code.line(fallback.line());
            }
            let saved = code.save_slots();
            let right = elvis_right_expression(code, facades, fallback);
            code.free_temporaries(saved);
            discard(code, &right?);
            code.mark(end);
            return Ok("V".to_owned());
        }
        code.load(&result, slot);
        code.insn(Insn::Jump(op::IFNULL, null));
        code.load(&result, slot);
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        if fallback.line() != 0 {
            code.line(fallback.line());
        }
        let right = elvis_right_expression(code, facades, fallback)?;
        if !right.starts_with('L') && !right.starts_with('[') && !is_nothing(&fallback.ty()) {
            return Err("the sides of an elvis have different types".to_owned());
        }
        code.mark(end);
        return Ok(result);
    }
    if let Some(line) = inline_call_line {
        code.raw_line(line);
    }
    // The elvis: a primitive result is never null (`goto end`), and neither is a new object (the end of
    // `?.let(::SamplingDecision)`, which kotlinc's `RedundantNullCheckMethodTransformer` knows), while
    // another reference result is checked with `dup; ifnonnull end` before falling through to the
    // shared `pop` + fallback.
    // A `Unit` value (a `let` whose block returns `Unit`) is never tested: kotlinc takes it as it is.
    // Nor is a local known not to be null (`out?.let { t } ?: ""` with a checked `t: String`).
    let mut never_null =
        code.top_is_new_object() || is_unit(&plain.ty()) || code.top_is_non_null_local();
    let mut cast_joined = false;
    // A wrapper result with a primitive right side (`s?.toDoubleOrNull() ?: 1.0`) is unboxed where it is
    // not null, and the elvis is primitive: `dup; ifnull null; doubleValue; goto end` (derived from
    // kotlinc output, `Header.findQValue`).
    let unboxed = descriptor(&fallback.ty()).ok().filter(|wanted| {
        !wanted.starts_with('L')
            && wanted != "V"
            && !is_nothing(&fallback.ty())
            && crate::lambda::boxed(wanted) == result
    });
    // A primitive value of an elvis whose right side is a reference is boxed, and is not null.
    let mut boxed_primitive = false;
    if !result.starts_with('L')
        && !result.starts_with('[')
        && descriptor(&fallback.ty()).is_ok_and(|right| right.starts_with('L'))
    {
        // The safe call's value, boxed for the elvis, is on the line where the safe call starts
        // when its receiver is on a line of its own (derived from kotlinc output, `letelvis15s4`).
        if multiline && inline_call_line.is_some() && receiver_start != 0 {
            let start = code.map_line(receiver_start);
            code.raw_line(start);
        }
        result = box_for(code, &result, &plain.ty());
        never_null = true;
        boxed_primitive = true;
    }
    if let Some(wanted) = unboxed {
        let method = match wanted.as_str() {
            "I" => "intValue",
            "B" => "byteValue",
            "S" => "shortValue",
            "Z" => "booleanValue",
            "C" => "charValue",
            "J" => "longValue",
            "D" => "doubleValue",
            _ => "floatValue",
        };
        let wrapper = crate::lambda::boxed(&wanted);
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNULL, null));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            wrapper[1..wrapper.len() - 1].to_owned(),
            method.to_owned(),
            format!("(){wanted}"),
            false,
        ));
        code.insn(Insn::Jump(op::GOTO, end));
        result = wanted;
    } else if (result.starts_with('L') || result.starts_with('[')) && !never_null {
        // An elvis returned as a supertype of its own class (`CharSequence` for a `String`) casts the value on its
        // not-null path, and the right side after its computation, so the join has no cast: `dup; ifnull null;
        // checkcast; goto end; null: pop; <right>; checkcast` (derived from kotlinc output, fixture elvissafe15u41e5,
        // `describeAll$lambda$0`: `aload_0; dup; ifnull; invokevirtual toString; dup; ifnull; checkcast CharSequence;
        // goto; pop; ldc "null"; checkcast CharSequence`).
        if let Some(wanted) = elvis_cast.as_deref()
            && wanted.starts_with('L')
            && wanted != result
        {
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNULL, null));
            code.insn(Insn::Type(
                op::CHECKCAST,
                wanted[1..wanted.len() - 1].to_owned(),
            ));
            code.insn(Insn::Jump(op::GOTO, end));
            result = wanted.to_owned();
            cast_joined = true;
        } else {
            // A let whose body ends in an inline call (`it.uppercase()`, `it.trim()`) leaves a second `nop` before the
            // join: the inner expansion's end `nop` and the let's own. A plain let (no elvis) has one, as `plainUpper`.
            // Derived from kotlinc output: probes `u` (`retUpper`, `argUpper`, `exprUpper`, `exprTrim`), and the
            // row 15u43aaaaa findings (`localTrim`, `retTrim`).
            if left_let_inline_tail {
                code.op(op::NOP);
                // The join's `dup` starts a line entry of the access's line of its own (`retTrim`, line 10 at `dup`).
                let join_line = code.map_line(access_line);
                code.raw_line(join_line);
            }
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, end));
        }
    } else {
        code.insn(Insn::Jump(op::GOTO, end));
    }
    code.mark(null);
    // A receiver held in a temporary left nothing on the stack for the null path.
    if temporary_slot.is_none() && !local_receiver && !builder_in_place {
        code.op(op::POP);
    }
    if fallback.line() != 0 {
        code.line(fallback.line());
    }
    // The elvis's temporary, which kotlinc's optimizations remove when the value is never null,
    // keeps its slot while the right side runs (derived from kotlinc output: `LocalCookie`).
    // A boxed value's temporary takes the first slot of the left side's inlined lambda frame: kotlinc
    // numbers the frame after the receiver's temporary, which its optimizations remove, and the elvis's
    // temporary after it too, so the right side starts one slot after the frame's start (derived from
    // kotlinc output: `LocalCookie.isExpired`, `letelvis15s4`).
    // A right side that is a safe access takes its own temporary first, which follows the
    // elvis's (derived from kotlinc output, `letelvis15s4`).
    let right_temporary = {
        let mut right = fallback;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = right
        {
            right = operand;
        }
        matches!(
            right,
            Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
        )
    };
    let elvis_saved = code.save_slots();
    if fused {
        let mut frame_slot = false;
        if boxed_primitive
            && let Some(start) = lambda_frame_start
            && start >= elvis_saved
        {
            code.set_next_slot(start);
            frame_slot = true;
        }
        if !(frame_slot && right_temporary) {
            code.temporary("Ljava/lang/Object;");
        }
    }
    let right = elvis_right_expression(code, facades, fallback);
    code.free_temporaries(elvis_saved);
    let mut right = right?;
    // A primitive that is the wrapper of the left side's type is boxed to it.
    if !right.starts_with('L') && crate::lambda::boxed(&right) == result {
        right = crate::lambda::box_value(code, &right);
    }
    // The right side is cast to the supertype on its own path (see the not-null path above).
    if cast_joined && right != result && right.starts_with('L') && !is_nothing(&fallback.ty()) {
        code.insn(Insn::Type(
            op::CHECKCAST,
            result[1..result.len() - 1].to_owned(),
        ));
        right = result.clone();
    }
    if right != result
        && !(right.starts_with('L') && result.starts_with('L'))
        && !is_nothing(&fallback.ty())
    {
        return Err("the sides of an elvis have different types".to_owned());
    }
    code.mark(end);
    Ok(result)
}

/// Moves a line entry at the end of the code, after a cast, to the cast: kotlinc marks the line
/// where an inline call's expansion ends, before its result is coerced.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
pub(super) fn move_line_before_cast(code: &mut Code<'_>) {
    if code.line_is_at_end()
        && matches!(code.insns.last(), Some(Insn::Label(_)))
        && let Some(cast) = code
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        && matches!(code.insns[cast], Insn::Type(op::CHECKCAST, _))
        && let Some((_, line)) = code.lines.pop()
    {
        let label = code.new_label();
        code.insns.insert(cast, Insn::Label(label));
        code.lines.push((label, line));
    }
}

/// A safe call `receiver?.f(args)`, as a safe access of the call on the stacked receiver.
/// A safe property access `receiver?.p`, with the elvis's right side as its null value if there is one.
/// `a?.p = v`: the receiver is tested with `dup; ifnull`, and the setter takes the value on the not-null
/// path; a `null` receiver is only popped, and the store is not made (derived from kotlinc output, fixture
/// `safeset15u41e3`: `aload; dup; ifnull L; <v>; invokevirtual setP; goto end; L: pop; end:`).
pub(super) fn safe_set_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    receiver: &Expr<'a>,
    value: &Expr<'a>,
    line: u32,
) -> Result<String, String> {
    let result = safe_access(code, facades, receiver, None, None, line, |stacked| {
        Expr::SetProperty {
            property: property.clone(),
            dispatch: Some(Box::new(stacked)),
            extension: None,
            value: Box::new(value.clone()),
            line,
            safe: false,
        }
    })?;
    if result != "V" {
        return Err(format!(
            "a safe store of a value of {result} is not lowered yet (row 15u41e3)"
        ));
    }
    Ok(result)
}

/// `a?.p op= v` (row 15u41e6): the receiver is tested with `dup; ifnull`, then copied to the temporary `temp`
/// (`astore`), and the setter and the getter inside `value` both read it. A `null` receiver is only popped.
/// Derived from kotlinc output (fixture `safeset15u41e3c`): `aload; dup; ifnull L; astore t; aload t; aload t;
/// getP; <v>; op; setP; goto end; L: pop; end:`. The temporary's slot is free after the statement.
pub(super) fn safe_compound<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    receiver: &Expr<'a>,
    temp: kt_front::fir::LocalId,
    value: &Expr<'a>,
    line: u32,
) -> Result<String, String> {
    let entry_slot = code.next_slot;
    if line != 0 {
        code.line(line);
    }
    let descriptor = expression(code, facades, receiver)?;
    if !descriptor.starts_with('L') {
        return Err(
            "a safe compound assignment of a primitive receiver is not lowered yet (row 15u41e6)"
                .to_owned(),
        );
    }
    let null = code.new_label();
    let end = code.new_label();
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNULL, null));
    let slot = code.temporary(&descriptor);
    code.store(&descriptor, slot);
    code.slots.insert(temp, (slot, descriptor.clone()));
    let receiver_ty = receiver.ty().with_nullable(false);
    let access = Expr::SetProperty {
        property: property.clone(),
        dispatch: Some(Box::new(Expr::GetLocal {
            id: temp,
            ty: receiver_ty,
            line,
        })),
        extension: None,
        value: Box::new(value.clone()),
        line,
        safe: false,
    };
    expression(code, facades, &access)?;
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(null);
    code.op(op::POP);
    code.mark(end);
    code.slots.remove(&temp);
    code.next_slot = entry_slot;
    Ok("V".to_owned())
}

/// `c?.n++`, `++c?.n`, `c?.n--`, `--c?.n` on an `Int` or `Long` property (row 15r44a2a): the receiver is tested with
/// `dup; ifnull`, copied to the temporary `temp` (`astore`), and the member increment reads and writes the property on
/// it. Derived from kotlinc output (probes `p1`, `p2`, `p3`, `p6` of row 15r44a2a): a statement is
/// `aload; dup; ifnull L; astore t; <member increment, value kept>; pop; goto end; L: pop; end:` (a prefix keeps the
/// read after the store, `aload; getN; pop`); a value boxes the increment's value on the not-null path
/// (`Integer.valueOf`, `Long.valueOf`) and pushes `aconst_null` on the null path (`pop; aconst_null`). The temporary's
/// slot is free after the expression. A receiver that kotlinc knows not to be null has no test; the checker refuses it.
#[allow(clippy::too_many_arguments)]
pub(super) fn safe_increment<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    target: &Expr<'a>,
    temp: kt_front::fir::LocalId,
    function: &str,
    prefix: bool,
    discarded: bool,
    ty: &Type,
    line: u32,
) -> Result<String, String> {
    let Expr::GetProperty {
        property,
        dispatch: Some(receiver),
        ..
    } = target
    else {
        return Err(format!(
            "line {line}: a safe increment of this target is not lowered yet (row 15r44a2a)"
        ));
    };
    let entry_slot = code.next_slot;
    if line != 0 {
        code.line(line);
    }
    let descriptor = expression(code, facades, receiver)?;
    if !descriptor.starts_with('L') {
        return Err(
            "a safe increment of a primitive receiver is not lowered yet (row 15r44a2a)".to_owned(),
        );
    }
    let null = code.new_label();
    let end = code.new_label();
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNULL, null));
    let slot = code.temporary(&descriptor);
    code.store(&descriptor, slot);
    code.slots.insert(temp, (slot, descriptor.clone()));
    let member = Expr::GetProperty {
        property: property.clone(),
        dispatch: Some(Box::new(Expr::GetLocal {
            id: temp,
            ty: receiver.ty().with_nullable(false),
            line,
        })),
        extension: None,
        safe: false,
        ty: ty.clone().with_nullable(false),
        line,
    };
    let value = increment_property(code, facades, &member, function, prefix, false, false, line)?;
    if discarded {
        code.op(if matches!(value.as_str(), "J" | "D") {
            op::POP2
        } else {
            op::POP
        });
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        code.op(op::POP);
        code.mark(end);
        code.slots.remove(&temp);
        code.next_slot = entry_slot;
        return Ok("V".to_owned());
    }
    let boxed = crate::lambda::boxed(&value);
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        boxed[1..boxed.len() - 1].to_owned(),
        "valueOf".to_owned(),
        format!("({value}){boxed}"),
        false,
    ));
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(null);
    code.op(op::POP);
    code.op(op::ACONST_NULL);
    code.mark(end);
    code.slots.remove(&temp);
    code.next_slot = entry_slot;
    Ok(boxed)
}

pub(super) fn safe_property_with<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    receiver: &Expr<'a>,
    ty: &Type,
    line: u32,
    fallback: Option<&Expr<'a>>,
) -> Result<String, String> {
    let compare = code.safe_compare.take();
    // Compared on the not-null path, the property has its own (not-null) type.
    let mut ty = ty.clone();
    if compare.is_some()
        && let Type::Class { nullable, .. } = &mut ty
    {
        *nullable = false;
    }
    // A property declared with a type parameter (`Pair<String, Int>.second`) is erased to `Object`, and
    // an elvis of the safe read takes the selector's own primitive type (`Int`), unboxed from `Number`
    // on the not-null path, with no null test of the value (derived from kotlinc output, `safeunbox15s1g`).
    let erased_selector = fallback.is_some()
        && compare.is_none()
        && matches!(property, kt_front::fir::PropertyTarget::Property(symbol) if matches!(symbol.ty, Type::Param { .. }));
    if erased_selector && let Type::Class { nullable: true, .. } = &ty {
        let mut primitive = ty.clone();
        if let Type::Class { nullable, .. } = &mut primitive {
            *nullable = false;
        }
        if descriptor(&primitive)
            .is_ok_and(|d| matches!(d.as_str(), "I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S"))
        {
            ty = primitive;
        }
    }
    safe_access(code, facades, receiver, None, fallback, line, |stacked| {
        let access = Expr::GetProperty {
            property: property.clone(),
            dispatch: Some(Box::new(stacked)),
            extension: None,
            safe: false,
            ty: ty.clone(),
            line,
        };
        match compare {
            Some((right, line)) => Expr::Equality {
                operator: kt_front::fir::EqualityOperator::Equals,
                left: Box::new(access),
                right: Box::new(right),
                line,
            },
            None => access,
        }
    })
}

/// Whether `left == right` compares a safe access with a primitive value (`a?.f() == true`).
pub(super) fn is_safe_primitive_equality(left: &Expr<'_>, right: &Expr<'_>) -> bool {
    matches!(
        left,
        Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
    ) && !is_marked_nullable(&right.ty())
        && !is_null_constant(right)
        && descriptor(&right.ty()).is_ok_and(|d| matches!(d.as_str(), "Z" | "I" | "C" | "B" | "S"))
}

/// `a?.f() == v` with a primitive `v`: the comparison is made on the access's value where the
/// receiver is not null, and is `false` where it is.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt:visitCall
pub(super) fn safe_primitive_equality<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
    line: u32,
) -> Result<String, String> {
    let fallse = Expr::Const {
        value: kt_front::fir::Constant::Boolean(false),
        ty: Type::boolean(),
        line: 0,
    };
    code.safe_compare = Some((right.clone(), line));
    let result = match left {
        Expr::GetProperty {
            property,
            dispatch: Some(receiver),
            ty,
            line,
            ..
        } => safe_property_with(code, facades, property, receiver, ty, *line, Some(&fallse)),
        _ => safe_call_with(code, facades, left, Some(&fallse)),
    };
    code.safe_compare = None;
    let result = result?;
    if result != "Z" {
        return Err("a safe comparison of another value is not lowered yet".to_owned());
    }
    Ok(result)
}

/// `String.plus` with one argument, whose access is a `StringBuilder` (`p?.plus("a")`).
pub(super) fn on_dispatch_string_plus(
    function: &FunctionSymbol<'_>,
    args: &[Argument<'_>],
    has_extension: bool,
) -> bool {
    !has_extension
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/String")
        && function.name == "plus"
        && matches!(args, [Argument::Value(_)])
}

pub(super) fn safe_call_with<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
    fallback: Option<&Expr<'a>>,
) -> Result<String, String> {
    let statement = std::mem::take(&mut code.safe_statement);
    let Expr::Call {
        function,
        dispatch,
        extension,
        type_args,
        args,
        ty,
        line,
        ..
    } = expr
    else {
        return Err("a safe call is a call".to_owned());
    };
    let mut receiver = extension
        .as_deref()
        .or(dispatch.as_deref())
        .ok_or_else(|| format!("a safe call of `{}` has no receiver", function.name))?;
    // A `String.plus` link under a discarded safe call (`p?.plus("b")?.length` as a statement) keeps its value in a
    // temporary and boxes the `length` before the `pop`; kotlinc pops the `int` (row 15u36ah4c, refused until lowered).
    if statement && fallback.is_none() && string_plus_link(receiver) {
        return Err(
            "a discarded safe call on a `String.plus` link is not lowered yet (row 15u36ah4c)"
                .to_owned(),
        );
    }
    // The receiver is tested for `null` as it is: a smart cast to its non-null type comes after the test.
    let mut smart = None;
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        target,
        ..
    } = receiver
        && descriptor(target).is_ok_and(|wanted| !wanted.starts_with('L'))
    {
        smart = Some(target.clone());
        receiver = operand;
    }
    // A platform `Int!`/`Long!` receiver that is not a call (a local) is read before its `null` test
    // here, which is not kotlinc's order (`aload; dup; ifnull; intValue`): refused (row 15r35aq15).
    // A platform `Int!`/`Long!` local is read unboxed before its `null` test (`aload; intValue; dup; ifnull`,
    // a `VerifyError` at run time, probe `nul_local`): refused until lowered (kotlinc: `aload; dup; ifnull;
    // intValue`).
    // kotlinc keeps the wrapper in the local's slot: `aload; dup; ifnull; intValue` (derived from kotlinc
    // output, probe `nul_local`). The local is read as its wrapper (`keep_platform_wrapper`), and the
    // platform receiver is unboxed after the `null` test, as a platform call receiver is.
    let platform_local = matches!(receiver, Expr::GetLocal { id, .. }
        if matches!(code.types.get(id), Some(Type::Flexible(..))))
        && descriptor(&receiver.ty()).is_ok_and(|d| d == "I" || d == "J");
    if platform_local && smart.is_none() {
        smart = Some(receiver.ty());
    }
    // The explicit receiver of `?.` is the extension receiver when there is one: a member extension
    // of an implicit dispatch receiver (a companion) is called on it.
    let on_dispatch = dispatch.is_some() && extension.is_none();
    // An inline `let` reads its receiver as the lambda's parameter: a primitive smart cast is unboxed there,
    // not before the null test (kotlinc's `dup; ifnull; checkcast Number; longValue; lstore`).
    let smart = if function.flags.inline && function.name == "let" {
        None
    } else {
        smart
    };
    // The call on the receiver found not null has the function's own result type: a `let` whose
    // block gives a `Boolean` gives it unboxed (derived from kotlinc output: `LocalCookie.isExpired`).
    // With an elvis, the value is coerced to the elvis's type after the call (a primitive is boxed
    // after the expansion); alone, the call's value is the nullable one (derived from kotlinc output).
    let call_ty = if fallback.is_some()
        && function.flags.inline
        && function.type_params.len() == type_args.len()
        && !is_marked_nullable(&function.return_type)
    {
        let map: HashMap<TypeParamId, TypeArg> = function
            .type_params
            .iter()
            .zip(type_args)
            .map(|(id, argument)| (*id, TypeArg::Type(Variance::Invariant, argument.clone())))
            .collect();
        let own = kt_front::session::substitute(&function.return_type, &map);
        if is_nullable(&own) { ty.clone() } else { own }
    } else {
        ty.clone()
    };
    // A primitive value is boxed on the not-null path, which kotlinc then knows is not null
    // (`RedundantNullCheckMethodTransformer`), so no temporary of the elvis stays.
    code.safe_fused = fallback.is_some()
        && !is_marked_nullable(&call_ty)
        && descriptor(&call_ty)
            .is_ok_and(|d| !d.starts_with('L') && !d.starts_with('[') && d != "V");
    let compare = code.safe_compare.take();
    if compare.is_some() {
        code.safe_fused = false;
    }
    code.safe_inline_access = function.flags.inline;
    code.safe_let_return = fallback.is_none()
        && function.flags.inline
        && function.name == "let"
        && args.iter().any(
            |arg| matches!(arg, Argument::Value(Expr::Lambda(lambda)) if returns_out_of(lambda)),
        );
    code.safe_drop = statement && fallback.is_none() && function.flags.inline;
    code.safe_builder_access = on_dispatch_string_plus(function, args, extension.is_some());
    // `x?.let { } ?: y` in an inlined lambda's body: kotlinc's IR temporaries of the elvis, of the
    // safe call and the `let`'s receiver take slots of the lambda's frame before the `let`'s own
    // locals. Their code is folded into `dup`s, so the slots stay unused, but an inline call after
    // them lays its locals over the `let`'s, and the lambda's `LocalVariablesSorter` then gives those
    // locals the `let`'s numbers (derived from kotlinc output and `-Xno-optimize`, `flatspill15s7c`:
    // `$this$flatMapTo` takes the slot of the inner `let`'s `r`, and the `flatMap` receiver a new one).
    // At the method level the unused slots are dropped (`removeUnusedLocalVariables`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
    let phantom_saved = code.save_slots();
    if !code.lambda_scope.is_empty()
        && fallback.is_some()
        && function.flags.inline
        && function.name == "let"
    {
        for _ in 0..3 {
            code.temporary(OBJECT_DESCRIPTOR);
        }
    }
    let phantom_on = code.save_slots() != phantom_saved;
    code.keep_platform_wrapper = platform_local;
    // A call on the primitive value of a safe link (`largest()?.area()?.toInt()`): kotlinc folds the two tests
    // into one, and the link before leaves its `Double` raw (no `Double.valueOf`, no second `dup; ifnull`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt
    // (derived from kotlinc output, sweep `c37`, row 15u47cab: `dup; ifnull; area; d2i; Integer.valueOf`).
    code.primitive_chain_consumer = primitive_link_receiver(expr);
    let result = safe_access(code, facades, receiver, smart, fallback, *line, |stacked| {
        let stacked = Box::new(stacked);
        let (dispatch, extension) = if on_dispatch {
            (Some(stacked), None)
        } else {
            (dispatch.clone(), Some(stacked))
        };
        // With an elvis, the call is read as its non-null value (`ops["max"]?.invoke(10, 2) ?: -1` unboxes
        // `Number.intValue` with no box test, derived from kotlinc output, row 15u48db, sweep `s15u48db`).
        let mut inner_ty = call_ty.clone();
        if fallback.is_some()
            && let Type::Class { nullable, .. } = &mut inner_ty
        {
            *nullable = false;
        }
        let call = Expr::Call {
            function: function.clone(),
            dispatch,
            extension,
            type_args: type_args.clone(),
            args: args.clone(),
            safe: false,
            in_operator: false,
            ty: inner_ty,
            line: *line,
            end_line: *line,
            site: 0,
        };
        match compare {
            Some((right, line)) => Expr::Equality {
                operator: kt_front::fir::EqualityOperator::Equals,
                left: Box::new(call),
                right: Box::new(right),
                line,
            },
            None => call,
        }
    });
    if phantom_on {
        code.free_temporaries(phantom_saved);
    }
    result
}

/// `when (p) { null -> null; else -> p.E }` over an unnamed subject that is a local, where the `else`
/// is a call on the subject: kotlinc lowers it as the safe call `p?.E` (`aload_0; dup; ifnull L; ..;
/// L: pop; aconst_null`). Returns that safe call, with the subject as its receiver.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
// (derived from kotlinc output: `when (p) { null -> null; else -> p.pick(b) }` has the safe call's bytecode).
pub(super) fn null_when_as_safe_call<'a>(
    temporary: LocalId,
    value: &Expr<'a>,
    branches: &[kt_front::fir::WhenBranch<'a>],
) -> Option<Expr<'a>> {
    let [first, second] = branches else {
        return None;
    };
    let null_branch = matches!(
        first.conditions.as_slice(),
        [Expr::Equality { operator: kt_front::fir::EqualityOperator::Equals, left, right, .. }]
            if matches!(&**left, Expr::GetLocal { id, .. } if *id == temporary)
                && matches!(&**right, Expr::Const { value: kt_front::fir::Constant::Null, .. })
    ) && matches!(
        first.body,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    );
    if !null_branch || !second.conditions.is_empty() {
        return None;
    }
    let Expr::Call {
        function,
        dispatch,
        extension,
        type_args,
        args,
        line: call_line,
        end_line,
        ..
    } = &second.body
    else {
        return None;
    };
    // The receiver is the subject, as it is or smart cast to its non-null type.
    // The subject is read as its temporary or as the local it is copied from.
    let Expr::GetLocal { id: source, .. } = value else {
        return None;
    };
    let source = *source;
    let is_subject = |receiver: &Expr<'a>| {
        let receiver = match receiver {
            Expr::TypeOp {
                operator: kt_front::fir::TypeOperator::SmartCast,
                operand,
                ..
            } => &**operand,
            other => other,
        };
        matches!(receiver, Expr::GetLocal { id, .. } if *id == temporary || *id == source)
    };
    let on_subject = |receiver: &Option<Box<Expr<'a>>>| receiver.as_deref().is_some_and(is_subject);
    // The receiver is the subject's value: the safe call tests it itself, as `p?.E` does.
    let replace = |receiver: &Option<Box<Expr<'a>>>| -> Option<Box<Expr<'a>>> {
        receiver.as_deref()?;
        Some(Box::new(value.clone()))
    };
    let (new_dispatch, new_extension) = if on_subject(extension) {
        (dispatch.clone(), replace(extension))
    } else if on_subject(dispatch) {
        (replace(dispatch), extension.clone())
    } else {
        return None;
    };
    Some(Expr::Call {
        function: function.clone(),
        dispatch: new_dispatch,
        extension: new_extension,
        type_args: type_args.clone(),
        args: args.clone(),
        safe: true,
        in_operator: false,
        // The `when`'s value is the call's, made nullable by the null branch.
        ty: second.body.ty().with_nullable(true),
        line: *call_line,
        end_line: *end_line,
        site: 0,
    })
}

/// Loads the value of a local: from its slot, or in a member of an anonymous object from its field.
/// The `Ref` cell of a shared local (row 15r44g): the cell's class, its descriptor, and the descriptor
/// of its `element` field. `IntRef` for `Int`, `ObjectRef` for a reference type (`captures::ref_cell`).
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:getProvider
pub(super) fn shared_cell(ty: &Type) -> Result<(String, String, String), String> {
    let cell = match kt_front::captures::ref_cell(ty) {
        Some(cell) => cell,
        None => {
            return Err(
                "a captured `var` of this type is not lowered yet (row 15r44g1)".to_owned(),
            );
        }
    };
    let class = format!("kotlin/jvm/internal/Ref${cell}");
    let element = element_of_cell(cell);
    Ok((class.clone(), format!("L{class};"), element.to_owned()))
}

/// The `element` field's descriptor of a `Ref` cell by its simple name: the primitive for `IntRef`,
/// `LongRef`, ... (`JvmSharedVariablesManager.kt:declareSharedVariable`), `Object` for `ObjectRef`.
pub(super) fn element_of_cell(simple: &str) -> &'static str {
    match simple {
        "IntRef" => "I",
        "LongRef" => "J",
        "ShortRef" => "S",
        "ByteRef" => "B",
        "CharRef" => "C",
        "DoubleRef" => "D",
        "FloatRef" => "F",
        "BooleanRef" => "Z",
        _ => OBJECT_DESCRIPTOR,
    }
}

/// Whether an initializer is the default of its element, so the field already holds it and no store is
/// written (`JvmSharedVariablesManager.kt:defineSharedValue`: `initializer.value == default.value`). A
/// `0.0` of `Double` or `Float` is the default only without its sign.
pub(super) fn is_default_value(value: &Expr<'_>, element: &str) -> bool {
    let Expr::Const { value, .. } = value else {
        return false;
    };
    match (value, element) {
        (kt_front::fir::Constant::Null, _) => element == OBJECT_DESCRIPTOR,
        (kt_front::fir::Constant::Boolean(value), "Z") => !value,
        (kt_front::fir::Constant::Double(value), "D") => value.to_bits() == 0,
        (kt_front::fir::Constant::Float(value), "F") => value.to_bits() == 0,
        (
            kt_front::fir::Constant::Int(0)
            | kt_front::fir::Constant::Long(0)
            | kt_front::fir::Constant::Short(0)
            | kt_front::fir::Constant::Byte(0)
            | kt_front::fir::Constant::Char(0),
            "I" | "J" | "S" | "B" | "C" | "D" | "F",
        ) => true,
        _ => false,
    }
}

/// The generic signature of a shared local's cell, given the value's signature (`Ref$ObjectRef<T>`);
/// `IntRef` is not generic, so it has none.
pub fn shared_signature(ty: &Type, value: Option<String>) -> Result<Option<String>, String> {
    let (_, cell, _) = shared_cell(ty)?;
    if cell != "Lkotlin/jvm/internal/Ref$ObjectRef;" {
        return Ok(None);
    }
    let value = match value {
        Some(value) => value,
        None => descriptor(ty)?,
    };
    Ok(Some(format!(
        "Lkotlin/jvm/internal/Ref$ObjectRef<{value}>;"
    )))
}

/// The `element` field's descriptor of a cell, from the cell's descriptor in a slot.
pub(super) fn cell_element(cell: &str) -> (String, String) {
    let class = cell[1..cell.len() - 1].to_owned();
    let simple = class.rsplit(['/', '$']).next().unwrap_or_default();
    let element = element_of_cell(simple);
    (class, element.to_owned())
}

/// Declares a shared local: `new Ref; dup; invokespecial <init>; astore`, then the value is stored in
/// the cell's `element` (`aload; <value>; putfield`). The local is in the cell's slot from after the
/// `astore`, as kotlinc has it.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:defineSharedValue
pub(super) fn shared_declaration<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    id: LocalId,
    value: Option<&Expr<'a>>,
    line: u32,
) -> Result<(), String> {
    let ty = code
        .types
        .get(&id)
        .cloned()
        .ok_or_else(|| "a shared local has no type".to_owned())?;
    let (class, cell, element) = shared_cell(&ty)?;
    if line != 0 {
        // A line after an inline expansion (`println`) is written again, as kotlinc marks it
        // (derived from kotlinc output, sweep `s62`: `println(c); var s = "a"` has the entry at `new ObjectRef`).
        code.line_mark_again(line);
    }
    code.insn(Insn::Type(op::NEW, class.clone()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.clone(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    let slot = code.skip_holes();
    code.store(&cell, slot);
    let start = code.here();
    code.declare(id, &cell, start, false);
    // A declaration with no value (a `lateinit` local, row 15u40k1) leaves the field at its default.
    let Some(value) = value else {
        return Ok(());
    };
    // The field starts at the default value, so a constant default (`0`, `false`, `null`) is not stored.
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:defineSharedValue
    if is_default_value(value, &element) {
        return Ok(());
    }
    code.load(&cell, slot);
    let pushed = expression(code, facades, value)?;
    stored_value(
        code,
        pushed,
        &element,
        "a shared local is given",
        "row 15r44g1",
    )?;
    code.insn(Insn::Field(
        op::PUTFIELD,
        class,
        "element".to_owned(),
        element,
    ));
    Ok(())
}

/// Loads a captured local for a closure or an object: a shared local's cell itself, not its value
/// (row 15r44g), otherwise its value.
pub fn load_capture<'a>(code: &mut Code<'a>, id: LocalId) -> Result<String, String> {
    if code.shared_locals.contains(&id)
        && let Some((slot, cell)) = code.slots.get(&id).cloned()
    {
        code.load(&cell, slot);
        return Ok(cell);
    }
    if let Some(cell) = load_captured_cell(code, id)? {
        return Ok(cell);
    }
    load_local(code, id)
}

/// Reads a shared local: `aload` of its cell, then `getfield element`. An `ObjectRef` element is
/// `Object`, so a read of a reference type is checked to the local's type.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:getSharedValue
pub(super) fn load_shared<'a>(
    code: &mut Code<'a>,
    id: LocalId,
    slot: u16,
    cell: &str,
) -> Result<String, String> {
    code.load(cell, slot);
    let declared = code.types.get(&id).cloned();
    read_cell_element(code, cell, declared)
}

/// Reads the `element` of the cell on the stack (`getfield element`). An `ObjectRef` element is
/// `Object`, so a reference type is checked to the declared type of the local.
pub(super) fn read_cell_element<'a>(
    code: &mut Code<'a>,
    cell: &str,
    declared: Option<Type>,
) -> Result<String, String> {
    let (class, element) = cell_element(cell);
    code.insn(Insn::Field(
        op::GETFIELD,
        class,
        "element".to_owned(),
        element.clone(),
    ));
    if !element.starts_with('L') {
        return Ok(element);
    }
    let declared = match declared {
        Some(ty) => descriptor(&ty)?,
        None => element.clone(),
    };
    if declared != element && declared.starts_with('L') {
        code.insn(Insn::Type(
            op::CHECKCAST,
            declared[1..declared.len() - 1].to_owned(),
        ));
        return Ok(declared);
    }
    Ok(element)
}

/// Whether a captured field of an anonymous object holds a `Ref` cell (a shared local), by its
/// descriptor (`captured_descriptor`).
pub fn is_cell(descriptor: &str) -> bool {
    descriptor.starts_with("Lkotlin/jvm/internal/Ref$")
}

/// The descriptor of a captured local that a closure or an object takes: its value, or its `Ref`
/// cell when it is shared (row 15r44g3).
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:getProvider
pub fn captured_descriptor(ty: &Type, shared: bool) -> Result<String, String> {
    if shared {
        Ok(shared_cell(ty)?.1)
    } else {
        descriptor(ty)
    }
}
