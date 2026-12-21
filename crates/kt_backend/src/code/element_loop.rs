use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn element_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    iterable: &Expr<'a>,
    iterator_function: &FunctionSymbol<'a>,
    destructured: &[(LocalId, Expr<'a>)],
    discard: bool,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    // A `String`, `CharSequence` or `StringBuilder` iterable is indexed, not iterated.
    if let Some(kind) = char_sequence_kind(iterable) {
        if !destructured.is_empty() || discard {
            return Err(
                "destructuring a for loop over a CharSequence is not lowered yet (row 15r45d)"
                    .to_owned(),
            );
        }
        return char_sequence_loop(
            code,
            facades,
            loop_key,
            Some(variable),
            None,
            iterable,
            kind,
            body,
            line,
        );
    }
    // `for ((i, c) in s.withIndex())` over a `String` is the character loop with the index copied.
    if let Some((receiver, kind, index, element)) = with_index_string(iterable, destructured) {
        return char_sequence_loop(
            code, facades, loop_key, element, index, receiver, kind, body, line,
        );
    }
    // `for ((i, v) in list.withIndex())` over a `List` is kotlinc's index loop (`WithIndexLoopHeader`).
    if let Some(receiver) = with_index_receiver(iterable, destructured, discard) {
        return with_index_loop(code, facades, loop_key, receiver, destructured, body, line);
    }
    // `for ((i, v) in array.withIndex())` is an index loop over the array, the index being the induction variable
    // (`WithIndexLoopHeader`, `IndexedGetLoopHeader`).
    if let Some(receiver) = with_index_array_receiver(iterable, destructured, discard) {
        return with_index_array_loop(code, facades, loop_key, receiver, destructured, body, line);
    }
    // A destructured `withIndex()` over a progression (not a `List`, a `Set` or an array) has another loop shape in
    // kotlinc, not checked (row 15u11a3). `(_, _)` over a progression is row 15u11d2a, over another receiver row 15u11d2b.
    if (!destructured.is_empty() || discard)
        && matches!(iterable, Expr::Call { function, .. } if function.name == "withIndex"
            && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.collections"))
    {
        if discard {
            return Err(
                "a for loop that destructures only `_` over withIndex() is not lowered yet (rows 15u11d2a for a progression, 15u11d2b for another receiver)"
                    .to_owned(),
            );
        }
        return Err(
            "a destructured withIndex loop over a receiver that is not a List, a Set or an array is not lowered yet (row 15u11a3)"
                .to_owned(),
        );
    }
    code.line(line);
    // `for (x in it.iterator())` over an `Iterator` value: the inline `Iterator<T>.iterator()` is `this`, and its
    // expansion starts with a `nop` on the `for` line, before the receiver's line is written again (derived from
    // kotlinc output, row 15u38a1, probes f1, f5: `line 3: 8` is the `nop`, `line 3: 9` the receiver's `aload_0`).
    // Kotlin: libraries/stdlib/src/kotlin/collections/Iterators.kt:iterator
    if identity_iterator_call(iterable) {
        code.op(op::NOP);
        code.line_again(line);
    }
    let scope = code.open_scope();
    let ty = iterable.ty();
    // The `next()` of a Java collection's iterator is platform typed, so kotlinc checks its result before the element
    // is cast (`dup; ldc "next(...)"; checkNotNullExpressionValue`). That holds for `values`, `keys` and `entries` of
    // a `HashMap`, `LinkedHashMap` or `TreeMap` receiver (the property is Kotlin's `MutableMap`, so the receiver's
    // class decides), and for an `ArrayList` value, whose `iterator()` is checked too (`dup; ldc "iterator(...)"`).
    // Derived from kotlinc output (probes `p1`, `a`, `c`, `d`, `e`, `g`, `i`, `j`); a `Map`, `MutableMap`, `List` or
    // `Collection` receiver has no check.
    let java_map_values = platform_element_source(iterable);
    // `entries` of a `SortedMap` or `NavigableMap` is checked as a `TreeMap`'s is (derived from kotlinc output, probe `f`
    // of fixture `sorteddestr15u37j1`: `next(...)` check, then `<get-value>(...)` on `e.value`). Its `values` and `keys`
    // are not (`platloop15u41k3c`).
    let java_array_list = erased_class(&ty).is_some_and(|id| {
        matches!(
            id.internal_name().as_str(),
            "java/util/ArrayList"
                | "java/util/HashSet"
                | "java/util/TreeSet"
                | "java/util/LinkedList"
        )
    });
    let platform_next = java_map_values || java_array_list; // A primitive array (`IntArray`, and a `vararg xs: Int`, which is an `int[]`) is indexed too.
    let primitive = descriptor(&ty)
        .ok()
        .and_then(|array| primitive_array_element(&array));
    let is_array = primitive.is_some()
        || matches!(&ty, Type::Class { id, .. } if id.internal_name() == "kotlin/Array");
    // A value of a primitive iterator class (`IntIterator`, `CharIterator`, ...) iterates its primitive element
    // (derived from kotlinc output, row 15u38a1, probes f1, f2, f4: `nextInt()I`, `nextChar()C`).
    let primitive_iterator = erased_class(&ty)
        .and_then(|id| super::call_member::primitive_iterator_element(&id.internal_name()));
    let element = match (&primitive, &ty) {
        (Some((_, element)), _) => element.clone(),
        (None, _) if primitive_iterator.is_some() => Type::simple(kt_front::names::ClassId::new(
            "kotlin",
            primitive_iterator.unwrap_or("Int"),
        )),
        // A source class with no type arguments of its own (`class Span : Iterable<Int>`) iterates the
        // element of its `Iterable` supertype.
        (None, Type::Class { id, args, .. })
            if args.is_empty() && facades.direct_supertypes(&id.internal_name()).is_some() =>
        {
            source_supertype_element(facades, id, "kotlin/collections/Iterable")
                .or_else(|| source_supertype_element(facades, id, "kotlin/collections/Iterator"))
                // A class with an `operator fun iterator(): Iterator<E>` of its own iterates `E` (derived from
                // kotlinc output, sweep `y23`'s `Stepper`: `checkcast String` after the `next()` of an `Iterator<String>`).
                .or_else(|| iterator_result_element(iterator_function))
                .unwrap_or_else(|| Type::simple(kt_front::names::ClassId::new("kotlin", "Any")))
        }
        (None, Type::Class { args, .. }) => match args.first() {
            Some(TypeArg::Type(Variance::In, _)) | None => {
                Type::simple(kt_front::names::ClassId::new("kotlin", "Any"))
            }
            Some(TypeArg::Type(_, element)) => element.clone(),
            // `for (x in items)` over a `List<*>` (or any `Iterable<*>`) iterates `Any?`: the element is
            // read as `Object` with no `checkcast` (derived from kotlinc 2.4.21 output, probe `x1`).
            // A star-projected `Map` is iterated by its entries (`Map.iterator()`, see below): the element is the
            // `Map.Entry`, its components `Any?` (derived from kotlinc output, probes `p1`, `p2` of row 15u38x1).
            Some(TypeArg::Star) => Type::nullable_any(),
        },
        _ => return Err("a for loop over this iterable is not lowered yet".to_owned()),
    };
    // A `Map` is iterated by its entries: `Map.iterator()` is an inline extension, so kotlinc calls
    // `entrySet().iterator()` and the element is a `Map.Entry` (derived from kotlinc output, `entries`
    // in fixture fordestr15u11).
    // Kotlin: libraries/stdlib/src/kotlin/collections/Maps.kt:iterator
    let map_descriptor = descriptor(&ty).ok();
    let map = map_descriptor.as_deref() == Some("Ljava/util/Map;");
    // A `HashMap`, `LinkedHashMap` or `TreeMap` value is a `Map` too: kotlinc casts it to `Map` for the
    // inline `Map.iterator()`'s `entrySet()` call (derived from kotlinc output, probes `h1`..`h4`, `m3`).
    let map_class = map_descriptor.as_deref().is_some_and(|d| {
        matches!(
            d,
            "Ljava/util/HashMap;"
                | "Ljava/util/LinkedHashMap;"
                | "Ljava/util/TreeMap;"
                | "Ljava/util/SortedMap;"
                | "Ljava/util/NavigableMap;"
        )
    });
    // A `SortedMap` or `NavigableMap` with a primitive value (`for ((k, v) in m)` with `m: SortedMap<String, Int>`)
    // keeps the platform `Integer` of `getValue` as a wrapper local, checked and unboxed at each use (derived from
    // kotlinc output, fixture `sorteddestr15u37j1`; a `HashMap` or `TreeMap` of the same value is `Number`).
    let platform_entries = matches!(
        map_descriptor.as_deref(),
        Some("Ljava/util/SortedMap;" | "Ljava/util/NavigableMap;")
    );
    // A primitive element of `values` or `keys` of a `SortedMap` or `NavigableMap` receiver is a platform type (a Java
    // interface's generic result), so kotlinc casts it to its exact wrapper and keeps the wrapper in a local, checked
    // and unboxed where it is used. Unlike `HashMap` or `TreeMap` (`Number`, no check), no `Number` cast.
    // Derived from kotlinc output (probes `a`, `b`, `c`, `d` of fixture `platloop15u41k3c`; `SortedMap<String, Long>`
    // `values`, `NavigableMap<String, Double>` `values`).
    let platform_wrapper = matches!(iterable,
    Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(property), dispatch: Some(receiver), .. }
        if matches!(property.name.as_str(), "values" | "keys")
            && erased_class(&receiver.ty()).is_some_and(|id| matches!(
                id.internal_name().as_str(),
                "java/util/SortedMap" | "java/util/NavigableMap"
            )));
    let element_descriptor = if map || map_class {
        "Ljava/util/Map$Entry;".to_owned()
    } else if platform_wrapper && descriptor(&element)?.len() == 1 {
        crate::lambda::boxed(&descriptor(&element)?)
    } else {
        descriptor(&element)?
    };
    // Another map class (`EnumMap`, a source class) has no `Map` iterator lowered yet (row 15u11e).
    if !map
        && !map_class
        && map_descriptor
            .as_deref()
            .is_some_and(|d| d.ends_with("Map;"))
    {
        return Err("a for loop over this map class is not lowered yet (row 15u11e)".to_owned());
    }
    let finish = code.new_label();
    if is_array {
        let array_descriptor = descriptor(&ty)?;
        if primitive.is_none()
            && !array_descriptor.starts_with("[L")
            && !array_descriptor.starts_with("[[")
        {
            return Err("a for loop over this array is not lowered yet".to_owned());
        }
        // The array is read in place when it is a `val` local or a parameter; a `var`, a smart cast
        // or any other value goes to a temporary, taken before the value is computed (kotlinc's
        // `indexedObject`, derived from kotlinc output).
        let array = match iterable {
            Expr::GetLocal { id, .. }
                if code.slots.contains_key(id)
                    && !code.shared_locals.contains(id)
                    && !code.var_locals.contains(id) =>
            {
                code.slot_of(*id)?.0
            }
            other => {
                let array = code.temporary(&array_descriptor);
                if expression(code, facades, other)? != array_descriptor {
                    return Err(
                        "a for loop over an array of another type is not lowered yet".to_owned(),
                    );
                }
                code.store(&array_descriptor, array);
                code.free_temporaries(array + 1);
                array
            }
        };
        let index = code.temporary("I");
        code.push_int(0);
        code.store("I", index);
        code.load(&array_descriptor, array);
        // An array of arrays (`Array<IntArray>`) is cast to `Object[]` for the length, in the loop's header only
        // (`aload_0; checkcast [Object; arraylength`; the element read has no cast). Derived from kotlinc output
        // (probes `Rf` and `Ra` of row 15u36aa; the same cast as `.size`).
        if array_descriptor.starts_with("[[") {
            code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
        }
        code.op(op::ARRAYLENGTH);
        let length = code.temporary("I");
        code.store("I", length);
        let increment = code.new_label();
        let head = code.here();
        code.set_loop(loop_key, increment, finish);
        code.load("I", index);
        code.load("I", length);
        code.insn(Insn::Jump(op::IF_ICMPGE, finish));
        code.load(&array_descriptor, array);
        code.load("I", index);
        array_element_at(code, &array_descriptor, &element_descriptor)?;
        let inner = code.open_scope();
        if discard {
            // `for ((_, _) in array)`: the element is popped, no component is read (derived from kotlinc
            // output, probe `d3`: `aaload; pop`, with no cast of an array element).
            code.op(op::POP);
        } else if destructured.is_empty() {
            let slot = code.next_slot();
            code.store(&element_descriptor, slot);
            let start = code.here();
            name_inline_local(code, variable);
            code.declare(variable, &element_descriptor, start, false);
        } else {
            // A destructured element of an array is a temporary and its components, as an `Iterable`'s
            // (derived from kotlinc output, probe `a1`: `aaload; astore_3; aload_3; invokevirtual component1`).
            destructure_element(code, facades, variable, &element_descriptor, destructured)?;
        }
        // A loop body is `Unit`: its discarded call that returns a wrapper is popped without `intValue` (fixture `discard15u35d2eb`).
        code.discard_wrapper_branch = true;
        branch(code, facades, body)?;
        let end = code.new_label();
        code.mark(end);
        code.close_scope(inner, end);
        code.mark(increment);
        code.line_mark_again(line);
        code.insn(Insn::Iinc(i32::from(index), 1));
        code.insn(Insn::Jump(op::GOTO, head));
    } else {
        let class = erased_class(&ty)
            .ok_or_else(|| "a for loop over this iterable is not lowered yet".to_owned())?;
        let iterable_descriptor = descriptor(&ty)?;
        // A progression value (`val r = 0..n`, `reversed()`) is iterated by kotlinc's `nextInt()`,
        // not by its `Iterator`, and its element type is not in the type arguments: refused.
        if let Some(name) = matches!(
            class.internal_name().as_str(),
            "kotlin/ranges/IntRange"
                | "kotlin/ranges/LongRange"
                | "kotlin/ranges/CharRange"
                | "kotlin/ranges/IntProgression"
                | "kotlin/ranges/LongProgression"
                | "kotlin/ranges/CharProgression"
        )
        .then(|| class.internal_name())
        {
            return Err(format!(
                "a for loop over a {name} value is not lowered yet (row 15r45a2b2)"
            ));
        }
        // The loop's iterator is a variable of the lowered loop (`val tmp0_iterator =
        // iterable.iterator()`), whose slot is taken before its initializer is generated: the
        // iterable's temporaries (the `vararg` array of `listOf("a", "b")`) come after it.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        // A value that is an `Iterator` is its own iterator: `Iterator<T>.iterator()` is an inline `this` in the
        // stdlib, so kotlinc calls nothing (derived from kotlinc output, `for (v in it)` over an `Iterator` local).
        // Kotlin: libraries/stdlib/src/kotlin/collections/Iterators.kt:iterator
        let own_iterator = matches!(
            class.internal_name().as_str(),
            "kotlin/collections/Iterator" | "kotlin/collections/MutableIterator"
        );
        // A source class that is an `Iterator` (not an `Iterable`) is its own iterator too: kotlinc calls no
        // `iterator()`, stores the value with the class's type, `checkcast`s it to `java/util/Iterator` for
        // `hasNext`, and calls the class's own `next` (`invokevirtual`, its boxed result unboxed as the
        // element). Derived from kotlinc output (row 15u35j1b, `for (i in Countdown(3))` over `Countdown : Iterator<Int>`).
        let source_iterator = !own_iterator
            && !map
            && source_has_supertype(facades, &class, "kotlin/collections/Iterator");
        // A primitive iterator value (`IntIterator`, `CharIterator`, ...) is its own iterator as a source `Iterator` is:
        // no `iterator()` call, `checkcast java/util/Iterator` for `hasNext`, and `next()` is the class's `nextInt()I`,
        // `nextChar()C` (derived from kotlinc output, row 15u38a1, probes f2 and f4).
        // Kotlin: libraries/stdlib/src/kotlin/collections/Iterators.kt:iterator
        let stored_iterator = source_iterator || primitive_iterator.is_some();
        if source_iterator {
            // Only a non-generic class whose `hasNext` and `next` are declared by it or by a source superclass
            // chain (not an interface), and whose element is a plain type, is lowered; the rest is refused.
            if !source_chain_declares(facades, &class, "hasNext")
                || !source_chain_declares(facades, &class, "next")
                || facades.is_interface(&class.internal_name())
                || is_primitive_value_class(&element)
                || !matches!(&ty, Type::Class { args, .. } if args.is_empty())
            {
                return Err(format!(
                    "a for loop over {} (an Iterator that does not declare its own hasNext and next) is not lowered yet (row 15u35j1b1)",
                    class.internal_name()
                ));
            }
        }
        // The loop's iterator is the value itself for a source `Iterator` (typed as its class), and a temporary
        // `java/util/Iterator` otherwise.
        let iterator_descriptor = if stored_iterator {
            iterable_descriptor.clone()
        } else {
            "Ljava/util/Iterator;".to_owned()
        };
        let iterator = code.temporary(&iterator_descriptor);
        if expression(code, facades, iterable)? != iterable_descriptor {
            return Err(
                "a for loop over an iterable of another type is not lowered yet".to_owned(),
            );
        }
        code.free_temporaries(iterator + 1);
        if stored_iterator {
            // No call and no line mark: the value is stored as it is (kotlinc's line table has none here).
        } else if own_iterator {
            // No call: the iterable's value is the iterator, stored on the `for` line again (kotlinc's `line 3` at
            // the `astore`).
            code.line_again(line);
        } else if map || map_class {
            if map_class {
                code.insn(Insn::Type(op::CHECKCAST, "java/util/Map".to_owned()));
            }
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "java/util/Map".to_owned(),
                "entrySet".to_owned(),
                "()Ljava/util/Set;".to_owned(),
                true,
            ));
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "java/util/Set".to_owned(),
                "iterator".to_owned(),
                "()Ljava/util/Iterator;".to_owned(),
                true,
            ));
            // The inline expansion ends on the `for` line again (kotlinc's `markLineNumber`).
            code.line_again(line);
        } else {
            let (opcode, owner, interface) = if owner_is_interface(facades, &class) {
                (op::INVOKEINTERFACE, jvm_name(&class.internal_name()), true)
            } else {
                (op::INVOKEVIRTUAL, jvm_name(&class.internal_name()), false)
            };
            code.insn(Insn::Method(
                opcode,
                owner,
                "iterator".to_owned(),
                "()Ljava/util/Iterator;".to_owned(),
                interface,
            ));
            // An `ArrayList`'s platform `iterator()` result is checked (`dup; ldc "iterator(...)"`), as its `next()`.
            if java_array_list {
                check_platform_result(code, "iterator(...)");
            }
        }
        code.store(&iterator_descriptor, iterator);
        let head = code.here();
        code.set_loop(loop_key, head, finish);
        code.load(&iterator_descriptor, iterator);
        if stored_iterator {
            code.insn(Insn::Type(op::CHECKCAST, "java/util/Iterator".to_owned()));
        }
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            "java/util/Iterator".to_owned(),
            "hasNext".to_owned(),
            "()Z".to_owned(),
            true,
        ));
        code.insn(Insn::Jump(op::IFEQ, finish));
        code.load(&iterator_descriptor, iterator);
        if let Some(name) = primitive_iterator {
            // The primitive `next` of the class (`nextInt()I`), with no wrapper and no cast.
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                jvm_name(&class.internal_name()),
                format!("next{name}"),
                format!("(){element_descriptor}"),
                false,
            ));
        } else if source_iterator {
            // The class's own `next`, which returns the wrapper of a primitive element (it overrides the generic
            // `Iterator<T>.next(): T`, `overrides_generic_primitive`).
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                jvm_name(&class.internal_name()),
                "next".to_owned(),
                format!("(){}", crate::lambda::boxed(&element_descriptor)),
                false,
            ));
            // The wrapper is unboxed by its own value method, with no `checkcast` (its static type is the wrapper).
            if let Some((method, primitive)) = unboxing_method(&element_descriptor) {
                let wrapper = crate::lambda::boxed(&element_descriptor);
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    wrapper[1..wrapper.len() - 1].to_owned(),
                    method.to_owned(),
                    format!("(){primitive}"),
                    false,
                ));
            }
        } else {
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "java/util/Iterator".to_owned(),
                "next".to_owned(),
                "()Ljava/lang/Object;".to_owned(),
                true,
            ));
            if platform_next {
                check_platform_result(code, "next(...)");
            }
        }
        // A primitive element is unboxed from its wrapper's supertype `Number` (or `Character`,
        // `Boolean`), as kotlinc does (`checkcast Number; intValue`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        // A value class element (`UInt`) is unboxed by its `unbox-impl`, not as a `Number`, which it is not
        // (derived from kotlinc output, fixture uprint15u13f1: `for (v in xs.map { it.toUInt() })`).
        if stored_iterator {
            // Unboxed above: a primitive wrapper by its value method, a reference element as it is.
        } else if platform_wrapper && element_descriptor.starts_with('L') {
            // The platform wrapper is cast to its exact class (`checkcast Long`), with no unboxing here.
            code.insn(Insn::Type(
                op::CHECKCAST,
                element_descriptor[1..element_descriptor.len() - 1].to_owned(),
            ));
        } else if is_non_null_result(&element) {
            // A `kotlin.Result` element is stored boxed (`box-impl`), so it is read back as `checkcast kotlin/Result;
            // unbox-impl()` (derived from kotlinc output, `for (x in listOf(r, f))`: `checkcast; unbox-impl; astore`).
            code.insn(Insn::Type(op::CHECKCAST, "kotlin/Result".to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "kotlin/Result".to_owned(),
                "unbox-impl".to_owned(),
                "()Ljava/lang/Object;".to_owned(),
                false,
            ));
        } else if !map
            && !map_class
            && let Type::Class {
                id, nullable: true, ..
            } = &element
            && is_module_value_class(&element)
            && value_class_underlying(id).is_some_and(|u| u.starts_with('L'))
        {
            // A nullable value class of the module over a reference (`for (x in l)` of `List<Key?>`) is cast to its
            // class, then unboxed null-safely (`checkcast Key; dup; ifnull; unbox-impl; goto; pop; aconst_null`), as
            // kotlinc does; the local is its underlying (derived from kotlinc output, sweep `s15u39e10i3`).
            let underlying = value_class_underlying(id).unwrap_or_default();
            let null = code.new_label();
            let end = code.new_label();
            code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNULL, null));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                id.internal_name(),
                "unbox-impl".to_owned(),
                format!("(){underlying}"),
                false,
            ));
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(null);
            code.op(op::POP);
            code.op(op::ACONST_NULL);
            code.mark(end);
        } else if !map && !map_class && unbox_value_class(code, &element)? {
            // A reference-underlying value class (`Key(val s: String)`) is read the same way: `checkcast Key;
            // unbox-impl()Ljava/lang/String;`, not `checkcast String` (derived from kotlinc output, fixture
            // vckeys15u39e10i3: `for (k in m.keys)` over a `LinkedHashMap<Key, Int>`).
        } else {
            element_cast(code, &element_descriptor)?;
        }
        let inner = code.open_scope();
        if discard {
            // `for ((_, _) in list)`: the element is cast (above) and popped; no component is read (derived from
            // kotlinc output, probes `d1`, `d4`, `d5`: `checkcast Pair; pop`).
            code.op(op::POP);
        } else if destructured.is_empty() {
            let slot = code.next_slot();
            code.store(&element_descriptor, slot);
            let start = code.here();
            name_inline_local(code, variable);
            code.declare(variable, &element_descriptor, start, false);
            // The entry of a Java map's `entries` is a platform `Map.Entry<K!, V!>` (`platform_element_source`): its
            // `value` is hashed through the wrapper (`hashCode`, derived from kotlinc output, fixture
            // `javahashentry15u39e10a2b2aaaaaaa`).
            if matches!(iterable, Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(property), .. } if property.name == "entries")
                && platform_element_source(iterable)
            {
                code.platform_loop_entries.insert(variable);
            }
            if platform_wrapper {
                code.platform_parameters.insert(variable);
                code.boxed_locals.insert(variable);
            } else if platform_next
                && element_descriptor.len() == 1
                && !is_value_class_type(&element)
            {
                // A value class element is a value of its class, not a platform wrapper: its `J` slot is read as
                // the class (derived from kotlinc output, `for (x in arrayList)` over `ArrayList<Big>`, fixture
                // vckeys15u39e10i3; the wrapper mark made `x.n` a stack merge error).
                code.unboxed_loop_locals.insert(variable);
            }
        } else {
            code.platform_entry_values = platform_entries;
            let destructured_result =
                destructure_element(code, facades, variable, &element_descriptor, destructured);
            code.platform_entry_values = false;
            destructured_result?;
        }
        let back = match tail_if(body) {
            Some(tail) => loop_tail_if(code, facades, tail, head)?,
            None => {
                code.discard_wrapper_branch = true;
                branch(code, facades, body)?;
                true
            }
        };
        let end = code.new_label();
        code.mark(end);
        code.close_scope(inner, end);
        if back {
            code.insn(Insn::Jump(op::GOTO, head));
        }
    }
    code.mark(finish);
    // The exit of an iterator loop: the statement after it on the same line is marked again (derived from kotlinc
    // output, probes ln: `for (x in xs) print(x); println("")` on one line has `line 1: 45` at the exit, where a
    // range loop has none). An array loop has no such exit mark (derived from kotlinc output: `for (x in intArrayOf(..))
    // s += x; println(s)` on one line, sweep s01; and `for (c in Color.values())`, sweep w03, has its mark at the increment).
    let indexed = descriptor(&iterable.ty()).is_ok_and(|d| d.starts_with('['));
    code.loop_exit_at = (!indexed).then(|| code.line_count());
    code.close_scope(scope, finish);
    Ok(())
}

/// The element of a primitive array, from its descriptor: `[I` is an `IntArray` (and a `vararg xs: Int`).
pub(super) fn primitive_array_element(array: &str) -> Option<(&'static str, Type)> {
    let (elem, name) = match array {
        "[I" => ("I", "Int"),
        "[J" => ("J", "Long"),
        "[C" => ("C", "Char"),
        "[D" => ("D", "Double"),
        "[F" => ("F", "Float"),
        "[S" => ("S", "Short"),
        "[B" => ("B", "Byte"),
        "[Z" => ("Z", "Boolean"),
        _ => return None,
    };
    Some((
        elem,
        Type::simple(kt_front::names::ClassId::new("kotlin", name)),
    ))
}

/// Whether the iterable is `iterator()` of an `Iterator` value (`it.iterator()` of an `Iterator<Int>`, of an `IntIterator`),
/// the stdlib's inline `Iterator<T>.iterator()` that returns its receiver (`Iterators.kt`).
fn identity_iterator_call(iterable: &Expr<'_>) -> bool {
    let Expr::Call {
        function,
        extension: Some(receiver),
        args,
        ..
    } = iterable
    else {
        return false;
    };
    function.name == "iterator"
        && args.is_empty()
        && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.collections")
        && erased_class(&receiver.ty()).is_some_and(|id| {
            matches!(
                id.internal_name().as_str(),
                "kotlin/collections/Iterator" | "kotlin/collections/MutableIterator"
            ) || super::call_member::primitive_iterator_element(&id.internal_name()).is_some()
        })
}

/// The `xALOAD` of an array element of this descriptor (`BALOAD` for a `boolean` or `byte`).
pub(super) fn array_load_opcode(element: &str) -> i32 {
    match element {
        "I" => op::IALOAD,
        "J" => op::LALOAD,
        "F" => op::FALOAD,
        "D" => op::DALOAD,
        "C" => op::CALOAD,
        "S" => op::SALOAD,
        "B" | "Z" => op::BALOAD,
        _ => op::AALOAD,
    }
}

/// The kind of a `for` iterable that is a character sequence, from its static type.
pub(super) fn char_sequence_kind(iterable: &Expr<'_>) -> Option<CharSeq> {
    match erased_class(&iterable.ty())?.internal_name().as_str() {
        "kotlin/String" => Some(CharSeq::String),
        "kotlin/CharSequence" => Some(CharSeq::Sequence),
        "java/lang/StringBuilder" => Some(CharSeq::Builder),
        _ => None,
    }
}

/// Pushes the receiver of a character loop: the slot it was stored in, or its value again (a constant
/// `ldc`), with the `checkcast` of a `StringBuilder` read as a `CharSequence`.
pub(super) fn push_chars<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    iterable: &Expr<'a>,
    object: Option<u16>,
    descriptor: &str,
    kind: CharSeq,
) -> Result<(), String> {
    match object {
        Some(slot) => code.load(descriptor, slot),
        None => {
            expression(code, facades, iterable)?;
        }
    }
    if kind == CharSeq::Builder {
        code.insn(Insn::Type(
            op::CHECKCAST,
            "java/lang/CharSequence".to_owned(),
        ));
    }
    Ok(())
}

/// A `for` over a `String`, `CharSequence` or `StringBuilder`: an indexed loop, as kotlinc's
/// `CharSequenceIterationHandler` and `StringIterationHandler` lower it. The receiver is a temporary
/// unless it is a `val` local, a parameter or a constant (`IndexedGetIterationHandler.build`,
/// `Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/IndexedGetIterationHandlers.kt:IndexedGetIterationHandler.build`).
/// The `String` length is cached in a temporary (`canCacheLast`), the others read `length()` at each test.
/// The receiver's slot, the index and the length come in that order, the element after them.
/// The in-place and constant cases are derived from kotlinc output (`for (c in s)` on a parameter,
/// `for (c in "ab")`, `for (c in s)` on a `var` or a smart cast: `astore` to a temporary).
#[allow(clippy::too_many_arguments)]
pub(super) fn char_sequence_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: Option<LocalId>,
    index_variable: Option<LocalId>,
    iterable: &Expr<'a>,
    kind: CharSeq,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    code.line(line);
    let scope = code.open_scope();
    let object_descriptor = descriptor(&iterable.ty())?;
    let finish = code.new_label();
    let object = match iterable {
        Expr::GetLocal { id, .. }
            if code.slots.contains_key(id)
                && !code.shared_locals.contains(id)
                && !code.var_locals.contains(id)
                && code
                    .slots
                    .get(id)
                    .is_some_and(|(_, held)| *held == *object_descriptor) =>
        {
            Some(code.slot_of(*id)?.0)
        }
        Expr::Const { .. } => None,
        other => {
            let slot = code.temporary(&object_descriptor);
            if expression(code, facades, other)? != object_descriptor {
                return Err(
                    "a for loop over a character sequence of another type is not lowered yet"
                        .to_owned(),
                );
            }
            code.store(&object_descriptor, slot);
            code.free_temporaries(slot + 1);
            Some(slot)
        }
    };
    let index = code.temporary("I");
    code.push_int(0);
    code.store("I", index);
    let length = if kind == CharSeq::String {
        let slot = code.temporary("I");
        push_chars(code, facades, iterable, object, &object_descriptor, kind)?;
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/String".to_owned(),
            "length".to_owned(),
            "()I".to_owned(),
            false,
        ));
        code.store("I", slot);
        Some(slot)
    } else {
        None
    };
    let increment = code.new_label();
    let head = code.here();
    code.set_loop(loop_key, increment, finish);
    code.load("I", index);
    match length {
        Some(slot) => code.load("I", slot),
        None => {
            push_chars(code, facades, iterable, object, &object_descriptor, kind)?;
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "java/lang/CharSequence".to_owned(),
                "length".to_owned(),
                "()I".to_owned(),
                true,
            ));
        }
    }
    code.insn(Insn::Jump(op::IF_ICMPGE, finish));
    let inner = code.open_scope();
    // `val i = index` for `for ((i, c) in s.withIndex())`: a copy of the index, before the character is read.
    if let Some(index_id) = index_variable {
        code.load("I", index);
        let slot = code.next_slot();
        code.store("I", slot);
        let start = code.here();
        code.declare(index_id, "I", start, false);
    }
    push_chars(code, facades, iterable, object, &object_descriptor, kind)?;
    code.load("I", index);
    if kind == CharSeq::String {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/String".to_owned(),
            "charAt".to_owned(),
            "(I)C".to_owned(),
            false,
        ));
    } else {
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            "java/lang/CharSequence".to_owned(),
            "charAt".to_owned(),
            "(I)C".to_owned(),
            true,
        ));
    }
    // A `_` element (`(i, _)`, `(_, _)`) is popped after `charAt`, with no slot (derived from kotlinc output,
    // probes `csi`, `cs`, `sti`, `st` in `withidx15u11d2`).
    match variable {
        Some(variable) => {
            let slot = code.next_slot();
            code.store("C", slot);
            let start = code.here();
            name_inline_local(code, variable);
            code.declare(variable, "C", start, false);
        }
        None => code.op(op::POP),
    }
    // A body that ends with an `if` jumps past its then-branch to the increment, as kotlinc's does.
    match tail_if(body) {
        Some(tail) => {
            loop_tail_if(code, facades, tail, increment)?;
        }
        None => {
            code.discard_wrapper_branch = true;
            branch(code, facades, body)?;
        }
    }
    let end = code.new_label();
    code.mark(end);
    code.close_scope(inner, end);
    code.mark(increment);
    // The increment marks its line again when the body ends with an inline call whose expansion reset the last
    // line (`g[ch] = 1`, `print(c)`), as the range loop's increment does. A body that ends with another statement
    // is marked by that statement's line first (`sb.append(c.uppercaseChar())`, fixture `forchars15u2`).
    if ends_with_inline_call(body) {
        code.line_mark_again(line);
    } else {
        code.line_at(increment, line);
    }
    code.insn(Insn::Iinc(i32::from(index), 1));
    code.insn(Insn::Jump(op::GOTO, head));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// A local of an inline function's body is named with its `$iv` per depth, as kotlinc names it.
pub(super) fn name_inline_local(code: &mut Code<'_>, id: LocalId) {
    if !code.frames.is_empty() && code.marker_scope.is_empty() {
        let ivs = "$iv".repeat(code.frames.len());
        if let Some(name) = code.names.get_mut(&id)
            && name != "_"
            && !name.starts_with('<')
        {
            name.push_str(&ivs);
        }
    }
}

/// The parts of a loop body that ends with an `if` without `else`: the statements before it, and the
/// Whether a loop body ends with a call of an inline function, whose expansion resets the last line that
/// kotlinc marks (`for (c in s) g[c] = 1`, an inline `set`; `for (c in s) print(c)`).
pub(super) fn ends_with_inline_call(body: &Expr<'_>) -> bool {
    let last = match body {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(last)) => last,
            _ => return false,
        },
        other => other,
    };
    matches!(last, Expr::Call { function, .. } if function.flags.inline)
}

/// The line of a loop body's first statement, for the `while (true)` head's `nop` (see `Statement::While`).
pub(super) fn body_first_line(body: &Expr<'_>) -> Option<u32> {
    match body {
        Expr::Block { statements, .. } => match statements.first()? {
            Statement::Expr(expr) => Some(expr.line()),
            Statement::Local { line, .. } => Some(*line),
            _ => None,
        },
        expr => Some(expr.line()),
    }
}

pub(super) fn tail_if<'r, 'a>(body: &'r Expr<'a>) -> Option<TailIf<'r, 'a>> {
    let Expr::Block { statements, .. } = body else {
        return None;
    };
    let (
        Statement::Expr(Expr::If {
            condition,
            then,
            otherwise: None,
            line,
            ..
        }),
        rest,
    ) = statements.split_last()?
    else {
        return None;
    };
    Some((rest, condition, then, *line))
}

/// A loop body that ends with an `if` without `else`, as kotlinc lowers it: the `if`'s false branch jumps to
/// the loop's `head` itself. Returns whether the then-branch falls through, so that the loop goes back to
/// `head` after it (the caller writes that `goto`, after the loop's variables end).
/// The `if` at the end of a `while` body. kotlinc's `if` jumps over its then-branch to a label that
/// comes before the loop's back jump, so a then-branch that ends in `break` (a `goto` to the loop's
/// end) is followed by that label and the back jump, and the `goto` stays (the redundant-goto pass
/// only drops a `goto` to a label right after it). Derived from kotlinc output: fixture
/// `whiletrue15u14b8`, `first`: `if_icmple 2; goto 14; 14: iload_1`.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantGotoMethodTransformer.kt:transform
pub(super) fn while_tail_if<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    (rest, condition, then, line): TailIf<'_, 'a>,
    head: usize,
) -> Result<(), String> {
    let scope = code.open_scope();
    block_statements(code, facades, rest)?;
    code.line(line);
    // A `||` chain of `local == constant` on one local is a switch whose default is the `goto` back, a then-branch
    // that returns included (derived from kotlinc output, probe s15u41jdaa `returning`: `tableswitch` with `default: 41`,
    // the `goto 2` back jump; probe s15u41jda `ints`).
    if let Some((variable, slot)) = if_switch_variable(code, condition, then, line) {
        let split = lateinit_split(code);
        let branches = [kt_front::fir::WhenBranch {
            conditions: vec![(*condition).clone()],
            body: then.clone(),
            line,
        }];
        int_when(code, facades, variable, slot, &branches, None, None)?;
        lateinit_join(code, split, false);
        let end = code.here();
        code.close_scope(scope, end);
        code.insn(Insn::Jump(op::GOTO, head));
        return Ok(());
    }
    if ends_with_return(then) {
        jump(code, facades, condition, head, false)?;
        branch(code, facades, then)?;
        let end = code.here();
        code.close_scope(scope, end);
        return Ok(());
    }
    let back = code.new_label();
    jump(code, facades, condition, back, false)?;
    branch(code, facades, then)?;
    code.mark(back);
    let end = code.here();
    code.close_scope(scope, end);
    code.insn(Insn::Jump(op::GOTO, head));
    Ok(())
}

pub(super) fn loop_tail_if<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    (rest, condition, then, line): TailIf<'_, 'a>,
    head: usize,
) -> Result<bool, String> {
    let scope = code.open_scope();
    block_statements(code, facades, rest)?;
    code.line(line);
    // A tail `if` whose condition is a `||` chain of `local == constant` on one local is a switch, as a mid-body `if`
    // is (`if_statement`; derived from kotlinc output, probe s15u41jda `captured`: a `for` body ending in
    // `if (ch == 'x' || ch == 'y') bump()` is a `tableswitch`).
    if let Some((variable, slot)) = if_switch_variable(code, condition, then, line) {
        let split = lateinit_split(code);
        let branches = [kt_front::fir::WhenBranch {
            conditions: vec![(*condition).clone()],
            body: then.clone(),
            line,
        }];
        int_when(code, facades, variable, slot, &branches, None, None)?;
        lateinit_join(code, split, false);
        let end = code.here();
        code.close_scope(scope, end);
        // The switch's default falls to the caller's end label, where the back jump is written (a then-branch that
        // returns included: derived from kotlinc output, probe s15u41jdaa `listHit`, `default: 69` is the `goto 15`).
        return Ok(true);
    }
    if ends_with_return(then) {
        jump(code, facades, condition, head, false)?;
        branch(code, facades, then)?;
        let end = code.here();
        code.close_scope(scope, end);
        return Ok(false);
    }
    // The `if`'s false branch jumps to a label before the back jump, as kotlinc's does (`ifnonnull L; <then>; L: goto
    // head`). The label keeps the back jump reachable while the redundant-goto pass runs, so a `break` that ends the
    // then-branch keeps its `goto` to the loop's end (derived from kotlinc output, probe s2 of row 15u38x1c: `a1`, `a2`,
    // `a6`, `a8`). Jumps to the back jump are redirected to `head` afterwards, as the label's jump is.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantGotoMethodTransformer.kt:transform
    let back = code.new_label();
    jump(code, facades, condition, back, false)?;
    branch(code, facades, then)?;
    code.mark(back);
    let end = code.here();
    code.close_scope(scope, end);
    Ok(true)
}

/// Whether a class is a function type of reflection, `KFunction` with its arity (`KFunction1`).
pub fn is_reflect_function(id: &kt_front::names::ClassId) -> bool {
    id.package == "kotlin.reflect"
        && id
            .relative
            .strip_prefix("KFunction")
            .is_some_and(|arity| !arity.is_empty() && arity.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether a type has type arguments that a `Signature` writes: a class with type arguments, or an
/// array whose element does (an array of a plain class has none).
pub fn has_type_arguments(ty: &Type) -> bool {
    // An inner class of a generic class is written with its outer type's arguments (row 15u20c1).
    if !ty.outer_args().is_empty() {
        return true;
    }
    match ty {
        Type::Param { .. } => true,
        Type::Class { id, args, .. } if id.internal_name() == "kotlin/Array" => {
            args.first().is_some_and(|argument| match argument {
                TypeArg::Type(Variance::In, _) => false,
                TypeArg::Type(_, element) => has_type_arguments(element),
                _ => false,
            })
        }
        Type::Class { args, .. } => !args.is_empty(),
        // A platform type is written as its lower bound (`MutableIterator<Event>`).
        Type::Flexible(lower, _) => has_type_arguments(lower),
        _ => false,
    }
}

/// The metadata reference to a type parameter: a parameter of the class (in `class_scope`) by its
/// index, or any other parameter of the scope by its name.
pub fn type_parameter_reference(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Option<kt_metadata::TypeParamRef> {
    let Type::Param { id, .. } = ty else {
        return None;
    };
    if let Some(index) = class_scope.iter().position(|(param, _)| param == id) {
        return Some(kt_metadata::TypeParamRef::Class(
            metadata_type_param_base() + index as i32,
        ));
    }
    scoped_type_parameter(ty, scope).map(kt_metadata::TypeParamRef::Name)
}

/// The name of a type parameter in the scope, as the `Signature` of a use of it writes it.
pub fn scoped_type_parameter(ty: &Type, scope: &[(TypeParamId, String)]) -> Option<String> {
    match ty {
        Type::Param { id, .. } => scope
            .iter()
            .find(|(param, _)| param == id)
            .map(|(_, name)| name.clone()),
        _ => None,
    }
}

impl MappingMode {
    pub(super) fn skip_declaration_site_wildcards(self) -> bool {
        self == MappingMode::Return
    }

    pub(super) fn skip_declaration_site_wildcards_if_possible(self) -> bool {
        matches!(
            self,
            MappingMode::Parameter | MappingMode::Return | MappingMode::Contravariant
        )
    }

    // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingMode.kt:toGenericArgumentMode
    pub(super) fn argument_mode(self, effective: Variance) -> MappingMode {
        match (self, effective) {
            (MappingMode::Parameter, Variance::Invariant) => MappingMode::Return,
            (MappingMode::Return, Variance::In) => MappingMode::Contravariant,
            (mode, _) => mode,
        }
    }
}

/// The variance of a use of a type parameter: the projection, or else the declared variance; a
/// projection against the declared variance is a star (`out`).
// Kotlin: core/compiler.common/src/org/jetbrains/kotlin/types/typeUtil.kt:getEffectiveVariance
pub(super) fn effective_variance(declared: Variance, projection: Variance) -> Variance {
    if declared == Variance::Invariant {
        return projection;
    }
    if projection == Variance::Invariant || projection == declared {
        return declared;
    }
    Variance::Out
}

/// Whether a type is a final class (not an enum class) whose arguments cannot be more precise
/// either, so that `out` it is the type itself.
// Kotlin: core/compiler.common/src/org/jetbrains/kotlin/types/TypeSystemCommonBackendContext.kt:canHaveSubtypesIgnoringNullability
pub(super) fn can_have_subtypes(ty: &Type, module: &Module<'_>) -> bool {
    match ty {
        Type::Flexible(lower, _) => can_have_subtypes(lower, module),
        Type::Class { id, args, .. } => {
            let class = module.class_variance(id);
            // Arrays are final: `kotlin/Array` and the primitive arrays (`IntArray`, ...), which are
            // builtins whose class variance does not say so. `List<IntArray>` is written without a
            // wildcard (derived from kotlinc output, fixture `wild15u42c`: `(Ljava/util/List<[I>;)V`).
            let final_class = class.final_class
                || matches!(
                    id.internal_name().as_str(),
                    "kotlin/Array"
                        | "kotlin/ByteArray"
                        | "kotlin/ShortArray"
                        | "kotlin/IntArray"
                        | "kotlin/LongArray"
                        | "kotlin/CharArray"
                        | "kotlin/BooleanArray"
                        | "kotlin/FloatArray"
                        | "kotlin/DoubleArray"
                );
            if !final_class {
                return true;
            }
            for (index, argument) in args.iter().enumerate() {
                let TypeArg::Type(projection, argument) = argument else {
                    return true;
                };
                let declared = class
                    .parameters
                    .get(index)
                    .copied()
                    .unwrap_or(Variance::Invariant);
                match effective_variance(declared, *projection) {
                    Variance::Out if can_have_subtypes(argument, module) => return true,
                    Variance::In if !is_any_type(argument) => return true,
                    _ => {}
                }
            }
            false
        }
        _ => true,
    }
}

// Kotlin: core/compiler.common/src/org/jetbrains/kotlin/types/TypeSystemCommonBackendContext.kt:isMostPreciseContravariantArgument
pub(super) fn is_any_type(ty: &Type) -> bool {
    match ty {
        Type::Flexible(lower, _) => is_any_type(lower),
        Type::Class { id, .. } => id.internal_name() == "kotlin/Any",
        _ => false,
    }
}

/// The wildcard of a type argument: `-` (`? super`), `+` (`? extends`) or none.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/state/KotlinTypeMapper.kt:getVarianceForWildcard
pub(super) fn wildcard_variance(
    declared: Variance,
    projection: Variance,
    argument: &Type,
    mode: MappingMode,
    module: &Module<'_>,
) -> Variance {
    if declared == Variance::Invariant {
        return projection;
    }
    if mode.skip_declaration_site_wildcards() {
        return Variance::Invariant;
    }
    if projection == Variance::Invariant || projection == declared {
        if mode.skip_declaration_site_wildcards_if_possible() {
            if declared == Variance::Out && !can_have_subtypes(argument, module) {
                return Variance::Invariant;
            }
            if declared == Variance::In && is_any_type(argument) {
                return Variance::Invariant;
            }
        }
        return declared;
    }
    Variance::Out
}

/// The generic form of a class type, as a `Signature` attribute writes it: its descriptor with the
/// type arguments in angle brackets, such as `Ljava/util/List<Ljava/lang/String;>;`, without
/// wildcards.
pub fn generic_descriptor(ty: &Type, scope: &[(TypeParamId, String)]) -> Result<String, String> {
    generic_text(ty, None, scope, MappingMode::Plain)
}

/// The generic form of a field's or a result's type, as kotlinc's `getOptimalModeForReturnType`
/// maps it: the declaration-site variance of the type arguments is not written (a use-site
/// projection of an invariant parameter is), except under a contravariant argument, where every
/// argument has its wildcard unless it cannot be more precise (`Function1<Function1<? super
/// Request, ? extends R>, Function1<Request, R>>`).
// Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingModeExtensions.kt:getOptimalModeForReturnType
pub fn return_generic_descriptor(
    ty: &Type,
    scope: &[(TypeParamId, String)],
    module: &Module<'_>,
) -> Result<String, String> {
    generic_text(ty, Some(module), scope, MappingMode::Return)
}

/// The generic form of a parameter's type, as kotlinc's `getOptimalModeForValueParameter` maps
/// it: a wildcard for each type argument whose declared variance the use does not repeat, unless
/// the argument cannot be more precise (a final class, `Any` for `in`); an invariant argument's own
/// arguments are mapped as a return type's.
// Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingModeExtensions.kt:getOptimalModeForValueParameter
pub fn parameter_generic_descriptor(
    ty: &Type,
    scope: &[(TypeParamId, String)],
    module: &Module<'_>,
) -> Result<String, String> {
    generic_text(ty, Some(module), scope, MappingMode::Parameter)
}

/// The generic form of a type in `TypeMappingMode.GENERIC_ARGUMENT` (an upper bound of a type
/// parameter): every declaration-site wildcard is written.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/state/KotlinTypeMapper.kt:writeFormalTypeParameter
pub fn generic_argument_descriptor(
    ty: &Type,
    scope: &[(TypeParamId, String)],
    module: &Module<'_>,
) -> Result<String, String> {
    generic_text(ty, Some(module), scope, MappingMode::Generic)
}

// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/IrTypeMapper.kt:writeGenericArguments
// Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/types/AbstractTypeMapper.kt:mapArrayType
pub(super) fn generic_text(
    ty: &Type,
    module: Option<&Module<'_>>,
    scope: &[(TypeParamId, String)],
    mode: MappingMode,
) -> Result<String, String> {
    if let Some(name) = scoped_type_parameter(ty, scope) {
        return Ok(format!("T{name};"));
    }
    match ty {
        // A platform type of a primitive (`Int!` of a Java generic result) is its wrapper on the JVM, so its
        // generic form is the wrapper too (`fun fD(q: ArrayDeque<Int>) = q.poll()` has the `Signature`
        // `...)Ljava/lang/Integer;`). Derived from kotlinc 2.4.21 output (probe `target/probe-15u42a6b6a1`).
        Type::Flexible(lower, _) => Ok(crate::lambda::boxed(&generic_text(
            lower, module, scope, mode,
        )?)),
        Type::Class { id, args, .. } if id.internal_name() == "kotlin/Array" => {
            match args.first() {
                Some(TypeArg::Type(Variance::In, _)) => Ok(format!("[{OBJECT_DESCRIPTOR}")),
                Some(TypeArg::Type(variance, element)) => Ok(format!(
                    "[{}",
                    generic_argument(element, module, scope, mode.argument_mode(*variance))?
                )),
                _ => Ok(format!("[{OBJECT_DESCRIPTOR}")),
            }
        }
        // An inner class of a generic class, named with its outer type's arguments: `LOuter<TU;>.In;`, the outer
        // arguments first (derived from kotlinc output, probe `g1` of row 15u20c1: `()LOuter<TU;>.In;`). One level
        // of inner classes only; the own arguments of such a class are not written yet.
        Type::Class { id, args, .. }
            if !ty.outer_args().is_empty() && id.relative.matches('.').count() == 1 =>
        {
            if !args.is_empty() {
                return Err(format!(
                    "type {}: an inner class with type arguments of its own named with its outer type's arguments is not lowered yet (row 15u20j1)",
                    id.internal_name()
                ));
            }
            let full = jvm_name(&id.internal_name());
            let (outer, simple) = full
                .rsplit_once('$')
                .ok_or_else(|| format!("inner class name {full} has no outer class"))?;
            let mut text = format!("L{outer}<");
            for argument in ty.outer_args() {
                match argument {
                    TypeArg::Type(_, argument) => {
                        text.push_str(&generic_argument(argument, module, scope, mode)?)
                    }
                    TypeArg::Star => text.push('*'),
                }
            }
            text.push_str(">.");
            text.push_str(simple);
            text.push(';');
            Ok(text)
        }
        Type::Class { id, args, .. } if !args.is_empty() => {
            // A function type of reflection is `KFunction` of its result, as kotlinc writes it.
            let reflect = is_reflect_function(id);
            // A non-null `Result` is its `Object` where it is erased, but its generic form keeps its class.
            let name = if reflect {
                "kotlin/reflect/KFunction".to_owned()
            } else if id.internal_name() == "kotlin/Result" {
                "kotlin/Result".to_owned()
            } else {
                class_internal_name(ty)?
            };
            let declared = module.map(|module| module.class_variance(id).parameters);
            // An `out` type parameter given `Nothing` (`Check<Nothing>` of `class Check<out T>`) is written
            // raw, `LCheck;`, with no type argument (derived from kotlinc 2.4.21 output: fixture
            // `nothingstr15u41c`, receiver and parameter `Check<Nothing>`).
            let nothing_out = !reflect
                && args.iter().enumerate().any(|(index, argument)| {
                    matches!(argument, TypeArg::Type(_, argument) if is_nothing(argument))
                        && declared.as_ref().and_then(|declared| declared.get(index))
                            == Some(&Variance::Out)
                });
            if nothing_out && !args.is_empty() {
                return Ok(format!("L{name};"));
            }
            let mut text = format!("L{name}<");
            for (index, argument) in args.iter().enumerate() {
                if reflect && index + 1 != args.len() {
                    continue;
                }
                let variance = match &declared {
                    _ if reflect => Variance::Out,
                    Some(declared) => declared.get(index).copied().unwrap_or(Variance::Invariant),
                    None => Variance::Invariant,
                };
                match argument {
                    // `In<Nothing>` is `In<*>`.
                    TypeArg::Type(_, argument)
                        if module.is_some() && variance == Variance::In && is_nothing(argument) =>
                    {
                        text.push('*')
                    }
                    TypeArg::Type(projection, argument) => {
                        if let Some(module) = module.filter(|_| mode != MappingMode::Plain) {
                            text.push_str(
                                match wildcard_variance(
                                    variance,
                                    *projection,
                                    argument,
                                    mode,
                                    module,
                                ) {
                                    Variance::In => "-",
                                    Variance::Out => "+",
                                    Variance::Invariant => "",
                                },
                            );
                        }
                        let argument_mode =
                            mode.argument_mode(effective_variance(variance, *projection));
                        text.push_str(&generic_argument(argument, module, scope, argument_mode)?)
                    }
                    TypeArg::Star => text.push('*'),
                }
            }
            text.push_str(">;");
            Ok(text)
        }
        // `Nothing` in a generic position is `Void`, as kotlinc writes it.
        other if is_nothing(other) => Ok("Ljava/lang/Void;".to_owned()),
        other => descriptor(other),
    }
}

pub(super) fn generic_argument(
    ty: &Type,
    module: Option<&Module<'_>>,
    scope: &[(TypeParamId, String)],
    mode: MappingMode,
) -> Result<String, String> {
    match ty {
        Type::Class { id, .. } if id.internal_name() == "kotlin/Unit" => Ok(UNIT_OBJECT.to_owned()),
        // A value class is a type argument as its class, which is boxed, not as its underlying type. A value
        // class with type arguments (`Result<Int>`) keeps them in its generic form (derived from kotlinc output,
        // probe `g1`: `List<Result<Int>>` is `Ljava/util/List<Lkotlin/Result<Ljava/lang/Integer;>;>;`).
        Type::Class { id, args, .. } if args.is_empty() && value_class_underlying(id).is_some() => {
            Ok(format!("L{};", jvm_name(&id.internal_name())))
        }
        other => {
            let descriptor = generic_text(other, module, scope, mode)?;
            Ok(crate::lambda::boxed(&descriptor))
        }
    }
}

/// A type in a `Signature` attribute, where a type parameter in the scope is its `T<name>;` reference.
pub fn generic_type_signature(
    ty: &Type,
    scope: &[(TypeParamId, String)],
) -> Result<String, String> {
    generic_text(ty, None, scope, MappingMode::Plain)
}

/// A type argument of a supertype that has type arguments, as a `Signature` attribute writes it: its own
/// type arguments carry declaration-site wildcards (`GENERIC_ARGUMENT`), the argument itself none.
/// Derived from kotlinc output (probe `a`, sweep `y14`): `FunctionReferenceImpl` of `(Int) -> (Int) -> Int`
/// is `Function1<Integer, Function1<-Integer, +Integer>>`.
pub fn supertype_argument_generic(
    ty: &Type,
    scope: &[(TypeParamId, String)],
    module: &Module<'_>,
) -> Result<String, String> {
    generic_text(ty, Some(module), scope, MappingMode::Generic)
}

/// A supertype in a `Signature` attribute: its generic form in `TypeMappingMode.SUPER_TYPE`, with
/// invariant type arguments at top level (and declaration-site wildcards on nested type arguments,
/// `GENERIC_ARGUMENT`, when `module` is given), which are boxed.
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingMode.kt:SUPER_TYPE
pub fn supertype_generic(
    ty: &Type,
    scope: &[(TypeParamId, String)],
    module: Option<&Module<'_>>,
) -> Result<String, String> {
    match ty {
        // An inner class named with its outer type's arguments and none of its own (`Outer<String>.In` as a
        // supertype of `class Base : Outer<String>`): `LOuter<Ljava/lang/String;>.In;` (derived from kotlinc output,
        // probe `sup`; the same form as a member's result, `generic_text`).
        Type::Class { args, .. } if args.is_empty() && !ty.outer_args().is_empty() => {
            let mode = if module.is_some() {
                MappingMode::Generic
            } else {
                MappingMode::Plain
            };
            generic_text(ty, module, scope, mode)
        }
        Type::Class { id, args, .. } if !args.is_empty() => {
            let mode = if module.is_some() {
                MappingMode::Generic
            } else {
                MappingMode::Plain
            };
            let mut text = format!("L{}<", jvm_name(&id.internal_name()));
            for argument in args {
                match argument {
                    TypeArg::Type(Variance::Invariant, argument) => {
                        text.push_str(&generic_argument(argument, module, scope, mode)?)
                    }
                    other => return Err(format!("type argument {other:?} is not lowered yet")),
                }
            }
            text.push_str(">;");
            Ok(text)
        }
        // `Nothing` in a generic position is `Void`, as kotlinc writes it.
        other if is_nothing(other) => Ok("Ljava/lang/Void;".to_owned()),
        other => descriptor(other),
    }
}

/// The `abbreviated_type` metadata reference of a type expanded from a typealias, when it has one.
pub fn type_alias_ref(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<Option<kt_metadata::AliasRef>, String> {
    let Some(abbrev) = ty.abbreviated() else {
        return Ok(None);
    };
    Ok(Some(kt_metadata::AliasRef {
        class_name: abbrev.id.internal_name(),
        nullable: abbrev.nullable,
        arguments: type_args_refs(class_scope, scope, &abbrev.args)?,
    }))
}

/// A full `TypeSignature` metadata reference (used for upper bounds and `vararg` elements).
pub fn type_signature_ref(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<kt_metadata::TypeSignature, String> {
    match type_parameter_reference(class_scope, scope, ty) {
        Some(reference) => Ok(kt_metadata::TypeSignature {
            class_name: String::new(),
            nullable: is_marked_nullable(ty),
            arguments: Vec::new(),
            outer_arguments: Vec::new(),
            type_parameter: Some(reference),
            alias: None,
            extension: false,
            flexible: None,
        }),
        None => Ok(kt_metadata::TypeSignature {
            class_name: metadata_class(ty)?,
            nullable: is_marked_nullable(ty),
            arguments: type_argument_refs(class_scope, scope, ty)?,
            outer_arguments: outer_type_argument_refs(class_scope, scope, ty)?,
            type_parameter: None,
            alias: type_alias_ref(class_scope, scope, ty)?,
            extension: ty.is_extension_function(),
            flexible: flexible_type_ref(class_scope, scope, ty)?,
        }),
    }
}

/// The type arguments of the outer class of an inner class type, as the metadata writes them in its
/// `outer_type` (`Outer<U>` of `Outer<U>.In`); empty for any other type (row 15u20c1).
pub fn outer_type_argument_refs(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<Vec<kt_metadata::TypeArgRef>, String> {
    type_args_refs(class_scope, scope, ty.outer_args())
}

/// The type arguments of a class type as the metadata records them: a class by its name, or a type
/// parameter by its reference.
pub fn type_argument_refs(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<Vec<kt_metadata::TypeArgRef>, String> {
    let Type::Class { args, .. } = ty else {
        return Ok(Vec::new());
    };
    type_args_refs(class_scope, scope, args)
}

/// The arguments of the outer type of an inner class type (`Outer<String>` of `Outer<String>.In`), as the metadata
/// writes them in the supertype's `outer_type` (row 15u20j1e1a, probe `sup`).
pub fn outer_argument_refs(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<Vec<kt_metadata::TypeArgRef>, String> {
    type_args_refs(class_scope, scope, ty.outer_args())
}

/// A platform type of a declaration (`ThreadLocal<MessageDigest!>!`) as the metadata writes it whole,
/// or `None` for any other type.
pub fn flexible_type_ref(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<Option<kt_metadata::TypeArgRef>, String> {
    match ty {
        Type::Flexible(..) => plain_type_arg_ref(class_scope, scope, ty).map(Some),
        _ => Ok(None),
    }
}

/// The metadata reference of one type argument's type, without its projection. A platform type
/// (`Event!`) keeps both bounds (`TypeArgRef::Flexible`).
pub(super) fn plain_type_arg_ref(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    argument: &Type,
) -> Result<kt_metadata::TypeArgRef, String> {
    if let Type::Flexible(lower, upper) = argument {
        return Ok(kt_metadata::TypeArgRef::Flexible {
            lower: Box::new(plain_type_arg_ref(class_scope, scope, lower)?),
            upper: Box::new(plain_type_arg_ref(class_scope, scope, upper)?),
        });
    }
    let nullable = is_marked_nullable(argument);
    let parameter_name = argument.parameter_name().map(str::to_owned);
    let plain = match type_parameter_reference(class_scope, scope, argument) {
        Some(reference) => kt_metadata::TypeArgRef::Param {
            reference,
            nullable,
            parameter_name,
            definitely_not_null: argument.is_definitely_not_null(),
        },
        None => {
            let alias = type_alias_ref(class_scope, scope, argument)?.map(Box::new);
            match argument {
                Type::Class { args, .. } if !args.is_empty() => kt_metadata::TypeArgRef::Generic {
                    class: metadata_class(argument)?,
                    nullable,
                    arguments: type_argument_refs(class_scope, scope, argument)?,
                    alias,
                    parameter_name,
                    extension: argument.is_extension_function(),
                },
                // An inner class of a generic class carries its outer type's arguments (`Outer<U>` of `Outer<U>.In`),
                // as its `outer_type` in the metadata (derived from kotlinc output, probe `p3` of row 15u20j1c).
                _ => kt_metadata::TypeArgRef::Class {
                    name: metadata_class(argument)?,
                    nullable,
                    alias,
                    parameter_name,
                    outer_arguments: type_args_refs(class_scope, scope, argument.outer_args())?,
                },
            }
        }
    };
    Ok(plain)
}

/// The metadata references of a list of type arguments, such as those a typealias use gives.
pub fn type_args_refs(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    args: &[TypeArg],
) -> Result<Vec<kt_metadata::TypeArgRef>, String> {
    args.iter()
        .map(|argument| match argument {
            TypeArg::Type(use_site, argument) => {
                // A platform type whose lower bound is enhanced (a Java `toString()`) is written as
                // that enhanced type, not as the platform type (derived from kotlinc output).
                let enhanced = match argument {
                    Type::Flexible(lower, _) => lower.is_enhanced(),
                    other => other.is_enhanced(),
                };
                let mut plain = match argument {
                    Type::Flexible(lower, _) if enhanced => {
                        plain_type_arg_ref(class_scope, scope, lower)?
                    }
                    _ => plain_type_arg_ref(class_scope, scope, argument)?,
                };
                if enhanced {
                    plain = kt_metadata::TypeArgRef::Enhanced {
                        argument: Box::new(plain),
                    };
                }
                Ok(match use_site {
                    Variance::Invariant => plain,
                    Variance::In => kt_metadata::TypeArgRef::Projected {
                        projection: kt_metadata::PROJECTION_IN,
                        argument: Box::new(plain),
                    },
                    Variance::Out => kt_metadata::TypeArgRef::Projected {
                        projection: kt_metadata::PROJECTION_OUT,
                        argument: Box::new(plain),
                    },
                })
            }
            TypeArg::Star => Ok(kt_metadata::TypeArgRef::Star),
        })
        .collect()
}

/// The JVM class of a Kotlin built-in class: the collection interfaces are the `java.util` ones.
/// The metadata keeps the Kotlin name.
pub fn jvm_name(internal: &str) -> String {
    if let Some(name) = internal.strip_prefix("kotlin/")
        && matches!(
            name,
            "String"
                | "CharSequence"
                | "Comparable"
                | "Number"
                | "Throwable"
                | "Enum"
                | "Cloneable"
        )
    {
        return format!("java/lang/{name}");
    }
    if let Some(arity) = internal.strip_prefix("kotlin/Function")
        && arity.parse::<u32>().is_ok()
    {
        return format!("kotlin/jvm/functions/Function{arity}");
    }
    match internal {
        "kotlin/Any" => "java/lang/Object",
        // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/builtins/jvm/JavaToKotlinClassMap.kt:init
        "kotlin/concurrent/atomics/AtomicInt" => "java/util/concurrent/atomic/AtomicInteger",
        "kotlin/concurrent/atomics/AtomicLong" => "java/util/concurrent/atomic/AtomicLong",
        "kotlin/concurrent/atomics/AtomicBoolean" => "java/util/concurrent/atomic/AtomicBoolean",
        "kotlin/concurrent/atomics/AtomicReference" => {
            "java/util/concurrent/atomic/AtomicReference"
        }
        "kotlin/concurrent/atomics/AtomicIntArray" => {
            "java/util/concurrent/atomic/AtomicIntegerArray"
        }
        "kotlin/concurrent/atomics/AtomicLongArray" => {
            "java/util/concurrent/atomic/AtomicLongArray"
        }
        "kotlin/concurrent/atomics/AtomicArray" => {
            "java/util/concurrent/atomic/AtomicReferenceArray"
        }
        "kotlin/collections/List" | "kotlin/collections/MutableList" => "java/util/List",
        "kotlin/collections/Collection" | "kotlin/collections/MutableCollection" => {
            "java/util/Collection"
        }
        "kotlin/collections/Set" | "kotlin/collections/MutableSet" => "java/util/Set",
        "kotlin/collections/Map" | "kotlin/collections/MutableMap" => "java/util/Map",
        "kotlin/collections/Map$Entry" | "kotlin/collections/MutableMap$MutableEntry" => {
            "java/util/Map$Entry"
        }
        "kotlin/collections/Iterable" | "kotlin/collections/MutableIterable" => {
            "java/lang/Iterable"
        }
        "kotlin/collections/Iterator" | "kotlin/collections/MutableIterator" => {
            "java/util/Iterator"
        }
        "kotlin/collections/ListIterator" | "kotlin/collections/MutableListIterator" => {
            "java/util/ListIterator"
        }
        other => other,
    }
    .to_owned()
}

/// The operands of a chain of `String.plus` calls, in order: a nested `plus` is one builder, as
/// kotlinc concatenates a chain of strings.
pub(super) fn string_operands<'b, 'a>(expr: &'b Expr<'a>, out: &mut Vec<&'b Expr<'a>>) {
    if let Expr::Call {
        function,
        dispatch: Some(left),
        extension: None,
        args,
        safe: false,
        ..
    } = expr
        && let Owner::Class(class) = &function.owner
        && class.internal_name() == "kotlin/String"
        && function.name == "plus"
        && let [Argument::Value(right)] = args.as_slice()
    {
        string_operands(left, out);
        string_operands(right, out);
    } else if let Expr::Template { parts, .. } = expr {
        for part in parts {
            string_operands(part, out);
        }
    } else if let Some(receiver) = to_string_receiver(expr) {
        // A `toString()` in a concatenation is its receiver, which the builder appends.
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/FlattenStringConcatenationLowering.kt:collectStringConcatenationArguments
        string_operands(receiver, out);
    } else {
        out.push(expr);
    }
}

/// The receiver of a call of `Any.toString()` (or an override of it, not through `super`) or of
/// the `Any?.toString()` extension.
pub(super) fn to_string_receiver<'b, 'a>(expr: &'b Expr<'a>) -> Option<&'b Expr<'a>> {
    let Expr::Call {
        function,
        dispatch,
        extension,
        args,
        safe: false,
        ..
    } = expr
    else {
        return None;
    };
    if function.name != "toString" || !args.is_empty() || !function.params.is_empty() {
        return None;
    }
    // A `toString()` declared by a Java class is not `Any.toString` nor an override with overridden
    // symbols in the IR, so it stays a call (`formatter.toString() + s`).
    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/FlattenStringConcatenationLowering.kt:isToString
    if matches!(function.origin, kt_front::symbols::Origin::Java)
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() != "java/lang/Object")
    {
        return None;
    }
    // The `toString()` of an unsigned value is the class's own call, not `Any.toString`: kotlinc keeps it
    // (`u.toString() + "x"` is `Integer.toUnsignedString(I)`, appended as a `String`; derived from kotlinc output,
    // fixture uprint15u13f1 and sweep s15u13f1a).
    if dispatch.as_deref().is_some_and(|receiver| {
        matches!(
            receiver.ty(),
            Type::Class { id, nullable: false, .. }
                if matches!(id.internal_name().as_str(), "kotlin/UInt" | "kotlin/ULong")
        )
    }) {
        return None;
    }
    match (dispatch.as_deref(), extension.as_deref(), &function.owner) {
        (Some(Expr::Super { .. }), _, _) => None,
        (Some(receiver), None, Owner::Class(_)) => Some(receiver),
        (None, Some(receiver), Owner::Package { package, .. }) if package == "kotlin" => {
            Some(receiver)
        }
        _ => None,
    }
}

/// Loads the extension receiver with this key: the receiver of the method or of the lambda that
/// captured it, or a field of an anonymous object's member.
pub fn load_receiver<'a>(code: &mut Code<'a>, key: u32, ty: &Type) -> Result<String, String> {
    let descriptor = descriptor(ty)?;
    if let Some((slot, slot_descriptor)) = code.inline_receivers.get(&key).cloned() {
        code.load(&slot_descriptor, slot);
        return Ok(slot_descriptor);
    }
    if let Some((slot, slot_descriptor)) = code.receiver_hoists.get(&key).cloned() {
        code.load(&slot_descriptor, slot);
        return Ok(slot_descriptor);
    }
    // The receiver of the innermost receiver lambda is `this` only for its own key; another receiver
    // (the enclosing function's, `payload` in `run { use { } }`) is one of the outer receivers.
    let matches_key = |found: Option<u32>| found.is_none_or(|found| found == key);
    let slot = if matches_key(code.receiver_key) {
        code.receiver
    } else {
        code.outer_receivers
            .iter()
            .rev()
            .find(|(slot, found)| slot.is_some() && matches_key(*found))
            .and_then(|(slot, _)| *slot)
    };
    if let Some(slot) = slot {
        code.load(&descriptor, slot);
        return Ok(descriptor);
    }
    let (field, field_descriptor) = code
        .receiver_fields
        .get(&key)
        .cloned()
        .ok_or_else(|| "`this` of an extension receiver outside its function".to_owned())?;
    let this_class = code
        .this_class
        .clone()
        .ok_or_else(|| "`this` of an extension receiver outside its function".to_owned())?;
    let slot = code
        .this_slot
        .ok_or_else(|| "`this` of an extension receiver outside its function".to_owned())?;
    code.load(&format!("L{this_class};"), slot);
    code.insn(Insn::Field(
        op::GETFIELD,
        this_class,
        field,
        field_descriptor.clone(),
    ));
    Ok(field_descriptor)
}

/// The name of the field or parameter that holds the captured extension receiver with this key.
pub fn receiver_capture_name<'a>(code: &Code<'a>, key: u32) -> Result<String, String> {
    if let Some((field, _)) = code.receiver_fields.get(&key) {
        return Ok(field.clone());
    }
    if code.inline_receivers.contains_key(&key) {
        return Ok(format!("$this_{}", code.callee));
    }
    if let Some(name) = &code.receiver_name {
        return Ok(format!("$this_{name}"));
    }
    // The receiver of an inlined lambda with a receiver is the `this` slot of the expansion.
    if code.receiver.is_some() {
        return Ok(format!("$this_{}", code.callee));
    }
    Err("a receiver is captured outside its function".to_owned())
}

/// Loads the `this` of the code's own class, which is what a captured `this` holds.
pub fn load_current_this<'a>(code: &mut Code<'a>) -> Result<String, String> {
    let this_class = code
        .this_class
        .clone()
        .ok_or_else(|| "`this` is not available in a static method".to_owned())?;
    let slot = code
        .this_slot
        .ok_or_else(|| "`this` is not available here yet".to_owned())?;
    let descriptor = format!("L{this_class};");
    code.load(&descriptor, slot);
    Ok(descriptor)
}

/// Loads the `this` of the class `class`: the receiver of the method, or of the object whose
/// `this$0` field holds the enclosing class's `this` (a member of an anonymous object).
pub fn load_this<'a>(code: &mut Code<'a>, class: &ClassId) -> Result<String, String> {
    let name = class.internal_name();
    let descriptor = format!("L{name};");
    if let Some((slot, underlying)) = code.value_this.clone()
        && code.owner == name
    {
        code.load(&underlying, slot);
        return Ok(underlying);
    }
    if let Some((slot, receiver)) = code.inline_this.clone()
        && receiver == descriptor
    {
        code.load(&descriptor, slot);
        return Ok(descriptor);
    }
    let slot = code.this_slot;
    // In an inlined lambda's body an object's `this` is its singleton too: the lambda is not a
    // member of the object.
    // Kotlin: compiler/fir/fir2ir/src/org/jetbrains/kotlin/fir/backend/Fir2IrVisitor.kt:shouldGenerateReceiverAsSingletonReference
    let in_lambda = !code.marker_scope.is_empty() && object_singleton(&name).is_some();
    if code.this_class.as_deref() == Some(name.as_str())
        && !in_lambda
        && let Some(slot) = slot
    {
        code.load(&descriptor, slot);
        return Ok(descriptor);
    }
    // An object's (or a companion's) `this` outside its own methods is its singleton, as kotlinc
    // reads it.
    if let Some((owner, field)) = object_singleton(&name) {
        code.insn(Insn::Field(op::GETSTATIC, owner, field, descriptor.clone()));
        return Ok(descriptor);
    }
    // An inlined lambda reads the enclosing `this` from its hoisted local (row 15u42a3).
    if let Some((outer, hoisted, descriptor)) = code.outer_hoist.clone()
        && outer == name
    {
        code.load(&descriptor, hoisted);
        return Ok(descriptor);
    }
    match (code.outer_field.clone(), slot, code.this_class.clone()) {
        (Some((outer, field, outer_descriptor)), Some(slot), Some(this_class)) if outer == name => {
            code.load(&format!("L{this_class};"), slot);
            code.insn(Insn::Field(
                op::GETFIELD,
                this_class,
                field,
                outer_descriptor.clone(),
            ));
            Ok(outer_descriptor)
        }
        // An enclosing class further out: each inner class's `this$0` is read in turn, from this class
        // (`aload_0; getfield this$0; getfield Outer$In.this$0`, derived from kotlinc output, row 15u20d).
        _ => {
            let hops = code
                .outer_chain
                .iter()
                .position(|(_, _, descriptor)| *descriptor == format!("L{name};"));
            match (hops, slot, code.this_class.clone()) {
                (Some(last), Some(slot), Some(this_class)) => {
                    code.load(&format!("L{this_class};"), slot);
                    for index in 0..=last {
                        let (owner, field, field_descriptor) = code.outer_chain[index].clone();
                        code.insn(Insn::Field(op::GETFIELD, owner, field, field_descriptor));
                    }
                    Ok(descriptor)
                }
                _ => Err(format!("`this` of {name} is not available here yet")),
            }
        }
    }
}

/// The descriptor of a local that has been declared, in its slot or its field.
pub fn local_descriptor<'a>(code: &Code<'a>, id: LocalId) -> Result<String, String> {
    if let Some((_, descriptor)) = code.slots.get(&id) {
        return Ok(descriptor.clone());
    }
    code.captured_fields
        .get(&id)
        .map(|(_, descriptor)| descriptor.clone())
        .ok_or_else(|| "a local variable is not lowered yet (row 15u21a3)".to_owned())
}

/// The operand of a smart cast whose own type is a `Throwable` (a caught `Exception` tested with
/// `is`), which a thrown value needs no cast of.
pub(super) fn throwable_smart_cast<'b, 'a>(
    facades: &Module<'a>,
    branch: &'b Expr<'a>,
) -> Option<&'b Expr<'a>> {
    let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = branch
    else {
        return None;
    };
    let mut queue = vec![operand.ty()];
    let mut seen = HashSet::new();
    while let Some(ty) = queue.pop() {
        let Ok(found) = descriptor(&ty) else {
            continue;
        };
        if matches!(
            found.as_str(),
            "Ljava/lang/Throwable;"
                | "Ljava/lang/Exception;"
                | "Ljava/lang/RuntimeException;"
                | "Ljava/lang/Error;"
        ) {
            return Some(operand);
        }
        let Type::Class { id, .. } = &ty else {
            continue;
        };
        let internal = id.internal_name();
        if seen.insert(internal.clone())
            && let Some(supertypes) = facades.direct_supertypes(&internal)
        {
            queue.extend(supertypes.iter().cloned());
        }
    }
    None
}

/// The lines of the links of a safe-call chain under its last link, from the receiver inwards: the
/// line of each safe access (`?.f()`, `?.p`).
pub(super) fn chain_link_lines(receiver: &Expr<'_>) -> Vec<u32> {
    let mut lines = Vec::new();
    let mut link = receiver;
    loop {
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = link
        {
            link = operand;
        }
        match link {
            Expr::Call {
                safe: true,
                dispatch,
                extension,
                line,
                ..
            } => {
                lines.push(*line);
                match extension.as_deref().or(dispatch.as_deref()) {
                    Some(inner) => link = inner,
                    None => break,
                }
            }
            Expr::GetProperty {
                safe: true,
                dispatch,
                extension,
                line,
                ..
            } => {
                lines.push(*line);
                match extension.as_deref().or(dispatch.as_deref()) {
                    Some(inner) => link = inner,
                    None => break,
                }
            }
            _ => break,
        }
    }
    lines
}

pub(super) fn unwrap_smart_cast<'a, 'b>(mut expr: &'b Expr<'a>) -> &'b Expr<'a> {
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = expr
    {
        expr = operand;
    }
    expr
}

/// Whether a safe-call chain starts with an inline call's value (`find { }?.second?.parseDate()`): its
/// innermost link after the safe links is an inline call.
pub(super) fn chain_starts_inline(receiver: &Expr<'_>) -> bool {
    let mut link = receiver;
    let mut safe_links = 0;
    loop {
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = link
        {
            link = operand;
        }
        match link {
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
                safe_links += 1;
                match extension.as_deref().or(dispatch.as_deref()) {
                    Some(inner) => link = inner,
                    None => return false,
                }
            }
            Expr::Call { function, .. } => return safe_links > 0 && function.flags.inline,
            _ => return false,
        }
    }
}

/// A safe access `receiver?.f(args)` or `receiver?.p`: the receiver is tested with `dup; ifnull`,
/// and the access takes the value that stays on the stack. A null receiver is the result: its `pop`
/// and `aconst_null`. `access` builds the access on the stacked receiver.
pub(super) fn safe_access<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    smart: Option<Type>,
    fallback: Option<&Expr<'a>>,
    access_line: u32,
    access: impl FnOnce(Expr<'a>) -> Expr<'a>,
) -> Result<String, String> {
    // The temporaries of a folded chain are variables of its block: their slots are free again
    // once the whole chain is lowered.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitBlock
    let outermost = code.chain_null.is_none();
    let entry_slot = code.next_slot;
    // A nullable value class (`Handle?`, a boxed value) smart cast to its non-null type is tested for `null` as
    // the box, and only then read (`dup; ifnull; unbox-impl`, derived from kotlinc output, row 15u40k1c): the
    // smart cast is not unboxed before the test, so the access reads the box, as it does for a non-null value.
    let mut receiver = receiver;
    let mut smart = smart;
    if smart.is_none()
        && let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            target,
            ..
        } = receiver
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = target
        && value_class_underlying(id).is_some()
    {
        smart = Some(target.clone());
        receiver = operand;
    }
    let result = safe_access_link(
        code,
        facades,
        receiver,
        smart,
        fallback,
        access_line,
        access,
    );
    if outermost && code.next_slot > entry_slot {
        code.next_slot = entry_slot;
    }
    result
}

/// Whether a safe access's receiver is a `val` or a parameter in its own slot, read in place (not a `var`, which
/// kotlinc copies to a temporary for a `String.plus`; derived from kotlinc output).
pub(super) fn val_local_receiver(code: &Code<'_>, receiver: &Expr<'_>) -> bool {
    matches!(receiver, Expr::GetLocal { id, .. }
        if !code.var_locals.contains(id)
            && !code.shared_locals.contains(id)
            && !code.boxed_locals.contains(id)
            && code.slots.contains_key(id))
}

/// Whether two expressions read the same place: a local, `this`, a property or a zero-argument getter
/// over one of those (`p.tag`, `requestURI.rawQuery`). Smart casts are looked through.
pub(super) fn same_place(a: &Expr<'_>, b: &Expr<'_>) -> bool {
    fn opt_same(a: &Option<Box<Expr<'_>>>, b: &Option<Box<Expr<'_>>>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => same_place(a, b),
            _ => false,
        }
    }
    let a = unwrap_smart_cast(a);
    let b = unwrap_smart_cast(b);
    match (a, b) {
        (Expr::GetLocal { id: x, .. }, Expr::GetLocal { id: y, .. }) => x == y,
        (Expr::This { target: x, .. }, Expr::This { target: y, .. }) => x == y,
        (
            Expr::GetProperty {
                property: px,
                dispatch: dx,
                extension: ex,
                ..
            },
            Expr::GetProperty {
                property: py,
                dispatch: dy,
                extension: ey,
                ..
            },
        ) => {
            let same_target = match (px, py) {
                (
                    kt_front::fir::PropertyTarget::Property(x),
                    kt_front::fir::PropertyTarget::Property(y),
                ) => x.name == y.name,
                (
                    kt_front::fir::PropertyTarget::JavaAccessor { getter: x, .. },
                    kt_front::fir::PropertyTarget::JavaAccessor { getter: y, .. },
                ) => x.name == y.name,
                _ => false,
            };
            same_target && opt_same(dx, dy) && opt_same(ex, ey)
        }
        (
            Expr::Call {
                function: fx,
                dispatch: dx,
                extension: ex,
                args: ax,
                ..
            },
            Expr::Call {
                function: fy,
                dispatch: dy,
                extension: ey,
                args: ay,
                ..
            },
        ) => {
            fx.name == fy.name
                && ax.is_empty()
                && ay.is_empty()
                && opt_same(dx, dy)
                && opt_same(ex, ey)
        }
        _ => false,
    }
}
