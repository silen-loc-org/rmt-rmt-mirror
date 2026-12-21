use super::*;

/// An assignment to a `var` of a source file: the field is stored in the file that declares it, and
/// the setter is called from any other file.
pub(super) fn set_package_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    dispatch: Option<&Expr<'a>>,
    extension: Option<&Expr<'a>>,
    value: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    if dispatch.is_some() {
        return Err(format!(
            "property {} with a receiver is not lowered yet",
            symbol.name
        ));
    }
    let Origin::Source { file } = symbol.origin else {
        return Err(format!(
            "assigning property {} of a library is not lowered yet",
            symbol.name
        ));
    };
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
        .clone();
    // An extension property has no field: its setter takes the receiver first, then the value
    // (`aload_0; sipush 700; invokestatic setCents(LMoney;I)V`, fixture `r15u37k3_ext_var_setter`, derived
    // from kotlinc output).
    if let Some(receiver) = extension {
        let receiver_descriptor = match &symbol.receiver {
            Some(ty) => descriptor(ty)?,
            None => return Err(format!("{}: a property without a receiver", symbol.name)),
        };
        let pushed = expression(code, facades, receiver)?;
        if pushed != receiver_descriptor {
            checkcast_parameter(
                code,
                receiver,
                &pushed,
                symbol.receiver.as_ref().expect("checked above"),
            )?;
        }
        let value_descriptor = descriptor(&symbol.ty)?;
        // A private extension property assigned from another class of its file goes through the facade's
        // `access$setX`, which takes the receiver as `$receiver` and the value as `<set-?>` and calls the private
        // setter (derived from kotlinc output, probe `p4`: `Holder.bump` calls `MainKt.access$setHidden(II)V`,
        // requested before the value's accessors).
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt
        let through_accessor =
            symbol.visibility == kt_front::symbols::Visibility::Private && code.owner != facade;
        let setter = setter_name(&symbol.name);
        let setter_descriptor = format!("({receiver_descriptor}{value_descriptor})V");
        if through_accessor {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticCall {
                    name: setter.clone(),
                    descriptor: setter_descriptor.clone(),
                    names: vec!["$receiver".to_owned(), extension_setter_value_name(symbol)],
                },
                line,
                code.static_initializer,
            );
        }
        let pushed = expression(code, facades, value)?;
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        if through_accessor {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade,
                crate::access::call_accessor(&setter),
                setter_descriptor,
                false,
            ));
            return Ok(());
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            setter,
            setter_descriptor,
            false,
        ));
        return Ok(());
    }
    let descriptor = descriptor(&symbol.ty)?;
    // A private top-level property assigned from another class of its file goes through the facade's
    // static setter (`access$setHidden$p`, fixture `lateinit15r19q_d`). kotlinc requests that setter
    // before the accessors of the assigned value: it visits the assignment before its children, so
    // `count = count + 5` asks for `access$setCount$p` before `access$getCount$p` (fixture `accorder15r19q2`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:visitSetField
    // A private `Delegates` property written from another class of its file goes through the facade's
    // `access$setX` (`Synthetic::StaticCall` of the private setter `setX(I)V`, its parameter `<set-?>`; derived
    // from kotlinc output, probe `cc`: `MainKt.access$setCount(I)V` calls `setCount`, and it is requested before
    // the value's accessors, as the `count + 1` of fixture `privdelegcls15r44a1a2d1a` shows).
    let delegate_setter = symbol.visibility == kt_front::symbols::Visibility::Private
        && code.owner != facade
        && facades.is_interface_delegate(&facade, &symbol.name);
    if delegate_setter {
        facades.request_member_at(
            &facade,
            crate::access::Synthetic::StaticCall {
                name: setter_name(&symbol.name),
                descriptor: format!("({descriptor})V"),
                names: vec!["<set-?>".to_owned()],
            },
            // The assignment's line orders the facade's members: a nested class read before this line
            // would otherwise take the first place (derived from kotlinc output, probe `p3`: `setCount` then `getCount`).
            line,
            code.static_initializer,
        );
    }
    let through_setter = file == code.file
        && symbol.visibility == kt_front::symbols::Visibility::Private
        && code.owner != facade
        && !delegate_setter;
    if through_setter {
        facades.request_member_at(
            &facade,
            crate::access::Synthetic::StaticFieldSet {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
    }
    let pushed = expression(code, facades, value)?;
    checkcast_parameter(code, value, &pushed, &symbol.ty)?;
    // A primitive value stored in a reference property (`var a: Any`) is boxed first, as kotlinc does
    // (`Integer.valueOf` before `setTopAny`, probe `delegtypes15r44a1a2b1`).
    if descriptor.starts_with('L') && !pushed.starts_with('L') && !pushed.starts_with('[') {
        crate::lambda::box_value(code, &pushed);
    }
    mark_store_line(code, value, line);
    // A private `lateinit` property is assigned in its own class only (fixture `lateinit15r19m`).
    // A top-level property with a custom setter is assigned through the setter, in its file too. A public
    // `lateinit` property is assigned through its setter, which kotlinc calls (fixture `lateinit15r19m`).
    let lateinit_setter =
        symbol.is_lateinit && symbol.visibility != kt_front::symbols::Visibility::Private;
    // A delegated top-level property has no field: it is assigned through its setter, which calls the delegate
    // (derived from kotlinc output, probe `d1`: `total = 5` is `setTotal(5)`).
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    if delegate_setter {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            crate::access::call_accessor(&setter_name(&symbol.name)),
            format!("({descriptor})V"),
            false,
        ));
    } else if through_setter {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            crate::access::field_setter_accessor(&symbol.name),
            format!("({descriptor})V"),
            false,
        ));
    } else if ((file == code.file && code.owner == facade) || is_jvm_field(symbol))
        && !has_custom_setter(symbol)
        && !lateinit_setter
        && !delegated
    {
        // A `@JvmField` var is stored with `putstatic` from any file (derived from kotlinc output, probe `i`).
        // Any other field is private to the facade: another class of the file calls the setter (kotlinc output,
        // fixture `topget15u20j1f2a`: `K.bump` calls `MainKt.setCount`; a `putstatic` was an `IllegalAccessError`).
        code.insn(Insn::Field(
            op::PUTSTATIC,
            facade,
            symbol.name.clone(),
            descriptor,
        ));
    } else {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            setter_name(&symbol.name),
            format!("({descriptor})V"),
            false,
        ));
    }
    Ok(())
}

/// `x++`, `++x`, `x--`, `--x` on a local delegated `var` with a user delegate (`var x by D()`, row 15u35a1c). The target
/// is the getter call `main$lambda$N(D)` and `setter` is `main$lambda$M(D, V)`; both take the hidden delegate. Derived
/// from kotlinc output (probe `p2`, optimized): a postfix is `getter; istore T; D; iload T; +d; setter` and its value is
/// `iload T`, kept only as a value; a prefix is `D; D; getter; +d; setter; D; getter`, and a statement pops that final
/// read. A tail increment of a discarded inline lambda is not measured, so refused (row 15u35a1ca).
#[allow(clippy::too_many_arguments)]
pub(super) fn increment_delegated_local<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    target: &Expr<'a>,
    setter: &FunctionSymbol<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
    tail: bool,
    line: u32,
) -> Result<String, String> {
    let Expr::Call { args, .. } = target else {
        return Err(format!(
            "line {line}: increment of this delegated local is not lowered yet (row 15u35a1c)"
        ));
    };
    let [Argument::Value(delegate)] = args.as_slice() else {
        return Err(format!(
            "line {line}: increment of this delegated local is not lowered yet (row 15u35a1c)"
        ));
    };
    if tail && !prefix {
        return Err(format!(
            "line {line}: increment of a delegated local ending a discarded inline lambda is not lowered yet (row 15u35a1ca)"
        ));
    }
    // The setter is a private static method of the file facade (`Origin::Source`), which the reading function is in.
    let Origin::Source { file } = setter.origin else {
        return Err(format!(
            "line {line}: increment of this delegated local is not lowered yet (row 15u35a1c)"
        ));
    };
    let owner = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the setter is unknown", setter.name))?
        .clone();
    if owner != code.owner {
        return Err(format!(
            "line {line}: increment of a delegated local from another facade is not lowered yet (row 15u35a1ca)"
        ));
    }
    let name = setter.name.clone();
    let setter_descriptor = function_descriptor(setter)?;
    let value = descriptor(&target.ty())?;
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let saved = code.save_slots();
    if prefix {
        expression(code, facades, delegate)?;
        expression(code, facades, target)?;
        add_increment(code, &value, delta);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.clone(),
            name.clone(),
            setter_descriptor.clone(),
            false,
        ));
        expression(code, facades, target)?;
        if discarded {
            code.op(op::POP);
            code.free_temporaries(saved);
            return Ok("V".to_owned());
        }
        code.free_temporaries(saved);
        return Ok(value);
    }
    expression(code, facades, target)?;
    let temporary = code.temporary(&value);
    code.store(&value, temporary);
    expression(code, facades, delegate)?;
    code.load(&value, temporary);
    add_increment(code, &value, delta);
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        owner,
        name,
        setter_descriptor,
        false,
    ));
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&value, temporary);
    code.free_temporaries(saved);
    Ok(value)
}

/// `x++`, `++x`, `x--`, `--x` on a property (rows 15r19q3, 15r44a). Derived from kotlinc output (fixtures
/// `accorder15r19q3`, `propinc15r44a`; scratch probes `mem`, `inst`, `objc`, `pubtop`, `cself`, `open`).
/// A member is read and written through its field inside its own class (`getfield`, `putfield`) and
/// through its accessors elsewhere (`invokevirtual getN`, `setN`); a top-level `var` is a static field in
/// its own facade and goes through the facade's accessors from another class of its file.
#[allow(clippy::too_many_arguments)]
pub(super) fn increment_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    target: &Expr<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
    tail: bool,
    line: u32,
) -> Result<String, String> {
    let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch,
        extension,
        safe: false,
        ..
    } = target
    else {
        // A getter call here is a local delegated `var` the setter of which is missing (row 15u35a1c).
        if let Expr::Call { .. } = target {
            return Err(format!(
                "line {line}: increment of a delegated property in this form is not lowered yet (row 15u35a1ca)"
            ));
        }
        return Err(format!(
            "line {line}: increment of a Java or library property is not lowered yet (row 15r44a1b)"
        ));
    };
    // A postfix `x++` that ends a discarded inline lambda is a `Unit` assignment, not a value: kotlinc writes it as
    // the prefix form without the final read (`iconst_1; iadd; putstatic`, probe `p1`, row 15u48baab). `tail` is set
    // only for that statement; the member's own field path does not take it yet (row 15u48baaba).
    let tail = tail && !prefix;
    if let Some(receiver) = extension {
        return increment_extension(
            code,
            facades,
            symbol,
            dispatch.as_deref(),
            receiver,
            function,
            prefix,
            discarded,
            tail,
        );
    }
    match dispatch {
        Some(receiver) => increment_member(
            code, facades, symbol, receiver, function, prefix, discarded, tail,
        ),
        None => increment_package(code, facades, symbol, function, prefix, discarded, tail),
    }
}

/// An array element that `increment_element` changes, by its kind: a primitive element (`IntArray`, `LongArray`,
/// `ShortArray`, ...; the descriptor is the element's), a boxed `Int`, `Long` or `Double` (`Array<Long>`; the kind is
/// the primitive), or an instance of a user class with an `inc` or `dec` member that returns the class (`Array<C>`;
/// the class's internal name).
enum ArrayElement {
    Primitive(&'static str),
    Boxed(&'static str),
    User(String),
}

/// The box class of a primitive kind (`Integer`, `Long`, `Double`, `Float`, `Short`, `Byte`, `Character`).
fn box_owner(kind: &str) -> &'static str {
    match kind {
        "I" => "java/lang/Integer",
        "J" => "java/lang/Long",
        "D" => "java/lang/Double",
        "F" => "java/lang/Float",
        "S" => "java/lang/Short",
        "B" => "java/lang/Byte",
        _ => "java/lang/Character",
    }
}

/// The unboxing method of a box class (`intValue`, `longValue`, ..., `charValue`).
fn unbox_name(kind: &str) -> &'static str {
    match kind {
        "I" => "intValue",
        "J" => "longValue",
        "D" => "doubleValue",
        "F" => "floatValue",
        "S" => "shortValue",
        "B" => "byteValue",
        _ => "charValue",
    }
}

impl ArrayElement {
    /// The descriptor of the array that holds the elements.
    fn array_descriptor(&self) -> String {
        match self {
            ArrayElement::Primitive(desc) => format!("[{desc}"),
            ArrayElement::Boxed(kind) => format!("[L{};", box_owner(kind)),
            ArrayElement::User(class) => format!("[L{class};"),
        }
    }

    /// The descriptor of the element as the stack holds it after its load (`S`, `B` and `C` are an `int`), and of
    /// the temporary that keeps the old element of a postfix.
    fn stack_descriptor(&self) -> String {
        match self {
            ArrayElement::Primitive(desc) | ArrayElement::Boxed(desc) => match *desc {
                "S" | "B" | "C" => "I".to_owned(),
                other => other.to_owned(),
            },
            ArrayElement::User(class) => format!("L{class};"),
        }
    }

    /// The descriptor of the value that the expression has: the element's own type (`S`, `B`, `C` stay).
    fn value_descriptor(&self) -> String {
        match self {
            ArrayElement::Primitive(desc) | ArrayElement::Boxed(desc) => (*desc).to_owned(),
            ArrayElement::User(_) => self.stack_descriptor(),
        }
    }

    /// The load and the store opcodes of the array.
    fn access_ops(&self) -> (i32, i32) {
        match self {
            ArrayElement::Primitive("I") => (op::IALOAD, op::IASTORE),
            ArrayElement::Primitive("J") => (op::LALOAD, op::LASTORE),
            ArrayElement::Primitive("F") => (op::FALOAD, op::FASTORE),
            ArrayElement::Primitive("D") => (op::DALOAD, op::DASTORE),
            ArrayElement::Primitive("S") => (op::SALOAD, op::SASTORE),
            ArrayElement::Primitive("B") => (op::BALOAD, op::BASTORE),
            ArrayElement::Primitive(_) => (op::CALOAD, op::CASTORE),
            ArrayElement::Boxed(_) | ArrayElement::User(_) => (op::AALOAD, op::AASTORE),
        }
    }

    /// The pop that drops a read element as a statement: `pop2` for a wide primitive, `pop` otherwise.
    fn pop_op(&self) -> i32 {
        match self {
            ArrayElement::Primitive("J" | "D") => op::POP2,
            _ => op::POP,
        }
    }
}

/// `a[i]++`, `++a[i]`, `a[i]--`, `--a[i]` on an array element (row 15u36a, row 15u36a1), with the array a local
/// and the index a constant, a local, or another expression (kept in a temporary). Element kinds: `IntArray`,
/// `LongArray`, `ShortArray`, `ByteArray`, `CharArray`, `DoubleArray`, `FloatArray`, `Array<Int>`, `Array<Long>`,
/// `Array<Double>` and `Array<C>` with a user `inc` or `dec` that returns `C`. Derived from kotlinc output (probes
/// `a`, `a2` of row 15u36a, and `p1`, `shapes/*` of row 15u36a1; the shapes of fixtures `z01` and `z38`): a postfix
/// keeps the old element in a temporary and stores `temporary + delta` (`inc` for a user class); a prefix stores
/// `element + delta` first and reads the element again (a statement pops that read, `aaload; pop`, `laload; pop2`;
/// a value reads it as the element's type). `Short`, `Byte` and `Char` elements are an `int` on the stack and narrow
/// the sum (`i2s`, `i2b`, `i2c`); a boxed element is unboxed after its load and boxed before its store
/// (`intValue`/`valueOf`, `longValue`/`valueOf`, `doubleValue`/`valueOf`). Returns `None` when the target is not an
/// array `get`. Other element types (`Array<Float>`, `Array<String>`, ...) are refused.
#[allow(clippy::too_many_arguments)]
pub(super) fn increment_element<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    target: &Expr<'a>,
    function: &Rc<FunctionSymbol<'a>>,
    prefix: bool,
    discarded: bool,
    line: u32,
) -> Option<Result<String, String>> {
    let Expr::Call {
        function: get,
        dispatch: Some(array),
        args,
        safe: false,
        ..
    } = target
    else {
        return None;
    };
    if get.name != "get" {
        return None;
    }
    let [Argument::Value(index)] = args.as_slice() else {
        return None;
    };
    // A Java array is a platform type: its element is read through the lower bound (see `lower_bound`).
    let array_ty = lower_bound(array.ty());
    let Type::Class {
        id,
        args: type_args,
        nullable: false,
        ..
    } = array_ty
    else {
        return None;
    };
    let refused = |row: &str| {
        Some(Err(format!(
            "line {line}: increment of an element of this array is not lowered yet (row {row})"
        )))
    };
    let element = match id.internal_name().as_str() {
        "kotlin/IntArray" => ArrayElement::Primitive("I"),
        "kotlin/LongArray" => ArrayElement::Primitive("J"),
        "kotlin/DoubleArray" => ArrayElement::Primitive("D"),
        "kotlin/FloatArray" => ArrayElement::Primitive("F"),
        "kotlin/ShortArray" => ArrayElement::Primitive("S"),
        "kotlin/ByteArray" => ArrayElement::Primitive("B"),
        "kotlin/CharArray" => ArrayElement::Primitive("C"),
        "kotlin/Array" => match type_args.as_slice() {
            [
                TypeArg::Type(
                    _,
                    Type::Class {
                        id: element_id,
                        nullable: false,
                        ..
                    },
                ),
            ] => match element_id.internal_name().as_str() {
                "kotlin/Int" => ArrayElement::Boxed("I"),
                "kotlin/Long" => ArrayElement::Boxed("J"),
                "kotlin/Double" => ArrayElement::Boxed("D"),
                "kotlin/Float" => ArrayElement::Boxed("F"),
                "kotlin/Short" => ArrayElement::Boxed("S"),
                "kotlin/Byte" => ArrayElement::Boxed("B"),
                "kotlin/Char" => ArrayElement::Boxed("C"),
                name if user_increment(function, name) => ArrayElement::User(name.to_owned()),
                _ => return refused("15u36a1"),
            },
            _ => return refused("15u36a1"),
        },
        // Other arrays (`BooleanArray`, `Array<Float>`, ...) are not measured yet.
        name if name.starts_with("kotlin/") && name.ends_with("Array") => {
            return refused("15u36a1");
        }
        _ => return None,
    };
    let array_descriptor = element.array_descriptor();
    let stack = element.stack_descriptor();
    let delta: i32 = if function.name == "inc" { 1 } else { -1 };
    let saved = code.save_slots();
    // A local array is read in place. Any other array (a field, a call result) is evaluated once into a temporary
    // before the index, and each access loads the temporary (`getA; astore tmp; iload i; iaload`; `arr()[i + j]++`
    // is `invokestatic; astore tmp`, then the index temporary; derived from kotlinc output, probes `shapes2/n1`..`n9`).
    let array_temp = if matches!(&**array, Expr::GetLocal { .. }) {
        None
    } else {
        match expression(code, facades, array) {
            Ok(pushed) if pushed == array_descriptor => {}
            Ok(_) => {
                return Some(Err(
                    "an array element of another type is not lowered yet".to_owned()
                ));
            }
            Err(error) => return Some(Err(error)),
        }
        let temp = code.temporary(&array_descriptor);
        code.store(&array_descriptor, temp);
        Some(temp)
    };
    // An index that is neither a constant nor a local is evaluated into a temporary first (`counts[c - 'a']++`:
    // `iload; bipush 97; isub; istore tmp`), before the array is loaded.
    let index_temp = if matches!(index, Expr::Const { .. } | Expr::GetLocal { .. }) {
        None
    } else {
        match expression(code, facades, index) {
            Ok(pushed) if pushed == "I" => {}
            Ok(_) => {
                return Some(Err(
                    "an array index of another type is not lowered yet".to_owned()
                ));
            }
            Err(error) => return Some(Err(error)),
        }
        let temp = code.temporary("I");
        code.store("I", temp);
        Some(temp)
    };
    // Pushes the array and the index, as each access does.
    let push_place = |code: &mut Code<'a>| -> Result<(), String> {
        match array_temp {
            Some(temp) => code.load(&array_descriptor, temp),
            None => {
                if expression(code, facades, array)? != array_descriptor {
                    return Err("an array element of another type is not lowered yet".to_owned());
                }
            }
        }
        match index_temp {
            Some(temp) => code.load("I", temp),
            None => {
                if expression(code, facades, index)? != "I" {
                    return Err("an array index of another type is not lowered yet".to_owned());
                }
            }
        }
        Ok(())
    };
    let (load_op, store_op) = element.access_ops();
    // The element on the stack, after its load (`intValue`, `longValue` or `doubleValue` of a boxed element).
    let read = |code: &mut Code<'a>| {
        code.op(load_op);
        if let ArrayElement::Boxed(kind) = element {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                box_owner(kind).to_owned(),
                unbox_name(kind).to_owned(),
                format!("(){kind}"),
                false,
            ));
        }
    };
    // The sum `element + delta` as the element's kind, boxed back for a boxed element; a user class calls its
    // `inc` or `dec` on the element. The sum is stored with the store opcode after it.
    let store_sum = |code: &mut Code<'a>, push_element: &dyn Fn(&mut Code<'a>)| {
        push_element(code);
        match &element {
            ArrayElement::Primitive(desc) => add_increment(code, desc, delta),
            ArrayElement::Boxed(kind) => {
                add_increment(code, kind, delta);
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    box_owner(kind).to_owned(),
                    "valueOf".to_owned(),
                    format!("({kind})L{};", box_owner(kind)),
                    false,
                ));
            }
            ArrayElement::User(class) => {
                let method = function
                    .jvm_name
                    .clone()
                    .unwrap_or_else(|| function.name.clone());
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    class.clone(),
                    method,
                    format!("()L{class};"),
                    false,
                ));
            }
        }
    };
    let value = element.value_descriptor();
    let result = (|| -> Result<String, String> {
        if prefix {
            // `++a[i]`: the sum is stored, then the element is read again (a statement pops it).
            push_place(code)?;
            push_place(code)?;
            store_sum(code, &|code| read(code));
            // The sum is stored before the read: the store comes after the sum, as `iastore`.
            code.op(store_op);
            push_place(code)?;
            if discarded {
                // A statement reads the element and pops it: no unboxing (`aaload; pop`, `laload; pop2`).
                code.op(load_op);
                code.op(element.pop_op());
                return Ok("V".to_owned());
            }
            read(code);
            return Ok(value);
        }
        // `a[i]++`: the old element goes to a temporary, the store writes `temporary + delta`, and the temporary
        // is the value.
        push_place(code)?;
        read(code);
        let temp = code.temporary(&stack);
        code.store(&stack, temp);
        push_place(code)?;
        store_sum(code, &|code| code.load(&stack, temp));
        code.op(store_op);
        if discarded {
            return Ok("V".to_owned());
        }
        code.load(&stack, temp);
        Ok(value)
    })();
    // A statement keeps its temporaries until the block ends: the next statement's temporaries come after them
    // (derived from kotlinc output, probe `shifted`: `a[i + j]++; a[i + j]--` uses slots 3, 4, then 5, 6). A value
    // frees them after it (`val v = a[0]++`: the temporary is reused by the next local).
    if !discarded {
        code.free_temporaries(saved);
    }
    Some(result)
}

/// Whether `function` is the `inc` or `dec` member of the user class `class` that returns the class itself, so an
/// element of `Array<class>` can be changed by it (the conditions of `increment_object_local`). Derived from
/// kotlinc output (probe `shapes/uc1`: `aaload; astore tmp; aload tmp; invokevirtual C.inc:()LC;; aastore`).
fn user_increment(function: &FunctionSymbol<'_>, class: &str) -> bool {
    matches!(function.name.as_str(), "inc" | "dec")
        && matches!(&function.owner, Owner::Class(owner) if owner.internal_name() == class)
        && function.params.is_empty()
        && function.receiver.is_none()
        && matches!(function.origin, Origin::Source { .. })
        && self::descriptor(&function.return_type).ok().as_deref()
            == Some(format!("L{class};").as_str())
}

/// Whether a descriptor is a primitive numeric type, which `inc` and `dec` change in place.
pub(super) fn is_numeric_primitive(descriptor: &str) -> bool {
    matches!(descriptor, "I" | "J" | "S" | "B" | "C" | "D" | "F")
}

/// Adds the increment `delta` to the value on the stack, as kotlinc's `inc`/`dec` of the type: `Short`,
/// `Byte` and `Char` narrow the sum (`i2s`, `i2b`, `i2c`), `Long`, `Double` and `Float` add their own
/// constant (`lconst_1`, `dconst_1`, `fconst_1`, or `ldc2_w -1`, `ldc -1.0`).
pub(super) fn add_increment<'a>(code: &mut Code<'a>, descriptor: &str, delta: i32) {
    match descriptor {
        "J" => {
            push_constant(code, &Constant::Long(i64::from(delta)), "J");
            code.op(op::LADD);
        }
        "D" => {
            push_constant(code, &Constant::Double(f64::from(delta)), "D");
            code.op(op::DADD);
        }
        "F" => {
            push_constant(code, &Constant::Float(delta as f32), "F");
            code.op(op::FADD);
        }
        _ => {
            code.push_int(delta);
            code.op(op::IADD);
            match descriptor {
                "S" => code.op(op::I2S),
                "B" => code.op(op::I2B),
                "C" => code.op(op::I2C),
                _ => {}
            }
        }
    }
}

/// `p.x++` on a public instance field of a Java class (`java.awt.Point.x`, row 15r44a1b): kotlinc reads and writes
/// the field itself, with `getfield` and `putfield` on the receiver and no accessor. The postfix form keeps the old
/// value in a temporary, the prefix form reads again after the write, as the accessor form does (`increment_member`).
/// Derived from kotlinc output (probe `a1c`: a statement is `aload_0; getfield; istore_1; aload_0; iload_1; iconst_1;
/// iadd; putfield`). Only a local or `this` receiver is lowered: any other needs a temporary, not measured.
#[allow(clippy::too_many_arguments)]
pub(super) fn increment_java_field<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    class: &ClassId,
    receiver: &Expr<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
) -> Result<String, String> {
    if !matches!(receiver, Expr::This { .. } | Expr::GetLocal { .. }) {
        return Err(format!(
            "{}: increment of this property is not lowered yet (row 15r44a1b)",
            symbol.name
        ));
    }
    let descriptor = descriptor(&symbol.ty)?;
    if !is_numeric_primitive(&descriptor) {
        return Err(format!(
            "{}: increment of this property is not lowered yet (row 15r44e)",
            symbol.name
        ));
    }
    let owner = jvm_name(
        &receiver_class(receiver)
            .unwrap_or_else(|| class.clone())
            .internal_name(),
    );
    let name = symbol.name.clone();
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let saved = code.save_slots();
    let read = |code: &mut Code<'a>, facades: &Module<'a>| -> Result<(), String> {
        expression(code, facades, receiver)?;
        code.insn(Insn::Field(
            op::GETFIELD,
            owner.clone(),
            name.clone(),
            descriptor.clone(),
        ));
        Ok(())
    };
    let write = |code: &mut Code<'a>| {
        code.insn(Insn::Field(
            op::PUTFIELD,
            owner.clone(),
            name.clone(),
            descriptor.clone(),
        ));
    };
    if prefix {
        expression(code, facades, receiver)?;
        read(code, facades)?;
        add_increment(code, &descriptor, delta);
        write(code);
        read(code, facades)?;
        code.free_temporaries(saved);
        return Ok(descriptor);
    }
    read(code, facades)?;
    let temporary = code.temporary(&descriptor);
    code.store(&descriptor, temporary);
    expression(code, facades, receiver)?;
    code.load(&descriptor, temporary);
    add_increment(code, &descriptor, delta);
    write(code);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&descriptor, temporary);
    code.free_temporaries(saved);
    Ok(descriptor)
}

/// `o.n++`, `this.n++`, `n++` in a member of its class, on a property of a class (row 15r44a). Inside
/// the class, a final property with a default getter is read from its field, and one with a default
/// setter is written to it. Otherwise the getter and setter are called on the receiver (`invokevirtual`),
/// as kotlinc does from other classes and for an open property. The postfix form keeps the old value in a
/// temporary (`R; getfield; istore tmp; R; iload tmp; +d; putfield`); the prefix form writes first and
/// reads again (`R; R; getfield; +d; putfield; R; getfield`), a statement pops that final read. Derived from
/// kotlinc output (probes `mem`, `inst`, `objc`, `cself`, `open`, `longp`, `setter`).
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:visitSetField
#[allow(clippy::too_many_arguments)]
pub(super) fn increment_member<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    receiver: &Expr<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
    tail: bool,
) -> Result<String, String> {
    let refused = |row: &str| {
        format!(
            "{}: increment of this property is not lowered yet (row {row})",
            symbol.name
        )
    };
    let Owner::Class(owner) = &symbol.owner else {
        return Err(refused("15r44a1b"));
    };
    // A public instance field of a Java class (`p.x` of `java.awt.Point`) is read and written with `getfield` and
    // `putfield` on the receiver, with no accessor.
    if symbol.origin == Origin::Java && symbol.java_field && !symbol.is_static {
        return increment_java_field(
            code, facades, symbol, owner, receiver, function, prefix, discarded,
        );
    }
    let Origin::Source { .. } = symbol.origin else {
        return Err(refused("15r44a1b"));
    };
    let owner_name = owner.internal_name();
    let descriptor = descriptor(&symbol.ty)?;
    if !is_numeric_primitive(&descriptor) {
        return Err(refused("15r44e"));
    }
    // The receiver of an inline lambda with a receiver (`apply { k++ }`) inside an object or a companion is the object's
    // own `this`, copied with a `checkcast` (row 15r44c8b1, `is_own_class_this` in `expand_call.rs`): the increment
    // itself is the same as in a class.
    // The lambda receiver's tail of an object's field takes no temporary only when the lambda returns `Unit` (`apply
    // { k++ }`); a `run` or a `with` on another result keeps the old value in one, which is discarded. A companion's
    // field is an accessor call, which keeps the temporary at any tail, as a member's does (derived from kotlinc output,
    // probes `o1`, `v3`, `v5`, `objinc15r44c8b1` of row 15r44c8b1).
    let tail = if super::set_source_property::is_own_lambda_receiver(code, receiver) {
        tail && code.inline_tail_unit && facades.companion_of(&owner_name).is_none()
    } else {
        tail
    };
    // A companion's `var` lives in a static field of its outer class (rows 15r44a5, 15r44a5g, 15r44a5i).
    if let Some((outer, _)) = facades.companion_of(&owner_name) {
        return increment_companion(
            code,
            facades,
            symbol,
            &owner_name,
            &outer,
            receiver,
            function,
            prefix,
            discarded,
            tail,
            None,
        );
    }
    // The own code of an object reads and writes its static field (`increment_object`).
    // An object's `@JvmField` var incremented in an expansion of a user inline function is not lowered yet: kotlinc
    // drops the postfix temporary there and reads the inlined `this` with no `INSTANCE` pop (derived from kotlinc
    // output, probe `a1`: `use()` calling `bump()`; `main` calling `O.bump()`). Row 15r44a5g1b1a1.
    if code.user_inline_depth > 0 && is_object_class(&owner_name) && is_jvm_field(symbol) {
        return Err(refused("15r44a5g1b1a1"));
    }
    // A public inline function's own method is the same as the object's other methods (derived from kotlinc output,
    // probe `a1`: `n++; --n` in `inline fun bump()` is `getstatic n; ...; putstatic n` with no `INSTANCE` read).
    if is_object_class(&owner_name)
        && code.this_class.as_deref() == Some(owner_name.as_str())
        && !code.foreign_this
    {
        return increment_object(
            code,
            symbol,
            receiver,
            &owner_name,
            &descriptor,
            function,
            prefix,
            discarded,
            tail,
        );
    }
    // A delegated property has no field: its getter and setter (the delegate calls) are called.
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    let has_field = !owner_is_interface(facades, owner)
        && !delegated
        && (symbol.constructor_parameter.is_some()
            || !symbol.declaration.is_some_and(|declaration| {
                declaration.getter.is_some() && declaration.initializer.is_none()
            }));
    if symbol.is_lateinit || (!has_field && !delegated) {
        return Err(refused("15r44a1"));
    }
    // The receiver is a `this` of the current class, a local, or an object; any other receiver needs a
    // temporary, as kotlinc makes one (row 15r44a2).
    // The receiver of an inline lambda with a receiver (`apply { k++ }`, `run { this.k++ }`) inside the class is loaded
    // from its slot, as an assignment to it is (`load_setter_receiver`), and its field is read and written with
    // `getfield` and `putfield` (row 15r44c8b).
    let own_class_this = matches!(
        receiver,
        Expr::This { target: kt_front::fir::ThisTarget::Class(class), .. }
            if code.this_class.as_deref() == Some(class.internal_name().as_str())
    );
    let lambda_this = matches!(
        receiver,
        Expr::This {
            target: kt_front::fir::ThisTarget::Receiver(_),
            ..
        }
    ) && code.this_class.as_deref() == Some(owner_name.as_str());
    let own_this = (own_class_this || lambda_this) && !code.foreign_this;
    // A call or a property read as the receiver is evaluated once into a temporary, which every access loads
    // (`make().n++`: `invokestatic make; astore; aload; getN; istore; aload; iload; +1; setN`, derived from kotlinc
    // output, probe `r2a`). A safe call's receiver is a null test, not lowered yet (row 15r44a2).
    // The outer `this` of an inner class is read again for each access (`aload_0; getfield this$0`), no temporary
    // (derived from kotlinc output, probe `r2c`).
    let temp_receiver = match receiver {
        Expr::This { .. } | Expr::GetLocal { .. } => false,
        Expr::Object {
            companion_of: None, ..
        } => false,
        // An enum entry is a static field read; kotlinc copies it to a temporary too (derived from kotlinc output,
        // probe `b1a`: `E.A.code++` is `getstatic A; astore_0; aload_0; getfield code; ...`).
        Expr::Call { safe: false, .. }
        | Expr::GetProperty { safe: false, .. }
        | Expr::EnumEntry { .. } => true,
        _ => return Err(refused("15r44a2")),
    };
    // Inside the class, only a final property is read and written through its field; a custom getter
    // is called (`getN`) and a custom setter is called (`setN`), as kotlinc does.
    let final_here = own_this
        && owner_name.as_str() == code.this_class.as_deref().unwrap_or_default()
        && symbol.modality == kt_front::symbols::Modality::Final;
    // A private property has no accessor to call from another value, so it is only reached in its class.
    // A private one with a custom getter is not lowered yet (row 15r44a1).
    let private = symbol.visibility == kt_front::symbols::Visibility::Private;
    // A private field of another class (an inner class's `calls++` on its outer class's `private var`) is
    // read and written through the owner's static accessors `access$getCalls$p` and `access$setCalls$p`,
    // as kotlinc does (derived from kotlinc output, fixture inner15u35l).
    let private_accessors = private && !final_here && !is_object_class(&owner_name);
    // A private `var` of another class with a custom getter or setter is read and written through the owner's
    // `access$getX` and `access$setX` (derived from kotlinc output, probe `pf7` of row 15h246d2); inside its own class it is
    // not lowered yet.
    if private && !private_accessors && (has_custom_getter(symbol) || !final_here) {
        return Err(refused("15r44a1"));
    }
    // A value of the class read through another variable of it is a field read too (not lowered yet).
    if let Expr::GetLocal { .. } = receiver
        && matches!(receiver.ty(), Type::Class { id, .. } if id.internal_name() == owner_name)
        && code.this_class.as_deref() == Some(owner_name.as_str())
    {
        return Err(refused("15r44a1"));
    }
    // A `@JvmField` property is a public field with no accessors: any code reads and writes it with `getfield` and
    // `putfield` on the receiver (derived from kotlinc output, probe `f`: `c.limit++` is `getfield; ... putfield`).
    let jvm_field = is_jvm_field(symbol);
    // A `@JvmField` var of an object is a static field: from other code the receiver is evaluated and popped before each
    // access, and the access is `getstatic`/`putstatic` (derived from kotlinc output, probe `g`: `O.n++` is
    // `getstatic n; istore; getstatic INSTANCE; pop; iload; iconst_1; iadd; putstatic n`, `++O.n` is `getstatic INSTANCE;
    // pop; getstatic n; iconst_1; iadd; putstatic n; getstatic n`).
    let object_jvm = jvm_field && is_object_class(&owner_name);
    if object_jvm && code.this_class.as_deref() == Some(owner_name.as_str()) {
        return Err(refused("15r44a5g1b1a"));
    }
    let read_field = (final_here || jvm_field) && has_field && !has_custom_getter(symbol);
    let write_field = (final_here || jvm_field) && has_field && !has_custom_setter(symbol);
    // A private setter is called without virtual dispatch (`invokespecial`), as the assignment path does.
    let private_call = private || private_setter(symbol);
    // The accessors are called on the receiver's class, which may be a subclass of the declaring class.
    let accessor_owner =
        receiver_class(receiver).map_or_else(|| owner_name.clone(), |class| class.internal_name());
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let name = symbol.name.clone();
    // The receiver's temporary is taken before the value's, and freed with it (as `increment_local`).
    let saved = code.save_slots();
    let receiver_temp = if temp_receiver {
        expression(code, facades, receiver)?;
        let receiver_descriptor = self::descriptor(&receiver.ty())?;
        let slot = code.temporary(&receiver_descriptor);
        code.store(&receiver_descriptor, slot);
        Some((receiver_descriptor, slot))
    } else {
        None
    };
    let load_receiver = |code: &mut Code<'a>, facades: &Module<'a>| -> Result<(), String> {
        if object_jvm {
            let pushed = expression(code, facades, receiver)?;
            discard(code, &pushed);
            return Ok(());
        }
        match &receiver_temp {
            Some((receiver_descriptor, slot)) => code.load(receiver_descriptor, *slot),
            None => {
                expression(code, facades, receiver)?;
            }
        }
        Ok(())
    };
    let read = |code: &mut Code<'a>, facades: &Module<'a>| -> Result<(), String> {
        if !object_jvm {
            load_receiver(code, facades)?;
        }
        if object_jvm {
            code.insn(Insn::Field(
                op::GETSTATIC,
                owner_name.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else if private_accessors && has_custom_getter(symbol) {
            // The owner's `access$getX` calls the private getter `getX` with `invokespecial` (see the plain read above).
            let getter = crate::mangle::getter_name(&symbol.name, &symbol.ty);
            facades.request_member_at(
                &owner_name,
                crate::access::Synthetic::Call {
                    name: getter.clone(),
                    descriptor: format!("(){descriptor}"),
                    names: Vec::new(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                owner_name.clone(),
                crate::access::call_accessor(&getter),
                format!("(L{owner_name};){descriptor}"),
                false,
            ));
        } else if private_accessors {
            facades.request_member_at(
                &owner_name,
                crate::access::Synthetic::Field {
                    field: name.clone(),
                    descriptor: descriptor.clone(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                owner_name.clone(),
                crate::access::field_accessor(&name),
                format!("(L{owner_name};){descriptor}"),
                false,
            ));
        } else if read_field {
            code.insn(Insn::Field(
                op::GETFIELD,
                owner_name.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                accessor_owner.clone(),
                getter_name(&name),
                format!("(){descriptor}"),
                false,
            ));
        }
        Ok(())
    };
    // The owner's setter accessor of a private `var` of another class: `access$setX(LOwner;D)V` for a custom setter (it
    // calls the private setter with `invokespecial`), `access$setX$p` for a plain field.
    let request_setter = |code: &mut Code<'a>, facades: &Module<'a>| {
        let member = if has_custom_setter(symbol) {
            crate::access::Synthetic::Call {
                name: setter_name(&name),
                descriptor: format!("({descriptor})V"),
                names: vec![super::set_source_property::setter_value_name(symbol)],
            }
        } else {
            crate::access::Synthetic::FieldSet {
                field: name.clone(),
                descriptor: descriptor.clone(),
            }
        };
        facades.request_member_at(
            &owner_name,
            member,
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
    };
    let write = |code: &mut Code<'a>| {
        if private_accessors {
            request_setter(code, facades);
            let accessor = if has_custom_setter(symbol) {
                crate::access::call_accessor(&setter_name(&name))
            } else {
                crate::access::field_setter_accessor(&name)
            };
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                owner_name.clone(),
                accessor,
                format!("(L{owner_name};{descriptor})V"),
                false,
            ));
        } else if object_jvm {
            code.insn(Insn::Field(
                op::PUTSTATIC,
                owner_name.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else if write_field {
            code.insn(Insn::Field(
                op::PUTFIELD,
                owner_name.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else if private_call {
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                owner_name.clone(),
                setter_name(&name),
                format!("({descriptor})V"),
                false,
            ));
        } else {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                accessor_owner.clone(),
                setter_name(&name),
                format!("({descriptor})V"),
                false,
            ));
        }
    };
    if prefix {
        // `++x` is `x = x + 1` with the setter outermost, so kotlinc's lowering requests the setter `access$setX$p`
        // before the getter `access$getX$p`; the postfix form reads first (derived from kotlinc output, probes `pe1`,
        // `pe3` and `pe2` of row 15h246d: `return ++count` and `--count` list `access$setCount$p` first, `count++` the
        // getter first).
        if private_accessors {
            request_setter(code, facades);
        }
        load_receiver(code, facades)?;
        read(code, facades)?;
        add_increment(code, &descriptor, delta);
        write(code);
        read(code, facades)?;
        code.free_temporaries(saved);
        return Ok(descriptor);
    }
    // The old value is kept in a temporary, which the increment reads back. The temporary's slot is free
    // after its last load, as in `increment_local`.
    read(code, facades)?;
    let temporary = code.temporary(&descriptor);
    code.store(&descriptor, temporary);
    load_receiver(code, facades)?;
    code.load(&descriptor, temporary);
    add_increment(code, &descriptor, delta);
    write(code);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&descriptor, temporary);
    code.free_temporaries(saved);
    Ok(descriptor)
}

/// `Owner.n++` and `n++` on a `var` of a companion (row 15r44a5). The backing field is a static field of
/// the outer class, so: in the outer class's own code it is read and written with `getstatic` and `putstatic`
/// and the companion is not loaded; a private field of the companion is read and written through the outer
/// class's static accessors `access$getN$cp` and `access$setN$cp` (the companion is not loaded either); any
/// other access calls the companion's `getN` and `setN` on its receiver (`getstatic Owner.Companion` from
/// outside, `this` inside the companion). The postfix form keeps the old value in a temporary, the prefix
/// form writes first and reads again, as `increment_member` does. Derived from kotlinc output (probes `p4`,
/// `p3`: `Outer.n++` is `getstatic Companion; getN; istore; getstatic Companion; iload; iconst_1; iadd; setN`;
/// `created++` in the companion is `invokestatic access$getCreated$cp; istore; iload; iconst_1; iadd;
/// invokestatic access$setCreated$cp`).
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:visitSetField
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/MoveCompanionObjectFieldsLowering.kt:MoveOrCopyCompanionObjectFieldsLowering.handle
#[allow(clippy::too_many_arguments)]
pub(super) fn increment_companion<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    companion: &str,
    outer: &str,
    receiver: &Expr<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
    tail: bool,
    user: Option<&Rc<FunctionSymbol<'a>>>,
) -> Result<String, String> {
    let refused = |row: &str| {
        format!(
            "{}: increment of this property is not lowered yet (row {row})",
            symbol.name
        )
    };
    let Origin::Source { .. } = symbol.origin else {
        return Err(refused("15r44a5i"));
    };
    if (symbol.is_lateinit && user.is_none())
        || symbol.declaration.is_some_and(|d| d.delegate.is_some())
    {
        return Err(refused("15r44a5i"));
    }
    let receiver_ok = matches!(
        receiver,
        Expr::This { .. } | Expr::Object { .. } | Expr::GetLocal { .. }
    );
    // A call or a property read as the receiver (`make().n++`, `h.c.n++`) is a value that kotlinc evaluates once,
    // before the access (row 15r44a5g). A safe call's receiver is a null test, not lowered yet (row 15r44a2a).
    let value_receiver = match receiver {
        Expr::Call { safe, .. } | Expr::GetProperty { safe, .. } => {
            if *safe {
                return Err(refused("15r44a2a"));
            }
            true
        }
        _ => false,
    };
    if !receiver_ok && !value_receiver {
        return Err(refused("15r44a5g"));
    }
    let descriptor = descriptor(&symbol.ty)?;
    let name = symbol.name.clone();
    let private = symbol.visibility == kt_front::symbols::Visibility::Private;
    // Where the field is: the outer class's own code reads it directly; a private field of the companion
    // goes through the accessors; any other access goes through the companion's accessors.
    // A `@JvmField` companion property is a public static field of the outer class, read and written from anywhere.
    let jvm_field = is_jvm_field(symbol);
    // A `@JvmField` companion property used from other code takes its prefix form with the receiver popped first,
    // as the postfix one does (derived from kotlinc output, probes `h1`, `h2`; row 15r44a5h).
    let in_companion = code.this_class.as_deref() == Some(companion);
    // The companion of an interface owns its field: its own code reads and writes it directly, on the companion
    // (derived from kotlinc output, probe `e`-based fixture `compiface15r44a5e`: `n++` is `getstatic I$Companion.n`).
    let interface_outer = facades.is_interface(outer);
    let direct =
        code.owner == outer && !interface_outer || jvm_field || interface_outer && in_companion;
    let field_owner = if interface_outer {
        companion.to_owned()
    } else {
        outer.to_owned()
    };
    let through_accessors = !direct && private;
    // A custom setter of a private `var`, or of a `private set` with a body, is called instead of the field: from the
    // companion with `invokespecial` on `this`, after the receiver, as its stores are (derived from kotlinc output,
    // probes `a` and `d` of row 15r44a5a1: `n++` is `access$getN$cp; istore_1; aload_0; iload_1; iconst_1; iadd;
    // invokespecial setN`). From other code it is not lowered yet (row 15r44a5a2).
    let private_custom = has_custom_setter(symbol) && (private || private_setter(symbol));
    // A tail form of it (the value of a block that returns `Unit`) is not measured, and neither is one from other code.
    if private_custom && (!in_companion || tail) {
        return Err(refused("15r44a5a2"));
    }
    // A value receiver is evaluated and popped before the access when the access takes no receiver: the outer class's
    // own `getstatic`, or a `@JvmField` field used from other code. Derived from kotlinc output (probes `g2`, `g3`,
    // `g8`, `h1`, `h2`): `make().raw++` is `invokestatic make; pop; getstatic raw; istore; ...`. From outside the companion
    // or inside it, the value goes to a temporary that the accessors load (probes `g1`, `g3`: `invokestatic make;
    // astore; aload; getN; istore; aload; iload; iconst_1; iadd; setN`). Other shapes are not measured (row 15r44a5g1).
    // Inside the companion, a `@JvmField` var and a companion of an interface are read and written directly, so the
    // receiver is evaluated and popped first too (derived from kotlinc output, probes `b` and `c`: `make().raw++` in
    // the companion is `invokestatic make; pop; getstatic raw; istore; ...; putstatic raw`, and so is `make().n++` in
    // the companion of `interface I`, with `getstatic`/`putstatic` on `I$Companion`).
    let pop_first = value_receiver
        && (code.owner == outer && !interface_outer
            || jvm_field && code.owner != outer && !in_companion
            || (jvm_field || interface_outer) && in_companion
            || through_accessors);
    // A `private set` var inside the companion has no setter method: the receiver is read once, and the store
    // (`access$setN$cp`) takes none. The postfix form therefore evaluates the receiver directly and keeps a gap slot
    // for the temporary that kotlinc drops (`receiver_inline`). The prefix form stores it, because it reads again.
    // Derived from kotlinc output (probes `a`, `d`, with `-Xno-optimize` for the slots: `make().n++` is
    // `invokestatic make; astore_1; aload_1; getN; istore_2; aload_1; pop; iload_2; iconst_1; iadd; access$setN$cp`,
    // which the optimizer reduces to `invokestatic make; getN; istore_1; ...` when slot 1 is unused).
    let private_set = private_setter(symbol) && !has_custom_setter(symbol);
    let receiver_inline = value_receiver
        && private_set
        && !pop_first
        && !through_accessors
        && !interface_outer
        && !prefix
        && !tail;
    let temp_receiver =
        value_receiver && !pop_first && !direct && !through_accessors && !receiver_inline;
    if value_receiver && !pop_first && !temp_receiver && !receiver_inline {
        return Err(refused("15r44a5g1"));
    }
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    // A class-typed property steps through its own `inc` or `dec` member, called on the value and stored back (row
    // 15r44a5i1; derived from kotlinc output, probe `i1`: `getN; astore; getstatic Companion; aload; invokevirtual
    // Num.inc; setN`). The member's owner is the value's class.
    let user_call = user.map(|function| {
        let class = match &function.owner {
            Owner::Class(class) => class.internal_name(),
            _ => String::new(),
        };
        let method = function
            .jvm_name
            .clone()
            .unwrap_or_else(|| function.name.clone());
        (class, method)
    });
    let bump = |code: &mut Code<'a>| match &user_call {
        Some((class, method)) => {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                class.clone(),
                method.clone(),
                format!("(){descriptor}"),
                false,
            ));
        }
        None => add_increment(code, &descriptor, delta),
    };
    let saved = code.save_slots();
    if pop_first {
        expression(code, facades, receiver)?;
        code.op(op::POP);
        // kotlinc keeps a slot for the receiver's temporary, unused, so the value's temporary is the next one
        // (derived from kotlinc output, probe `g2`: `make().raw++` in `main` stores its old value in `istore_1`).
        // A private companion `var` read through its accessors has no field access that uses the slot, so it is a gap
        // that `drop_unused_gaps` drops (probe `g`: `make().n++` is `invokestatic make; pop; access$getN$cp; istore_1`).
        if through_accessors {
            code.reserve_gap();
        } else {
            let receiver_descriptor = self::descriptor(&receiver.ty())?;
            let _receiver_slot = code.temporary(&receiver_descriptor);
        }
    }
    // The temporary of a value receiver is taken before the value's, and freed with it (as `increment_member`).
    let receiver_temp = if temp_receiver {
        expression(code, facades, receiver)?;
        let receiver_descriptor = self::descriptor(&receiver.ty())?;
        let slot = code.temporary(&receiver_descriptor);
        code.store(&receiver_descriptor, slot);
        Some((receiver_descriptor, slot))
    } else {
        None
    };
    // The receiver of a `@JvmField` companion property is evaluated and popped where a receiver would load
    // (derived from kotlinc output: `Outer.raw++` is `getstatic raw; istore; getstatic Companion; pop; iload; ...`).
    let load_receiver = |code: &mut Code<'a>, facades: &Module<'a>| -> Result<(), String> {
        if let Some((receiver_descriptor, slot)) = &receiver_temp {
            code.load(receiver_descriptor, *slot);
        } else if pop_first {
            // The value was evaluated and popped before the access.
        } else if jvm_field && code.owner != outer && !in_companion {
            expression(code, facades, receiver)?;
            code.op(op::POP);
        } else if !direct && !through_accessors {
            expression(code, facades, receiver)?;
        }
        Ok(())
    };
    let read = |code: &mut Code<'a>, facades: &Module<'a>| -> Result<(), String> {
        if !jvm_field {
            load_receiver(code, facades)?;
        }
        if direct {
            code.insn(Insn::Field(
                op::GETSTATIC,
                field_owner.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else if through_accessors {
            facades.request_member_at(
                outer,
                crate::access::Synthetic::CompanionField {
                    field: name.clone(),
                    descriptor: descriptor.clone(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                outer.to_owned(),
                crate::access::companion_field_accessor(&name),
                format!("(){descriptor}"),
                false,
            ));
        } else {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                companion.to_owned(),
                module_accessor(symbol, getter_name(&name), facades),
                format!("(){descriptor}"),
                false,
            ));
        }
        // A private `lateinit` field is checked at each read (probe `priv2`: `access$getN$cp; dup; ifnonnull`). A public
        // one is read through its getter, which checks it.
        if symbol.is_lateinit && private {
            lateinit_read_check(code, &name);
        }
        Ok(())
    };
    // A `private set` has no setter method: the companion stores through the outer class's `access$setX$cp`
    // with no receiver (derived from kotlinc output, probe `a`: `p++` is `aload_0; getP; istore; iload; iconst_1;
    // iadd; invokestatic access$setP$cp`), while it reads with `getP`.
    let write = |code: &mut Code<'a>, facades: &Module<'a>| {
        if direct {
            code.insn(Insn::Field(
                op::PUTSTATIC,
                field_owner.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else if private_custom {
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                companion.to_owned(),
                module_setter_accessor(symbol, setter_name(&name), facades),
                format!("({descriptor})V"),
                false,
            ));
        } else if through_accessors || private_set {
            facades.request_member_at(
                outer,
                crate::access::Synthetic::CompanionFieldSet {
                    field: name.clone(),
                    descriptor: descriptor.clone(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                outer.to_owned(),
                crate::access::companion_field_setter_accessor(&name),
                format!("({descriptor})V"),
                false,
            ));
        } else {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                companion.to_owned(),
                module_setter_accessor(symbol, setter_name(&name), facades),
                format!("({descriptor})V"),
                false,
            ));
        }
    };
    if prefix || tail {
        // The store of a `private set` takes no receiver, so only the read loads it (the first load is for the store).
        if private_custom {
            expression(code, facades, receiver)?;
        } else if !private_set {
            load_receiver(code, facades)?;
        }
        read(code, facades)?;
        bump(code);
        write(code, facades);
        if tail {
            code.free_temporaries(saved);
            return Ok("V".to_owned());
        }
        read(code, facades)?;
        code.free_temporaries(saved);
        return Ok(descriptor);
    }
    // The old value is kept in a temporary, which the increment reads back (as `increment_member`). A receiver
    // that is read once keeps a gap slot first, which `drop_unused_gaps` drops when nothing uses it.
    if receiver_inline {
        code.reserve_gap();
    }
    read(code, facades)?;
    let temporary = code.temporary(&descriptor);
    code.store(&descriptor, temporary);
    if private_custom {
        expression(code, facades, receiver)?;
    } else if !private_set {
        load_receiver(code, facades)?;
    }
    code.load(&descriptor, temporary);
    bump(code);
    write(code, facades);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&descriptor, temporary);
    code.free_temporaries(saved);
    Ok(descriptor)
}

/// `++`/`--` of a `lateinit` companion `var`, or of a companion `var` without an initializer that an `init` block
/// assigns (row 15r44a5i1b), of a class type whose own `inc` or `dec` member returns the class (row 15r44a5i1): the
/// companion's accessors read and store the value, and the member is called on it (`increment_companion` with the user
/// member). Returns `None` for other targets. Derived from kotlinc output, probes `i1` (`lateinit`) and `privinc`,
/// `pubinc` (init-assigned: the same shape, and no null check, since the field is not `lateinit`).
pub(super) fn increment_lateinit_companion<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    target: &Expr<'a>,
    function: &Rc<FunctionSymbol<'a>>,
    prefix: bool,
    discarded: bool,
    tail: bool,
) -> Option<Result<String, String>> {
    let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(receiver),
        extension: None,
        safe: false,
        ..
    } = target
    else {
        return None;
    };
    // A companion `var` with no initializer and no accessors of its own: an `init` block assigns it.
    let init_assigned = symbol.declaration.is_some_and(|d| {
        d.initializer.is_none() && d.delegate.is_none() && d.getter.is_none() && d.setter.is_none()
    });
    if !(symbol.is_lateinit || init_assigned)
        || !symbol.is_var
        || !matches!(symbol.origin, Origin::Source { .. })
    {
        return None;
    }
    let Owner::Class(owner) = &symbol.owner else {
        return None;
    };
    let owner_name = owner.internal_name();
    let (outer, _) = facades.companion_of(&owner_name)?;
    let descriptor = self::descriptor(&symbol.ty).ok()?;
    if is_numeric_primitive(&descriptor) || !descriptor.starts_with('L') {
        return None;
    }
    let refused = || {
        Some(Err(format!(
            "{}: increment of this property is not lowered yet (row 15r44a5i)",
            symbol.name
        )))
    };
    // The member must be the value's own `inc` or `dec`: no parameters, no receiver, a source member returning the class.
    let Owner::Class(member_class) = &function.owner else {
        return refused();
    };
    if member_class.internal_name() != descriptor[1..descriptor.len() - 1]
        || !function.params.is_empty()
        || function.receiver.is_some()
        || !matches!(function.origin, Origin::Source { .. })
        || self::descriptor(&function.return_type).ok().as_deref() != Some(descriptor.as_str())
    {
        return refused();
    }
    Some(increment_companion(
        code,
        facades,
        symbol,
        &owner_name,
        &outer,
        receiver,
        &function.name,
        prefix,
        discarded,
        tail,
        Some(function),
    ))
}

/// `n++`, `++n`, `n += 1` in an object's own code on its property (row 15r44a1, sweep `s23`). The backing
/// field of an object's property is static, so the object's own code reads and writes it with `getstatic`
/// and `putstatic`, and loads no receiver: the object's own `this` is discarded with no code
/// (`object_field_receiver`). The postfix form keeps the old value in a temporary; a statement ends at
/// the `putstatic`. Derived from kotlinc output (probe `objinc`: `fun next() = ++n` is `getstatic; iconst_1;
/// iadd; putstatic; getstatic`; `n++` as a statement is `getstatic; istore tmp; iload tmp; iconst_1; iadd;
/// putstatic`). Custom accessors and delegates of an object's property are not lowered yet (row 15r44a1a).
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmPropertiesLowering.kt:patchReceiver
#[allow(clippy::too_many_arguments)]
pub(super) fn increment_object<'a>(
    code: &mut Code<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    receiver: &Expr<'a>,
    owner_name: &str,
    descriptor: &str,
    function: &str,
    prefix: bool,
    discarded: bool,
    tail: bool,
) -> Result<String, String> {
    let refused = |row: &str| {
        format!(
            "{}: increment of this property is not lowered yet (row {row})",
            symbol.name
        )
    };
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    if delegated || has_custom_getter(symbol) || has_custom_setter(symbol) {
        return Err(refused("15r44a1a"));
    }
    // Only the object's own `this` (or its implicit receiver) has no code, as `object_field_receiver` needs.
    let own = super::set_source_property::is_own_lambda_receiver(code, receiver)
        || match receiver {
            Expr::This {
                target: kt_front::fir::ThisTarget::Class(class),
                ..
            }
            | Expr::Object {
                class,
                implicit: true,
                companion_of: None,
                ..
            } => class.internal_name() == owner_name,
            _ => false,
        };
    if !own || code.this_slot.is_none() || code.foreign_this {
        return Err(refused("15r44a2"));
    }
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let name = symbol.name.clone();
    let owner = owner_name.to_owned();
    let get = |code: &mut Code<'a>| {
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner.clone(),
            name.clone(),
            descriptor.to_owned(),
        ));
    };
    let put = |code: &mut Code<'a>| {
        code.insn(Insn::Field(
            op::PUTSTATIC,
            owner.clone(),
            name.clone(),
            descriptor.to_owned(),
        ));
    };
    if prefix || tail {
        get(code);
        add_increment(code, descriptor, delta);
        put(code);
        if tail {
            return Ok("V".to_owned());
        }
        get(code);
        return Ok(descriptor.to_owned());
    }
    // The old value is kept in a temporary, which the increment reads back (as `increment_member`).
    let saved = code.save_slots();
    get(code);
    let temporary = code.temporary(descriptor);
    code.store(descriptor, temporary);
    code.load(descriptor, temporary);
    add_increment(code, descriptor, delta);
    put(code);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(descriptor, temporary);
    code.free_temporaries(saved);
    Ok(descriptor.to_owned())
}

/// `count++` and the like on a top-level `var` of a file (rows 15r19q3, 15r44a). In its own facade the
/// field is accessed directly (`getstatic`, `putstatic`). From another class of the file, a private one
/// goes through the facade's synthetic accessors (`access$getCount$p`), and a public one through its
/// getter and setter (`getTotal`, `setTotal`). The postfix form stores the old value in a temporary
/// (`tmp = count; count = tmp + 1; tmp`), and a statement loads nothing after the store. The prefix form is
/// `count = count + 1; count`, and a statement pops the final read. The setter is requested before the
/// getter for the prefix form, the getter before the setter for the postfix form, as the visits of
/// `SyntheticAccessorLowering.kt` request them (`SyntheticAccessorTransformer.visitSetField` before its
/// children, `visitGetField` on the read).
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:visitSetField
pub(super) fn increment_package<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
    tail: bool,
) -> Result<String, String> {
    let refused = |row: &str| {
        format!(
            "{}: increment of this property is not lowered yet (row {row})",
            symbol.name
        )
    };
    let Owner::Package { .. } = &symbol.owner else {
        return Err(refused("15r44a1"));
    };
    let Origin::Source { file } = symbol.origin else {
        return Err(refused("15r44a1"));
    };
    let descriptor = descriptor(&symbol.ty)?;
    if !is_numeric_primitive(&descriptor) {
        return Err(refused("15r44e"));
    }
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    // A top-level `var` of another file is read and written through its facade's accessors, as kotlinc does
    // (`direct` is false): `getTotal`, `setTotal` (derived from kotlinc output, probe `m3`, row 15r44a3).
    if symbol.is_lateinit
        || has_custom_getter(symbol)
        || has_custom_setter(symbol)
        || !matches!(
            symbol.visibility,
            kt_front::symbols::Visibility::Public | kt_front::symbols::Visibility::Private
        )
    {
        return Err(refused("15r44a1"));
    }
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
        .clone();
    let private = symbol.visibility == kt_front::symbols::Visibility::Private;
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let direct = code.owner == facade;
    // A delegated property has no field. Its own facade calls `getX`/`setX` directly, as a private or a public
    // one (derived from kotlinc output, probes `own`, `priv`: `invokestatic getCount; istore; iload; iconst_1;
    // iadd; invokestatic setCount`). From another class of its file a private one goes through the facade's
    // `access$getX` and `access$setX`, which call its private `getX`/`setX` (probe `p1`: `bump` is
    // `access$getCount; istore; iload; iconst_1; iadd; access$setCount`). A public one is called as
    // `MainKt.getCount` and `MainKt.setCount` (probe `pub`: `Holder.bump` is `invokestatic MainKt.getCount`).
    let via_accessor = delegated && !direct && private;
    let name = symbol.name.clone();
    let request_getter = |code: &Code<'a>, facades: &Module<'a>| {
        if via_accessor {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticCall {
                    name: getter_name(&name),
                    descriptor: format!("(){descriptor}"),
                    names: Vec::new(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
        } else if !delegated && !direct && private {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticField {
                    field: name.clone(),
                    descriptor: descriptor.clone(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
        }
    };
    let request_setter = |code: &Code<'a>, facades: &Module<'a>| {
        if via_accessor {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticCall {
                    name: setter_name(&name),
                    descriptor: format!("({descriptor})V"),
                    names: vec!["<set-?>".to_owned()],
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
        } else if !delegated && !direct && private {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticFieldSet {
                    field: name.clone(),
                    descriptor: descriptor.clone(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
        }
    };
    // A postfix statement inside an inlined lambda is lowered as a prefix one with no value (`getstatic; iconst_1;
    // iadd; putstatic`), as `increment_local` does (derived from kotlinc output, probe `p1` of row 15u48baabb).
    // A plain statement in a function keeps its temporary.
    let statement_in_lambda = discarded && !prefix && code.inline_lambda_depth > 0;
    if prefix || tail || statement_in_lambda {
        request_setter(code, facades);
    }
    // A `@JvmField` var is a public static field of its file's facade, read and written with `getstatic` and
    // `putstatic` from any file (derived from kotlinc output, probe `i` of row 15r44a5g1b1: `top++` in another file).
    let jvm_field = is_jvm_field(symbol);
    let read = |code: &mut Code<'a>, facades: &Module<'a>| {
        request_getter(code, facades);
        if (direct || jvm_field) && !delegated {
            code.insn(Insn::Field(
                op::GETSTATIC,
                facade.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else {
            let accessor = if via_accessor {
                crate::access::call_accessor(&getter_name(&name))
            } else if !delegated && !direct && private {
                crate::access::field_accessor(&name)
            } else {
                getter_name(&name)
            };
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade.clone(),
                accessor,
                format!("(){descriptor}"),
                false,
            ));
        }
    };
    let write = |code: &mut Code<'a>| {
        if (direct || jvm_field) && !delegated {
            code.insn(Insn::Field(
                op::PUTSTATIC,
                facade.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else {
            let accessor = if via_accessor {
                crate::access::call_accessor(&setter_name(&name))
            } else if !delegated && !direct && private {
                crate::access::field_setter_accessor(&name)
            } else {
                setter_name(&name)
            };
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade.clone(),
                accessor,
                format!("({descriptor})V"),
                false,
            ));
        }
    };
    if prefix || tail || statement_in_lambda {
        read(code, facades);
        add_increment(code, &descriptor, delta);
        write(code);
        if tail || statement_in_lambda {
            return Ok("V".to_owned());
        }
        read(code, facades);
        return Ok(descriptor);
    }
    // The old value is kept in a temporary, which the increment reads back. The temporary's slot is free
    // after the value is loaded, so a `println(count++)` argument takes the same slot (kotlinc's block scope).
    let saved = code.save_slots();
    read(code, facades);
    let slot = code.temporary(&descriptor);
    code.store(&descriptor, slot);
    code.load(&descriptor, slot);
    add_increment(code, &descriptor, delta);
    request_setter(code, facades);
    write(code);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&descriptor, slot);
    code.free_temporaries(saved);
    Ok(descriptor)
}

/// The name of the value parameter of an extension property's synthetic `access$setX` accessor: the setter's declared
/// parameter (`set(v)` gives `v`), or `<set-?>` for a default setter (derived from kotlinc output, probe `p10`: a private
/// `var Int.hidden` with `set(v)` is `access$setHidden(II)V` with its second local named `v`).
fn extension_setter_value_name(symbol: &kt_front::symbols::PropertySymbol<'_>) -> String {
    setter_parameter_name(symbol).unwrap_or_else(|| "<set-?>".to_owned())
}

/// `x++`, `++x`, `x--`, `--x` on an extension property (row 15r44a1a2d2c): a top-level one, or a member one of its class
/// (`var Int.c` declared in `class K`, with `this` as the dispatch receiver). The getter takes the receiver, the setter
/// takes the receiver then the value (`getCount(I)I`, `setCount(II)V`), and a delegated one has the same call sites.
/// Derived from kotlinc output, probes `p1`, `p2`, `p4`, `p7`, `p8`, `p9` (no upstream rule read). The receiver is read
/// once into a temporary unless it is a constant, `this`, or a `val` or a parameter: a call, a property, a `var` local
/// and an arithmetic receiver are copied first (`make().count++` is `invokestatic make; istore_0; iload_0; getCount;
/// istore_1; iload_0; iload_1; iconst_1; iadd; setCount`, probe `p3`; `(s + 1).count++` and `top.count++`, probe `p6`).
/// The accesses follow `increment_package`: a postfix statement keeps the old value in a temporary, a prefix writes
/// then reads back, and each access pushes the receiver again (the dispatch first). A private one of another class of
/// its file goes through the facade's `access$getX(I)I` and `access$setX(II)V`, which take `$receiver` and `<set-?>`
/// (probe `p9`).
#[allow(clippy::too_many_arguments)]
pub(super) fn increment_extension<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    dispatch: Option<&Expr<'a>>,
    receiver: &Expr<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
    tail: bool,
) -> Result<String, String> {
    let refused = |row: &str| {
        format!(
            "{}: increment of this extension property is not lowered yet (row {row})",
            symbol.name
        )
    };
    let Some(receiver_type) = symbol.receiver.as_ref() else {
        return Err(refused("15r44a1a2d2c"));
    };
    let Origin::Source { file } = symbol.origin else {
        return Err(refused("15r44a1b"));
    };
    let receiver_descriptor = descriptor(receiver_type)?;
    let descriptor = descriptor(&symbol.ty)?;
    if !is_numeric_primitive(&descriptor) {
        return Err(refused("15r44e"));
    }
    // A member extension is read through `this` of its class, as `invokevirtual` on the class; any other dispatch
    // receiver is not lowered yet.
    let member = match (dispatch, &symbol.owner) {
        (None, Owner::Package { .. }) => None,
        (
            Some(Expr::This {
                target: kt_front::fir::ThisTarget::Class(class),
                ..
            }),
            Owner::Class(_),
        ) if code.this_class.as_deref() == Some(class.internal_name().as_str())
            && !code.foreign_this =>
        {
            Some(class.internal_name())
        }
        _ => return Err(refused("15r44a1a2d2c")),
    };
    let private = symbol.visibility == kt_front::symbols::Visibility::Private;
    if !matches!(
        symbol.visibility,
        kt_front::symbols::Visibility::Public | kt_front::symbols::Visibility::Private
    ) || (member.is_some() && private)
    {
        return Err(refused("15r44a1a2d2c"));
    }
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
        .clone();
    // A private top-level extension read or written from another class of its file goes through the facade's accessors.
    let via_accessor = member.is_none() && private && code.owner != facade;
    let name = symbol.name.clone();
    let getter = getter_name(&name);
    let setter = setter_name(&name);
    let getter_descriptor = format!("({receiver_descriptor}){descriptor}");
    let setter_descriptor = format!("({receiver_descriptor}{descriptor})V");
    let request_getter = |code: &Code<'a>, facades: &Module<'a>| {
        if via_accessor {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticCall {
                    name: getter.clone(),
                    descriptor: getter_descriptor.clone(),
                    names: vec!["$receiver".to_owned()],
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
        }
    };
    let request_setter = |code: &Code<'a>, facades: &Module<'a>| {
        if via_accessor {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticCall {
                    name: setter.clone(),
                    descriptor: setter_descriptor.clone(),
                    names: vec!["$receiver".to_owned(), extension_setter_value_name(symbol)],
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
        }
    };
    // The getter or the setter call: a member's `invokevirtual`, a top-level one's `invokestatic` on the facade (or its
    // `access$` accessor from another class of the file).
    let access = |code: &mut Code<'a>, write: bool| {
        let (method, desc) = if write {
            (setter_name(&name), setter_descriptor.clone())
        } else {
            (getter_name(&name), getter_descriptor.clone())
        };
        match &member {
            Some(owner) => code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                owner.clone(),
                method,
                desc,
                false,
            )),
            None if via_accessor => code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade.clone(),
                crate::access::call_accessor(&method),
                desc,
                false,
            )),
            None => code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade.clone(),
                method,
                desc,
                false,
            )),
        }
    };
    // The receiver a copied one reads from its temporary; `this`, a constant, a `val` and a parameter are pushed in place.
    let temp_receiver = match receiver {
        Expr::Const { .. } | Expr::This { .. } => false,
        Expr::GetLocal { id, .. } => code.var_locals.contains(id),
        Expr::Call { safe: false, .. } | Expr::GetProperty { safe: false, .. } => true,
        _ => return Err(refused("15r44a1a2d2c")),
    };
    // A postfix keeps the old value in a temporary everywhere, also as a statement inside an inlined lambda and as the
    // tail of a `Unit` lambda (`forEach { s.count++ }`, probes `p13`, `p11`); only the package path drops it (row 15u48baab).
    // A wide tail (`Long`, `Double`) is not measured.
    if tail && matches!(descriptor.as_str(), "J" | "D") {
        return Err(refused("15r44a1a2d2c"));
    }
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let saved = code.save_slots();
    let receiver_slot = if temp_receiver {
        let pushed = expression(code, facades, receiver)?;
        if pushed != receiver_descriptor {
            checkcast_parameter(code, receiver, &pushed, receiver_type)?;
        }
        let slot = code.temporary(&receiver_descriptor);
        code.store(&receiver_descriptor, slot);
        Some(slot)
    } else {
        None
    };
    // Each access pushes the dispatch receiver (a member), then the extension receiver.
    let push_receiver = |code: &mut Code<'a>, facades: &Module<'a>| -> Result<(), String> {
        if let Some(dispatch) = dispatch {
            expression(code, facades, dispatch)?;
        }
        match receiver_slot {
            Some(slot) => code.load(&receiver_descriptor, slot),
            None => {
                let pushed = expression(code, facades, receiver)?;
                if pushed != receiver_descriptor {
                    checkcast_parameter(code, receiver, &pushed, receiver_type)?;
                }
            }
        }
        Ok(())
    };
    // A prefix writes, then reads the new value back (`push_receiver; push_receiver; getX; +d; setX; push_receiver; getX`,
    // probe `p1`: the statement pops the read).
    if prefix {
        request_setter(code, facades);
        push_receiver(code, facades)?;
        push_receiver(code, facades)?;
        request_getter(code, facades);
        access(code, false);
        add_increment(code, &descriptor, delta);
        access(code, true);
        push_receiver(code, facades)?;
        request_getter(code, facades);
        access(code, false);
        code.free_temporaries(saved);
        return Ok(descriptor);
    }
    // The old value is kept in a temporary, which the new value is computed from (`push_receiver; getX; tmp = old;
    // push_receiver; tmp; +d; setX`).
    push_receiver(code, facades)?;
    request_getter(code, facades);
    access(code, false);
    let slot = code.temporary(&descriptor);
    code.store(&descriptor, slot);
    request_setter(code, facades);
    push_receiver(code, facades)?;
    code.load(&descriptor, slot);
    add_increment(code, &descriptor, delta);
    access(code, true);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&descriptor, slot);
    code.free_temporaries(saved);
    Ok(descriptor)
}

/// `x++`, `++x`, `x--`, `--x` on a local of a primitive type (row 15r44). Derived from kotlinc output
/// (fixtures `incdec15r44`, scratch probes `int`, `prim`):
/// - `Int`: `iinc` for a statement (postfix or prefix), `iinc; iload` for a prefix value, `iload; iinc`
///   for a postfix value. No temporary.
/// - `Long`, `Double`, `Float`, `Short`, `Byte`, `Char`: a postfix keeps the old value in a temporary,
///   `tmp = x; x = tmp + d; tmp` (a statement loads nothing after the store, a value loads `tmp`); a prefix
///   is `x = x + d; x` (a statement loads nothing). The constant is `lconst_1` or `ldc2_w -1` for `Long`,
///   `dconst_1` or `ldc -1.0` for `Double`, `fconst_1` or `ldc -1.0` for `Float`, and `iconst_1` or `iconst_m1`
///   for the int stack; `Short`, `Byte`, `Char` narrow with `i2s`, `i2b`, `i2c`.
///
/// A temporary's slot is free after its last load (`free_temporaries`), as in `increment_property`.
/// `++`/`--` of a local of a class type with a user `inc` or `dec` member that returns the class itself (row
/// 15r44e). kotlinc calls the member on the local and stores the result back; a postfix keeps the old value in a
/// temporary, as a statement too, and a prefix value is the stored local read back. Derived from kotlinc output,
/// probes `e2` (`s1`..`s4`, `v1`..`v3`): `aload; invokevirtual Big.inc:()LBig; astore`, `aload; astore tmp; aload tmp;
/// invokevirtual; astore`. Returns `None` for other targets (still refused by `increment_local`).
pub(super) fn increment_object_local<'a>(
    code: &mut Code<'a>,
    id: LocalId,
    function: &Rc<FunctionSymbol<'a>>,
    prefix: bool,
    discarded: bool,
    tail: bool,
) -> Option<Result<String, String>> {
    let (slot, descriptor) = code.slots.get(&id).cloned()?;
    if !descriptor.starts_with('L') || descriptor.starts_with('[') {
        return None;
    }
    if code.shared_locals.contains(&id)
        || code.captured_parameters.contains(&id)
        || code.inline_lambda_depth > 0
        || tail
        || code
            .backing_field
            .as_ref()
            .is_some_and(|field| field.local == id)
        || !matches!(
            code.types.get(&id),
            Some(Type::Class {
                nullable: false,
                ..
            })
        )
        || !function.params.is_empty()
        || function.receiver.is_some()
        || !matches!(function.origin, Origin::Source { .. })
    {
        return None;
    }
    let Owner::Class(class) = &function.owner else {
        return None;
    };
    if class.internal_name() != descriptor[1..descriptor.len() - 1]
        || self::descriptor(&function.return_type).ok().as_deref() != Some(descriptor.as_str())
    {
        return None;
    }
    let method = function
        .jvm_name
        .clone()
        .unwrap_or_else(|| function.name.clone());
    let call = |code: &mut Code<'a>| {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class.internal_name(),
            method.clone(),
            format!("(){descriptor}"),
            false,
        ));
    };
    let saved = code.save_slots();
    if prefix {
        code.load(&descriptor, slot);
        call(code);
        code.store(&descriptor, slot);
        if discarded {
            code.free_temporaries(saved);
            return Some(Ok("V".to_owned()));
        }
        code.load(&descriptor, slot);
        code.free_temporaries(saved);
        return Some(Ok(descriptor));
    }
    // The old value is kept in a temporary, which is loaded as the value.
    code.load(&descriptor, slot);
    let temporary = code.temporary(&descriptor);
    code.store(&descriptor, temporary);
    code.load(&descriptor, temporary);
    call(code);
    code.store(&descriptor, slot);
    if discarded {
        code.free_temporaries(saved);
        return Some(Ok("V".to_owned()));
    }
    code.load(&descriptor, temporary);
    code.free_temporaries(saved);
    Some(Ok(descriptor))
}

/// `++c`, `c--` on a shared local that an anonymous object reads through its `$c` field (row 15r44g3): each access
/// loads the cell from the field (`aload_0; getfield $c`), then reads or writes its `element`. Derived from kotlinc
/// output (probe `k2`, in `object : S { override fun go() { ++c; c--; val before = c++; big++; return ++c } }`): a
/// prefix statement is `cell; cell; getfield element; +1; putfield; cell; getfield; pop`, a postfix statement is
/// `cell; getfield element; istore tmp; cell; iload tmp; -1; iadd; putfield`, and a postfix value loads `tmp` after
/// the store. The element's kind sets the add and the temporary (`add_increment`), as a shared local's does.
/// Row 15r44g3a; the increment of a shared local's cell in the enclosing function is `increment_local` below.
#[allow(clippy::too_many_arguments)]
pub(super) fn increment_captured_cell<'a>(
    code: &mut Code<'a>,
    id: LocalId,
    cell: &str,
    function: &str,
    prefix: bool,
    discarded: bool,
    line: u32,
) -> Result<String, String> {
    let (class, element) = cell_element(cell);
    if !matches!(element.as_str(), "I" | "J" | "S" | "B" | "C" | "D" | "F") {
        return Err(format!(
            "line {line}: increment of a shared local of this kind is not lowered yet (row 15r44g2)"
        ));
    }
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let wide = matches!(element.as_str(), "J" | "D");
    let saved = code.save_slots();
    let element_field = |code: &mut Code<'a>| {
        code.insn(Insn::Field(
            op::GETFIELD,
            class.clone(),
            "element".to_owned(),
            element.clone(),
        ));
    };
    if prefix {
        load_captured_cell(code, id)?;
        load_captured_cell(code, id)?;
        element_field(code);
        add_increment(code, &element, delta);
        code.insn(Insn::Field(
            op::PUTFIELD,
            class.clone(),
            "element".to_owned(),
            element.clone(),
        ));
        load_captured_cell(code, id)?;
        element_field(code);
        if discarded {
            code.op(if wide { op::POP2 } else { op::POP });
            code.free_temporaries(saved);
            return Ok("V".to_owned());
        }
        code.free_temporaries(saved);
        return Ok(element);
    }
    load_captured_cell(code, id)?;
    element_field(code);
    let temporary = code.temporary(&element);
    code.store(&element, temporary);
    load_captured_cell(code, id)?;
    code.load(&element, temporary);
    add_increment(code, &element, delta);
    code.insn(Insn::Field(
        op::PUTFIELD,
        class,
        "element".to_owned(),
        element.clone(),
    ));
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&element, temporary);
    code.free_temporaries(saved);
    Ok(element)
}

/// Captured locals stay refused (row 15r44b), other types (user `inc`) stay refused (row 15r44e).
pub(super) fn increment_local<'a>(
    code: &mut Code<'a>,
    id: LocalId,
    function: &str,
    prefix: bool,
    discarded: bool,
    tail: bool,
    line: u32,
) -> Result<String, String> {
    let refused =
        || format!("line {line}: increment of this local is not lowered yet (row 15r44e)");
    // A shared local that an anonymous object reads through its own `$c` field (row 15r44g3) is incremented in
    // the cell the field holds.
    if !code.slots.contains_key(&id)
        && let Some((_, cell)) = code.captured_fields.get(&id).cloned()
        && is_cell(&cell)
    {
        return increment_captured_cell(code, id, &cell, function, prefix, discarded, line);
    }
    let Some((slot, descriptor)) = code.slots.get(&id).cloned() else {
        return Err(format!(
            "line {line}: increment of a captured local is not lowered yet (row 15r44b)"
        ));
    };
    if code.shared_locals.contains(&id) {
        // A shared numeric local (`IntRef`, `LongRef`, ...): as a statement a postfix is `tmp = cell.element;
        // cell.element = tmp + d` (derived from kotlinc output, `capvar15r44bc`); a prefix is `cell.element =
        // cell.element + d` then `cell.element`, a statement pops that read (`getfield; pop`, row 15r44g2, probe
        // `g2s`). As a value, a postfix is the same with the old value in a temporary, loaded after the store
        // (the lambda `{ c++ }` of `counter` and `g`, row 15r44c). The element's kind sets the add and the
        // temporary (`add_increment`, `g2l`, `g2c`, `g2d`, `g2f`, `g2b2`). Other cells are not lowered yet.
        let (class, element) = cell_element(&descriptor);
        if !matches!(element.as_str(), "I" | "J" | "S" | "B" | "C" | "D" | "F") {
            return Err(format!(
                "line {line}: increment of a shared local of this kind is not lowered yet (row 15r44g2)"
            ));
        }
        let saved = code.save_slots();
        if prefix {
            code.load(&descriptor, slot);
            code.load(&descriptor, slot);
            code.insn(Insn::Field(
                op::GETFIELD,
                class.clone(),
                "element".to_owned(),
                element.clone(),
            ));
            add_increment(code, &element, if function == "inc" { 1 } else { -1 });
            code.insn(Insn::Field(
                op::PUTFIELD,
                class.clone(),
                "element".to_owned(),
                element.clone(),
            ));
            code.load(&descriptor, slot);
            code.insn(Insn::Field(
                op::GETFIELD,
                class,
                "element".to_owned(),
                element.clone(),
            ));
            if discarded {
                code.op(if matches!(element.as_str(), "J" | "D") {
                    op::POP2
                } else {
                    op::POP
                });
                code.free_temporaries(saved);
                return Ok("V".to_owned());
            }
            code.free_temporaries(saved);
            return Ok(element);
        }
        code.load(&descriptor, slot);
        code.insn(Insn::Field(
            op::GETFIELD,
            class.clone(),
            "element".to_owned(),
            element.clone(),
        ));
        let temporary = code.temporary(&element);
        code.store(&element, temporary);
        code.load(&descriptor, slot);
        code.load(&element, temporary);
        add_increment(code, &element, if function == "inc" { 1 } else { -1 });
        code.insn(Insn::Field(
            op::PUTFIELD,
            class,
            "element".to_owned(),
            element.clone(),
        ));
        if discarded {
            code.free_temporaries(saved);
            return Ok("V".to_owned());
        }
        code.load(&element, temporary);
        code.free_temporaries(saved);
        return Ok(element);
    }
    if code.captured_parameters.contains(&id) {
        return Err(format!(
            "line {line}: increment of a captured local is not lowered yet (row 15r44b)"
        ));
    }
    if !matches!(
        code.types.get(&id),
        Some(Type::Class {
            nullable: false,
            ..
        })
    ) {
        return Err(refused());
    }
    if code
        .backing_field
        .as_ref()
        .is_some_and(|field| field.local == id)
    {
        return Err(refused());
    }
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    if is_cell(&descriptor) {
        return Err(format!(
            "line {line}: increment of a shared local in an inlined lambda of an anonymous object is not lowered yet (row 15r44g3b3)"
        ));
    }
    if !matches!(descriptor.as_str(), "I" | "J" | "D" | "F" | "S" | "B" | "C") {
        return Err(refused());
    }
    // A postfix statement of an inlined lambda that is not its last has no value, so it is the prefix's assignment
    // with no temporary (derived from kotlinc output: `run { a++; b++ }` stores `a` as `iload; iconst_1; iadd; istore`).
    // The same for every numeric kind: `Long`, `Double`, `Float`, `Short`, `Byte`, `Char` add their own constant and
    // narrow as a statement does (derived from kotlinc output, probes `c4l`, `c4d`, `c4f`, `c4s`; row 15r44c4).
    // A local declared in the inlined lambda body is incremented with `iinc`, as a statement, when it is `Int`
    // (derived from kotlinc output, fixtures loopret15u35f and probe `p3`: `while (i > 0) { append(i); i-- }` in
    // `buildString` is `iinc`, `run { var a = n; a++; a }` too). A local of the enclosing function keeps the
    // load, add and store above (`run { a++; b++ }` in `outer`).
    let inner_local = code
        .inline_body_slots
        .last()
        .is_some_and(|&base| slot >= base);
    if descriptor == "I" && inner_local && discarded && !prefix && !tail {
        code.insn(Insn::Iinc(i32::from(slot), delta));
        return Ok("V".to_owned());
    }
    if code.inline_lambda_depth > 0 && discarded && !prefix && !tail {
        code.load(&descriptor, slot);
        add_increment(code, &descriptor, delta);
        code.store(&descriptor, slot);
        return Ok("V".to_owned());
    }
    if descriptor == "I" && code.inline_lambda_depth == 0 {
        if discarded {
            code.insn(Insn::Iinc(i32::from(slot), delta));
            return Ok("V".to_owned());
        }
        if prefix {
            code.insn(Insn::Iinc(i32::from(slot), delta));
            code.load("I", slot);
        } else {
            // The postfix value is the old value, loaded before the `iinc`.
            code.load("I", slot);
            code.insn(Insn::Iinc(i32::from(slot), delta));
        }
        return Ok("I".to_owned());
    }
    let saved = code.save_slots();
    if prefix {
        code.load(&descriptor, slot);
        add_increment(code, &descriptor, delta);
        code.store(&descriptor, slot);
        if discarded {
            code.free_temporaries(saved);
            return Ok("V".to_owned());
        }
        code.load(&descriptor, slot);
        code.free_temporaries(saved);
        return Ok(descriptor);
    }
    code.load(&descriptor, slot);
    let temp = code.temporary(&descriptor);
    code.store(&descriptor, temp);
    code.load(&descriptor, temp);
    add_increment(code, &descriptor, delta);
    code.store(&descriptor, slot);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&descriptor, temp);
    code.free_temporaries(saved);
    Ok(descriptor)
}

/// `x++` or `x--` as a statement on a local of type `Int?` that is smart cast to `Int` (its slot holds an
/// `Integer`): `aload; intValue; istore tmp; iload tmp; iconst_1; iadd; Integer.valueOf; astore` (derived
/// from kotlinc output, row 15u12a). `None` for any other form, which the caller refuses.
pub(super) fn increment_boxed_int_local<'a>(
    code: &mut Code<'a>,
    id: LocalId,
    function: &str,
    prefix: bool,
    discarded: bool,
) -> Option<Result<String, String>> {
    if code.shared_locals.contains(&id) || code.captured_parameters.contains(&id) {
        return None;
    }
    let (slot, descriptor) = code.slots.get(&id).cloned()?;
    if descriptor != "Ljava/lang/Integer;" {
        return None;
    }
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let saved = code.save_slots();
    // The new value is the old one plus `delta`, boxed back into the local.
    let store_sum = |code: &mut Code<'a>, temp: u16| {
        code.load("I", temp);
        add_increment(code, "I", delta);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "java/lang/Integer".to_owned(),
            "valueOf".to_owned(),
            "(I)Ljava/lang/Integer;".to_owned(),
            false,
        ));
        code.store(&descriptor, slot);
    };
    if prefix {
        // `++x` as a value: the sum is stored first, then the local is read back (derived from kotlinc
        // output, fixture incvalue15u12a1: `aload; intValue; iconst_1; iadd; valueOf; astore; aload; intValue`).
        code.load(&descriptor, slot);
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/Integer".to_owned(),
            "intValue".to_owned(),
            "()I".to_owned(),
            false,
        ));
        add_increment(code, "I", delta);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "java/lang/Integer".to_owned(),
            "valueOf".to_owned(),
            "(I)Ljava/lang/Integer;".to_owned(),
            false,
        ));
        code.store(&descriptor, slot);
        if discarded {
            code.free_temporaries(saved);
            return Some(Ok("V".to_owned()));
        }
        code.load(&descriptor, slot);
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/Integer".to_owned(),
            "intValue".to_owned(),
            "()I".to_owned(),
            false,
        ));
        code.free_temporaries(saved);
        return Some(Ok("I".to_owned()));
    }
    // `x++` (or `x--`): the old value is read into a temporary, the sum stored, and the temporary is the value.
    // (derived from kotlinc output, fixture incvalue15u12a1 and row 15u12a: `aload; intValue; istore tmp;
    // iload tmp; iconst_1; iadd; valueOf; astore`)
    code.load(&descriptor, slot);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/Integer".to_owned(),
        "intValue".to_owned(),
        "()I".to_owned(),
        false,
    ));
    let temp = code.temporary("I");
    code.store("I", temp);
    store_sum(code, temp);
    if discarded {
        code.free_temporaries(saved);
        return Some(Ok("V".to_owned()));
    }
    code.load("I", temp);
    code.free_temporaries(saved);
    Some(Ok("I".to_owned()))
}

/// An assignment to a Java property that has a setter `setX`, called on the receiver's class.
pub(super) fn set_java_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    dispatch: Option<&Expr<'a>>,
    value: &Expr<'a>,
) -> Result<(), String> {
    let kt_front::fir::PropertyTarget::Property(symbol) = property else {
        return Err("assigning a property of this kind is not lowered yet".to_owned());
    };
    let Owner::Class(class) = &symbol.owner else {
        return Err(format!(
            "assigning property {} of a package is not lowered yet",
            symbol.name
        ));
    };
    let receiver =
        dispatch.ok_or_else(|| format!("the property {} needs a receiver", symbol.name))?;
    let descriptor = descriptor(&symbol.ty)?;
    // A public instance field of a Java class (`p.y = v` of `java.awt.Point`, row 15r44a1b1): the receiver, the
    // value, then `putfield` on the receiver's class, with no setter. Derived from kotlinc output (probe `a1e` of
    // row 15r44a1b1 and fixture `javaset15r44a1b1`: `aload_0; iconst_5; putfield Point.y:I`).
    if symbol.origin == Origin::Java && symbol.java_field && !symbol.is_static {
        expression(code, facades, receiver)?;
        let pushed = expression(code, facades, value)?;
        if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L')) {
            return Err(format!(
                "the value of property {} does not have its type",
                symbol.name
            ));
        }
        let named = receiver_class(receiver).unwrap_or_else(|| class.clone());
        code.insn(Insn::Field(
            op::PUTFIELD,
            jvm_name(&named.internal_name()),
            symbol.name.clone(),
            descriptor,
        ));
        return Ok(());
    }
    if symbol.origin != Origin::Java || symbol.java_field {
        return Err(format!(
            "assigning property {} is not lowered yet ({:?} java_field={})",
            symbol.name, symbol.origin, symbol.java_field
        ));
    }
    expression(code, facades, receiver)?;
    let pushed = expression(code, facades, value)?;
    if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L')) {
        return Err(format!(
            "the value of property {} does not have its type",
            symbol.name
        ));
    }
    let named = receiver_class(receiver).unwrap_or_else(|| class.clone());
    let interface = owner_is_interface(facades, &named);
    let setter = setter_name(&symbol.name);
    code.insn(Insn::Method(
        if interface {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        },
        jvm_name(&named.internal_name()),
        setter,
        format!("({descriptor})V"),
        interface,
    ));
    Ok(())
}

/// The class of a receiver's static type, which kotlinc names in a call even for a member that the
/// class inherits.
/// The class that a type erases to: a class, or the first bound of a type parameter.
pub(super) fn erased_class(ty: &Type) -> Option<ClassId> {
    match ty {
        Type::Class { id, .. } => Some(id.clone()),
        Type::Flexible(lower, _) => erased_class(lower),
        Type::Param { id, .. } => {
            let bound = TYPE_PARAM_BOUNDS.with(|table| {
                table
                    .borrow()
                    .get(id.0 as usize)
                    .and_then(|bounds| bounds.first().cloned())
            });
            bound.and_then(|bound| erased_class(&bound))
        }
        _ => None,
    }
}

pub(super) fn receiver_class(receiver: &Expr<'_>) -> Option<ClassId> {
    match receiver.ty() {
        Type::Class { id, .. } => Some(id),
        // A platform value of a Java class (`ConcurrentHashMap.keys`, a `KeySetView!`) is read
        // through its own class.
        Type::Flexible(lower, _) => match *lower {
            Type::Class { id, .. } => Some(id),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn get_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    dispatch: Option<&Expr<'a>>,
    line: u32,
) -> Result<String, String> {
    // A smart-cast receiver of a property its original type declares is read on that type, with no cast
    // (`log.append(e.at)` of a `SimEvent` smart-cast to `Tick`, `at` declared on `SimEvent`: kotlinc calls
    // `SimEvent.getAt` on `e`). A property declared in the subclass keeps the cast. Derived from kotlinc
    // output (probe p5 of row 15u41jab); same rule as the smart-cast receiver of a call above.
    let unwrapped = match (property, dispatch) {
        (
            kt_front::fir::PropertyTarget::Property(symbol),
            Some(Expr::TypeOp {
                operator: kt_front::fir::TypeOperator::SmartCast,
                operand,
                ..
            }),
        ) if matches!((&symbol.owner, erased_class(&operand.ty())),
            (Owner::Class(declaring), Some(original))
                if jvm_name(&declaring.internal_name()) == jvm_name(&original.internal_name())
                    && jvm_name(&original.internal_name()) != "java/lang/Object") =>
        {
            Some(operand.as_ref())
        }
        _ => None,
    };
    let dispatch = unwrapped.or(dispatch);
    if let (kt_front::fir::PropertyTarget::Property(symbol), Some(receiver)) = (property, dispatch)
        && symbol.name == "code"
        && matches!(&receiver.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Char")
    {
        // A `Char` is an `int` on the stack, so its code is the value itself; the `@InlineOnly`
        // getter's expansion resets the last line (see the `Char.code` value above).
        let descriptor = expression(code, facades, receiver)?;
        code.line_reset_at = Some(code.line_count());
        code.char_code_reset_at = Some(code.line_count());
        return Ok(descriptor);
    }
    if let (kt_front::fir::PropertyTarget::Property(symbol), Some(receiver)) = (property, dispatch)
        && symbol.name == "size"
        && matches!(&lower_bound(receiver.ty()), Type::Class { id, .. } if matches!(id.internal_name().as_str(), "kotlin/Array" | "kotlin/ByteArray" | "kotlin/IntArray" | "kotlin/LongArray" | "kotlin/ShortArray" | "kotlin/CharArray" | "kotlin/BooleanArray" | "kotlin/FloatArray" | "kotlin/DoubleArray"))
    {
        // The size of an array is its length. An array of arrays (`Array<IntArray>`) is cast to `Object[]`
        // first (derived from kotlinc output: `arrayOf(intArrayOf(1)).size` is `checkcast [Object; arraylength`).
        let pushed = expression(code, facades, receiver)?;
        if pushed.starts_with("[[") {
            // The line of an inline call's result is written after its cast (`nest<Long>(2, 3L).size`: `checkcast
            // [Object` then `arraylength` with the line at the `arraylength`, derived from kotlinc output, fixture
            // `nest15u1b1aa`).
            code.line_after_expansion = matches!(receiver, Expr::Call { function, .. } if function.flags.inline && function.declaration.is_some());
            code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
        }
        // An erased generic call's array (`rows[0].size` of a `List<IntArray>`, `List.get` returns `Object`) is cast
        // before `arraylength`: a primitive array to its own type, a reference array to `Object[]` (derived from
        // kotlinc output: `checkcast [I; arraylength` and `checkcast [Object; arraylength`, probes `V`, `W`, row 15u42c1a).
        if pushed == OBJECT_DESCRIPTOR
            && let Expr::Call { function, .. } = receiver
            && matches!(function.return_type, Type::Param { .. })
            && let Ok(wanted) = descriptor(&receiver.ty())
            && wanted.starts_with('[')
        {
            let cast = if wanted.starts_with("[L") || wanted.starts_with("[[") {
                "[Ljava/lang/Object;".to_owned()
            } else {
                wanted
            };
            code.insn(Insn::Type(op::CHECKCAST, cast));
        }
        code.op(op::ARRAYLENGTH);
        return Ok("I".to_owned());
    }
    if let kt_front::fir::PropertyTarget::Property(symbol) = property
        && symbol.java_field
        && symbol.is_static
        && (dispatch.is_none() || matches!(dispatch, Some(Expr::Object { .. })))
    {
        // A static field of a Java class (or enum constant like `HttpClient.Version.HTTP_1_1`) is read with `getstatic`.
        let Owner::Class(class) = &symbol.owner else {
            return Err(format!(
                "the Java field {} of a package is not lowered yet",
                symbol.name
            ));
        };
        let descriptor = descriptor(&symbol.ty)?;
        let owner = jvm_name(&class.internal_name());
        if let Some(constant) = facades.java_const_value(&owner, &symbol.name) {
            push_constant(code, &constant, &descriptor);
            return Ok(descriptor);
        }
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        return Ok(descriptor);
    }
    if let kt_front::fir::PropertyTarget::Property(symbol) = property
        && symbol.java_field
        && !symbol.is_static
        && let Some(receiver) = dispatch
    {
        // An instance field of a Java class (`this.def` on `GZIPOutputStream`) is read with `getfield`.
        let Owner::Class(class) = &symbol.owner else {
            return Err(format!(
                "the Java field {} of a package is not lowered yet",
                symbol.name
            ));
        };
        expression(code, facades, receiver)?;
        let owner = receiver_class(receiver).unwrap_or_else(|| class.clone());
        let descriptor = descriptor(&symbol.ty)?;
        code.insn(Insn::Field(
            op::GETFIELD,
            jvm_name(&owner.internal_name()),
            symbol.name.clone(),
            descriptor.clone(),
        ));
        return Ok(descriptor);
    }
    let kt_front::fir::PropertyTarget::Property(symbol) = property else {
        // A Java getter seen as a property: `invokevirtual` of the getter on the receiver.
        let kt_front::fir::PropertyTarget::JavaAccessor { getter, .. } = property else {
            return Err("a property of this kind is not lowered yet".to_owned());
        };
        let Owner::Class(class) = &getter.owner else {
            return Err(format!(
                "the getter {} of a package is not lowered yet",
                getter.name
            ));
        };
        let receiver =
            dispatch.ok_or_else(|| format!("the getter {} needs a receiver", getter.name))?;
        expression(code, facades, receiver)?;
        // The getter is a call: its name on a line of its own (`Duration.between(\n a,\n b\n).seconds`)
        // marks that line at the call, after the receiver (derived from kotlinc output, `letelvis15s4`).
        if line != 0 && receiver.line() != 0 && line != receiver.line() {
            let mapped = code.map_line(line);
            code.line_mark(mapped);
        }
        let descriptor = function_descriptor(getter)?;
        let owner = receiver_class(receiver).unwrap_or_else(|| class.clone());
        let interface = owner_is_interface(facades, &owner);
        code.insn(Insn::Method(
            if interface {
                op::INVOKEINTERFACE
            } else {
                op::INVOKEVIRTUAL
            },
            jvm_name(&owner.internal_name()),
            getter.name.clone(),
            descriptor.clone(),
            interface,
        ));
        return Ok(descriptor[descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis")
            + 1..]
            .to_owned());
    };
    let Owner::Class(class) = &symbol.owner else {
        return package_property(code, facades, symbol, dispatch);
    };
    let owner = class.internal_name();
    let descriptor = descriptor(&symbol.ty)?;
    // The entries of an enum class are read through its static `getEntries()`, which kotlinc calls
    // without a receiver.
    if dispatch.is_none()
        && symbol.name == "entries"
        && symbol.declaration.is_none()
        && descriptor == "Lkotlin/enums/EnumEntries;"
    {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner,
            "getEntries".to_owned(),
            format!("(){descriptor}"),
            false,
        ));
        return Ok(descriptor);
    }
    // A `@JvmField` of a library object is a static field of its class, which kotlinc reads with
    // `getstatic` and no receiver.
    if matches!(symbol.origin, Origin::Kotlin)
        && let Some(field) = facades.static_field(&owner, &symbol.name)
    {
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner,
            symbol.name.clone(),
            field.clone(),
        ));
        return Ok(field);
    }
    // A `@JvmField` property of a source companion or object is a public static field on the outer
    // class/interface (for a companion) or on the object itself, read directly with `getstatic`.
    if is_jvm_field(symbol) {
        if let Some((outer, _)) = facades.companion_of(&owner) {
            code.insn(Insn::Field(
                op::GETSTATIC,
                outer,
                symbol.name.clone(),
                descriptor.clone(),
            ));
            return Ok(descriptor);
        }
        if is_object_class(&owner) {
            code.insn(Insn::Field(
                op::GETSTATIC,
                owner,
                symbol.name.clone(),
                descriptor.clone(),
            ));
            return Ok(descriptor);
        }
        if let Some(receiver) = dispatch {
            expression(code, facades, receiver)?;
            code.insn(Insn::Field(
                op::GETFIELD,
                owner,
                symbol.name.clone(),
                descriptor.clone(),
            ));
            return Ok(descriptor);
        }
    }
    let receiver = dispatch.ok_or_else(|| {
        format!(
            "property {} without a receiver is not lowered yet",
            symbol.name
        )
    })?;
    // A property with a getter and no backing field is read through its getter.
    // An interface's property has no backing field: it is read through its getter.
    // An abstract property has no backing field in its class: it is read through its getter, even inside
    // the declaring class (derived from kotlinc output, fixture `absval15h246a`: `tick()` is `invokevirtual C.getStep()`).
    let has_field = !owner_is_interface(facades, class)
        && symbol.modality != kt_front::symbols::Modality::Abstract
        && !symbol
            .declaration
            .is_some_and(|declaration| declaration.delegate.is_some())
        && (symbol.constructor_parameter.is_some()
            || !symbol.declaration.is_some_and(|declaration| {
                declaration.getter.is_some() && declaration.initializer.is_none()
            }));
    // A public inline function's body reads its class's properties through their getters, as kotlinc does,
    // since its code is copied into other classes.
    // A property with a custom getter is read through it, inside its class too, private or not: a private
    // getter with `invokespecial` (kotlinc, derived from kotlinc output, probes of `show() = y + 1`).
    // A `lateinit` property is read through its getter inside its class too: the getter checks it (fixture `lateinit15r19m`).
    // A private one has no getter: its field is read and checked where it is read (fixture `lateinit15r19q_a`).
    let private_lateinit =
        symbol.is_lateinit && symbol.visibility == kt_front::symbols::Visibility::Private;
    let through_getter = (code.public_inline
        && symbol.visibility != kt_front::symbols::Visibility::Private
        && matches!(receiver, Expr::This { .. })
        && code.this_class.as_deref() == Some(owner.as_str()))
        || has_custom_getter(symbol)
        || (symbol.is_lateinit && !private_lateinit);
    let overriding = symbol
        .declaration
        .is_some_and(|d| d.modifiers.has("override"))
        || symbol
            .constructor_parameter
            .is_some_and(|p| p.modifiers.has("override"));
    let inside = has_field
        && !through_getter
        && !overriding
        && symbol.modality != kt_front::symbols::Modality::Open
        && facades.companion_of(&owner).is_none()
        // A lambda's receiver of the class's type is read through the lambda, not the method's `this`.
        // A `this` smart cast to a subclass (`when (this) { is Arrive -> "$at" }` of the superclass's `at`) is read
        // from the field too, with no cast: the property is a member of the declared class. Derived from kotlinc
        // output (fixture whensealed15u41jaa: `aload_0; getfield at` in the `is Arrive` branch).
        && matches!(unwrap_smart_cast(receiver), Expr::This { target: kt_front::fir::ThisTarget::Class(_), .. })
        && code.this_class.as_deref() == Some(owner.as_str())
        // A lambda of an anonymous object that took the enclosing class's `this` is a method of the
        // object: it calls the getter.
        && !code.foreign_this;
    // A final property of the class read through any other value of the class is read from its field
    // too, as kotlinc does inside the class (except companion properties, which live on the outer class).
    let through_value = has_field
        && !inside
        && !through_getter
        && !overriding
        && symbol.modality == kt_front::symbols::Modality::Final
        && facades.companion_of(&owner).is_none()
        // A lambda's method of the class (static, without `this`) reads the field too.
        && !code.foreign_this
        && (code.this_class.as_deref() == Some(owner.as_str())
            || code.this_class.is_none() && code.owner == owner)
        && matches!(&receiver.ty(), Type::Class { id, .. } if id.internal_name() == owner);
    // The backing field of a companion's property is a static field of the outer class. The outer
    // class reads it directly, public or private, as kotlinc does; other classes call the getter, or
    // the accessor of a private field.
    let companion_outer = has_field
        .then(|| {
            facades
                .companion_of(&owner)
                .filter(|(outer, _)| !facades.is_interface(outer))
                .map(|(outer, _)| outer)
        })
        .flatten();
    // The outer class reads a companion property with a custom getter through the getter (`Companion.getBase()`,
    // probe of fixture `compgetinit15r44a5c`); a plain one is read from its field. A `lateinit` one is read through its
    // getter, which checks it (probe `i1` extended, row 15r44a5i1). A private `lateinit` one is read directly from the
    // outer class's own code and checked where it is read (probe `priv2`, row 15r44a5i1a).
    if let Some(outer) = companion_outer.as_ref().filter(|outer| {
        code.owner == **outer
            && !has_custom_getter(symbol)
            && (!symbol.is_lateinit || private_lateinit)
    }) {
        code.insn(Insn::Field(
            op::GETSTATIC,
            outer.clone(),
            symbol.name.clone(),
            descriptor.clone(),
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
        return Ok(descriptor);
    }
    // A private companion property with a custom getter is read through that getter (`invokespecial`), as kotlinc does
    // (derived from kotlinc output, probe `compgetinit15r44a5c`: `show()` calls `getZ`).
    // The companion of an interface owns its field, which its own code reads with `getstatic` (kotlinc,
    // probe `e`: `fun f() = n` is `getstatic n`), as an object's own code does.
    if has_field
        && !has_custom_getter(symbol)
        && !is_jvm_field(symbol)
        && code.this_class.as_deref() == Some(owner.as_str())
        && facades
            .companion_of(&owner)
            .is_some_and(|(outer, _)| facades.is_interface(&outer))
    {
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner.clone(),
            symbol.name.clone(),
            descriptor.clone(),
        ));
        return Ok(descriptor);
    }
    let private_companion_outer = companion_outer.filter(|_| {
        symbol.visibility == kt_front::symbols::Visibility::Private && !has_custom_getter(symbol)
    });
    if let Some(outer) = private_companion_outer {
        facades.request_member_at(
            &outer,
            crate::access::Synthetic::CompanionField {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer,
            crate::access::companion_field_accessor(&symbol.name),
            format!("(){descriptor}"),
            false,
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
        return Ok(descriptor);
    }
    // A lambda of an inner class that captured the outer `this` has the outer class as its `this_class`, but it is a method
    // of the inner class: its private field is read through the owner's accessor too (derived from kotlinc output, probe
    // `pd` of row 15h246d: `balance` in `run`'s lambda is `invokestatic Bank.access$getBalance$p`).
    let private_field = has_field
        && !inside
        && !through_value
        && symbol.visibility == kt_front::symbols::Visibility::Private
        && (code.this_class.as_deref() != Some(owner.as_str()) || code.foreign_this);
    if inside && is_object_class(&owner) {
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if inside {
        load_this(code, class)?;
        code.insn(Insn::Field(
            op::GETFIELD,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if through_value && is_object_class(&owner) {
        object_field_receiver(code, facades, symbol, receiver)?;
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if through_value {
        expression(code, facades, receiver)?;
        code.insn(Insn::Field(
            op::GETFIELD,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if private_field && has_custom_getter(symbol) {
        // A private `var` with a custom getter read from another class (an inner class's `total` on its outer class, or a
        // lambda of it) calls the owner's static accessor `access$getTotal(LOwner;)I`, which calls the private getter with
        // `invokespecial`; the field is not read. Derived from kotlinc output, probe `pf2` of row 15h246d2: `return total` is
        // `aload_0; getfield this$0; invokestatic Bank.access$getTotal`, and `access$getTotal` is `aload_0; invokespecial
        // getTotal:()I; ireturn`. Upstream source not fetched.
        expression(code, facades, receiver)?;
        let getter = crate::mangle::getter_name(&symbol.name, &symbol.ty);
        facades.request_member_at(
            &owner,
            crate::access::Synthetic::Call {
                name: getter.clone(),
                descriptor: format!("(){descriptor}"),
                names: Vec::new(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.clone(),
            crate::access::call_accessor(&getter),
            format!("(L{owner};){descriptor}"),
            false,
        ));
    } else if private_field {
        // A private field read from another class goes through the owner's static accessor.
        expression(code, facades, receiver)?;
        facades.request_member_at(
            &owner,
            crate::access::Synthetic::Field {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.clone(),
            crate::access::field_accessor(&symbol.name),
            format!("(L{owner};){descriptor}"),
            false,
        ));
        // A private `lateinit` field is checked where another class reads it (derived from kotlinc output, probe `pf2`
        // of row 15h246d: `access$getName$p; dup; ifnonnull; pop; ldc "name"; throwUninitializedPropertyAccessException`).
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else {
        // The length of a string literal is a constant, which kotlinc folds.
        if let (
            Expr::Const {
                value: kt_front::fir::Constant::String(text),
                ..
            },
            "length",
        ) = (receiver, symbol.name.as_str())
        {
            code.push_int(
                i32::try_from(text.encode_utf16().count()).expect("a string is shorter than 2^31"),
            );
            return Ok("I".to_owned());
        }
        // A getter on a line of its own after its receiver (`xs.filter { }\n.values`): the chain
        // starts on its receiver's first line, and the getter's call marks its own line after the
        // receiver, as kotlinc's `visitCall` marks a call after its arguments (derived from kotlinc
        // output, `chainproplines15s3c`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitCall
        let receiver_start = expr_start_line(receiver);
        let own_line = line != 0 && receiver.line() != 0 && line != receiver.line();
        if own_line && receiver_start != 0 && receiver_start < line {
            code.line(receiver_start);
        }
        let pushed = expression(code, facades, receiver)?;
        // A built-in class that is a Java class (`String.length`) has the Java method under the
        // property's own name; a Kotlin property has its getter. The receiver's class names it.
        let named = receiver_class(receiver).unwrap_or_else(|| class.clone());
        let java_name = jvm_name(&named.internal_name());
        // So is an erased generic property (`entry.value.length` of a `Map.Entry<String, String>`).
        if matches!(receiver, Expr::Call { .. } | Expr::GetProperty { .. })
            && pushed.starts_with('L')
            && pushed != format!("L{java_name};")
            && java_name != "java/lang/Object"
        {
            code.insn(Insn::Type(op::CHECKCAST, java_name.clone()));
        }
        // A property of an interface bound of a type parameter that is not its erasure (`it.price` of `T : Named,
        // T : Priced`, `x.b` of `T : A, T : B`): the receiver is cast to the declaring interface before the getter,
        // as call_member does for a method (derived from kotlinc output, probe r15u43n: `checkcast Priced;
        // invokeinterface Priced.getPrice`). A call or property receiver is cast above.
        if matches!(receiver.ty(), Type::Param { .. })
            && !matches!(receiver, Expr::Call { .. } | Expr::GetProperty { .. })
            && owner_is_interface(facades, class)
            && class.internal_name() != "kotlin/Any"
            && erased_class(&receiver.ty())
                .is_some_and(|erased| erased.internal_name() != class.internal_name())
        {
            code.insn(Insn::Type(op::CHECKCAST, jvm_name(&class.internal_name())));
        }
        if own_line {
            code.line(line);
        } else if line != 0
            && (code.source_reset_at == Some(code.line_count())
                || (code.line_reset_at == Some(code.line_count())
                    && matches!(receiver, Expr::Call { function, .. } if function.flags.inline)))
        {
            // After an inline call with a lambda, the getter's call marks its line again
            // (`pick(p) { it.first }.length`), as `visitCall` does after the line reset. A library inline
            // receiver (`xs.apply { add(1) }.size`) resets the line too, and the getter's call marks it again.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
            let mapped = code.map_line(line);
            code.line_mark(mapped);
        }
        // `Map.keys`, `values` and `entries` are `keySet()`, `values()` and `entrySet()`, even where the Java class
        // has a method of the same name (`ConcurrentHashMap.keys()` is an `Enumeration`).
        // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinSpecialProperties.kt
        let (owner, name) = if let Some(special) = special_builtin_getter(class, &symbol.name) {
            (java_name, special.to_owned())
        // A built-in property that the Java class has as a method of its own name (`StringBuilder.length()`,
        // `CharSequence.length`) is that method: the class's name is the Java one, so no rename is needed.
        } else if matches!(symbol.origin, Origin::Builtin)
            && facades.has_nullary_method(&java_name, &symbol.name)
        {
            (java_name, symbol.name.clone())
        } else if symbol.name == "length"
            && symbol.receiver.is_none()
            && matches!(symbol.origin, Origin::Source { .. })
            && matches!(symbol.ty, Type::Class { ref id, .. } if id.internal_name() == "kotlin/Int")
            && implements_char_sequence(facades, &named.internal_name())
        {
            // A source class's `length` is its `CharSequence.length`, which kotlinc calls as the Java
            // `length()` (the special bridge of the override). Its getter is `getLength()`, called only
            // through the bridge. Derived from kotlinc output (probe `15u42a6b3` cs).
            // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinSpecialProperties.kt
            (java_name, "length".to_owned())
        } else if symbol.name == "size"
            && symbol.receiver.is_none()
            && matches!(symbol.origin, Origin::Source { .. })
            && matches!(symbol.ty, Type::Class { ref id, .. } if id.internal_name() == "kotlin/Int")
            && implements_collection(facades, &named.internal_name())
        {
            // A source class's `size` is its `Collection.size`, which kotlinc calls as the Java `size()` (the
            // bridge of the override calls `getSize()`). Same as `length` above. Derived from kotlinc output
            // (fixture `coll15u42a6b2ba`: `invokevirtual D.size()I` for `class D : AbstractList<String>()`).
            // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinSpecialProperties.kt
            (java_name, "size".to_owned())
        } else if symbol.receiver.is_none()
            && matches!(symbol.name.as_str(), "keys" | "values" | "entries")
            && implements_map(facades, &named.internal_name())
        {
            // The `keys`, `values` and `entries` of a source map (an override, or inherited from `AbstractMap`) are the
            // `Map` methods `keySet()`, `values()` and `entrySet()`, as for the built-in ones below. Derived from kotlinc output
            // (probe `15u42a6b2ba` m: `M.entrySet` for `override val entries` of `class M : AbstractMap`).
            // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinSpecialProperties.kt
            let special = match symbol.name.as_str() {
                "keys" => "keySet",
                "values" => "values",
                _ => "entrySet",
            };
            (java_name, special.to_owned())
        } else if class.internal_name() == "kotlin/Enum"
            || (class.internal_name().starts_with("kotlin/collections/") && symbol.name == "size")
        {
            // `name` and `ordinal` are the Java methods `name()` and `ordinal()` of `java.lang.Enum`, and
            // `size` is `size()` of the collections.
            (named.internal_name(), symbol.name.clone())
        } else {
            let mut getter = crate::mangle::getter_name(&symbol.name, &symbol.ty);
            // An `internal` property of a source class/companion has its getter mangled with the module name.
            if matches!(symbol.origin, Origin::Source { .. }) && module_mangled(symbol) {
                getter = format!("{getter}${}", facades.module_suffix());
            }
            (java_name, getter)
        };
        let interface = owner_is_interface(facades, &named);
        // A private getter is called with `invokespecial`, as kotlinc calls private members. So is the getter of
        // `super.p` (`override val label get() = "B:" + super.label`): virtual dispatch would call the override
        // again, a StackOverflowError (sweep `z20`; probe `s1`: kotlinc `invokespecial W.getLabel`).
        let private = symbol.visibility == kt_front::symbols::Visibility::Private
            || matches!(receiver, Expr::Super { .. });
        // A private delegated property (its `lazy` getter) read from another class calls the owner's static
        // accessor `access$getX(LOwner;)T`, which calls the private getter with `invokespecial` (kotlinc, probe
        // `privdeleg15r44a1a6b`, `Nested` and `View`: `RuleSet.access$getSize`). The receiver is on the stack.
        if symbol.visibility == kt_front::symbols::Visibility::Private
            && !matches!(receiver, Expr::Super { .. })
            && symbol
                .declaration
                .is_some_and(|declaration| declaration.delegate.is_some())
            && !has_custom_getter(symbol)
            && code.this_class.as_deref() != Some(class.internal_name().as_str())
        {
            let declaring = class.internal_name();
            facades.request_member_at(
                &declaring,
                crate::access::Synthetic::Call {
                    name: name.clone(),
                    descriptor: format!("(){descriptor}"),
                    names: Vec::new(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                declaring.clone(),
                crate::access::call_accessor(&name),
                format!("(L{declaring};){descriptor}"),
                false,
            ));
            return Ok(descriptor);
        }
        // A source property that overrides a generic member with a primitive type has a getter that returns the
        // wrapper: the read calls it with the boxed descriptor and unboxes the result (`boxed_getter`; derived from
        // kotlinc output, probe `15u42a6b3b`: `invokevirtual E.getValue:()Integer; intValue`).
        let boxed_getter = !private && facades.boxed_getter(&class.internal_name(), &symbol.name);
        let getter_descriptor = if boxed_getter {
            format!("(){}", crate::lambda::boxed(&descriptor))
        } else {
            format!("(){descriptor}")
        };
        code.insn(Insn::Method(
            if private {
                op::INVOKESPECIAL
            } else if interface {
                op::INVOKEINTERFACE
            } else {
                op::INVOKEVIRTUAL
            },
            owner,
            name,
            getter_descriptor,
            interface && !private,
        ));
        if boxed_getter && let Some((method, primitive)) = unboxing_method(&descriptor) {
            let wrapper = crate::lambda::boxed(&descriptor);
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                wrapper[1..wrapper.len() - 1].to_owned(),
                method.to_owned(),
                format!("(){primitive}"),
                false,
            ));
            return Ok(primitive.to_owned());
        }
    }
    Ok(descriptor)
}
