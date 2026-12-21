use super::*;

/// An array argument of another array class is cast to the parameter's array class, as a subclass value is:
/// `arrayOf(3)` for `Array<out Number>` is `checkcast [Ljava/lang/Number;` before the call (derived from
/// kotlinc output, probe `arrarg15u35m2e`; a `checkcast` in a constructor and a local too, probe `cast`).
/// An `Object[]` parameter (`Array<Any>`, an erased `Array<T>`) takes no cast, as `Object` takes none, and
/// a primitive array (`IntArray`) or an equal class takes none.
pub(super) fn checkcast_array_parameter<'a>(
    code: &mut Code<'a>,
    value: &Expr<'a>,
    pushed: &str,
    target: &str,
) -> Result<(), String> {
    // A property of a type parameter read as a primitive array (`arr.value.sum()` of `Box<IntArray>`) is erased to
    // `Object` and is cast to the array first (derived from kotlinc output, probe `b` of row 15u36i: `getValue;
    // checkcast [I; invokestatic sum`).
    // A call whose result is a type parameter (`arr.get()` of `Box<IntArray>`) is erased the same way (derived from
    // kotlinc output, probe `i19`: `invokevirtual get; checkcast [I; invokestatic sum`).
    if target.starts_with('[')
        && pushed == OBJECT_DESCRIPTOR
        && (is_erased_property(value) || is_erased_call(value))
    {
        code.insn(Insn::Type(op::CHECKCAST, target.to_owned()));
        return Ok(());
    }
    // An `Array<Array<T>>` (`[[`) given as an `Array<out T>` receiver (`arrayOf(arrayOf("a")).toList()`) is cast to its
    // erasure `Object[]` first (derived from kotlinc output, probe `p4` c1/c4; same rule as `library.rs` for inline
    // extensions).
    if target == "[Ljava/lang/Object;" && pushed.starts_with("[[") {
        code.insn(Insn::Type(op::CHECKCAST, target.to_owned()));
        return Ok(());
    }
    if !target.starts_with("[L")
        || !pushed.starts_with("[L")
        || target == pushed
        || target == "[Ljava/lang/Object;"
    {
        return Ok(());
    }
    let erased_cast = code.erased_value_cast.take().is_some_and(|at| {
        code.insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            == Some(at)
    });
    if is_function_invoke(value) || erased_cast {
        code.drop_checkcast();
    }
    code.insn(Insn::Type(op::CHECKCAST, target.to_owned()));
    Ok(())
}

/// A discarded `removeAt(index)` of a `MutableList<Int>`: its erased `remove(I)Object` value is
/// popped without the unboxing its `Int` type would give (`xs.removeAt(0)` as a statement;
/// derived from kotlinc output, `s15`: `invokeinterface List.remove; pop`).
pub(crate) fn is_generic_discard(value: &Expr<'_>) -> bool {
    matches!(
        value,
        Expr::Call { function, dispatch: Some(_), .. }
            if function.name == "removeAt"
                && matches!(function.origin, Origin::Builtin | Origin::Java)
    )
}

pub(crate) fn is_function_invoke(value: &Expr<'_>) -> bool {
    matches!(
        value,
        Expr::Call { function, dispatch: Some(_), .. }
            if function.name == "invoke"
                && matches!(&function.owner, Owner::Class(class)
                    if class.package == "kotlin" && class.relative.starts_with("Function"))
    )
}

/// `new C(args)`: the object is created, duplicated under the arguments, and its constructor called.
/// kotlinc's redundant boxing elimination in its simplest case: a primitive boxed and at once
/// unboxed (`Character.valueOf(C); checkcast Character; charValue()`, a primitive given to an
/// inlined lambda through `Function1.invoke`'s `Object`) stays the primitive.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:transform
/// A `checkcast` of the `null` that is just pushed is dropped: a cast of a known null is a no-op, and
/// kotlinc's cleanup removes it (`ifEmpty { null }` of an inlined body has no cast after its `null`).
pub(super) fn remove_null_casts(insns: Vec<Insn>) -> Vec<Insn> {
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    for insn in insns {
        if matches!(insn, Insn::Type(op::CHECKCAST, _))
            && matches!(
                out.iter().rev().find(|i| !matches!(i, Insn::Label(_))),
                Some(Insn::Op(op::ACONST_NULL))
            )
            && out
                .last()
                .is_some_and(|i| matches!(i, Insn::Op(op::ACONST_NULL)))
        {
            continue;
        }
        out.push(insn);
    }
    out
}

/// kotlinc's redundant boxing elimination of a boxed local: a primitive boxed and stored into a
/// temporary (`Integer.valueOf; astore n`, the receiver of an inlined `also`) whose every load is
/// unboxed at once (`aload n; checkcast Number; intValue`) or used as the primitive (`aload n;
/// ireturn`) keeps the primitive in the local. A two-slot value takes one more slot: the locals
/// after it move up by one.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:transform
/// Moves the slots above each wide (`J`/`D`) result slot up by one. kotlinc stores the primitive result
/// of an inlined generic body boxed in a one-slot local, and `RedundantBoxingMethodTransformer` unboxes
/// it to a wide local: `buildVariablesRemapping` adds the width to every index above the box's
/// variable, across the whole method, so the locals allocated before the expansion move too (`forEach`
/// before a `use { ..toLong() }` gets a hole). Measured on kotlinc output: `use { it.available().toLong() }`
/// keeps `$i$a` and the handler's temporary one slot higher. The instructions, the table and the lambda regions'
/// bases (`renumber_lambda_bodies`) are renumbered in the same space.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:buildVariablesRemapping
pub(super) fn wide_box_shift(boxes: &[u16]) -> impl Fn(i32) -> i32 {
    let mut boxes = boxes.to_vec();
    boxes.sort_unstable();
    boxes.dedup();
    move |slot: i32| {
        if is_captured_wide_slot(slot) {
            return slot;
        }
        slot + boxes
            .iter()
            .filter(|&&box_slot| i32::from(box_slot) < slot)
            .count() as i32
    }
}

pub(super) fn widen_wide_boxes(
    insns: Vec<Insn>,
    locals: Vec<LocalVariableNode>,
    shift: &impl Fn(i32) -> i32,
) -> (Vec<Insn>, Vec<LocalVariableNode>) {
    let insns = insns
        .into_iter()
        .map(|insn| match insn {
            Insn::Var(opcode, slot) if !is_captured_wide_slot(slot) => {
                Insn::Var(opcode, shift(slot))
            }
            Insn::Iinc(slot, increment) => Insn::Iinc(shift(slot), increment),
            other => other,
        })
        .collect();
    let locals = locals
        .into_iter()
        .map(|mut local| {
            if !is_captured_wide_slot(local.index) {
                local.index = shift(local.index);
            }
            local
        })
        .collect();
    (insns, locals)
}

/// The descriptor of a box class (`java/lang/Integer` is `Ljava/lang/Integer;`).
pub(super) fn descriptor_of_wrapper(wrapper: &str) -> String {
    format!("L{wrapper};")
}

/// The unboxing call `Number.intValue()I` (or `longValue`, `floatValue`, `doubleValue`, of the wrapper or
/// `Number`) on a box of `primitive`: `Some(None)` when it is that primitive's own, `Some(Some(op))` for the
/// conversion of kotlinc's `cast` of the unboxed value (`d2i`, `i2l`, ...), `None` for any other call.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:adaptCastInstruction
pub(super) fn number_conversion(
    primitive: &str,
    method: &str,
    unboxed: &str,
) -> Option<Option<i32>> {
    let target = match (method, unboxed) {
        ("intValue", "()I") => "I",
        ("longValue", "()J") => "J",
        ("floatValue", "()F") => "F",
        ("doubleValue", "()D") => "D",
        _ => return None,
    };
    if target == primitive {
        return Some(None);
    }
    let conversion = match (primitive, target) {
        ("I", "J") => op::I2L,
        ("I", "F") => op::I2F,
        ("I", "D") => op::I2D,
        ("J", "I") => op::L2I,
        ("J", "F") => op::L2F,
        ("J", "D") => op::L2D,
        ("F", "I") => op::F2I,
        ("F", "J") => op::F2L,
        ("F", "D") => op::F2D,
        ("D", "I") => op::D2I,
        ("D", "J") => op::D2L,
        ("D", "F") => op::D2F,
        _ => return None,
    };
    Some(Some(conversion))
}

// The boxing optimization of kotlinc, which removes a box whose every use unboxes it (probes `ag1`, `u12b1`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:transform
pub(super) fn remove_boxed_locals(
    insns: Vec<Insn>,
    locals: Vec<LocalVariableNode>,
    parameter_end: u16,
) -> (Vec<Insn>, Vec<LocalVariableNode>) {
    remove_boxed_locals_once(insns, locals, parameter_end)
}

pub(super) fn remove_boxed_locals_once(
    mut insns: Vec<Insn>,
    mut locals: Vec<LocalVariableNode>,
    parameter_end: u16,
) -> (Vec<Insn>, Vec<LocalVariableNode>) {
    let unbox_name = |primitive: &str| match primitive {
        "I" => Some(("intValue", op::ILOAD, op::ISTORE, op::IRETURN)),
        "J" => Some(("longValue", op::LLOAD, op::LSTORE, op::LRETURN)),
        "D" => Some(("doubleValue", op::DLOAD, op::DSTORE, op::DRETURN)),
        "F" => Some(("floatValue", op::FLOAD, op::FSTORE, op::FRETURN)),
        "C" | "Z" | "S" | "B" => Some(match primitive {
            "C" => "charValue",
            "Z" => "booleanValue",
            "S" => "shortValue",
            _ => "byteValue",
        })
        .map(|name| (name, op::ILOAD, op::ISTORE, op::IRETURN)),
        _ => None,
    };
    // The boxes are decided from the last one back: a box's window runs to the next store of its slot, so the
    // boxes after it are already decided (a later box of the slot that is unboxed makes the earlier one primitive too).
    let mut next_index = insns.len();
    while next_index > 0 {
        next_index -= 1;
        let index = next_index;
        if index + 1 >= insns.len() {
            continue;
        }
        let Insn::Method(op::INVOKESTATIC, wrapper, name, descriptor, false) = &insns[index] else {
            continue;
        };
        // The box's store follows it, with labels between them (`Integer.valueOf; L; astore`).
        let next_at = (index + 1..insns.len())
            .find(|at| !matches!(insns[*at], Insn::Label(_)))
            .unwrap_or(insns.len());
        // A box cast to a declared supertype before its store (`Integer.valueOf; checkcast Number; astore`) takes the
        // cast with it when the box is removed, as kotlinc's redundant box does (derived from kotlinc output, probe `e`
        // of row 15u35a5aaaa: `val n: Number = 3.7` read by `intValue` is `dstore; dload; d2i`, no cast).
        let cast_at = match insns.get(next_at) {
            Some(Insn::Type(op::CHECKCAST, _)) => (next_at + 1..insns.len())
                .find(|at| !matches!(insns[*at], Insn::Label(_)))
                .filter(|at| matches!(insns[*at], Insn::Var(op::ASTORE, _)))
                .map(|_| next_at),
            _ => None,
        };
        let next_at = match cast_at {
            Some(cast) => (cast + 1..insns.len())
                .find(|at| !matches!(insns[*at], Insn::Label(_)))
                .unwrap_or(insns.len()),
            None => next_at,
        };
        // A box that jumps to a join (`Integer.valueOf; goto J; ...; J: istore`, one branch of `val x: Int? = if (c) 1 else 2`)
        // is one of the values the join stores. The join's store is found past its label. Such a store is primitive
        // when the other branches' boxes were already removed (the boxes are decided from the last one back).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingInterpreter.kt:BoxedValueDescriptor
        // (derived from kotlinc output, probe `localelvis15u40o2a2` `lC`).
        let (store_at, joined) = match insns.get(next_at) {
            Some(Insn::Jump(op::GOTO, target)) => {
                let Some(label_at) = insns
                    .iter()
                    .position(|insn| matches!(insn, Insn::Label(label) if label == target))
                else {
                    continue;
                };
                let at = (label_at + 1..insns.len())
                    .find(|at| !matches!(insns[*at], Insn::Label(_)))
                    .unwrap_or(insns.len());
                (at, true)
            }
            _ => (next_at, false),
        };
        let slot = match insns.get(store_at) {
            Some(Insn::Var(op::ASTORE, slot)) if !joined => *slot,
            Some(Insn::Var(op::ISTORE | op::LSTORE | op::DSTORE | op::FSTORE, slot)) if joined => {
                *slot
            }
            _ => continue,
        };
        // A box that joins another value at a label before its store (the right side of `Integer.getInteger(p) ?:
        // Integer.valueOf(11)`: the left wrapper of a call is `dup`ed and jumps to the store) is one of the joined
        // reference values: kotlinc keeps it boxed (derived from kotlinc output, fixture elvis15u35k).
        if insns[index + 1..store_at].iter().any(|insn| {
            matches!(insn, Insn::Label(label) if insns.iter().enumerate().any(|(at, other)| {
                // The instructions before the jump, labels skipped: `dup`, then the call.
                let before: Vec<&Insn> = insns[..at].iter().rev().filter(|insn| !matches!(insn, Insn::Label(_))).take(2).collect();
                matches!(other, Insn::Jump(op::IFNONNULL, target) if target == label)
                    && matches!(before.first(), Some(Insn::Op(op::DUP)))
                    && matches!(before.get(1), Some(Insn::Method(op::INVOKESTATIC | op::INVOKEVIRTUAL, _, name, _, _)) if name != "valueOf")
            }))
        }) {
            continue;
        }
        if name != "valueOf"
            || descriptor.len() <= 3
            || !descriptor[2..].starts_with(')')
            || (slot as u16) < parameter_end
        {
            continue;
        }
        let primitive = descriptor[1..2].to_owned();
        let wrapper = wrapper.clone();
        let Some((unbox, load, store, ret)) = unbox_name(&primitive) else {
            continue;
        };
        if joined && !matches!(insns[store_at], Insn::Var(code, _) if code == store) {
            continue;
        }
        // The box's live range: from its store to the next reference store of the slot, which starts
        // another value that the slot's earlier or later loads do not read (a reused slot).
        let end = insns
            .iter()
            .enumerate()
            .skip(store_at + 1)
            .find(|(_, insn)| matches!(insn, Insn::Var(op::ASTORE, s) if *s == slot))
            .map_or(insns.len(), |(at, _)| at);
        // A local of the slot that is live over the box (its range covers the box's store) is another
        // value of the slot: the box stays. A local that ends before the box, or starts after the
        // window, is not.
        let label_at: HashMap<usize, usize> = insns
            .iter()
            .enumerate()
            .filter_map(|(at, insn)| match insn {
                Insn::Label(label) => Some((*label, at)),
                _ => None,
            })
            .collect();
        // A covering local of the slot is another value of it, unless every store of the slot in its range is a box
        // of this primitive: its own boxes are unboxed together, as kotlinc does (`var x: Int? = 5; x = 6`, row 15u12b1).
        // The box call before a store, labels between them skipped (`Integer.valueOf; L; astore`).
        let is_box = |at: usize| {
            let mut before_at = (0..at)
                .rev()
                .find(|before| !matches!(insns[*before], Insn::Label(_)));
            // The cast of a box before the store is part of the box (see `cast_at`).
            if let Some(cast) = before_at
                && matches!(insns[cast], Insn::Type(op::CHECKCAST, _))
            {
                before_at = (0..cast)
                    .rev()
                    .find(|before| !matches!(insns[*before], Insn::Label(_)));
            }
            before_at.is_some_and(|before| matches!(&insns[before], Insn::Method(op::INVOKESTATIC, owner, name, boxed, false)
                    if *owner == wrapper && name == "valueOf" && *boxed == format!("({primitive}){}", descriptor_of_wrapper(&wrapper))))
        };
        let boxes_only = |local: &LocalVariableNode| {
            let from = label_at.get(&local.start).copied().unwrap_or(0);
            let to = label_at.get(&local.end).copied().unwrap_or(insns.len());
            // A store of the slot just before the local starts is its initial value (`var x: Int? = null`): it must be a box too.
            let initial_is_box = (0..from)
                .rev()
                .find(|at| matches!(insns[*at], Insn::Var(op::ASTORE, s) if s == slot))
                .is_none_or(is_box);
            initial_is_box
                && insns
                    .iter()
                    .enumerate()
                    .take(to)
                    .skip(from)
                    .all(|(at, insn)| match insn {
                        Insn::Var(op::ASTORE, s) if *s == slot => is_box(at),
                        _ => true,
                    })
        };
        if locals.iter().any(|local| {
            local.index == slot
                && label_at.get(&local.start).is_none_or(|start| *start < end)
                && label_at.get(&local.end).is_none_or(|stop| *stop > index)
                && !boxes_only(local)
        }) {
            continue;
        }
        // kotlinc decides a boxed local as a whole, not each box: one load of the local in its range that is a reference
        // use (`println(c)` of an `Int?` local after `c = c?.inc()`, which reads an `Object`) keeps every box of the local,
        // including the boxes whose window ends before that load (`var c: Int? = 0; c = c!! + 1; c = c?.inc(); println(c)`,
        // derived from kotlinc output, probe `vc` of row 15r35aq15hb). Kotlin: compiler/backend/src/org/jetbrains/kotlin/
        // codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:removeValuesClashingWithVariablesPass
        let reference_use = locals.iter().any(|local| {
            if local.index != slot
                || !label_at.get(&local.start).is_none_or(|start| *start < end)
                || !label_at.get(&local.end).is_none_or(|stop| *stop > index)
            {
                return false;
            }
            let from = label_at.get(&local.start).copied().unwrap_or(0);
            let to = label_at.get(&local.end).copied().unwrap_or(insns.len());
            (from..to.min(insns.len())).any(|at| {
                if !matches!(insns[at], Insn::Var(op::ALOAD, s) if s == slot) {
                    return false;
                }
                let next = (at + 1..insns.len())
                    .find(|after| !matches!(insns[*after], Insn::Label(_)))
                    .unwrap_or(insns.len());
                let next_after = (next + 1..insns.len())
                    .find(|after| !matches!(insns[*after], Insn::Label(_)))
                    .unwrap_or(insns.len());
                let unboxes = |at: usize| {
                    matches!(insns.get(at), Some(Insn::Method(op::INVOKEVIRTUAL, owner, method, unboxed, _))
                        if (owner == &wrapper || owner == "java/lang/Number")
                            && method == unbox
                            && *unboxed == format!("(){primitive}"))
                };
                let clean = match insns.get(next) {
                    Some(Insn::Type(op::CHECKCAST, class)) => {
                        (class == &wrapper || class == "java/lang/Number") && unboxes(next_after)
                    }
                    Some(Insn::Method(op::INVOKEVIRTUAL, owner, method, unboxed, _))
                        if owner == &wrapper || owner == "java/lang/Number" =>
                    {
                        (method == unbox && *unboxed == format!("(){primitive}"))
                            || number_conversion(&primitive, method, unboxed).is_some()
                    }
                    Some(Insn::Op(code)) => *code == ret,
                    Some(Insn::Var(code, _)) => *code == store,
                    _ => false,
                };
                !clean
            })
        });
        if reference_use {
            continue;
        }
        // Each load and how many instructions after it its unboxing takes.
        let mut loads: Vec<(usize, Vec<usize>)> = Vec::new();
        // A label that a jump reaches is a join of paths, so the instruction after it is not the load's own.
        let jump_targets: HashSet<usize> = insns
            .iter()
            .filter_map(|insn| match insn {
                Insn::Jump(_, target) => Some(*target),
                _ => None,
            })
            .collect();
        let skip_labels = |from: usize| {
            (from..insns.len())
                .find(|at| !matches!(&insns[*at], Insn::Label(label) if !jump_targets.contains(label)))
                .unwrap_or(insns.len())
        };
        // The unboxing calls that become a conversion of the primitive (`Number.intValue` of a `Double` box: `d2i`).
        let mut converted: Vec<(usize, i32)> = Vec::new();
        let mut ok = true;
        for (at, insn) in insns.iter().enumerate().take(end).skip(index + 1) {
            match insn {
                Insn::Var(op::ASTORE, s) if *s == slot && at == store_at => {}
                Insn::Var(op::ALOAD, s) if *s == slot => {
                    // Labels do not take bytes: the unboxing follows the load past them.
                    let next = skip_labels(at + 1);
                    match insns.get(next) {
                        Some(Insn::Type(op::CHECKCAST, class))
                            if (*class == wrapper || class == "java/lang/Number")
                                && matches!(insns.get(skip_labels(next + 1)), Some(Insn::Method(op::INVOKEVIRTUAL, owner, method, unboxed, _))
                                    if (*owner == wrapper || owner == "java/lang/Number")
                                        && method == unbox
                                        && *unboxed == format!("(){primitive}")) =>
                        {
                            loads.push((at, vec![next, skip_labels(next + 1)]));
                        }
                        Some(Insn::Method(op::INVOKEVIRTUAL, owner, method, unboxed, _))
                            if (*owner == wrapper || owner == "java/lang/Number")
                                && method == unbox
                                && *unboxed == format!("(){primitive}") =>
                        {
                            loads.push((at, vec![next]));
                        }
                        Some(Insn::Method(op::INVOKEVIRTUAL, owner, method, unboxed, _))
                            if (*owner == wrapper || owner == "java/lang/Number")
                                && matches!(
                                    number_conversion(&primitive, method, unboxed),
                                    Some(Some(_))
                                ) =>
                        {
                            if let Some(Some(conversion)) =
                                number_conversion(&primitive, method, unboxed)
                            {
                                converted.push((next, conversion));
                            }
                            loads.push((at, Vec::new()));
                        }
                        _ => match insns[next..]
                            .iter()
                            .find(|insn| !matches!(insn, Insn::Label(_)))
                        {
                            Some(Insn::Op(code)) if *code == ret => loads.push((at, Vec::new())),
                            Some(Insn::Var(code, _)) if *code == store => {
                                loads.push((at, Vec::new()));
                            }
                            _ => ok = false,
                        },
                    }
                }
                // The primitive store and load of the unboxed value (`also`'s result, `iload 0; istore 0`)
                // are accesses of the slot once it holds the primitive.
                Insn::Var(code, s) if *s == slot && (*code == store || *code == load) => {}
                Insn::Var(_, s) | Insn::Iinc(s, _) if *s == slot => ok = false,
                _ => {}
            }
            if !ok {
                break;
            }
        }
        // A box whose window reads nothing still takes the primitive when a later box of the slot already did (the
        // slot holds a primitive from there on, as kotlinc's local does, row 15u12b1).
        let primitive_store = insns
            .iter()
            .take(end)
            .skip(store_at + 1)
            .any(|insn| matches!(insn, Insn::Var(code, s) if *s == slot && *code == store));
        // A box of a constant (`val x: Any = 7`, `val n: Int? = 7`) takes the primitive even when nothing reads it
        // (kotlinc's `RedundantBoxingInterpreter`: the box has no consumer but an unbox or an `is` test; derived from
        // kotlinc output, probes `h1`, `k1`, `k2`, `k3`). A box of any other value keeps its box when nothing reads it.
        let constant_box = (0..index)
            .rev()
            .find(|before| !matches!(insns[*before], Insn::Label(_)))
            .is_some_and(|before| {
                matches!(
                    insns[before],
                    Insn::Op(op::ICONST_M1..=op::LCONST_1 | op::FCONST_0..=op::DCONST_1)
                        | Insn::IntOp(op::BIPUSH | op::SIPUSH, _)
                        | Insn::Ldc(_)
                )
            });
        if !ok || (loads.is_empty() && !primitive_store && !constant_box) {
            continue;
        }
        let wide = matches!(primitive.as_str(), "J" | "D");
        let mut remove: HashSet<usize> = HashSet::new();
        remove.insert(index);
        remove.extend(cast_at);
        insns[store_at] = Insn::Var(store, slot);
        for (at, unboxing) in loads {
            insns[at] = Insn::Var(load, slot);
            remove.extend(unboxing);
        }
        for (call, conversion) in converted {
            insns[call] = Insn::Op(conversion);
        }
        if wide {
            for (at, insn) in insns.iter_mut().enumerate() {
                if at == store_at {
                    continue;
                }
                match insn {
                    Insn::Var(_, s) | Insn::Iinc(s, _) if *s > slot => *s += 1,
                    _ => {}
                }
            }
            for local in &mut locals {
                if local.index > slot {
                    local.index += 1;
                }
            }
        }
        // The covering local of the slot is now the primitive, so its table entry takes the primitive descriptor.
        let boxed_descriptor = format!("L{wrapper};");
        for local in &mut locals {
            if local.index == slot
                && (local.descriptor == boxed_descriptor
                    || local.descriptor == "Ljava/lang/Number;"
                    || local.descriptor == OBJECT_DESCRIPTOR)
                && label_at.get(&local.start).is_none_or(|start| *start < end)
                && label_at.get(&local.end).is_none_or(|stop| *stop > index)
            {
                local.descriptor = primitive.clone();
            }
        }
        let mut position = 0;
        insns.retain(|_| {
            position += 1;
            !remove.contains(&(position - 1))
        });
    }
    (insns, locals)
}

pub(super) fn remove_box_unbox(insns: Vec<Insn>) -> Vec<Insn> {
    let unbox_name = |primitive: &str| match primitive {
        "I" => Some("intValue"),
        "J" => Some("longValue"),
        "D" => Some("doubleValue"),
        "F" => Some("floatValue"),
        "C" => Some("charValue"),
        "Z" => Some("booleanValue"),
        "S" => Some("shortValue"),
        "B" => Some("byteValue"),
        _ => None,
    };
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    let mut index = 0;
    while index < insns.len() {
        if let Insn::Method(op::INVOKESTATIC, wrapper, name, descriptor, false) = &insns[index]
            && name == "valueOf"
            && descriptor.len() > 3
            && descriptor.starts_with('(')
            && descriptor[2..].starts_with(')')
            && let Some(unbox) = unbox_name(&descriptor[1..2])
        {
            let primitive = &descriptor[1..2];
            let mut next = index + 1;
            if matches!(insns.get(next), Some(Insn::Type(op::CHECKCAST, class)) if class == wrapper || class == "java/lang/Number")
            {
                next += 1;
            }
            if let Some(Insn::Method(op::INVOKEVIRTUAL, owner, method, unboxed, _)) =
                insns.get(next)
                && (owner == wrapper || owner == "java/lang/Number")
                && method == unbox
                && *unboxed == format!("(){primitive}")
            {
                index = next + 1;
                continue;
            }
        }
        out.push(insns[index].clone());
        index += 1;
    }
    out
}

/// kotlinc's rewrite of a value loaded for a null check and loaded again right after it: `aload v;
/// ifnonnull L; .. L: aload v` keeps the value on the stack (`aload v; dup; ifnonnull L; pop; ..
/// L:`), with a `swap` when one load (`aload x`, or a one-slot `getstatic`) comes first; `aload v;
/// ifnull L; aload v` likewise, with the `pop` at `L` when every jump to `L` is such a check.
/// Applies to any local (`if (v == null) a else f(v)` of a parameter), not only temporaries.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:simplifyKnownSafeCallPatterns
/// Whether the code after the jump at `jump` reaches a value return before any other jump.
pub(super) fn returns_before_jump(insns: &[Insn], jump: usize) -> bool {
    for insn in &insns[jump + 1..] {
        match insn {
            Insn::Label(_) => {}
            Insn::Op(op::IRETURN..=op::ARETURN) => return true,
            Insn::Jump(..) | Insn::TableSwitch { .. } | Insn::LookupSwitch { .. } => return false,
            _ => {}
        }
    }
    false
}

pub(super) fn simplify_known_safe_call_patterns(
    insns: Vec<Insn>,
    lines: &[(usize, u32)],
    handlers: &[TryCatchNode],
    locals: &[LocalVariableNode],
) -> Vec<Insn> {
    let line_labels: HashSet<usize> = lines.iter().map(|(label, _)| *label).collect();
    let mut position: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            position.insert(*label, index);
        }
    }
    // The next instruction after `index` that is not a label, unless a label in between has a line
    // (in kotlinc's list a line number node sits there, and the pattern does not match).
    let next_real = |index: usize| -> Option<usize> {
        let mut at = index + 1;
        while let Some(insn) = insns.get(at) {
            match insn {
                Insn::Label(label) if line_labels.contains(label) => return None,
                Insn::Label(_) => at += 1,
                _ => return Some(at),
            }
        }
        None
    };
    // The labels at the position of `label` (only labels between them).
    let group = |label: usize| -> Vec<usize> {
        let Some(&at) = position.get(&label) else {
            return Vec::new();
        };
        let mut start = at;
        while start > 0 && matches!(insns[start - 1], Insn::Label(_)) {
            start -= 1;
        }
        let mut end = at;
        while matches!(insns.get(end + 1), Some(Insn::Label(_))) {
            end += 1;
        }
        insns[start..=end]
            .iter()
            .filter_map(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect()
    };
    // The jumps into a position, and whether the code before it falls through into it.
    let predecessors = |labels: &[usize]| -> (Vec<usize>, bool) {
        let mut jumps = Vec::new();
        let mut other = false;
        for (index, insn) in insns.iter().enumerate() {
            match insn {
                Insn::Jump(_, target) if labels.contains(target) => jumps.push(index),
                Insn::TableSwitch {
                    default,
                    labels: targets,
                    ..
                }
                | Insn::LookupSwitch {
                    default,
                    labels: targets,
                    ..
                } if labels.contains(default) || targets.iter().any(|t| labels.contains(t)) => {
                    other = true;
                }
                _ => {}
            }
        }
        if handlers.iter().any(|h| labels.contains(&h.handler)) {
            other = true;
        }
        let first = labels
            .first()
            .and_then(|label| position.get(label))
            .copied()
            .unwrap_or(0);
        let falls = insns[..first]
            .iter()
            .rev()
            .find(|insn| !matches!(insn, Insn::Label(_)))
            .is_some_and(|insn| {
                !matches!(
                    insn,
                    Insn::Jump(op::GOTO, _)
                        | Insn::Op(op::IRETURN..=op::RETURN | op::ATHROW)
                        | Insn::TableSwitch { .. }
                        | Insn::LookupSwitch { .. }
                )
            });
        (jumps, other || falls)
    };
    let is_aload = |index: usize, slot: i32| matches!(insns.get(index), Some(Insn::Var(op::ALOAD, s)) if *s == slot);
    let one_slot_static = |index: usize| matches!(insns.get(index), Some(Insn::Field(op::GETSTATIC, _, _, desc)) if desc != "J" && desc != "D");
    let mut removed: HashSet<usize> = HashSet::new();
    let mut before: HashMap<usize, Vec<Insn>> = HashMap::new();
    let mut after: HashMap<usize, Vec<Insn>> = HashMap::new();
    let mut done_labels: HashSet<usize> = HashSet::new();
    for index in 0..insns.len() {
        let Insn::Var(op::ALOAD, slot) = insns[index] else {
            continue;
        };
        if removed.contains(&index) {
            continue;
        }
        let Some(jump) = next_real(index) else {
            continue;
        };
        match insns[jump] {
            Insn::Jump(op::IFNONNULL, target) => {
                if before.contains_key(&jump) {
                    continue;
                }
                let labels = group(target);
                let (jumps, other) = predecessors(&labels);
                if other || jumps != [jump] {
                    continue;
                }
                // The instruction right after the target label (no line number in between).
                let Some(&at) = position.get(&target) else {
                    continue;
                };
                if line_labels.contains(&target) {
                    continue;
                }
                let Some(first) = next_real(at) else { continue };
                if is_aload(first, slot) {
                    before.entry(jump).or_default().push(Insn::Op(op::DUP));
                    after.entry(jump).or_default().push(Insn::Op(op::POP));
                    removed.insert(first);
                } else if matches!(insns[first], Insn::Var(op::ALOAD, _)) || one_slot_static(first)
                {
                    let Some(second) = next_real(first) else {
                        continue;
                    };
                    if !is_aload(second, slot) {
                        continue;
                    }
                    before.entry(jump).or_default().push(Insn::Op(op::DUP));
                    after.entry(jump).or_default().push(Insn::Op(op::POP));
                    after.entry(first).or_default().push(Insn::Op(op::SWAP));
                    removed.insert(second);
                }
            }
            Insn::Jump(op::IFNULL, target) => {
                if done_labels.contains(&target) {
                    continue;
                }
                let labels = group(target);
                let (jumps, other) = predecessors(&labels);
                if other || jumps.is_empty() {
                    continue;
                }
                // Each jump is `aload v; ifnull L` followed by a load of `v` (after one other load).
                let mut parts: Vec<(usize, Option<usize>, usize)> = Vec::new();
                for &part in &jumps {
                    let Insn::Jump(op::IFNULL, _) = insns[part] else {
                        break;
                    };
                    let Some(load) = insns[..part]
                        .iter()
                        .rposition(|insn| !matches!(insn, Insn::Label(_)))
                    else {
                        break;
                    };
                    let Insn::Var(op::ALOAD, v) = insns[load] else {
                        break;
                    };
                    // A named local read on the way to a `return` (`val c = memo[n]; if (c != null) return
                    // c`) keeps its load: kotlinc rewrites a temporary, and the value of an `if` expression
                    // (`if (v != null) v.length else 0`, fixture `nullpeep15g6dc`), but not the reload of an
                    // `if` statement that returns (probes `a4`, `b1`, `b2` of row 15u47aa).
                    if locals.iter().any(|local| local.index == v)
                        && returns_before_jump(&insns, part)
                    {
                        break;
                    }
                    if next_real(load) != Some(part) {
                        break;
                    }
                    let Some(first) = next_real(part) else { break };
                    // derived from kotlinc output: a reload that is returned (`if (v != null) return v`) keeps its load.
                    if is_aload(first, v)
                        && !matches!(
                            next_real(first).and_then(|n| insns.get(n)),
                            Some(Insn::Op(op::ARETURN))
                        )
                    {
                        parts.push((part, None, first));
                    } else if matches!(insns[first], Insn::Var(op::ALOAD, _))
                        || one_slot_static(first)
                    {
                        let Some(second) = next_real(first) else {
                            break;
                        };
                        if !is_aload(second, v) {
                            break;
                        }
                        parts.push((part, Some(first), second));
                    } else {
                        break;
                    }
                }
                if parts.len() != jumps.len() {
                    continue;
                }
                for (part, swap_after, load) in parts {
                    before.entry(part).or_default().push(Insn::Op(op::DUP));
                    removed.insert(load);
                    if let Some(first) = swap_after {
                        after.entry(first).or_default().push(Insn::Op(op::SWAP));
                    }
                }
                // The `pop` goes after the labels at the target, so a line that starts there is the
                // `pop`'s (derived from kotlinc output: `ServerFilters$ValidateRequestTracingHeaders`,
                // `else -> next(..)` has its line at the `pop`).
                let Some(at) = labels
                    .iter()
                    .filter_map(|label| position.get(label))
                    .max()
                    .copied()
                else {
                    continue;
                };
                after.entry(at).or_default().push(Insn::Op(op::POP));
                done_labels.insert(target);
            }
            _ => {}
        }
    }
    if removed.is_empty() && before.is_empty() {
        return insns;
    }
    let mut out = Vec::with_capacity(insns.len() + 4);
    for (index, insn) in insns.into_iter().enumerate() {
        if let Some(inserted) = before.remove(&index) {
            out.extend(inserted);
        }
        if !removed.contains(&index) {
            out.push(insn);
        }
        if let Some(inserted) = after.remove(&index) {
            out.extend(inserted);
        }
    }
    out
}

/// kotlinc's removal of redundant `goto`s: a `goto` to a label right after it (only labels and `nop`s
/// between) becomes a `nop`, and a jump to a label followed by a `goto` jumps to that `goto`'s
/// target. A line entry stops both, as kotlinc keeps jumps over line numbers.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantGotoMethodTransformer.kt:transform
pub(super) fn remove_redundant_gotos(
    mut insns: Vec<Insn>,
    lines: &[(usize, u32)],
    kept: &HashSet<usize>,
) -> Vec<Insn> {
    let line_labels: HashSet<usize> = lines.iter().map(|(label, _)| *label).collect();
    let mut removed: Vec<usize> = Vec::new();
    let mut current: HashSet<usize> = HashSet::new();
    let mut replace: HashMap<usize, usize> = HashMap::new();
    let mut pending: Option<usize> = None;
    for index in (0..insns.len()).rev() {
        match &insns[index] {
            Insn::Label(label) => {
                // The line number node follows its label: walking backwards it comes first.
                if line_labels.contains(label) {
                    current.clear();
                    pending = None;
                }
                current.insert(*label);
                if let Some(goto) = pending {
                    replace.insert(*label, goto);
                }
            }
            Insn::Jump(op::GOTO, target) => {
                pending = Some(index);
                if current.contains(target) && !kept.contains(target) {
                    removed.push(index);
                } else {
                    current.clear();
                }
            }
            Insn::Op(op::NOP | OPTIONAL_NOP) => {}
            _ => {
                current.clear();
                pending = None;
            }
        }
    }
    if !replace.is_empty() {
        let targets: HashMap<usize, usize> = replace
            .iter()
            .filter_map(|(label, goto)| match insns[*goto] {
                Insn::Jump(_, target) => Some((*label, target)),
                _ => None,
            })
            .collect();
        for insn in &mut insns {
            if let Insn::Jump(_, target) = insn {
                let mut seen: Vec<usize> = Vec::new();
                let mut last = *target;
                let mut cycle = false;
                while let Some(next) = targets.get(&last) {
                    if seen.contains(next) {
                        cycle = true;
                        break;
                    }
                    seen.push(*next);
                    last = *next;
                }
                if !cycle {
                    *target = last;
                }
            }
        }
    }
    for index in removed {
        insns[index] = Insn::Op(OPTIONAL_NOP);
    }
    insns
}

/// Drops a line entry that repeats the entry before it (the same line, at the same offset or at an earlier one)
/// in a method with a loop (a jump to a label at or before it). Derived from kotlinc output, not from a read of
/// its source: `map`/`forEach`/`while` after or before a `?: error(..)` statement (probes `o`, `f1`, `f4`, `g1`),
/// and the c16 `main` of sweep `c16` (`val base = .. ?: error(..)`, line 51 written again at offset 0). A method
/// with no loop keeps the repeat (probes `y`, `f6`, `f7`).
pub(super) fn drop_loop_repeated_lines(
    insns: &[Insn],
    lines: Vec<(usize, u32)>,
) -> Vec<(usize, u32)> {
    let mut position: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            position.insert(*label, index);
        }
    }
    let has_loop = insns.iter().enumerate().any(|(index, insn)| {
        matches!(insn, Insn::Jump(_, target) if position.get(target).is_some_and(|&at| at <= index))
    });
    if !has_loop {
        return lines;
    }
    let mut kept: Vec<(usize, u32)> = Vec::with_capacity(lines.len());
    for (label, line) in lines {
        let here = position.get(&label).copied();
        let repeats = kept.last().is_some_and(|&(prev, prev_line)| {
            let (Some(at), Some(before)) = (here, position.get(&prev).copied()) else {
                return false;
            };
            // Same line at the same offset (only labels between), or written after the entry at an earlier offset.
            prev_line == line
                && (at <= before
                    || insns[before..=at]
                        .iter()
                        .all(|insn| matches!(insn, Insn::Label(_))))
        });
        if !repeats {
            kept.push((label, line));
        }
    }
    kept
}

/// kotlinc's dead code elimination: instructions not reachable from the entry (nor from the handler of
/// a range with reachable code) go, with the line entries whose run has only dead instructions, and
/// the handlers left with empty ranges. Labels stay, as locals and lines refer to them.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/DeadCodeEliminationMethodTransformer.kt:transform
pub(crate) fn eliminate_dead_code(
    insns: Vec<Insn>,
    lines: Vec<(usize, u32)>,
    handlers: Vec<TryCatchNode>,
    locals: &[LocalVariableNode],
    unvisited: &HashSet<usize>,
) -> (Vec<Insn>, Vec<(usize, u32)>, Vec<TryCatchNode>) {
    let mut position: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            position.insert(*label, index);
        }
    }
    // kotlinc's `InstructionLivenessAnalyzer` keeps a label that is not reached only when a local
    // variable or a try block names it, or when it is the last instruction of the method.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/InstructionLivenessAnalyzer.kt:analyze
    let mut named: HashSet<usize> = HashSet::new();
    for local in locals {
        named.insert(local.start);
        named.insert(local.end);
    }
    for handler in &handlers {
        named.insert(handler.start);
        named.insert(handler.end);
        named.insert(handler.handler);
    }
    if let Some(Insn::Label(last)) = insns.last() {
        named.insert(*last);
    }
    let at = |label: &usize| position.get(label).copied();
    let mut live = vec![false; insns.len()];
    let mut work: Vec<usize> = vec![0];
    let mut handler_done = vec![false; handlers.len()];
    loop {
        while let Some(index) = work.pop() {
            if index >= insns.len() || live[index] {
                continue;
            }
            live[index] = true;
            match &insns[index] {
                Insn::Jump(opcode, target) => {
                    if let Some(to) = at(target) {
                        work.push(to);
                    }
                    if *opcode != op::GOTO {
                        work.push(index + 1);
                    }
                }
                Insn::TableSwitch {
                    default, labels, ..
                }
                | Insn::LookupSwitch {
                    default, labels, ..
                } => {
                    work.extend(std::iter::once(default).chain(labels).filter_map(&at));
                }
                Insn::Op(op::IRETURN..=op::RETURN | op::ATHROW) => {}
                _ => work.push(index + 1),
            }
        }
        // A handler is live when its range has a live instruction.
        let mut more = false;
        for (index, handler) in handlers.iter().enumerate() {
            if handler_done[index] {
                continue;
            }
            let (Some(start), Some(end)) = (at(&handler.start), at(&handler.end)) else {
                continue;
            };
            if (start..end).any(|i| live[i] && !matches!(insns[i], Insn::Label(_))) {
                handler_done[index] = true;
                if let Some(to) = at(&handler.handler) {
                    work.push(to);
                    more = true;
                }
            }
        }
        if !more {
            break;
        }
    }
    // A label that nothing reaches goes unless a kept line entry is at it: kotlinc removes the label and
    // keeps the line entry at the next instruction, which here is the same position.
    let unreached_label = |index: usize| {
        !live[index] && matches!(insns[index], Insn::Label(label) if !named.contains(&label))
    };
    let dead_insn = |index: usize| !live[index] && !matches!(insns[index], Insn::Label(_));
    if !(0..insns.len()).any(|index| dead_insn(index) || unreached_label(index)) {
        return (insns, lines, handlers);
    }
    // A line entry is dead when its run (to the next entry of another line) has dead instructions only.
    let mut line_at: HashMap<usize, Vec<u32>> = HashMap::new();
    for (label, line) in &lines {
        if let Some(index) = at(label) {
            line_at.entry(index).or_default().push(*line);
        }
    }
    // The entries after this one at the same label are line nodes that follow it directly: a line of
    // another number there ends the run before any instruction, so this entry has no instruction of its own.
    let line_dead = |label: usize, line: u32, later: &[(usize, u32)]| -> bool {
        let Some(start) = at(&label) else {
            return false;
        };
        if later
            .iter()
            .take_while(|(other_label, _)| *other_label == label)
            .any(|(_, other)| *other != line)
        {
            return true;
        }
        let mut has_dead = false;
        for index in start + 1..insns.len() {
            if let Some(found) = line_at.get(&index)
                && found.iter().any(|other| *other != line)
            {
                return has_dead;
            }
            match insns[index] {
                Insn::Label(_) => {}
                _ if live[index] => return false,
                _ => has_dead = true,
            }
        }
        true
    };
    // A line entry at a label that nothing reaches has no frame in kotlinc's analysis, and goes, unless
    // a reached label follows it with no instruction in between: the entry is at that label then.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/ConstantConditionEliminationMethodTransformer.kt:transform
    let anchored: Vec<(usize, u32)> = lines
        .into_iter()
        .filter_map(|(label, line)| {
            if unvisited.contains(&label) {
                return Some((label, line));
            }
            let start = at(&label)?;
            if live[start] {
                return Some((label, line));
            }
            for index in start + 1..insns.len() {
                match insns[index] {
                    Insn::Label(next) if live[index] => return Some((next, line)),
                    Insn::Label(_) => {}
                    _ => return None,
                }
            }
            None
        })
        .collect();
    let lines: Vec<(usize, u32)> = (0..anchored.len())
        .filter(|&i| {
            unvisited.contains(&anchored[i].0)
                || !line_dead(anchored[i].0, anchored[i].1, &anchored[i + 1..])
        })
        .map(|i| anchored[i])
        .collect();
    let line_labels: HashSet<usize> = lines.iter().map(|(label, _)| *label).collect();
    let handlers: Vec<TryCatchNode> = handlers
        .into_iter()
        .filter(|handler| {
            let (Some(start), Some(end)) = (at(&handler.start), at(&handler.end)) else {
                return true;
            };
            (start..end).any(|i| live[i] && !matches!(insns[i], Insn::Label(_)))
        })
        .collect();
    let insns = insns
        .into_iter()
        .enumerate()
        .filter(|(index, insn)| {
            live[*index]
                || matches!(insn, Insn::Label(label) if named.contains(label) || line_labels.contains(label))
        })
        .map(|(_, insn)| insn)
        .collect();
    (insns, lines, handlers)
}

/// The call's line that a branch value's expansion (of a function with a body of its own) wrote at
/// its end marks nothing before the branch's `goto`: kotlinc's next mark is after the jump.
pub(super) fn drop_branch_call_line(code: &mut Code<'_>, value: &Expr<'_>) {
    if let Expr::Call { function, line, .. } = value
        && function.flags.inline
        && function.flags.body_class.is_some()
    {
        let mapped = code.map_line(*line);
        code.drop_line_at_end(mapped);
    }
}

/// Whether an expression has an inline call with a lambda argument in it (not inside a lambda)
/// whose body is inlined in place (not a library body that hands it to an object, `sortedBy`).
pub(super) fn has_inline_lambda_call(facades: &Module<'_>, expr: &Expr<'_>) -> bool {
    let arg_has = |args: &[Argument<'_>]| {
        args.iter().any(|argument| match argument {
            Argument::Value(value) => has_inline_lambda_call(facades, value),
            Argument::Vararg(elements, _) => elements
                .iter()
                .any(|(_, e)| has_inline_lambda_call(facades, e)),
            Argument::Default => false,
        })
    };
    match expr {
        Expr::Call {
            function,
            dispatch,
            extension,
            args,
            ..
        } => {
            (function.flags.inline
                && args.iter().any(|a| {
                    matches!(
                        a,
                        Argument::Value(Expr::Lambda(_) | Expr::CallableReference { .. })
                    )
                })
                && crate::library::invokes_lambdas_in_place(facades, function))
                || dispatch
                    .as_deref()
                    .is_some_and(|e| has_inline_lambda_call(facades, e))
                || extension
                    .as_deref()
                    .is_some_and(|e| has_inline_lambda_call(facades, e))
                || arg_has(args)
        }
        Expr::New { args, .. } => arg_has(args),
        Expr::Elvis { left, right, .. } => {
            has_inline_lambda_call(facades, left) || has_inline_lambda_call(facades, right)
        }
        Expr::TypeOp { operand, .. } | Expr::NotNull { operand, .. } => {
            has_inline_lambda_call(facades, operand)
        }
        Expr::Template { parts, .. } => parts.iter().any(|e| has_inline_lambda_call(facades, e)),
        Expr::GetProperty {
            dispatch,
            extension,
            ..
        } => {
            dispatch
                .as_deref()
                .is_some_and(|e| has_inline_lambda_call(facades, e))
                || extension
                    .as_deref()
                    .is_some_and(|e| has_inline_lambda_call(facades, e))
        }
        _ => false,
    }
}

/// Drops the entry written after a box's `valueOf` (`move_line_after_box`) when the instruction after it
/// is a load, a store or a `swap`: the argument of an enclosing inline call (`mapTo`'s receiver), where
/// kotlinc writes no entry of its own.
// Derived from kotlinc output: probe `pk` (`listOf('a', 'b').map { it.uppercaseChar() }` in `println`),
// and sweep programs b23, c04, c36, e06 (the same line as the entry before it).
pub(super) fn drop_box_line_repeats(
    insns: &[Insn],
    lines: Vec<(usize, u32)>,
    handlers: &[TryCatchNode],
) -> Vec<(usize, u32)> {
    let mut position: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            position.insert(*label, index);
        }
    }
    let mut kept: Vec<(usize, u32)> = Vec::with_capacity(lines.len());
    for (label, line) in lines {
        let boxed = position.get(&label).is_some_and(|&at| {
            let mut before_insns = insns[..at]
                .iter()
                .rev()
                .filter(|insn| !matches!(insn, Insn::Label(_)));
            let before = before_insns.next();
            // The `nop` that ends a lambda's scope right before the `valueOf` (`move_line_after_box`'s first branch).
            let nop_before = matches!(before_insns.next(), Some(Insn::Op(op::NOP | OPTIONAL_NOP)));
            let after = insns[at..]
                .iter()
                .find(|insn| !matches!(insn, Insn::Label(_)));
            // A store inside a try range keeps its entry (popul15s7c: `Long.valueOf` after the `nop` of an inlined `use`
            // in a `try`, `astore 8` in its range, kotlinc keeps `line 11`).
            let in_try = handlers.iter().any(|handler| {
                matches!((position.get(&handler.start), position.get(&handler.end)), (Some(&start), Some(&end)) if start <= at && at < end)
            });
            matches!(before, Some(Insn::Method(op::INVOKESTATIC, owner, name, _, _))
                if name == "valueOf" && matches!(owner.as_str(), "java/lang/Integer" | "java/lang/Long" | "java/lang/Character" | "java/lang/Boolean" | "java/lang/Short" | "java/lang/Byte" | "java/lang/Double" | "java/lang/Float"))
                && (matches!(after, Some(Insn::Var(op::ALOAD, _)) | Some(Insn::Op(op::SWAP)))
                    // Derived from kotlinc output: sweeps x09 (`Integer.valueOf` after `nop`, before `astore 28`),
                    // e06 (`nop`, `valueOf`, `astore 29`). `forelvis15s7k`'s `Long.valueOf` has no `nop` before it,
                    // and kotlinc keeps its entry before `astore 7`.
                    || (nop_before && !in_try && matches!(after, Some(Insn::Var(op::ASTORE, _)))))
        });
        if boxed && kept.last().is_some_and(|&(_, last)| last == line) {
            continue;
        }
        kept.push((label, line));
    }
    kept
}

/// Keeps one of two entries of the same line at the same position (only labels between their
/// labels), the later one: an inline call that ends an inlined lambda writes its line once, as
/// kotlinc does (`pattern.toRegex().run { BiDiMapping(..) }` of `StringBiDiMappings.regex`).
pub(super) fn drop_duplicate_lines(
    insns: &[Insn],
    lines: Vec<(usize, u32)>,
    keep: &HashSet<usize>,
) -> Vec<(usize, u32)> {
    let mut position: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            position.insert(*label, index);
        }
    }
    let mut kept: Vec<(usize, u32)> = Vec::with_capacity(lines.len());
    for (label, line) in lines {
        if let Some(&(last_label, last_line)) = kept.last()
            && last_line == line
            && !keep.contains(&label)
            && let (Some(&from), Some(&to)) = (position.get(&last_label), position.get(&label))
            && from < to
            && insns[from..=to]
                .iter()
                .all(|insn| matches!(insn, Insn::Label(_)))
        {
            kept.pop();
        }
        kept.push((label, line));
    }
    kept
}

/// The labels that something refers to: a jump, a switch, a line entry, a handler or a local variable's
/// range. A label that nothing refers to is a line label the cleanup dropped, which kotlinc never wrote.
pub(super) fn label_references(
    insns: &[Insn],
    lines: &[(usize, u32)],
    handlers: &[TryCatchNode],
    locals: &[LocalVariableNode],
) -> HashSet<usize> {
    let mut referenced: HashSet<usize> = HashSet::new();
    for insn in insns {
        match insn {
            Insn::Jump(_, label) => {
                referenced.insert(*label);
            }
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                referenced.insert(*default);
                referenced.extend(labels.iter().copied());
            }
            _ => {}
        }
    }
    referenced.extend(lines.iter().map(|(label, _)| *label));
    for handler in handlers {
        referenced.extend([handler.start, handler.end, handler.handler]);
    }
    for local in locals {
        referenced.extend([local.start, local.end]);
    }
    referenced
}

/// kotlinc's last jump cleanup: a conditional jump over a `goto` to the label right after the
/// `goto` (`ifne L; goto M; L:`) becomes the negated jump to the `goto`'s target (`ifeq M; L:`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/NegatedJumpsMethodTransformer.kt:transform
pub(super) fn negate_jumps_over_gotos(insns: Vec<Insn>, referenced: &HashSet<usize>) -> Vec<Insn> {
    fn negated(opcode: i32) -> Option<i32> {
        Some(match opcode {
            op::IFNULL => op::IFNONNULL,
            op::IFNONNULL => op::IFNULL,
            op::IFEQ => op::IFNE,
            op::IFNE => op::IFEQ,
            op::IFLT => op::IFGE,
            op::IFGE => op::IFLT,
            op::IFLE => op::IFGT,
            op::IFGT => op::IFLE,
            op::IF_ICMPEQ => op::IF_ICMPNE,
            op::IF_ICMPNE => op::IF_ICMPEQ,
            op::IF_ICMPLT => op::IF_ICMPGE,
            op::IF_ICMPGE => op::IF_ICMPLT,
            op::IF_ICMPLE => op::IF_ICMPGT,
            op::IF_ICMPGT => op::IF_ICMPLE,
            op::IF_ACMPEQ => op::IF_ACMPNE,
            op::IF_ACMPNE => op::IF_ACMPEQ,
            _ => return None,
        })
    }
    // The labels nothing refers to are skipped: the line label that a `break` or `continue` branch writes
    // is dropped later, and kotlinc has no label there (`if (c) break else stmt` in a `for` body).
    let skip_unreferenced = |mut at: usize| {
        while matches!(insns.get(at), Some(Insn::Label(label)) if !referenced.contains(label)) {
            at += 1;
        }
        at
    };
    // The first instruction at or after `at` that is not a label, or the position of `label` among the labels.
    let labels_to = |mut at: usize, label: usize| {
        while matches!(insns.get(at), Some(Insn::Label(other)) if *other != label) {
            at += 1;
        }
        at
    };
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    let mut index = 0;
    while index < insns.len() {
        if let Insn::Jump(opcode, label) = &insns[index]
            && let Some(negated) = negated(*opcode)
            && let goto_at = skip_unreferenced(index + 1)
            && let Some(Insn::Jump(op::GOTO, target)) = insns.get(goto_at)
            // The labels between the `goto` and the target are passed over, even when a local variable's range
            // ends there: a `break` in a loop body whose local ends before the loop's `continue` label (derived
            // from kotlinc output, probe `e40`: `if (a && b) break` jumps `if_acmpeq` to the break directly).
            && let after = labels_to(goto_at + 1, *label)
            && matches!(insns.get(after), Some(Insn::Label(next)) if next == label)
        {
            out.push(Insn::Jump(negated, *target));
            out.extend(insns[index + 1..goto_at].iter().cloned());
            out.extend(insns[goto_at + 1..after].iter().cloned());
            index = after;
            continue;
        }
        out.push(insns[index].clone());
        index += 1;
    }
    out
}

/// kotlinc's `simplifyTrivialInstructions` removes a `nop` that is immediately followed by a `goto`
/// (a `goto` is meaningful), unless the `nop` follows a try-catch start label. The then-branch's inlined
/// `Unit` lambda leaves such a `nop` before the branch's `goto` (probes `p1`, `p2`, `ifPos`, fixture
/// `ifelse15u48bbab`). Derived from kotlinc output, and from
/// compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:simplifyTrivialInstructions.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:simplifyTrivialInstructions
pub(super) fn remove_nops_before_goto(insns: Vec<Insn>, handlers: &[TryCatchNode]) -> Vec<Insn> {
    let tcb_starts: HashSet<usize> = handlers.iter().map(|handler| handler.start).collect();
    let mut out = Vec::with_capacity(insns.len());
    for (index, insn) in insns.iter().enumerate() {
        let is_nop = matches!(insn, Insn::Op(op::NOP | OPTIONAL_NOP));
        let before_goto = matches!(insns.get(index + 1), Some(Insn::Jump(op::GOTO, _)));
        let after_tcb_start = matches!(index.checked_sub(1).map(|prev| &insns[prev]), Some(Insn::Label(label)) if tcb_starts.contains(label));
        if is_nop && before_goto && !after_tcb_start {
            continue;
        }
        out.push(insn.clone());
    }
    out
}

/// kotlinc's cleanup of `nop`s, for the optional ones: a `nop` stays only when it is the first `nop`
/// of a range from a line number to the next line number or local variable boundary that has no
/// other instruction, or the first instruction of an exception handler's range; the others go.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantNopsCleanupMethodTransformer.kt:transform
pub(super) fn remove_redundant_nops(
    insns: Vec<Insn>,
    lines: &[(usize, u32)],
    locals: &[LocalVariableNode],
    handlers: &[TryCatchNode],
) -> Vec<Insn> {
    if !insns
        .iter()
        .any(|insn| matches!(insn, Insn::Op(OPTIONAL_NOP)))
    {
        return insns;
    }
    let is_nop = |insn: &Insn| matches!(insn, Insn::Op(op::NOP | OPTIONAL_NOP));
    let mut line_count: HashMap<usize, usize> = HashMap::new();
    for (label, _) in lines {
        *line_count.entry(*label).or_default() += 1;
    }
    let boundaries: HashSet<usize> = locals
        .iter()
        .flat_map(|local| [local.start, local.end])
        .collect();
    let mut required: HashSet<usize> = HashSet::new();
    // A range starts at the last line number of a label, and ends at the next special label.
    let mut first_nop: Option<usize> = None;
    let mut in_range = false;
    for (index, insn) in insns.iter().enumerate() {
        match insn {
            Insn::Label(_) => {
                // Labels at one offset are one point (kotlinc's `LabelNormalizationMethodTransformer` merges
                // them before the cleanup): a line start and a local's end at the same offset make one point,
                // which starts the range. Only the run's first label acts; the others are skipped.
                if index > 0 && matches!(insns[index - 1], Insn::Label(_)) {
                    continue;
                }
                let run: Vec<usize> = insns[index..]
                    .iter()
                    .take_while(|insn| matches!(insn, Insn::Label(_)))
                    .filter_map(|insn| match insn {
                        Insn::Label(label) => Some(*label),
                        _ => None,
                    })
                    .collect();
                let lines_here: usize = run
                    .iter()
                    .map(|label| line_count.get(label).copied().unwrap_or(0))
                    .sum();
                let boundary = run.iter().any(|label| boundaries.contains(label));
                if boundary || lines_here > 0 {
                    if in_range && let Some(nop) = first_nop {
                        required.insert(nop);
                    }
                    in_range = false;
                    first_nop = None;
                }
                if lines_here > 0 {
                    in_range = true;
                }
            }
            _ if is_nop(insn) => {
                if in_range && first_nop.is_none() {
                    first_nop = Some(index);
                }
            }
            _ => {
                in_range = false;
                first_nop = None;
            }
        }
    }
    // The first instruction of a handler's range is kept when it is a `nop`.
    for handler in handlers {
        let start = insns
            .iter()
            .position(|insn| matches!(insn, Insn::Label(label) if *label == handler.start));
        if let Some(start) = start
            && let Some(offset) = insns[start..]
                .iter()
                .position(|insn| !matches!(insn, Insn::Label(_)))
            && is_nop(&insns[start + offset])
        {
            required.insert(start + offset);
        }
    }
    insns
        .into_iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Op(OPTIONAL_NOP) => required.contains(&index).then_some(Insn::Op(op::NOP)),
            other => Some(other),
        })
        .collect()
}

/// The descriptor of a captured value of a local class's constructor call: the `Ref` cell of a shared local
/// (row 15u37d3c), else the value's descriptor.
fn captured_value_descriptor(code: &Code<'_>, value: &Expr<'_>) -> Result<String, String> {
    match value {
        Expr::GetLocal { id, ty, .. } if code.shared_locals.contains(id) => {
            captured_descriptor(ty, true)
        }
        _ => descriptor(&value.ty()),
    }
}

/// Pushes a captured value of a local class's constructor call and returns its descriptor. A shared local is
/// passed as its `Ref` cell, not its value: loaded from its slot, or from its captured field (row 15u37d3c).
pub(crate) fn push_captured_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    value: &Expr<'a>,
) -> Result<String, String> {
    // A captured local of a constructor is read from its parameter slot (`captured_slots`), not its id's slot.
    if let Expr::GetLocal { id, .. } = value
        && let Some((slot, descriptor)) = code.captured_slots.get(id).cloned()
    {
        code.load(&descriptor, slot);
        return Ok(descriptor);
    }
    if let Expr::GetLocal { id, ty, .. } = value
        && code.shared_locals.contains(id)
    {
        if let Some(cell) = array_constructor::load_captured_cell(code, *id)? {
            return Ok(cell);
        }
        let (slot, _) = code
            .slots
            .get(id)
            .cloned()
            .ok_or_else(|| "a shared local passed to a local class has no slot".to_owned())?;
        let cell = captured_descriptor(ty, true)?;
        code.load(&cell, slot);
        return Ok(cell);
    }
    expression(code, facades, value)?;
    descriptor(&value.ty())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn new_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    constructor: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    ty: &Type,
    call_line: u32,
    outer: Option<&Expr<'a>>,
    captured: &[Expr<'a>],
) -> Result<String, String> {
    let Owner::Class(class) = &constructor.owner else {
        return Err("a constructor of a class is expected".to_owned());
    };
    // A local class of a lambda body built by an inline expansion is created then (`InnerClasses`, row 15u37d4e1).
    facades.note_inline_local(&class.internal_name());
    if let Some(underlying) = value_class_underlying(class) {
        // A value class with a default value of its parameter is built by its `constructor-impl$default` when the
        // argument is left out: the placeholder of the value, the mask `1` and a `null` marker (derived from kotlinc
        // output, probe 15u40j3 `W()`: `iconst_0; iconst_1; aconst_null; invokestatic constructor-impl$default(IILDefaultConstructorMarker;)I`).
        if let [Argument::Default] = args {
            push_argument(code, facades, constructor, 0, &Argument::Default)?;
            code.push_int(1);
            code.op(op::ACONST_NULL);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                class.internal_name(),
                "constructor-impl$default".to_owned(),
                format!("({underlying}I{MARKER_DESCRIPTOR}){underlying}"),
                false,
            ));
            return Ok(underlying);
        }
        // A value class is built by its static `constructor-impl`, which checks the value.
        let [Argument::Value(value)] = args else {
            return Err(format!(
                "{}: a value class takes one value",
                constructor.name
            ));
        };
        let pushed = expression(code, facades, value)?;
        if pushed != underlying {
            return Err(format!(
                "{}: the value of a value class has another type",
                constructor.name
            ));
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            class.internal_name(),
            "constructor-impl".to_owned(),
            format!("({underlying}){underlying}"),
            false,
        ));
        return Ok(underlying);
    }
    // `Any()` makes a `java/lang/Object`.
    let owner = jvm_name(&class.internal_name());
    let descriptor = function_descriptor(constructor)?;
    let parameters = &descriptor[..descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1];
    // An inner class's constructor takes its outer instance first, after `new; dup` (derived from kotlinc
    // output, fixture `inner15u20`: `new In; dup; new Outer; dup; bipush 4; invokespecial Outer.<init>;
    // invokespecial In.<init>(LOuter;)V`). A constructor of an inner class without its outer instance is
    // not lowered (row 15u20h): the front end gives every inner constructor call its instance.
    let inner_parameters;
    let parameters = match outer {
        Some(_) => {
            inner_parameters = format!("(L{};{}", outer_class_name(class)?, &parameters[1..]);
            inner_parameters.as_str()
        }
        None if facades.is_inner(&class.internal_name()) => {
            return Err(format!(
                "{}: an inner class constructed without its outer instance is not lowered yet (row 15u20h)",
                constructor.name
            ));
        }
        None => parameters,
    };
    // A local class's captured locals are passed first, after `new; dup` (row 15u37d3): their descriptors
    // come before the parameters' (derived from kotlinc output, probe `cap2`: `new; dup; aload_1; iload_2;
    // iload_0; iconst_3; invokespecial <init>(String, int, int, int)`).
    let captured_parameters;
    let parameters = if captured.is_empty() {
        parameters
    } else {
        if outer.is_some() {
            return Err(format!(
                "{}: a local class with an outer instance and captured locals is not lowered yet (row 15u37d3b)",
                constructor.name
            ));
        }
        if args.iter().any(|argument| matches!(argument, Argument::Value(value) if has_inline_lambda_call(facades, value))) {
            return Err(format!(
                "{}: a local class with captured locals and an inline call argument is not lowered yet (row 15u37d3b)",
                constructor.name
            ));
        }
        let mut descriptors = String::new();
        for value in captured {
            descriptors.push_str(&captured_value_descriptor(code, value)?);
        }
        captured_parameters = format!("({descriptors}{}", &parameters[1..]);
        captured_parameters.as_str()
    };
    // A static method of the class (a companion property's lambda, lowered in the class) calls its own
    // private constructor directly, with no accessor (derived from kotlinc output: `MimeTypes`'s
    // `standardTypes` lambda calls `<init>(Map)`).
    let same_class = code.this_class.as_deref() == Some(owner.as_str()) || code.owner == owner;
    // A constructor with a value class parameter of a source class is private in the class file, and the class
    // holds its synthetic constructor with the `DefaultConstructorMarker`, so it is called with no accessor.
    let marked = matches!(constructor.origin, Origin::Source { .. })
        && constructor.visibility != kt_front::symbols::Visibility::Private
        && crate::mangle::constructor_marked(constructor.params.iter().map(|param| &param.ty));
    // A marked constructor is called through its marker constructor even from its own class, where a private one is
    // called directly (derived from kotlinc output, probes 15u40j4 `G.twice` and `P.twice`: `invokespecial <init>(II, marker)`
    // inside the class that holds the constructor).
    let private_access =
        (constructor.visibility == kt_front::symbols::Visibility::Private && !same_class) || marked;
    // The accessor of a private constructor is requested before the arguments are lowered, as
    // kotlinc's `SyntheticAccessorLowering` creates it before it visits the call's arguments
    // (`MimeTypes(standardTypes.map + overrides)`: the constructor, then `access$getMap$p`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:visitFunctionAccess
    // A call with omitted arguments goes to the owner's `$default` constructor instead, which is package-private
    // and synthetic, so no accessor is made for it (derived from kotlinc output, probe row 15u40j2: the companion's
    // `E(1)` is `new E; dup; iconst_1; iconst_0; iconst_2; aconst_null; invokespecial E.<init>(IIILDefaultConstructorMarker;)V`,
    // and `E` holds only that synthetic `<init>` besides its private `<init>(II)V`).
    let has_defaults = args
        .iter()
        .any(|argument| matches!(argument, Argument::Default));
    if private_access && !marked && !has_defaults {
        facades.request_member_at(
            &owner,
            crate::access::Synthetic::Constructor {
                descriptor: format!("{parameters}V"),
                names: constructor
                    .params
                    .iter()
                    .map(|param| param.name.clone())
                    .collect(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
    }
    // A constructor whose argument is an inline call's value takes its arguments first, into
    // temporaries, and makes the object after them (`Mem(ByteArray(n).also { })` stores the array
    // before `new`, as kotlinc does).
    // An argument with an inline call with a lambda anywhere in it (`listOfNotNull(c?.let { })`)
    // does too: kotlinc's `UninitializedStoresProcessor` moves the `new` after the arguments.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/UninitializedStoresProcessor.kt:run
    let inline_argument = args.iter().any(
        |argument| matches!(argument, Argument::Value(value) if has_inline_lambda_call(facades, value)),
    );
    if inline_argument
        && !private_access
        && args
            .iter()
            .all(|argument| matches!(argument, Argument::Value(_) | Argument::Default))
    {
        let saved = code.save_slots();
        // The arguments are on the stack, then stored top first, each in the next temporary.
        let mut descriptors = Vec::with_capacity(args.len());
        let mut mask: u32 = 0;
        for (index, argument) in args.iter().enumerate() {
            // An argument on another line marks it where it starts; the constructor's line written at the
            // same place (where kotlinc's moved `new` was) stays.
            if let Argument::Value(value) = argument {
                let start = expr_start_line(value);
                if start != 0 && start != call_line {
                    code.line_keeping(start);
                }
            }
            // An `@InlineOnly` expansion keeps its slots while the arguments are made (kotlinc's temporary
            // of the argument takes the slot after them).
            code.inline_only_argument = true;
            code.keep_expansion_slots = true;
            // Inside an inlined lambda, kotlinc's `new; dup` are still under the arguments when an
            // expansion among them spills the stack (derived from kotlinc output:
            // `BiDiBodyLensSpec.toLens$lambda$0`, `trycatchlet15s5c`).
            let uninitialized = code.uninitialized_below;
            if !code.marker_scope.is_empty() {
                code.uninitialized_below = 2;
            }
            let reset_before = code.line_reset_at;
            let pushed = push_argument(code, facades, constructor, index, argument);
            code.uninitialized_below = uninitialized;
            // An argument read after an expansion marks its line, which kotlinc forgot: the reset is
            // used up (`LensFailure(metas.map(::Invalid), e, ..)`: `e`'s mark, no mark of the call).
            if reset_before.is_some()
                && code.line_reset_at == reset_before
                && matches!(argument, Argument::Value(value) if !matches!(value, Expr::Const { .. }))
            {
                code.line_reset_at = None;
            }
            code.inline_only_argument = false;
            code.keep_expansion_slots = false;
            if pushed? {
                mask |= 1 << index;
            }
            descriptors.push(parameter_descriptor(&constructor.params[index])?);
        }
        // A call with defaults passes the mask and a `null` marker, stored like the arguments.
        if mask != 0 {
            code.push_int(mask as i32);
            code.op(op::ACONST_NULL);
            descriptors.push("I".to_owned());
            descriptors.push("Ljava/lang/Object;".to_owned());
        }
        // The constructor call marks its line after its arguments, at the first store (kotlinc's mark
        // is deduplicated, and reset by an expansion among the arguments).
        // A call with defaults writes no mark here (kotlinc's `LensFailure(.., cause = e)` has none).
        if call_line != 0 && mask == 0 {
            // The line an argument's expansion wrote after it marks nothing: the call's is next.
            if code.line_after_expansion
                && let Some(last) = code.last_line()
            {
                code.drop_line_at_end(last);
            }
            let mapped = code.map_line(call_line);
            code.line_mark(mapped);
        }
        // Their slots come after every other local of the method (`Code::finish`).
        let mut temporaries = vec![(0u16, String::new()); descriptors.len()];
        let mut offset = code.late_end;
        for (index, pdesc) in descriptors.iter().enumerate().rev() {
            let at = code.insn_count();
            code.store(pdesc, 0);
            code.late_sites.push((at, offset));
            temporaries[index] = (offset, pdesc.clone());
            offset += if matches!(pdesc.as_str(), "J" | "D") {
                2
            } else {
                1
            };
        }
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/processUninitializedStores.kt:run
        code.late_end = offset;
        code.insn(Insn::Type(op::NEW, owner.clone()));
        code.op(op::DUP);
        for (offset, pdesc) in &temporaries {
            let at = code.insn_count();
            code.load(pdesc, 0);
            code.late_sites.push((at, *offset));
        }
        let target = if mask == 0 {
            format!("{parameters}V")
        } else {
            format!(
                "{}I{MARKER_DESCRIPTOR})V",
                &parameters[..parameters.len() - 1]
            )
        };
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            owner,
            "<init>".to_owned(),
            target,
            false,
        ));
        code.free_temporaries(saved);
        return self::descriptor(ty);
    }
    code.insn(Insn::Type(op::NEW, owner.clone()));
    code.op(op::DUP);
    if let Some(outer) = outer {
        expression(code, facades, outer)?;
        checkcast_outer_instance(code, outer, &outer_class_name(class)?);
    }
    for value in captured {
        push_captured_value(code, facades, value)?;
    }
    // The arguments are lowered after `new; dup` on the constructor's line, so an inline argument on that line
    // writes no `nop` (`Box(s.substring(1).toInt(), e)`: derived from kotlinc output, probe c of row 15u41i5c2).
    let outer_line = std::mem::replace(
        &mut code.operand_line,
        (call_line != 0).then_some(call_line),
    );
    let mask = arguments_with_lines(code, facades, constructor, args, call_line, true, false);
    code.operand_line = outer_line;
    let mask = mask?;
    if private_access {
        // A private constructor called from another class goes through the constructor that the
        // owner holds for it, which takes the `DefaultConstructorMarker` after the parameters.
        // A constructor marked by a value class parameter with defaults is called through its public `$default`
        // constructor, `(params, int mask, DefaultConstructorMarker)`, as the public path below does (derived from
        // kotlinc output, probe row 15u42b `Box(Email, Int = 0)`: `Box(String, int, int, DefaultConstructorMarker)`
        // with the default value, the mask and `null`). A private constructor without a marker with defaults is called
        // through its `$default` too, which the owner holds package-private (row 15u40j2).
        let target = format!("{parameters}V");
        // Kotlin: derived from kotlinc output (`y05`, `Account$Companion.open`: `line 30: 18`, then `line 30: 31` at
        // the `invokespecial` after `aconst_null`, where the constructor is the synthetic one with the marker). After
        // an inline last argument, its expansion's end entry is not written there, and the call's line is written
        // after the `null` marker instead (row 15r44a5j). Without one, the call's line is not written again.
        let last_inline = matches!(
            args.last(),
            Some(Argument::Value(Expr::Call { function, .. })) if function.flags.inline
        );
        let after_inline = call_line != 0 && last_inline;
        if after_inline && code.line_is_at_end() {
            code.lines.pop();
        }
        if mask != 0 {
            code.push_int(mask as i32);
        }
        code.op(op::ACONST_NULL);
        if after_inline {
            code.line_again(call_line);
        }
        let descriptor = if mask == 0 {
            crate::access::marked_constructor(&target)
        } else {
            format!(
                "{}I{MARKER_DESCRIPTOR})V",
                &parameters[..parameters.len() - 1]
            )
        };
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            owner,
            "<init>".to_owned(),
            descriptor,
            false,
        ));
        return self::descriptor(ty);
    }
    if mask == 0 {
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            owner,
            "<init>".to_owned(),
            format!("{parameters}V"),
            false,
        ));
    } else {
        // A constructor call with defaults passes the mask and a `null` marker to the synthetic
        // constructor that takes a `DefaultConstructorMarker`.
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            owner,
            "<init>".to_owned(),
            format!(
                "{}I{MARKER_DESCRIPTOR})V",
                &parameters[..parameters.len() - 1]
            ),
            false,
        ));
    }
    self::descriptor(ty)
}

/// The outer class of an inner class type, written as the metadata's outer type (`Outer` for `Outer.In`;
/// derived from kotlinc output, fixture `inner15u20`: field 10 of a supertype). A type of a member is
/// written with its outer type by the metadata writer (`outer_type_message`, from `Module::inner_outers`).
pub fn metadata_outer(facades: &Module<'_>, ty: &Type) -> Result<Option<String>, String> {
    match ty {
        Type::Flexible(lower, _) => metadata_outer(facades, lower),
        Type::Class { id, .. } if facades.is_inner(&id.internal_name()) => {
            outer_class_name(id).map(Some)
        }
        _ => Ok(None),
    }
}

/// An outer instance whose class is a subclass of the inner class's outer class is cast to that class first. Derived
/// from kotlinc output, probe `newsub`: `new Outer$In; dup; aload_0; checkcast Outer; iconst_3;
/// invokespecial Outer$In.<init>(LOuter;I)V` (the outer is `Base : Outer<String>`, its receiver of type `Base`).
pub(crate) fn checkcast_outer_instance(code: &mut Code<'_>, outer: &Expr<'_>, outer_class: &str) {
    if outer
        .ty()
        .class_id()
        .is_some_and(|id| id.internal_name() != outer_class)
    {
        code.insn(Insn::Type(op::CHECKCAST, outer_class.to_owned()));
    }
}

/// The internal name of the class an inner class is nested in (`Outer` for `Outer$In`), derived from its
/// id (the class's `relative` name without its last segment).
pub(crate) fn outer_class_name(class: &kt_front::names::ClassId) -> Result<String, String> {
    let (outer, _) = class.relative.rsplit_once('.').ok_or_else(|| {
        format!(
            "{}: an inner class is nested in a class",
            class.internal_name()
        )
    })?;
    Ok(kt_front::names::ClassId::new(class.package.clone(), outer).internal_name())
}

/// A member function of a source class, called on its receiver with `invokevirtual`.
/// Whether a class type is an interface, whose members are called with `invokeinterface`.
pub(crate) fn owner_is_interface(facades: &Module<'_>, id: &kt_front::names::ClassId) -> bool {
    facades.is_interface(&id.internal_name())
}

/// The element name of a primitive iterator class of `kotlin/collections` (`kotlin/collections/DoubleIterator`
/// is `Double`, whose `nextDouble` is the method `next()` calls), for `next()` on that class.
pub(super) fn primitive_iterator_element(class: &str) -> Option<&'static str> {
    Some(match class {
        "kotlin/collections/ByteIterator" => "Byte",
        "kotlin/collections/ShortIterator" => "Short",
        "kotlin/collections/IntIterator" => "Int",
        "kotlin/collections/LongIterator" => "Long",
        "kotlin/collections/FloatIterator" => "Float",
        "kotlin/collections/DoubleIterator" => "Double",
        "kotlin/collections/CharIterator" => "Char",
        "kotlin/collections/BooleanIterator" => "Boolean",
        _ => return None,
    })
}

/// The descriptor letter of a primitive array class and the name of its iterator class in `kotlin/collections`
/// (`kotlin/DoubleArray` is `D`, `kotlin/collections/DoubleIterator`), for `iterator()` of the array.
pub(super) fn primitive_array_iterator(array: &str) -> Option<(char, &'static str)> {
    Some(match array {
        "kotlin/ByteArray" => ('B', "kotlin/collections/ByteIterator"),
        "kotlin/ShortArray" => ('S', "kotlin/collections/ShortIterator"),
        "kotlin/IntArray" => ('I', "kotlin/collections/IntIterator"),
        "kotlin/LongArray" => ('J', "kotlin/collections/LongIterator"),
        "kotlin/FloatArray" => ('F', "kotlin/collections/FloatIterator"),
        "kotlin/DoubleArray" => ('D', "kotlin/collections/DoubleIterator"),
        "kotlin/CharArray" => ('C', "kotlin/collections/CharIterator"),
        "kotlin/BooleanArray" => ('Z', "kotlin/collections/BooleanIterator"),
        _ => return None,
    })
}

pub(super) fn call_member<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    owner: &str,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    // `iterator()` of a primitive array (`data.iterator()` on a `DoubleArray`) is the static
    // `ArrayIteratorsKt.iterator([D)DoubleIterator` of the stdlib, with the array as its only argument
    // (derived from kotlinc output, row 15u38a: `getfield data; invokestatic kotlin/jvm/internal/
    // ArrayIteratorsKt.iterator:([D)Lkotlin/collections/DoubleIterator;`, probes `a`, `a2`, `a3`).
    // rmt would `invokevirtual kotlin/DoubleArray.iterator`, a class that does not exist at run time.
    let array_iterator = match receiver.ty() {
        Type::Class { id, .. } if function.name == "iterator" && args.is_empty() => {
            primitive_array_iterator(&id.internal_name())
        }
        _ => None,
    };
    // A member of an interface bound of a type parameter with several bounds (`value.compareTo(..)` of
    // `T : Number, T : Comparable<T>`): the receiver is erased to its first bound, and kotlinc casts it to the
    // bound that declares the member before the arguments (`getfield value:Number; checkcast
    // java/lang/Comparable; aload_1; ..; invokeinterface Comparable.compareTo:(Ljava/lang/Object;)I`; derived
    // from kotlinc output, row 15u38b, probe `c1`). The erasure of the first bound is not a subtype of the
    // declaring interface, so the cast is needed (a first bound that implements it would also run: a
    // `checkcast` to an interface the object has).
    let second_bound = match (&function.owner, receiver.ty()) {
        (Owner::Class(declaring), Type::Param { id, .. })
            if owner_is_interface(facades, declaring)
                && declaring.internal_name() != "kotlin/Any"
                && TYPE_PARAM_BOUNDS
                    .with(|table| table.borrow().get(id.0 as usize).map_or(0, Vec::len))
                    > 1
                && erased_class(&receiver.ty())
                    .is_none_or(|first| first.internal_name() != declaring.internal_name()) =>
        {
            Some(declaring.internal_name())
        }
        _ => None,
    };
    if function.flags.jvm_static && facades.companion_of(owner).is_none() {
        // A `@JvmStatic` member of an object is a static method: the object is not passed.
        return call_static_member(code, facades, function, args, call_line);
    }
    if call_line != 0 && receiver.line() != 0 && receiver.line() != call_line {
        code.line(receiver.line());
    }
    // A smart-cast receiver of a member that its original type declares is called on that type, with
    // no cast (`e.printStackTrace(..)` of a `Throwable` smart-cast to `Exception`).
    let receiver = match receiver {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } if matches!((&function.owner, erased_class(&operand.ty())),
            (Owner::Class(declaring), Some(original))
                if jvm_name(&declaring.internal_name()) == jvm_name(&original.internal_name())
                    && jvm_name(&original.internal_name()) != "java/lang/Object") =>
        {
            operand.as_ref()
        }
        other => other,
    };
    // An implicit `this` receiver has no line of its own: the call's line is written before its load
    // (`rep(t, { }, { })` in an initializer, `line 9` at the `aload_0`; derived from kotlinc output).
    let implicit_receiver = call_line != 0
        && (receiver.line() == 0 || receiver.line() == call_line)
        && matches!(receiver, Expr::This { .. });
    if implicit_receiver {
        code.line(call_line);
    }
    // A receiver that is a constructor call or a call is evaluated under this call's line for the
    // bridge line of an inline lambda class in its arguments (`Spec(.., { }, { })` then `.required(..)`
    // on a later line: the bridge is at `.required`; derived from kotlinc output).
    let saved_receiver_line = code.current_call_line;
    if call_line != 0 && matches!(receiver, Expr::Call { .. } | Expr::New { .. }) {
        code.current_call_line = Some(call_line);
    }
    let pushed = expression(code, facades, receiver);
    code.current_call_line = saved_receiver_line;
    let pushed = pushed?;
    // If a generic call receiver erased to a supertype (`HttpMessage`) of the target receiver
    // class (`Request`), cast it before evaluating arguments and invoking the member.
    // So is a built-in property read through a Java override of its getter
    // (`ConcurrentHashMap.keys`, `keySet()Set` cast to `KeySetView`).
    // A property of a type parameter with a bound (`value.toDouble()` of `Stat<T : Number>`) is erased to `Object`,
    // and is cast to its bound before the member call (derived from kotlinc output, sweep `z39`: `getValue;
    // checkcast Number; doubleValue`).
    let erased_property = matches!(receiver, Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(symbol), .. }
        if matches!(symbol.ty, Type::Param { .. }));
    if (matches!(receiver, Expr::Call { .. })
        || erased_property
        || is_java_override_value(receiver))
        && pushed.starts_with('L')
        && let Some(id) = erased_class(&receiver.ty())
    {
        let target = jvm_name(&id.internal_name());
        if pushed != format!("L{target};") && target != "java/lang/Object" {
            code.insn(Insn::Type(op::CHECKCAST, target));
        }
    }
    // When calling an inherited `$default` method declared on a supertype (`LensBuilder.required$default`
    // or `PathLensSpec.of$default`) on a subtype receiver (`BiDiLensBuilder` / `BiDiPathLensSpec`),
    // cast the receiver to the declaring supertype before evaluating arguments.
    if args.iter().any(|a| matches!(a, Argument::Default))
        && let Owner::Class(declaring) = &function.owner
        && pushed.starts_with('L')
    {
        let declaring_name = jvm_name(&declaring.internal_name());
        if pushed != format!("L{declaring_name};") && declaring_name != "java/lang/Object" {
            // The line a source expansion writes again after itself is kotlinc's next mark, the
            // first argument's: the cast has none (derived from kotlinc output: `Header.enum<..>()
            // .multi.required("Allow")`).
            let again = match code.last_line() {
                Some(last) if is_source_expansion(facades, receiver) => {
                    let before = code.line_count();
                    code.drop_line_at_end(last);
                    (code.line_count() != before).then_some(last)
                }
                _ => None,
            };
            code.insn(Insn::Type(op::CHECKCAST, declaring_name));
            if let Some(line) = again {
                code.line_forced(line);
            }
        }
    }
    if let Some(declaring) = &second_bound {
        code.insn(Insn::Type(op::CHECKCAST, jvm_name(declaring)));
    }
    if call_line != 0 && call_line != receiver.line() && !implicit_receiver {
        code.line(call_line);
    }
    if let Some((array, iterator)) = array_iterator {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/ArrayIteratorsKt".to_owned(),
            "iterator".to_owned(),
            format!("([{array})L{iterator};"),
            false,
        ));
        return Ok(format!("L{iterator};"));
    }
    code.args_after_inline =
        matches!(receiver, Expr::Call { function, .. } if function.flags.inline);
    // The receiver stays on the stack under the arguments, so a `break` or `continue` in them pops it.
    code.jump_stack.push(pushed.clone());
    let reset_before = (code.line_reset_at, code.source_reset_at);
    // The receiver's type arguments are the substitution of a member's type parameter (`MutableList<String>.add`).
    let saved_receiver = code
        .argument_receiver
        .replace((std::ptr::from_ref(function) as usize, receiver.ty()));
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true);
    code.argument_receiver = saved_receiver;
    code.jump_stack.pop();
    let mask = mask?;
    mark_after_inline_receiver(code, receiver, args, call_line);
    if mask == 0 {
        mark_after_inline_arguments(code, facades, args, call_line, reset_before);
    }
    // The `invoke` of a class that implements a function type returns the boxed result.
    let boxed_invoke = function.name == "invoke"
        && matches!(&function.owner, Owner::Class(declaring)
            if facades.function_arity(&declaring.internal_name()) == Some(function.params.len()));
    // A source member that overrides a generic member and returns a primitive is written with its wrapper as the
    // result (`Countdown.next()Integer` for `Iterator<Int>.next(): T`), so a call through the class names that
    // descriptor and unboxes it (derived from kotlinc output, row 15u35j1b: `println(it.next())`; probe `gen`).
    let boxed_member = !boxed_invoke
        && matches!(&function.owner, Owner::Class(declaring)
        if facades.direct_supertypes(&declaring.internal_name()).is_some()
            && function_parameters_descriptor(function)?.is_some_and(|parameters| {
                facades.boxed_member(&declaring.internal_name(), &function.name, &parameters)
            }))
        && unboxing_method(&descriptor_of_type(&function.return_type)?).is_some();
    let mut descriptor = if boxed_invoke {
        boxed_function_descriptor(function)?
    } else if boxed_member {
        let parameters = function_parameters_descriptor(function)?.unwrap_or_default();
        format!(
            "{parameters}{}",
            crate::lambda::boxed(&descriptor_of_type(&function.return_type)?)
        )
    } else {
        java_member_descriptor(function)?
    };
    // A `super` call is not virtual; any other call goes to the receiver's static class, as kotlinc
    // names it even for a member inherited from a superclass.
    // A `super` call to an interface's default method (`super.greet()` in a class that implements
    // `Named`) names the interface with an `InterfaceMethodref`.
    // Derived from kotlinc output (`invokespecial Named.greet` with `InterfaceMethodref`).
    let mut super_of_interface = false;
    let (mut opcode, mut owner) = match receiver {
        Expr::Super {
            ty: Type::Class { id, .. },
            ..
        } => {
            super_of_interface = owner_is_interface(facades, id);
            (op::INVOKESPECIAL, id.internal_name())
        }
        other => match smart_cast_receiver_class(facades, other) {
            Some(id)
                if owner_is_interface(facades, &id)
                    && matches!(&function.owner, Owner::Class(decl) if decl.internal_name() == "kotlin/Any") =>
            {
                (op::INVOKEVIRTUAL, "java/lang/Object".to_owned())
            }
            Some(id) if owner_is_interface(facades, &id) => {
                (op::INVOKEINTERFACE, jvm_name(&id.internal_name()))
            }
            Some(id) => (op::INVOKEVIRTUAL, jvm_name(&id.internal_name())),
            None => (op::INVOKEVIRTUAL, owner.to_owned()),
        },
    };
    // The member of the second bound is called on that bound (see `second_bound`).
    if let Some(declaring) = &second_bound {
        opcode = op::INVOKEINTERFACE;
        owner = jvm_name(declaring);
    }
    // A private member is called directly, with `invokespecial`, from its own class (as kotlinc
    // calls it). From another class it is called through the owner's static accessor, which takes
    // the receiver as its first argument.
    let mut name = method_name(function);
    // A source class's `get(Int): Char` is its `CharSequence.charAt(int)`, called as `charAt` (the special bridge
    // of the override, `char_sequence_bridges`). Derived from kotlinc output (probe `15u42a6b3` cs).
    // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinMethodsWithSpecialGenericSignature.kt
    if name == "get"
        && matches!(function.origin, Origin::Source { .. })
        && function_descriptor(function).ok().as_deref() == Some("(I)C")
        && implements_char_sequence(facades, &owner)
    {
        name = "charAt".to_owned();
    }
    // A source class's `toInt()` (and the other conversions) is its `Number.intValue()`, the bridge of the override
    // (`number_bridges`), called as `intValue` on the class. Derived from kotlinc output (probe `15u42a6b3a` p).
    if matches!(function.origin, Origin::Source { .. })
        && let Some((value, descriptor)) = number_value_method(&name)
        && function_descriptor(function).ok().as_deref() == Some(descriptor)
        && implements_number(facades, &owner)
    {
        name = value.to_owned();
    }
    // `next()` of a primitive iterator (`it.next()` on a `DoubleIterator`, the result of `iterator()` of a
    // `DoubleArray`) is `nextDouble()D`, the method the class declares for its element type (derived from
    // kotlinc output, row 15u38a, probe `a2`: `invokevirtual kotlin/collections/DoubleIterator.nextDouble:()D`).
    if name == "next"
        && args.is_empty()
        && let Some(primitive) = erased_class(&receiver.ty())
            .and_then(|id| primitive_iterator_element(&id.internal_name()))
    {
        name = format!("next{primitive}");
    }
    // A private member with defaults is called through its `$default` method, which is static.
    if function.visibility == kt_front::symbols::Visibility::Private
        && mask == 0
        && let Owner::Class(declaring) = &function.owner
    {
        // An object's static initializer (`<clinit>`, no `this`) is its own class too.
        if code.this_class.as_deref() != Some(declaring.internal_name().as_str())
            && code.owner != declaring.internal_name()
        {
            let mut names = Vec::new();
            if function.receiver.is_some() {
                names.push("$receiver".to_owned());
            }
            names.extend(function.params.iter().map(|p| p.name.clone()));
            facades.request_member_at(
                &declaring.internal_name(),
                crate::access::Synthetic::Call {
                    name: name.clone(),
                    descriptor: descriptor.clone(),
                    names,
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            name = crate::access::call_accessor(&name);
            descriptor = format!("(L{};{}", declaring.internal_name(), &descriptor[1..]);
            opcode = op::INVOKESTATIC;
            owner = declaring.internal_name();
        } else {
            opcode = op::INVOKESPECIAL;
            owner = declaring.internal_name();
        }
    }
    // `compareAndExchange` of an atomic is the stdlib's static `AtomicIntrinsicsKt.compareAndExchange`
    // (the JDK method is not used), with the receiver as its first parameter.
    // Kotlin: libraries/stdlib/jvm/src/kotlin/concurrent/internal/AtomicIntrinsics.kt:compareAndExchange
    if mask == 0
        && opcode == op::INVOKEVIRTUAL
        && name == "compareAndExchange"
        && matches!(&function.owner, Owner::Class(declaring) if declaring.internal_name().starts_with("kotlin/concurrent/atomics/"))
    {
        descriptor = format!("(L{owner};{}", &descriptor[1..]);
        opcode = op::INVOKESTATIC;
        owner = "kotlin/concurrent/internal/AtomicIntrinsicsKt".to_owned();
    }
    if mask != 0 {
        if opcode == op::INVOKESPECIAL {
            return Err(format!(
                "{}: a super call with default arguments is not lowered yet",
                function.name
            ));
        }
        // A member with defaults is called through its static `$default` method, which takes the
        // receiver first, the mask and a `null` marker.
        let Owner::Class(declaring) = &function.owner else {
            return Err(format!(
                "{}: a member of a class is expected",
                function.name
            ));
        };
        let close = descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis");
        let return_part = match &function.flags.default_return_type {
            Some(ty) => self::descriptor(ty)?,
            None => descriptor[close + 1..].to_owned(),
        };
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            declaring.internal_name(),
            format!("{}$default", method_name(function)),
            format!(
                "(L{};{}I{OBJECT_DESCRIPTOR}){return_part}",
                declaring.internal_name(),
                &descriptor[1..close]
            ),
            owner_is_interface(facades, declaring),
        ));
        return Ok(return_part);
    }
    // A suspend member called from a suspend lambda's state machine takes its continuation, the state machine
    // itself (`aload_0; checkcast Continuation`), last, and returns `Object` (the suspension point's result).
    // Derived from kotlinc 2.4.21 output (fixture `seqyield15u35f2`: `aload_0; checkcast Continuation;
    // invokevirtual SequenceScope.yield:(Object, Continuation)Object`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt
    if code.suspend_state && function.flags.suspend {
        let close = descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis");
        descriptor = format!(
            "{}Lkotlin/coroutines/Continuation;)Ljava/lang/Object;",
            &descriptor[..close]
        );
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Type(
            op::CHECKCAST,
            "kotlin/coroutines/Continuation".to_owned(),
        ));
    }
    code.insn(Insn::Method(
        opcode,
        owner,
        name,
        descriptor.clone(),
        opcode == op::INVOKEINTERFACE || super_of_interface,
    ));
    let returned = descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned();
    if boxed_invoke {
        let wanted = descriptor_of_type(&function.return_type)?;
        if wanted != returned {
            let (wrapper, method) = match wanted.as_str() {
                "I" => ("java/lang/Integer", "intValue"),
                "Z" => ("java/lang/Boolean", "booleanValue"),
                "C" => ("java/lang/Character", "charValue"),
                "J" => ("java/lang/Long", "longValue"),
                "D" => ("java/lang/Double", "doubleValue"),
                "F" => ("java/lang/Float", "floatValue"),
                other => return Err(format!("a boxed result of {other} is not lowered yet")),
            };
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                wrapper.to_owned(),
                method.to_owned(),
                format!("(){wanted}"),
                false,
            ));
            return Ok(wanted);
        }
    }
    if boxed_member {
        let wanted = descriptor_of_type(&function.return_type)?;
        let wrapper = crate::lambda::boxed(&wanted);
        let (method, primitive) =
            unboxing_method(&wanted).expect("a boxed next has a primitive result");
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            wrapper[1..wrapper.len() - 1].to_owned(),
            method.to_owned(),
            format!("(){primitive}"),
            false,
        ));
        return Ok(primitive.to_owned());
    }
    Ok(returned)
}
