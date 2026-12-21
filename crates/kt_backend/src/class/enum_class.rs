use super::*;

/// The getter of a property delegated to a user class: `this.x$delegate.getValue(this,
/// $$delegatedProperties[index])`, returned as the property's type (derived from kotlinc output).
#[allow(clippy::too_many_arguments)]
pub(super) fn delegated_user_getter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter: &str,
    descriptor: &str,
    (delegate, get): (&str, &str),
    field: &str,
    index: usize,
    object: bool,
    outer: Option<&str>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    load_user_delegate(
        &mut code,
        class,
        outer,
        &property.name,
        field,
        delegate,
        object,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETSTATIC,
        class.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        delegate_owner(delegate),
        "getValue".to_owned(),
        get.to_owned(),
        false,
    ));
    user_getter_result(&mut code, get, descriptor);
    code.return_value(descriptor);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: getter_access(property),
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        // A private delegated getter has no nullability annotation (fixture `delegprop15r44a1a6`).
        invisible_annotations: nullability(&property.ty)
            .filter(|_| property.visibility != Visibility::Private)
            .map(annotation)
            .into_iter()
            .collect(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}

/// The result of a user delegate's `getValue` (`get`, its full descriptor), cast or boxed to the property's
/// `descriptor`. A generic `getValue` returns `Object`: the property's type is cast to, as kotlinc does (`checkcast
/// java/lang/String`; an `Int` is `checkcast java/lang/Number; intValue`; probe `d1`, `Settings.getTheme` and
/// `getVolume`). Shared by the class's and the file facade's accessors.
pub(crate) fn user_getter_result(code: &mut Code<'_>, get: &str, descriptor: &str) {
    let returned = &get[get
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..];
    if returned != descriptor {
        if crate::lambda::is_primitive_descriptor(returned) {
            // A primitive result is boxed for an `Object` or wrapper property (validated by `accessor_descriptors`).
            crate::lambda::box_value(code, returned);
        } else if descriptor == "I" {
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Number".to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/Number".to_owned(),
                "intValue".to_owned(),
                "()I".to_owned(),
                false,
            ));
        } else {
            code.insn(Insn::Type(op::CHECKCAST, delegate_owner(descriptor)));
        }
    }
}

/// The setter of a `var` delegated to a user class: `this.x$delegate.setValue(this,
/// $$delegatedProperties[index], value)`. The null check of a reference value has no line, as in
/// `setter_method`.
#[allow(clippy::too_many_arguments)]
pub(super) fn delegated_user_setter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    descriptor: &str,
    delegate: &str,
    set: &str,
    field: &str,
    index: usize,
    object: bool,
    outer: Option<&str>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
    // A `private` property's setter has no parameter null check (derived from kotlinc output, sweep `s15r44a1a5a1`).
    if nullability(&property.ty) == Some(NOT_NULL)
        && property.visibility != Visibility::Private
        && !code::private_setter(property)
        && (descriptor.starts_with('L') || descriptor.starts_with('['))
    {
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Ldc(Constant::String("<set-?>".to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    code.line(line);
    load_user_delegate(
        &mut code,
        class,
        outer,
        &property.name,
        field,
        delegate,
        object,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETSTATIC,
        class.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    code.load(descriptor, slot);
    // A generic `setValue` takes `Object`: a primitive value is boxed first (`Integer.valueOf`, probe `d1`). A
    // `Number` parameter takes the boxed `Int` cast to `Number` (probe `v9`). Validated by `accessor_descriptors`.
    let parameter = crate::lambda::parameter_descriptors(set)[2];
    if parameter != descriptor {
        crate::lambda::box_value(&mut code, descriptor);
        if parameter != OBJECT_DESCRIPTOR {
            code.insn(Insn::Type(op::CHECKCAST, delegate_owner(parameter)));
        }
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        delegate_owner(delegate),
        "setValue".to_owned(),
        set.to_owned(),
        false,
    ));
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    // A `private set` is a `private final` setter (derived from kotlinc output, probe `compset15r44a1a5a3`).
    let private_set = code::private_setter(property);
    MethodNode {
        access: if private_set {
            op::ACC_PRIVATE | op::ACC_FINAL
        } else {
            getter_access(property)
        },
        // An `internal` property's setter carries the module suffix (`setY$main`; fixture `deleg15r44a1a6a`).
        name: if code::setter_module_mangled(property) {
            format!(
                "{}${}",
                crate::code::setter_name(&property.name),
                code::current_module_suffix()
            )
        } else {
            crate::code::setter_name(&property.name)
        },
        descriptor: format!("({descriptor})V"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: match nullability(&property.ty) {
            Some(nullability)
                if (descriptor.starts_with('L') || descriptor.starts_with('['))
                    && property.visibility != Visibility::Private
                    && !private_set =>
            {
                vec![vec![annotation(nullability)]]
            }
            _ => Vec::new(),
        },
        code: Some(code.finish(end)),
    }
}

/// Whether a `Delegates.observable` or `vetoable` property holds a value that is read back from the
/// `ReadWriteProperty` as kotlinc reads it: `Int`, `Long`, `Double`, `Float` (`checkcast Number` and the
/// primitive accessor), `Boolean` (`checkcast Boolean; booleanValue`), `Char` (`checkcast Character;
/// charValue`), `Byte` and `Short` (`checkcast Number; byteValue`/`shortValue`), an `Any` (no cast), a class and a
/// primitive array (`checkcast [I`). Derived from kotlinc output (fixtures `valtypes15r44a1a2b`,
/// `delegtypes15r44a1a2b1`); the casts are those of `lambda::unbox_result`, which kotlinc writes for a lambda's
/// erased parameter.
pub(crate) fn interface_value_cast(name: &str, descriptor: &str) -> Result<(), String> {
    match descriptor {
        "I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S" => Ok(()),
        _ if descriptor.starts_with('L') || descriptor.starts_with('[') => Ok(()),
        _ => Err(format!(
            "{name}: a `Delegates` property of this type is not lowered yet (row 15r44a1a2b1)"
        )),
    }
}

/// The getter of a property delegated to a `ReadWriteProperty` (`Delegates.observable`): `this.x$delegate
/// .getValue(this, $$delegatedProperties[index])` through the interface, cast to the property's type
/// (derived from kotlinc output, fixture `observable15r44a1a2`).
#[allow(clippy::too_many_arguments)]
pub(super) fn delegated_interface_getter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter: &str,
    descriptor: &str,
    delegate: &str,
    index: usize,
    object: bool,
) -> Result<MethodNode, String> {
    interface_value_cast(&property.name, descriptor)?;
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    load_delegate(
        &mut code,
        class,
        &format!("{}$delegate", property.name),
        delegate,
        object,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETSTATIC,
        class.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/properties/ReadWriteProperty".to_owned(),
        "getValue".to_owned(),
        "(Ljava/lang/Object;Lkotlin/reflect/KProperty;)Ljava/lang/Object;".to_owned(),
        true,
    ));
    crate::lambda::unbox_result(&mut code, descriptor)?;
    code.return_value(descriptor);
    let end = code.new_label();
    code.mark(end);
    Ok(MethodNode {
        access: getter_access(property),
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: nullability(&property.ty)
            .filter(|_| property.visibility != Visibility::Private)
            .map(annotation)
            .into_iter()
            .collect(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    })
}

/// The setter of a `var` delegated to a `ReadWriteProperty`: `this.x$delegate.setValue(this,
/// $$delegatedProperties[index], value)` through the interface, the value boxed to `Object` (derived from
/// kotlinc output, fixture `observable15r44a1a2`).
#[allow(clippy::too_many_arguments)]
pub(super) fn delegated_interface_setter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    descriptor: &str,
    delegate: &str,
    index: usize,
    object: bool,
) -> Result<MethodNode, String> {
    interface_value_cast(&property.name, descriptor)?;
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
    // The null check of a non-null reference value has no line (as in `delegated_user_setter`).
    if nullability(&property.ty) == Some(NOT_NULL)
        && (descriptor.starts_with('L') || descriptor.starts_with('['))
    {
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Ldc(Constant::String("<set-?>".to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    code.line(line);
    load_delegate(
        &mut code,
        class,
        &format!("{}$delegate", property.name),
        delegate,
        object,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETSTATIC,
        class.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    code.load(descriptor, slot);
    crate::lambda::box_value(&mut code, descriptor);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/properties/ReadWriteProperty".to_owned(),
        "setValue".to_owned(),
        "(Ljava/lang/Object;Lkotlin/reflect/KProperty;Ljava/lang/Object;)V".to_owned(),
        true,
    ));
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    Ok(MethodNode {
        // A `private set` is a `private final` setter, not the property's visibility (derived from kotlinc output,
        // probes `v4`, `v11`; row 15r44a1a2d2a1a).
        access: if code::private_setter(property) {
            op::ACC_PRIVATE | op::ACC_FINAL
        } else {
            getter_access(property)
        },
        name: crate::code::setter_name(&property.name),
        descriptor: format!("({descriptor})V"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: match nullability(&property.ty) {
            Some(nullability) if descriptor.starts_with('L') || descriptor.starts_with('[') => {
                vec![vec![annotation(nullability)]]
            }
            _ => Vec::new(),
        },
        code: Some(code.finish(end)),
    })
}

/// The cast and unbox of a `Map` delegate's value (row 15r44a1a3, 15r44a1a3b). Derived from kotlinc output (fixture
/// `delegprop15r44a1a3`, probe `p1` for the other types): a numeric primitive is cast to `Number` and unboxed with its
/// `xValue()`, a `Boolean` and a `Char` are cast to their wrapper and unboxed with `booleanValue()` and `charValue()`, a
/// class is cast to itself, and `Any` (`Object`) gets no cast at all.
pub(crate) fn map_value_cast(name: &str, descriptor: &str) -> Result<MapValueCast, String> {
    let refuse =
        format!("{name}: a `Map` delegate of this type is not lowered yet (row 15r44a1a3b)");
    let number = |method: &'static str, unbox: &'static str| -> Result<MapValueCast, String> {
        Ok((
            Some(("java/lang/Number", method, unbox)),
            Some("java/lang/Number".to_owned()),
        ))
    };
    match descriptor {
        "I" => number("intValue", "()I"),
        "J" => number("longValue", "()J"),
        "F" => number("floatValue", "()F"),
        "D" => number("doubleValue", "()D"),
        "B" => number("byteValue", "()B"),
        "S" => number("shortValue", "()S"),
        "Z" => Ok((
            Some(("java/lang/Boolean", "booleanValue", "()Z")),
            Some("java/lang/Boolean".to_owned()),
        )),
        "C" => Ok((
            Some(("java/lang/Character", "charValue", "()C")),
            Some("java/lang/Character".to_owned()),
        )),
        "Ljava/lang/Object;" => Ok((None, None)),
        _ if descriptor.starts_with('L') => {
            Ok((None, Some(descriptor[1..descriptor.len() - 1].to_owned())))
        }
        _ => Err(refuse),
    }
}

/// The body of a `Map` delegate's getter, from its line to the return: `load` pushes the map (a class's field, or a
/// file facade's static field), then `MapsKt.getOrImplicitDefaultNullable(map, property.name)` cast to the
/// property's type. `owner` holds `$$delegatedProperties` at `index`. The `Map` is held in a temporary, and the
/// line is set again at the return (derived from kotlinc output, fixtures `delegprop15r44a1a3` and probes `pm1`,
/// `pm2` for a top-level `Map`).
pub(crate) fn map_getter_body(
    code: &mut Code<'_>,
    line: u32,
    name: &str,
    descriptor: &str,
    owner: &str,
    index: usize,
    load: impl FnOnce(&mut Code<'_>),
) -> Result<(), String> {
    let (unbox, cast) = map_value_cast(name, descriptor)?;
    code.line(line);
    load(code);
    let map = code.temporary("Ljava/util/Map;");
    code.store("Ljava/util/Map;", map);
    code.insn(Insn::Field(
        op::GETSTATIC,
        owner.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    code.load("Ljava/util/Map;", map);
    code.op(op::SWAP);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/reflect/KProperty".to_owned(),
        "getName".to_owned(),
        "()Ljava/lang/String;".to_owned(),
        true,
    ));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/collections/MapsKt".to_owned(),
        "getOrImplicitDefaultNullable".to_owned(),
        "(Ljava/util/Map;Ljava/lang/Object;)Ljava/lang/Object;".to_owned(),
        false,
    ));
    if let Some(cast) = cast {
        code.insn(Insn::Type(op::CHECKCAST, cast));
    }
    if let Some((owner, method, unbox_descriptor)) = unbox {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            owner.to_owned(),
            method.to_owned(),
            unbox_descriptor.to_owned(),
            false,
        ));
    }
    code.line_again(line);
    code.return_value(descriptor);
    Ok(())
}

/// The private static `getX$delegate(C)` of a class member delegated to another property of the class (`by data`): it
/// returns that property's field, `aload_0; getfield data; areturn`, on the member's line. Its receiver is the parameter
/// `<this>` (derived from kotlinc output, probe `m1`: `private static Object getLabel$delegate(C)`, written after the
/// property's setter; row 15r44a1a3a).
pub(super) fn delegated_holder_accessor(
    class: &str,
    line: u32,
    getter: &str,
    field: &str,
    descriptor: &str,
    object: bool,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.anonymous_parameter("<this>", &format!("L{class};"), start);
    code.line(line);
    // An object's field is static, read without the receiver (probe `m3`: `getstatic data; areturn`).
    if object {
        code.insn(Insn::Field(
            op::GETSTATIC,
            class.to_owned(),
            field.to_owned(),
            descriptor.to_owned(),
        ));
    } else {
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            field.to_owned(),
            descriptor.to_owned(),
        ));
    }
    code.return_value("Ljava/lang/Object;");
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_PRIVATE | op::ACC_STATIC,
        name: format!("{getter}$delegate"),
        descriptor: format!("(L{class};)Ljava/lang/Object;"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}

/// The getter of a property delegated to a `Map`: `MapsKt.getOrImplicitDefaultNullable(this.x$delegate,
/// property.name)`, cast to the property's type (derived from kotlinc output, fixture `delegprop15r44a1a3`).
#[allow(clippy::too_many_arguments)]
pub(super) fn delegated_map_getter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter: &str,
    descriptor: &str,
    delegate: &str,
    field: &str,
    index: usize,
    object: bool,
    outer: Option<&str>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    map_getter_body(
        &mut code,
        line,
        &property.name,
        descriptor,
        class,
        index,
        |code| load_user_delegate(code, class, outer, &property.name, field, delegate, object),
    )?;
    let end = code.new_label();
    code.mark(end);
    Ok(MethodNode {
        access: getter_access(property),
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: nullability(&property.ty)
            .filter(|_| property.visibility != Visibility::Private)
            .map(annotation)
            .into_iter()
            .collect(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    })
}

/// The body of a `Map` delegate's setter, from its line to the return: `load` pushes the map (see
/// `map_getter_body`), then `Map.put(map, property.name, value)`. A reference value is passed as it is; a primitive
/// is boxed into a temporary first (`Integer.valueOf`), and the map and the property are held in temporaries
/// (derived from kotlinc output, fixture `delegprop15r44a1a3` and probe `pm3` for a top-level `MutableMap`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn map_setter_body(
    code: &mut Code<'_>,
    line: u32,
    name: &str,
    descriptor: &str,
    slot: u16,
    owner: &str,
    index: usize,
    load: impl FnOnce(&mut Code<'_>),
) -> Result<(), String> {
    // A primitive is boxed with its wrapper's `valueOf`, and a reference (`Any` included) is stored as it is (derived from
    // kotlinc output, probe `p1`: `setD` `Double.valueOf`, `setFlag` `Boolean.valueOf`, `setO` no boxing).
    let boxed = match descriptor {
        "I" => Some((
            "java/lang/Integer",
            "(I)Ljava/lang/Integer;",
            "Ljava/lang/Integer;",
        )),
        "J" => Some(("java/lang/Long", "(J)Ljava/lang/Long;", "Ljava/lang/Long;")),
        "Z" => Some((
            "java/lang/Boolean",
            "(Z)Ljava/lang/Boolean;",
            "Ljava/lang/Boolean;",
        )),
        "C" => Some((
            "java/lang/Character",
            "(C)Ljava/lang/Character;",
            "Ljava/lang/Character;",
        )),
        "B" => Some(("java/lang/Byte", "(B)Ljava/lang/Byte;", "Ljava/lang/Byte;")),
        "S" => Some((
            "java/lang/Short",
            "(S)Ljava/lang/Short;",
            "Ljava/lang/Short;",
        )),
        "F" => Some((
            "java/lang/Float",
            "(F)Ljava/lang/Float;",
            "Ljava/lang/Float;",
        )),
        "D" => Some((
            "java/lang/Double",
            "(D)Ljava/lang/Double;",
            "Ljava/lang/Double;",
        )),
        _ if descriptor.starts_with('L') => None,
        _ => {
            return Err(format!(
                "{name}: a `Map` delegate of this type is not lowered yet (row 15r44a1a3b)"
            ));
        }
    };
    code.line(line);
    load(code);
    let map = code.temporary("Ljava/util/Map;");
    code.store("Ljava/util/Map;", map);
    code.insn(Insn::Field(
        op::GETSTATIC,
        owner.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    match boxed {
        Some((wrapper, valueof, wrapper_descriptor)) => {
            // A primitive: the property is held in a temporary, and the boxed value in another.
            let prop = code.temporary("Lkotlin/reflect/KProperty;");
            code.store("Lkotlin/reflect/KProperty;", prop);
            code.load(descriptor, slot);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                wrapper.to_owned(),
                "valueOf".to_owned(),
                valueof.to_owned(),
                false,
            ));
            let boxed_slot = code.temporary(wrapper_descriptor);
            code.store(wrapper_descriptor, boxed_slot);
            code.load("Ljava/util/Map;", map);
            code.load("Lkotlin/reflect/KProperty;", prop);
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "kotlin/reflect/KProperty".to_owned(),
                "getName".to_owned(),
                "()Ljava/lang/String;".to_owned(),
                true,
            ));
            code.load(wrapper_descriptor, boxed_slot);
        }
        None => {
            code.load("Ljava/util/Map;", map);
            code.op(op::SWAP);
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "kotlin/reflect/KProperty".to_owned(),
                "getName".to_owned(),
                "()Ljava/lang/String;".to_owned(),
                true,
            ));
            code.load(descriptor, slot);
        }
    }
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Map".to_owned(),
        "put".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;".to_owned(),
        true,
    ));
    code.op(op::POP);
    code.line_again(line);
    code.op(op::RETURN);
    Ok(())
}

/// The setter of a `var` delegated to a `MutableMap`: `MapsKt`-free `Map.put(this.x$delegate,
/// property.name, value)` (see `map_setter_body`).
#[allow(clippy::too_many_arguments)]
pub(super) fn delegated_map_setter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    descriptor: &str,
    delegate: &str,
    field: &str,
    index: usize,
    object: bool,
    outer: Option<&str>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
    // A `private` property's setter (or one with a `private set`) has no parameter null check, as in `delegated_user_setter`
    // (derived from kotlinc output, probe `p1`).
    let checked = property.visibility != Visibility::Private && !code::private_setter(property);
    if checked
        && nullability(&property.ty) == Some(NOT_NULL)
        && (descriptor.starts_with('L') || descriptor.starts_with('['))
    {
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Ldc(Constant::String("<set-?>".to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    map_setter_body(
        &mut code,
        line,
        &property.name,
        descriptor,
        slot,
        class,
        index,
        |code| load_user_delegate(code, class, outer, &property.name, field, delegate, object),
    )?;
    let end = code.new_label();
    code.mark(end);
    Ok(MethodNode {
        // A `private set` is a `private final` setter, as in `delegated_interface_setter` (row 15r44a1a2d2a1a).
        access: if code::private_setter(property) {
            op::ACC_PRIVATE | op::ACC_FINAL
        } else {
            getter_access(property)
        },
        name: crate::code::setter_name(&property.name),
        descriptor: format!("({descriptor})V"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: match nullability(&property.ty) {
            Some(nullability)
                if checked && (descriptor.starts_with('L') || descriptor.starts_with('[')) =>
            {
                vec![vec![annotation(nullability)]]
            }
            _ => Vec::new(),
        },
        code: Some(code.finish(end)),
    })
}

/// The `<clinit>` that builds `$$delegatedProperties`: one `PropertyReference1Impl` (`MutablePropertyReference1Impl`
/// for a `var`) per user-delegated property, with its class, name, getter signature and flags `0`.
/// Derived from kotlinc output (`Holder` in `delegprop15r44a1a`); no line numbers.
/// The `$$delegatedProperties` entries of a class's (or object's) user-delegated properties, in declaration
/// order: the name, the getter's signature and whether it is a `var`.
/// The getter a `$$delegatedProperties` entry names. An `internal` property's getter carries the module suffix, as
/// the getter method does (`getY$main()I`; derived from kotlinc output, fixture `deleg15r44a1a6a`).
fn delegated_getter_name(symbol: &kt_front::symbols::PropertySymbol<'_>) -> String {
    let getter = crate::mangle::getter_name(&symbol.name, &symbol.ty);
    if code::module_mangled(symbol) {
        format!("{getter}${}", code::current_module_suffix())
    } else {
        getter
    }
}

pub(super) fn user_delegate_entries(
    initializers: &[kt_front::check::CheckedProperty<'_>],
) -> Result<Vec<(String, String, bool)>, String> {
    let mut entries = Vec::new();
    for initialized in initializers
        .iter()
        .filter(|initialized| initialized.delegate_accessors.is_some())
    {
        let descriptor = code::descriptor(&initialized.symbol.ty)?;
        let getter = delegated_getter_name(&initialized.symbol);
        entries.push((
            initialized.symbol.name.clone(),
            format!("{getter}(){descriptor}"),
            initialized.symbol.is_var,
        ));
    }
    Ok(entries)
}

/// The entries of a plain class's `$$delegatedProperties`, in one order: the class's user-delegated properties and
/// its member functions' local user delegates, as they are declared (`index`). Derived from kotlinc output (probe
/// `mixdeleg15u35a2bb`: `n` of `f`, `p`, `m` and `w` of `g`, `q` get `0`, `1`, `2`, `3`, `4` in source order; a `lazy`
/// is in neither the array nor the order).
pub(super) fn class_delegated_refs(
    checked: &CheckedClass<'_>,
) -> Result<Vec<DelegatedRef>, String> {
    let mut refs: Vec<(usize, DelegatedRef)> = Vec::new();
    for initialized in checked
        .property_initializers
        .iter()
        .filter(|initialized| initialized.delegate_accessors.is_some())
    {
        let descriptor = code::descriptor(&initialized.symbol.ty)?;
        let getter = delegated_getter_name(&initialized.symbol);
        refs.push((
            initialized.delegate_index,
            DelegatedRef::Property(
                initialized.symbol.name.clone(),
                format!("{getter}(){descriptor}"),
                initialized.symbol.is_var,
            ),
        ));
    }
    for (position, local) in checked
        .local_delegates
        .iter()
        .enumerate()
        .filter(|(_, local)| local.user)
    {
        refs.push((
            local.index,
            DelegatedRef::Local(local.name.clone(), local.mutable, position),
        ));
    }
    refs.sort_by_key(|(index, _)| *index);
    Ok(refs.into_iter().map(|(_, entry)| entry).collect())
}

/// The `<clinit>` that builds a plain class's `$$delegatedProperties` from its entries (see `class_delegated_refs`).
pub(super) fn delegated_refs_initializer(class: &str, refs: &[DelegatedRef]) -> MethodNode {
    let mut code = Code::default();
    emit_delegated_refs(&mut code, class, refs);
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_STATIC,
        name: "<clinit>".to_owned(),
        descriptor: "()V".to_owned(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}

/// The code that stores `$$delegatedProperties`: an array of the properties' `KProperty`, in `<clinit>`.
pub(super) fn emit_delegated_properties(
    code: &mut Code,
    class: &str,
    properties: &[(String, String, bool)],
) {
    let refs: Vec<DelegatedRef> = properties
        .iter()
        .map(|(name, signature, is_var)| {
            DelegatedRef::Property(name.clone(), signature.clone(), *is_var)
        })
        .collect();
    emit_delegated_refs(code, class, &refs);
}

/// Stores the array of a class's entries: a `PropertyReference1Impl` (`MutablePropertyReference1Impl` for a `var`) per
/// property, a `PropertyReference0Impl` (`MutablePropertyReference0Impl`) per member local named `<v#N>`, flags `0`.
pub(super) fn emit_delegated_refs(code: &mut Code, class: &str, refs: &[DelegatedRef]) {
    code.push_int(refs.len() as i32);
    code.insn(Insn::Type(
        op::ANEWARRAY,
        "kotlin/reflect/KProperty".to_owned(),
    ));
    code.insn(Insn::Var(op::ASTORE, 0));
    for (index, entry) in refs.iter().enumerate() {
        let (reference, name, second) = match entry {
            DelegatedRef::Property(name, signature, is_var) => (
                if *is_var {
                    "kotlin/jvm/internal/MutablePropertyReference1Impl"
                } else {
                    "kotlin/jvm/internal/PropertyReference1Impl"
                },
                name,
                signature.clone(),
            ),
            DelegatedRef::Local(name, is_var, position) => (
                if *is_var {
                    "kotlin/jvm/internal/MutablePropertyReference0Impl"
                } else {
                    "kotlin/jvm/internal/PropertyReference0Impl"
                },
                name,
                format!("<v#{position}>"),
            ),
        };
        code.insn(Insn::Var(op::ALOAD, 0));
        code.push_int(index as i32);
        code.insn(Insn::Type(op::NEW, reference.to_owned()));
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::Class(class.to_owned())));
        code.insn(Insn::Ldc(Constant::String(name.clone())));
        code.insn(Insn::Ldc(Constant::String(second)));
        code.push_int(0);
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            reference.to_owned(),
            "<init>".to_owned(),
            "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;I)V".to_owned(),
            false,
        ));
        code.op(op::AASTORE);
    }
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        class.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
}

pub(super) fn code_load_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "J" => op::LLOAD,
        "F" => op::FLOAD,
        "D" => op::DLOAD,
        "I" | "Z" | "C" | "B" | "S" => op::ILOAD,
        _ => op::ALOAD,
    }
}

pub(super) fn has_constant_initializer(checked: &CheckedClass<'_>, name: &str) -> bool {
    checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == name)
        .is_some_and(|initialized| {
            can_be_used_for_const_val(&initialized.symbol.ty)
                && is_constant_initializer(initialized.initializer.as_ref())
        })
}

/// Whether kotlinc sets `HAS_CONSTANT` for a `val` of this declared type: a non-null primitive (`Int`,
/// `Char`, `Boolean`, `Double`, the unsigned types) or `String`. `Any`, `CharSequence`, `Comparable<String>`
/// and `String?` do not. Derived from kotlinc output (fixture `constany15u35m2b`; `String?`, `Comparable<String>`
/// and the numeric types checked with a scratch `Shapes` class).
// Kotlin: compiler/fir/fir-serialization/src/org/jetbrains/kotlin/fir/serialization/FirElementSerializer.kt:serializeProperty
// (`canBeUsedForConstVal`; its definition is not in the fetched sources, so the list above is derived from kotlinc).
pub(crate) fn can_be_used_for_const_val(ty: &Type) -> bool {
    match ty {
        Type::Class {
            id,
            args,
            nullable: false,
            ..
        } => {
            args.is_empty()
                && id.package == "kotlin"
                && matches!(
                    id.relative.as_str(),
                    "Int"
                        | "Long"
                        | "Short"
                        | "Byte"
                        | "Char"
                        | "Boolean"
                        | "Float"
                        | "Double"
                        | "String"
                        | "UInt"
                        | "ULong"
                        | "UShort"
                        | "UByte"
                )
        }
        _ => false,
    }
}

/// Whether a property's initializer is a literal other than `null`: the property's `HAS_CONSTANT` flag
/// (for a `val`; a `var` never has it).
pub(super) fn is_constant_initializer(initializer: Option<&Expr<'_>>) -> bool {
    match initializer {
        Some(Expr::Const { value, .. }) => !matches!(value, kt_front::fir::Constant::Null),
        // A string template of literals and `const val`s is folded to a constant too (`"$APP $MAJOR"`),
        // so the `val` has `HAS_CONSTANT`. Derived from kotlinc output (fixture `compmeta15u41k9`).
        Some(Expr::Template { parts, .. }) => parts.iter().all(|part| match part {
            Expr::Const { value, .. } => !matches!(value, kt_front::fir::Constant::Null),
            Expr::GetProperty {
                property: kt_front::fir::PropertyTarget::Property(symbol),
                extension: None,
                ..
            } => code::is_const_property(symbol),
            _ => false,
        }),
        _ => false,
    }
}

/// The getters of an interface's properties, as functions of the interface: an abstract getter for a
/// property without a getter expression, and a default one whose body is the getter expression. They
/// are lowered with the interface's functions, but their metadata is the property's.
pub(crate) fn interface_getters<'a>(checked: &CheckedClass<'a>) -> Vec<CheckedFunction<'a>> {
    checked
        .symbol
        .properties
        .iter()
        .map(|property| {
            let body = checked
                .property_initializers
                .iter()
                .find(|initialized| initialized.symbol.name == property.name)
                .and_then(|initialized| initialized.getter.clone());
            let symbol = FunctionSymbol {
                name: crate::mangle::getter_name(&property.name, &property.ty),
                owner: property.owner.clone(),
                type_params: Vec::new(),
                receiver: None,
                params: Vec::new(),
                return_type: property.ty.clone(),
                visibility: property.visibility,
                modality: if body.is_some() {
                    Modality::Open
                } else {
                    Modality::Abstract
                },
                flags: Default::default(),
                jvm_name: None,
                jvm_descriptor: None,
                origin: property.origin,
                declaration: None,
                contract: Default::default(),
            };
            CheckedFunction {
                symbol: std::rc::Rc::new(symbol),
                order: 0,
                body: kt_front::fir::Body {
                    locals: Vec::new(),
                    parameters: Vec::new(),
                    defaults: Vec::new(),
                    body,
                    receiver_key: None,
                    return_key: None,
                },
                parameter_aliases: Vec::new(),
                return_alias: None,
            }
        })
        .collect()
}

/// An interface: an abstract interface with no constructor, whose member
/// functions are all abstract (its default methods are not lowered yet).
pub(super) fn interface_class<'a>(
    checked: &CheckedClass<'a>,
    companion: Option<&CheckedClass<'a>>,
    source_file: &str,
    facades: &Module<'a>,
    module: Option<&str>,
    sealed_subclasses: &[String],
) -> Result<ClassNode, String> {
    let symbol = &checked.symbol;
    let name = symbol.id.internal_name();
    let class_scope = class_type_scope(symbol)?;
    let class_fields = Fields {
        type_params: class_scope.clone(),
        ..Fields::default()
    };
    let only_interfaces = symbol.supertypes.iter().all(|ty| match ty {
        Type::Class { id, .. } if id.internal_name() == "kotlin/Any" => true,
        Type::Class { id, .. } => facades.is_interface(&id.internal_name()),
        _ => false,
    });
    let (interfaces, interface_metadata) =
        interface_supertypes(&symbol.supertypes, facades, &class_scope)?;
    let signature = class_signature(
        "java/lang/Object",
        &symbol.supertypes,
        facades,
        &class_scope,
        &class_scope,
    )?;
    if symbol.visibility != Visibility::Public
        || !symbol.constructors.is_empty()
        || !only_interfaces
    {
        return Err(format!(
            "interface {name}: only public interfaces without constructors are lowered yet"
        ));
    }
    let mut fields = Vec::new();
    if let (Some(companion_id), Some(field)) = (&symbol.companion, companion_simple_name(symbol)) {
        fields.push(FieldNode {
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
            name: field,
            descriptor: format!("L{};", companion_id.internal_name()),
            signature: None,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: vec![annotation("Lorg/jetbrains/annotations/NotNull;")],
        });
        // Non-private `const val`s and `@JvmField` properties of an interface's companion are
        // `public static final` fields on the interface itself.
        if let Some(companion) = companion {
            let companion_name = companion.symbol.id.internal_name();
            for property in &companion.symbol.properties {
                if code::is_const_property(property)
                    && property.visibility != Visibility::Private
                    && let Some(constant) = facades.const_value(&companion_name, &property.name)
                {
                    let descriptor = code::descriptor(&property.ty)?;
                    fields.push(FieldNode {
                        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
                        name: property.name.clone(),
                        descriptor,
                        signature: None,
                        constant: Some(constant),
                        visible_annotations: Vec::new(),
                        invisible_annotations: nullability(&property.ty)
                            .map(annotation)
                            .into_iter()
                            .collect(),
                    });
                } else if code::is_jvm_field(property) {
                    let descriptor = code::descriptor(&property.ty)?;
                    let mut invisible = vec![annotation("Lkotlin/jvm/JvmField;")];
                    invisible.extend(nullability(&property.ty).map(annotation));
                    fields.push(FieldNode {
                        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
                        name: property.name.clone(),
                        descriptor,
                        signature: generic_property_signature(&property.ty, &[], facades)?,
                        constant: None::<Constant>,
                        visible_annotations: Vec::new(),
                        invisible_annotations: invisible,
                    });
                }
            }
        }
    }
    let mut methods = Vec::new();
    let mut signatures = Vec::new();
    let mut lambdas = Vec::new();
    let mut member_methods: Vec<((u32, u32), Vec<MethodNode>)> = Vec::new();
    let getters = interface_getters(checked);
    for function in &getters {
        let line = symbol
            .properties
            .iter()
            .find(|p| crate::mangle::getter_name(&p.name, &p.ty) == function.symbol.name)
            .and_then(|p| p.declaration.map(|d| d.line))
            .unwrap_or(0);
        let (method, produced, _) = lower_function(function, facades, Some(&name), &class_fields)?;
        let mut group = vec![method];
        lambdas.extend(produced);
        group.extend(crate::facade::interface_default_method(
            &name, function, facades,
        )?);
        // An abstract `var` has an abstract setter after its getter, its parameter annotated with
        // its nullability (derived from kotlinc output).
        if let Some(property) = symbol.properties.iter().find(|p| {
            crate::mangle::getter_name(&p.name, &p.ty) == function.symbol.name && p.is_var
        }) && function.symbol.modality == Modality::Abstract
        {
            let descriptor = code::descriptor(&property.ty)?;
            let reference = descriptor.starts_with('L') || descriptor.starts_with('[');
            group.push(MethodNode {
                access: abstract_accessor_visibility(property) | op::ACC_ABSTRACT,
                name: code::setter_name(&property.name),
                descriptor: format!("({descriptor})V"),
                signature: generic_property_signature(&property.ty, &class_scope, facades)?
                    .map(|signature| format!("({signature})V")),
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
                visible_parameter_annotations: Vec::new(),
                annotable_parameters: None,
                invisible_parameter_annotations: if reference {
                    vec![
                        nullability(&property.ty)
                            .map(annotation)
                            .into_iter()
                            .collect(),
                    ]
                } else {
                    Vec::new()
                },
                code: None,
            });
        }
        let order = symbol
            .properties
            .iter()
            .find(|p| crate::mangle::getter_name(&p.name, &p.ty) == function.symbol.name)
            .and_then(|p| property_order(checked, &p.name));
        member_methods.push((member_key(line, order), group));
    }
    let function_arity = symbol.supertypes.iter().find_map(|ty| match ty {
        Type::Class { args, .. } if crate::lambda::is_function_type(ty) => Some(args.len() - 1),
        Type::Class { id, .. } => facades.function_arity(&id.internal_name()),
        _ => None,
    });
    for function in &checked.functions {
        let line = function
            .symbol
            .declaration
            .map_or(0, |declaration| declaration.line);
        let overrides_invoke = function_arity.is_some_and(|arity| {
            function.symbol.name == "invoke"
                && function.symbol.params.len() == arity
                && invoke_overrides_function_type(symbol, function, facades)
        });
        let function_fields = Fields {
            boxed_return: overrides_invoke || overrides_generic_primitive(checked, function),
            inherited_operator: inherits_operator(checked, function),
            library_return_status: library_return_status(checked, function),
            ..class_fields.clone()
        };
        let (method, produced, signature) =
            lower_function(function, facades, Some(&name), &function_fields)?;
        let mut group = vec![method];
        lambdas.extend(produced);
        group.extend(crate::facade::interface_default_method(
            &name, function, facades,
        )?);
        member_methods.push((member_key(line, Some(function.order)), group));
        signatures.push(signature);
    }
    member_methods.sort_by_key(|(key, _)| *key);
    methods.extend(member_methods.into_iter().flat_map(|(_, group)| group));
    methods.extend(lambdas);
    if let Some(companion_checked) = companion {
        methods.extend(jvm_static_bridges(checked, companion_checked, facades)?);
    }
    // An override with a narrower result (`Request.header(...): Request` over
    // `HttpMessage.header(...): HttpMessage`) gets a default bridge with the overridden erasure, on
    // the interface's line (kotlinc 2.4.21, `Request` in http4k-core).
    override_bridges(checked, &name, &mut methods, true)?;
    // Each default method is called through the interface by a bridge, which `$DefaultImpls` calls,
    // ordered by declaration line, then by the member's index on that line (matching the interface methods above;
    // derived from kotlinc output for `interface I { val zz get() = 1; fun aa() = 2; val mm get() = 3 }`).
    let mut own_defaults: Vec<((u32, u32), &CheckedFunction<'a>)> = getters
        .iter()
        .filter(|f| f.symbol.modality != Modality::Abstract)
        .map(|f| {
            let property = symbol
                .properties
                .iter()
                .find(|p| crate::mangle::getter_name(&p.name, &p.ty) == f.symbol.name);
            let line = property
                .and_then(|p| p.declaration.map(|d| d.line))
                .unwrap_or(0);
            let order = property.and_then(|p| property_order(checked, &p.name));
            (member_key(line, order), f)
        })
        .chain(
            checked
                .functions
                .iter()
                .filter(|f| f.symbol.modality != Modality::Abstract)
                .map(|f| {
                    let line = f.symbol.declaration.map_or(0, |d| d.line);
                    (member_key(line, Some(f.order)), f)
                }),
        )
        .collect();
    own_defaults.sort_by_key(|(key, _)| *key);
    for (_, function) in own_defaults {
        let descriptor = code::function_descriptor(&function.symbol)?;
        let parameters = code::parameter_list(&function.symbol)?;
        methods.push(default_access_bridge(
            &name,
            &function.symbol.name,
            &descriptor,
            &parameters,
            result_of(&descriptor),
            checked.start_line,
            last_is_vararg(&function.symbol.params),
        ));
    }
    // The defaults an interface inherits from its superinterfaces are bridged in it too, with
    // superinterface type arguments substituted (e.g. `Store<OUT> : LensInjector<OUT, Request>`).
    for (method, descriptor, _parameters, default_symbol) in inherited_defaults(checked, facades) {
        let subst = match &default_symbol.owner {
            Owner::Class(declaring) => {
                facades.supertype_substitution(&name, &declaring.internal_name())
            }
            _ => std::collections::HashMap::new(),
        };
        let (sub_params, sub_result, _) =
            substituted_default_signature(&default_symbol, &subst, facades)?;
        methods.push(default_access_bridge(
            &name,
            &method,
            &descriptor,
            &sub_params,
            &sub_result,
            inherited_line(checked),
            last_is_vararg(&default_symbol.params),
        ));
    }
    if let (Some(companion_id), Some(field)) = (&symbol.companion, companion_simple_name(symbol)) {
        let (clinit, clinit_lambdas) = interface_companion_initializer(
            &name,
            &companion_id.internal_name(),
            &field,
            companion,
            facades,
        )?;
        methods.extend(clinit_lambdas);
        methods.push(clinit);
    }
    let impls = default_impls_id(&symbol.id);
    let mut property_signatures = Vec::new();
    for property in &symbol.properties {
        let descriptor = code::descriptor(&property.ty)?;
        // An abstract property is `final` in the interface's flags with its modality (`ABSTRACT`, 32);
        // a default getter is open (16), and its getter is written with that modality too.
        let default_getter = checked.property_initializers.iter().any(|initialized| {
            initialized.symbol.name == property.name && initialized.getter.is_some()
        });
        let modality = if default_getter {
            OPEN_BITS
        } else {
            ABSTRACT_BITS
        };
        // An abstract `var` is a `var` with a setter (`IS_VAR`, `HAS_SETTER`).
        let abstract_var = property.is_var && !default_getter;
        property_signatures.push(PropertySignature {
            receiver_outer_arguments: Vec::new(),
            delegate_method: None,
            type_parameter_offset: 0,
            type_parameters: Vec::new(),
            enum_constructor: false,
            declared: property
                .declaration
                .map_or(0, |declaration| declaration.line),
            order: property
                .declaration
                .map_or(0, |declaration| declaration.order),
            has_field: false,
            receiver: None,
            field_name: None,
            explicit_accessor_flags: false,
            setter_flags: 0,
            setter_parameter: None,
            getter_flags: if default_getter {
                0x40 | (visibility_bits(property.visibility) << 1) | OPEN_BITS
            } else {
                0
            },
            type_parameter: code::type_parameter_reference(
                &class_scope,
                &class_scope,
                &property.ty,
            ),
            arguments: code::type_argument_refs(&class_scope, &class_scope, &property.ty)?,
            outer_arguments: code::outer_type_argument_refs(
                &class_scope,
                &class_scope,
                &property.ty,
            )?,
            field_descriptor: None,
            flags: 518
                + modality
                + if abstract_var {
                    IS_VAR_BIT | HAS_SETTER_BIT
                } else {
                    0
                },
            enhanced: property.ty.is_enhanced(),
            name: property.name.clone(),
            class_name: code::metadata_class(&property.ty)?,
            nullable: code::is_marked_nullable(&property.ty),
            alias: code::type_alias_ref(&class_scope, &class_scope, &property.ty)?,
            extension: property.ty.is_extension_function(),
            flexible: None,
            backing_field_annotations: Vec::new(),
            jvm_flags: 0,
            getter_name: crate::mangle::getter_name(&property.name, &property.ty),
            getter_descriptor: format!("(){descriptor}"),
            setter_name: if abstract_var {
                code::setter_name(&property.name)
            } else {
                String::new()
            },
            setter_descriptor: if abstract_var {
                format!("({descriptor})V")
            } else {
                String::new()
            },
            annotations: Vec::new(),
            synthetic_method: None,
        });
    }
    let has_defaults = getters.iter().chain(&checked.functions).any(|f| {
        f.symbol.modality != Modality::Abstract || f.body.defaults.iter().any(Option::is_some)
    }) || !inherited_defaults(checked, facades).is_empty();
    let modality = if symbol.modality == kt_front::symbols::Modality::Sealed {
        SEALED_MODALITY
    } else {
        ABSTRACT_MODALITY
    };
    let fun_interface = if symbol.is_fun_interface {
        FUN_INTERFACE
    } else {
        0
    };
    let iface_deprecation = checked
        .deprecated
        .clone()?
        .map(crate::facade::deprecation_of);
    let iface_meta_annotations: Vec<kt_metadata::MetaAnnotation> =
        iface_deprecation.iter().map(|d| d.meta.clone()).collect();
    let (d1, d2) = encode_class(
        &name,
        DEFAULT_FLAGS + INTERFACE_KIND + modality + fun_interface,
        "kotlin/Any",
        &[],
        None,
        None,
        false,
        &interface_metadata,
        0,
        None,
        &[],
        &property_signatures,
        &signatures,
        sealed_subclasses,
        &[],
        companion_simple_name(symbol).as_deref(),
        &symbol.nested,
        module,
        INTERFACE_JVM_FLAGS,
        false,
        &metadata_type_parameters(symbol, facades, &class_scope)?,
        None,
        &iface_meta_annotations,
        facades.inner_outers(),
        0,
        &[],
    );
    let mut inner_classes = Vec::new();
    if symbol.id.relative.contains('.') {
        inner_classes.push(inner_class_entry(&symbol.id));
    }
    if let Some(companion) = &symbol.companion {
        inner_classes.push(inner_class_entry(companion));
    }
    let companion_name = companion_simple_name(symbol);
    inner_classes.extend(
        symbol
            .nested
            .iter()
            .filter(|nested| Some(*nested) != companion_name.as_ref())
            .map(|nested| {
                inner_class_entry(&kt_front::names::ClassId::new(
                    symbol.id.package.clone(),
                    format!("{}.{nested}", symbol.id.relative),
                ))
            }),
    );
    if has_defaults {
        inner_classes.push(inner_class_entry(&impls));
    }
    let mut visible_annotations = Vec::new();
    if let Some(deprecation) = &iface_deprecation {
        visible_annotations.push(deprecation.class_file.clone());
    }
    visible_annotations.push(metadata_annotation(CLASS_KIND, d1, d2));
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC
            | op::ACC_INTERFACE
            | op::ACC_ABSTRACT
            | if iface_deprecation.is_some() {
                op::ACC_DEPRECATED
            } else {
                0
            },
        name,
        signature,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces,
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes,
        visible_annotations,
        invisible_annotations: Vec::new(),
        fields,
        methods,
    })
}

/// The synthetic constructor of a sealed class (or of a class with a value class parameter) that its
/// subclasses (or callers) call:
/// The line of a constructor's default-value check: marked again after an inline default's expansion.
pub(super) fn mark_after_expansion(code: &mut Code<'_>, line: u32, after_expansion: &mut bool) {
    if std::mem::take(after_expansion) {
        code.line_forced(line);
    } else {
        code.line(line);
    }
}

/// `Shape(params..., DefaultConstructorMarker $constructor_marker) { this(params...); }`.
pub(super) fn sealed_marker_constructor(
    class: &str,
    parameters: &[&kt_front::symbols::ValueParam],
    descriptor: &str,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let mut slots = Vec::new();
    for parameter in parameters {
        let param_desc = code::descriptor(&parameter.ty)?;
        let slot = code.anonymous_parameter(&parameter.name, &param_desc, start);
        slots.push((slot, param_desc));
    }
    code.anonymous_parameter(
        "$constructor_marker",
        "Lkotlin/jvm/internal/DefaultConstructorMarker;",
        start,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    for (slot, param_desc) in &slots {
        code.load(param_desc, *slot);
    }
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.to_owned(),
        "<init>".to_owned(),
        descriptor.to_owned(),
        false,
    ));
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let close = descriptor.rfind(')').unwrap_or(0);
    let marker_descriptor = format!(
        "{}Lkotlin/jvm/internal/DefaultConstructorMarker;)V",
        &descriptor[..close]
    );
    Ok(MethodNode {
        access: op::ACC_PUBLIC | op::ACC_SYNTHETIC,
        name: "<init>".to_owned(),
        descriptor: marker_descriptor,
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    })
}

/// An `enum class` with entries and no constructor parameters, properties or member functions.
/// kotlinc gives it the superclass `Enum<C>` with the private constructor `(String, int)`, the entry
/// fields, `$VALUES` and `$ENTRIES`, and the members `values`, `valueOf`, `getEntries` and the
/// synthetic `$values`, which the static initializer calls to build the array.
pub(super) fn enum_class<'a>(
    checked: &CheckedClass<'a>,
    companion: Option<&CheckedClass<'a>>,
    source_file: &str,
    module: Option<&str>,
    facades: &Module<'a>,
) -> Result<ClassNode, String> {
    let symbol = &checked.symbol;
    let name = symbol.id.internal_name();
    let array = format!("[L{name};");
    let entries_descriptor = "Lkotlin/enums/EnumEntries;";
    let private = symbol.visibility == Visibility::Private;
    if symbol.modality != Modality::Final
        || !(private || symbol.visibility == Visibility::Public)
        || !symbol.type_params.is_empty()
        || symbol
            .nested
            .iter()
            .any(|nested| Some(nested) != companion_simple_name(symbol).as_ref())
        || symbol.is_inner
        // A constructor `var` is lowered only with `@JvmField` (a field, no accessors, not final; probes `b1a`, `b1b`
        // of row 15r44a5g1b1b1, derived from kotlinc output). Without it the accessors are not derived yet, so the enum
        // is refused.
        || symbol.properties.iter().any(|property| {
            property.name != "entries"
                && match property.constructor_parameter {
                    Some(_) => property.is_var && !code::is_jvm_field(property),
                    None => !enum_body_property_lowered(checked, property),
                }
        })
        || symbol
            .supertypes
            .iter()
            .any(|ty| !matches!(ty, Type::Class { id, .. } if id.internal_name() == "kotlin/Enum"))
    {
        return Err(format!(
            "enum {name}: only enums with plain body properties (row 15u14b15b) and no nested classes are lowered yet"
        ));
    }
    let [constructor] = symbol.constructors.as_slice() else {
        return Err(format!("enum {name}: one primary constructor is expected"));
    };
    // A `vararg` parameter is its array (`[I`, `[Ljava/lang/String;`), as a class's constructor (`parameter_descriptor`).
    let parameter_descriptors: String = constructor
        .params
        .iter()
        .map(code::parameter_descriptor)
        .collect::<Result<_, _>>()?;
    let enum_constructor_descriptor = format!("(Ljava/lang/String;I{parameter_descriptors})V");
    // The enum's constructor parameters, by name and descriptor: the marker constructor takes them after the name and
    // the ordinal.
    let enum_parameters: Vec<(String, String)> = constructor
        .params
        .iter()
        .map(|parameter| {
            Ok((
                parameter.name.clone(),
                code::parameter_descriptor(parameter)?,
            ))
        })
        .collect::<Result<_, String>>()?;
    // `ACC_VARARGS` only when the last parameter is the `vararg` (`constructor_method.rs`).
    let vararg = constructor
        .params
        .last()
        .is_some_and(|parameter| parameter.vararg_element.is_some());
    let entries = &symbol.enum_entries;
    // An enum with an entry body, or with an abstract member, is abstract: its entries are subclasses.
    let abstract_enum = checked
        .functions
        .iter()
        .any(|function| function.symbol.modality == Modality::Abstract);
    let companion_info = match (&symbol.companion, companion) {
        (None, _) => None,
        (Some(_), Some(companion)) => Some((
            companion.symbol.id.internal_name(),
            companion_simple_name(symbol).unwrap_or_default(),
        )),
        (Some(_), None) => {
            return Err(format!("enum {name}: a companion is expected"));
        }
    };
    // A companion's properties and `init` blocks are static members of the enum, written by its static initializer
    // after `$ENTRIES` and the companion (`companion_property_steps`). A companion with only functions has none.
    let companion_steps = companion.filter(|companion| {
        !companion.property_initializers.is_empty() || !companion.init_blocks.is_empty()
    });

    let mut fields: Vec<FieldNode> = Vec::new();
    if let Some((companion_name, field)) = &companion_info {
        fields.push(FieldNode {
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
            name: field.clone(),
            descriptor: format!("L{companion_name};"),
            signature: None,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: vec![annotation("Lorg/jetbrains/annotations/NotNull;")],
        });
    }
    // A constructor property is a private field, emitted BEFORE the enum entry static fields
    // (matching kotlinc's field order), with its generic `Signature` and nullability annotation.
    for property in symbol
        .properties
        .iter()
        .filter(|property| property.constructor_parameter.is_some())
    {
        let descriptor = code::descriptor(&property.ty)?;
        // A `@JvmField` constructor `val` is a public (or protected) final field with the `JvmField` annotation before
        // the nullability one (derived from kotlinc output, probe `p2`: `public final int code`).
        let jvm_field = code::is_jvm_field(property);
        let access = if !jvm_field {
            op::ACC_PRIVATE
        } else if property.visibility == Visibility::Protected {
            op::ACC_PROTECTED
        } else {
            op::ACC_PUBLIC
        };
        // A `@JvmField` constructor `var` is not final (derived from kotlinc output, probe `b1a`: `public int code`).
        fields.push(FieldNode {
            access: access | if property.is_var { 0 } else { op::ACC_FINAL },
            name: property.name.clone(),
            descriptor,
            signature: generic_property_signature(&property.ty, &[], facades)?,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: jvm_field
                .then(|| annotation("Lkotlin/jvm/JvmField;"))
                .into_iter()
                .chain(nullability(&property.ty).map(annotation))
                .collect(),
        });
    }
    // A body property with an initializer has a private field after the constructor properties' (kotlinc
    // order: `code`, `zz`, `count`, then the entries); a `var`'s is not final (derived from kotlinc output).
    for property in symbol
        .properties
        .iter()
        .filter(|p| is_enum_body_property(p))
    {
        if !has_enum_body_field(checked, property) {
            continue;
        }
        // A `@JvmField` body property's field is public (or protected) with the `JvmField` annotation before the
        // nullability one (derived from kotlinc output, probe `p2`: `public int tag`).
        let jvm_field = code::is_jvm_field(property);
        let access = if !jvm_field {
            op::ACC_PRIVATE
        } else if property.visibility == Visibility::Protected {
            op::ACC_PROTECTED
        } else {
            op::ACC_PUBLIC
        };
        fields.push(FieldNode {
            access: access | if property.is_var { 0 } else { op::ACC_FINAL },
            name: property.name.clone(),
            descriptor: code::descriptor(&property.ty)?,
            signature: generic_property_signature(&property.ty, &[], facades)?,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: jvm_field
                .then(|| annotation("Lkotlin/jvm/JvmField;"))
                .into_iter()
                .chain(nullability(&property.ty).map(annotation))
                .collect(),
        });
    }
    // The companion's static fields go before the entries (`bySymbol` before `ADD` in kotlinc's output), after the
    // body properties. They are made with the static initializer below and spliced in here.
    let companion_fields_at = fields.len();
    fields.extend(entries.iter().map(|entry| FieldNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL | op::ACC_ENUM,
        name: entry.clone(),
        descriptor: format!("L{name};"),
        signature: None,
        constant: None::<Constant>,
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
    }));
    let synthetic = op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL | op::ACC_SYNTHETIC;
    for (field, descriptor) in [
        ("$VALUES", array.as_str()),
        ("$ENTRIES", entries_descriptor),
    ] {
        fields.push(FieldNode {
            access: synthetic,
            name: field.to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
    }

    let parameters: Vec<(String, String)> = constructor
        .params
        .iter()
        .map(|parameter| {
            Ok((
                parameter.name.clone(),
                code::parameter_descriptor(parameter)?,
            ))
        })
        .collect::<Result<_, String>>()?;
    let enum_ctor_sig = {
        let mut text = String::from("(");
        for parameter in &constructor.params {
            match &parameter.vararg_element {
                // The array of a `vararg`: `[` and the element's generic form (`[LOuter<Ljava/lang/String;>.In;`,
                // probe `enumva`; `[I` for `Int`, probe `enumplain`).
                Some(element) => {
                    text.push('[');
                    match parameter_generic_signature(element, facades)? {
                        Some(sig) => text.push_str(&sig),
                        None => text.push_str(&code::descriptor(element)?),
                    }
                }
                None => match parameter_generic_signature(&parameter.ty, facades)? {
                    Some(sig) => text.push_str(&sig),
                    None => text.push_str(&code::descriptor(&parameter.ty)?),
                },
            }
        }
        text.push_str(")V");
        Some(text)
    };
    let stored: Vec<Option<(String, String)>> = constructor
        .params
        .iter()
        .map(|parameter| {
            symbol
                .properties
                .iter()
                .find(|property| {
                    property.constructor_parameter.is_some() && property.name == parameter.name
                })
                .map(|property| Ok((property.name.clone(), code::descriptor(&property.ty)?)))
                .transpose()
        })
        .collect::<Result<_, String>>()?;
    let class_file = match symbol.origin {
        Origin::Source { file } => file,
        _ => 0,
    };
    let (enum_ctor, enum_ctor_lambdas) = enum_constructor(
        &name,
        class_file,
        checked.line,
        &parameters,
        &stored,
        &enum_constructor_descriptor,
        vararg,
        enum_ctor_sig,
        &checked.property_initializers,
        facades,
    )?;
    let mut methods = vec![enum_ctor];
    methods.extend(enum_ctor_lambdas);
    // A public constructor property has a getter (emitted before member functions); a private one
    // is read directly from its field.
    for property in symbol
        .properties
        .iter()
        .filter(|property| property.constructor_parameter.is_some())
        .filter(|property| property.visibility != Visibility::Private)
        .filter(|property| !code::is_jvm_field(property))
    {
        let descriptor = code::descriptor(&property.ty)?;
        let mut getter = getter_method(
            &name,
            checked.line,
            property,
            &crate::mangle::getter_name(&property.name, &property.ty),
            &descriptor,
            None,
            None,
            &[],
            None,
            None,
            facades,
        )?;
        getter.signature = generic_property_signature(&property.ty, &[], facades)?
            .map(|signature| format!("(){signature}"));
        methods.push(getter);
    }
    // Body property accessors and member functions, in declaration order (`member_key`, as a class's).
    let mut groups: Vec<((u32, u32), Vec<MethodNode>)> = Vec::new();
    for property in symbol
        .properties
        .iter()
        .filter(|p| is_enum_body_property(p))
        // A `@JvmField` body property has no accessors (derived from kotlinc output, probe `p2`).
        .filter(|p| !code::is_jvm_field(p))
    {
        let descriptor = code::descriptor(&property.ty)?;
        let line = property_line(property, checked);
        let initialized = checked
            .property_initializers
            .iter()
            .find(|initialized| initialized.symbol.name == property.name);
        let mut getter = getter_method(
            &name,
            line,
            property,
            &crate::mangle::getter_name(&property.name, &property.ty),
            &descriptor,
            initialized.and_then(|initialized| initialized.getter.as_ref()),
            initialized.and_then(|initialized| initialized.getter_field),
            initialized.map_or(&[], |initialized| initialized.locals.as_slice()),
            None,
            None,
            facades,
        )?;
        getter.signature = generic_property_signature(&property.ty, &[], facades)?
            .map(|signature| format!("(){signature}"));
        let mut accessors = vec![getter];
        if property.is_var {
            let mut setter = setter_method(
                &name,
                code::default_setter_line(property, line),
                property,
                &descriptor,
                facades,
            );
            setter.signature = generic_property_signature(&property.ty, &[], facades)?
                .map(|signature| format!("({signature})V"));
            accessors.push(setter);
        }
        groups.push((
            member_key(line, property_order(checked, &property.name)),
            accessors,
        ));
    }
    let mut signatures = Vec::new();
    let mut overloads = Vec::new();
    for function in &checked.functions {
        let (method, produced, signature) =
            lower_function(function, facades, Some(&name), &Fields::default())?;
        overloads.extend(crate::facade::overload_methods(
            function,
            facades,
            Some(&name),
            &name,
            &method,
        )?);
        let line = function
            .symbol
            .declaration
            .map_or(checked.line, |declaration| declaration.line);
        let mut group = vec![method];
        group.extend(produced);
        group.extend(crate::facade::default_method(
            function,
            facades,
            Some(&name),
        )?);
        groups.push((member_key(line, Some(function.order)), group));
        signatures.push(signature);
    }
    groups.sort_by_key(|(key, _)| *key);
    methods.extend(groups.into_iter().flat_map(|(_, group)| group));
    methods.extend(overloads);
    methods.push(enum_values(&name, &array));
    methods.push(enum_value_of(&name));
    methods.push(enum_get_entries(&name, entries_descriptor));
    methods.push(enum_build_values(&name, entries, &array));
    let (initializer, lambdas, companion_statics) = enum_initializer(
        &name,
        match symbol.origin {
            Origin::Source { file } => file,
            _ => 0,
        },
        checked.entry_line,
        &checked.entry_lines,
        entries,
        &symbol.enum_entry_bodies,
        &array,
        entries_descriptor,
        companion_info
            .as_ref()
            .map(|(companion_name, field)| (companion_name.as_str(), field.as_str())),
        companion_steps.map(|companion| (checked, companion)),
        &EnumArguments {
            calls: &checked.entry_calls,
            locals: &checked.entry_locals,
            constructor: &enum_constructor_descriptor,
            facades,
        },
    )?;
    fields.splice(companion_fields_at..companion_fields_at, companion_statics);
    methods.extend(lambdas);
    // The static bridges of the companion's `@JvmStatic` members come after the static initializer's lambdas, as the
    // companion's statics are built before them for an ordinary class (derived from kotlinc output, probes `p3` and
    // `s15h246e` of row 15h246e: `public static final Level parse(String)` after `lazyCodes_delegate$lambda$0`).
    if let Some(companion_checked) = companion {
        methods.extend(jvm_static_bridges(checked, companion_checked, facades)?);
    }
    // The synthetic constructor with the `DefaultConstructorMarker` is the superclass call of an entry's body.
    if abstract_enum || !symbol.enum_entry_bodies.is_empty() {
        methods.push(enum_marker_constructor(
            &name,
            &enum_constructor_descriptor,
            &enum_parameters,
        )?);
    }
    methods.push(initializer);

    let visibility = if private {
        PRIVATE_VISIBILITY
    } else {
        DEFAULT_FLAGS
    };
    let enum_super_arg = TypeArgRef::Class {
        name: name.clone(),
        nullable: false,
        alias: None,
        parameter_name: None,
        outer_arguments: Vec::new(),
    };
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/FunctionCodegen.kt:calculateMethodFlags
    // (the enum constructor of a `vararg` is `ACC_VARARGS`, derived from kotlinc output, probe `enumplain`:
    // `private E(String, int, int[])` with flags `0x0082`). The metadata's `ValueParameter` of a `vararg` is the
    // element's `vararg_element_type`, as the class's primary constructor writes it (`lower.rs`, derived from kotlinc
    // output, probe `enumplain`).
    let enum_ctor_params: Vec<ValueParameter> = constructor
        .params
        .iter()
        .map(|parameter| {
            let (class_name, arguments, vararg_element) = match &parameter.vararg_element {
                Some(element) => (
                    code::vararg_class_name(element),
                    if code::is_primitive_vararg(element) {
                        Vec::new()
                    } else {
                        code::type_args_refs(
                            &[],
                            &[],
                            &[kt_front::types::TypeArg::Type(
                                kt_front::types::Variance::Invariant,
                                element.clone(),
                            )],
                        )?
                    },
                    Some(Box::new(code::type_signature_ref(&[], &[], element)?)),
                ),
                None => (
                    code::metadata_class(&parameter.ty)?,
                    code::type_argument_refs(&[], &[], &parameter.ty)?,
                    None,
                ),
            };
            Ok::<_, String>(ValueParameter {
                noinline: parameter.noinline,
                crossinline: parameter.crossinline,
                name: parameter.name.clone(),
                class_name,
                nullable: code::is_marked_nullable(&parameter.ty),
                type_parameter: None,
                arguments,
                declares_default: parameter.has_default,
                alias: code::type_alias_ref(&[], &[], &parameter.ty)?,
                extension: parameter.ty.is_extension_function(),
                vararg_element,
                flexible: None,
            })
        })
        .collect::<Result<_, _>>()?;
    let mut enum_property_signatures = Vec::new();
    for property in symbol
        .properties
        .iter()
        .filter(|property| property.constructor_parameter.is_some())
    {
        let descriptor = code::descriptor(&property.ty)?;
        let private_prop = property.visibility == Visibility::Private;
        let jvm_field = code::is_jvm_field(property);
        enum_property_signatures.push(PropertySignature {
            receiver_outer_arguments: Vec::new(),
            delegate_method: None,
            type_parameter_offset: 0,
            type_parameters: Vec::new(),
            enum_constructor: true,
            declared: property
                .declaration
                .map_or(checked.line, |declaration| declaration.line),
            order: property
                .declaration
                .map_or(0, |declaration| declaration.order),
            has_field: true,
            receiver: None,
            field_name: None,
            // A `@JvmField` property has no getter: it writes its accessor flags (its visibility) and `hasAnnotations`
            // in its flags (derived from kotlinc output, probe `p2`).
            explicit_accessor_flags: jvm_field,
            // A `@JvmField` var has no setter method, but its setter flags carry the visibility (probe `b1a`, as a
            // body `var`: `enum_body_property_signature`).
            setter_flags: if jvm_field && property.is_var {
                visibility_bits(property.visibility) << 1
            } else {
                0
            },
            setter_parameter: None,
            getter_flags: if jvm_field {
                visibility_bits(property.visibility) << 1
            } else {
                0
            },
            arguments: code::type_argument_refs(&[], &[], &property.ty)?,
            outer_arguments: code::outer_type_argument_refs(&[], &[], &property.ty)?,
            type_parameter: None,
            // The field's descriptor is written when the class id does not map to it, as for a class's property
            // (`lower.rs`; a nullable `Int` is `Ljava/lang/Integer;`; derived from kotlinc output, probe `e` of
            // row 15r44a5g1b1b2).
            field_descriptor: field_descriptor_written(&property.ty, &descriptor)
                .then(|| descriptor.clone()),
            // The visibility of a `@JvmField` property is in its flags (`512`, `visibility_bits << 1`, `hasAnnotations`):
            // public `519`, protected `517` (derived from kotlinc output, probes `p2`, `p3`).
            // A `@JvmField` var adds the var and setter bits (`1799` public, probe `b1a`).
            flags: if jvm_field {
                let base = 512 | (visibility_bits(property.visibility) << 1) | 1;
                if property.is_var {
                    base | IS_VAR_BIT | HAS_SETTER_BIT
                } else {
                    base
                }
            } else if private_prop {
                514
            } else {
                0
            },
            enhanced: property.ty.is_enhanced(),
            name: property.name.clone(),
            class_name: code::metadata_class(&property.ty)?,
            nullable: code::is_marked_nullable(&property.ty),
            alias: code::type_alias_ref(&[], &[], &property.ty)?,
            extension: property.ty.is_extension_function(),
            flexible: None,
            // A `@JvmField` property's field carries the annotation in its metadata (probe `p2`, field 34).
            backing_field_annotations: if jvm_field {
                vec![kt_metadata::MetaAnnotation::new("kotlin/jvm/JvmField")]
            } else {
                Vec::new()
            },
            jvm_flags: 0,
            getter_name: if private_prop || jvm_field {
                String::new()
            } else {
                crate::mangle::getter_name(&property.name, &property.ty)
            },
            getter_descriptor: if private_prop || jvm_field {
                String::new()
            } else {
                format!("(){descriptor}")
            },
            setter_name: String::new(),
            setter_descriptor: String::new(),
            annotations: Vec::new(),
            synthetic_method: None,
        });
    }
    for property in symbol
        .properties
        .iter()
        .filter(|p| is_enum_body_property(p))
    {
        enum_property_signatures.push(enum_body_property_signature(checked, property)?);
    }
    let (d1, d2) = encode_class(
        &name,
        visibility + ENUM_KIND + ENUM_HAS_ENTRIES,
        "kotlin/Enum",
        std::slice::from_ref(&enum_super_arg),
        None,
        None,
        false,
        &[],
        0,
        Some(&ConstructorSignature {
            jvm_name: None,
            parameters: enum_ctor_params,
            // A parameter of an inner class of a generic class is written with its outer type's arguments (probe
            // `enumctor`: `E(x: LOuter<String>.In)` writes `outer_type` `Outer<String>` in the constructor's parameter).
            parameter_outer_arguments: constructor
                .params
                .iter()
                .map(|parameter| match &parameter.vararg_element {
                    Some(_) => Ok(Vec::new()),
                    None => code::outer_type_argument_refs(&[], &[], &parameter.ty),
                })
                .collect::<Result<_, String>>()?,
            descriptor: enum_constructor_descriptor.clone(),
            flags: PRIVATE_VISIBILITY,
            annotations: Vec::new(),
        }),
        &[],
        &enum_property_signatures,
        &signatures,
        &[],
        entries,
        companion_info.as_ref().map(|(_, field)| field.as_str()),
        &symbol.nested,
        module,
        0,
        false,
        &[],
        None,
        &[],
        facades.inner_outers(),
        0,
        &[],
    );
    let mut inner_classes = Vec::new();
    if symbol.id.relative.contains('.') {
        inner_classes.push(inner_class_entry(&symbol.id));
    }
    if let Some(companion) = &symbol.companion {
        inner_classes.push(inner_class_entry(companion));
    }
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: if private { 0 } else { op::ACC_PUBLIC }
            | if abstract_enum {
                op::ACC_ABSTRACT
            } else if symbol.enum_entry_bodies.is_empty() {
                // An enum whose entries have bodies is open, not final (derived from kotlinc output: `public class E`
                // of probe `en1`, `enumbody15u14b15b` is final).
                op::ACC_FINAL
            } else {
                0
            }
            | op::ACC_SUPER
            | op::ACC_ENUM,
        name: name.clone(),
        signature: Some(format!("Ljava/lang/Enum<L{name};>;")),
        super_name: Some("java/lang/Enum".to_owned()),
        interfaces: Vec::new(),
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes,
        visible_annotations: vec![metadata_annotation(CLASS_KIND, d1, d2)],
        invisible_annotations: Vec::new(),
        fields,
        methods,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn enum_constructor<'a>(
    class: &str,
    file: usize,
    line: u32,
    parameters: &[(String, String)],
    stored: &[Option<(String, String)>],
    descriptor: &str,
    vararg: bool,
    signature: Option<String>,
    initializers: &[kt_front::check::CheckedProperty<'a>],
    facades: &Module<'a>,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    code.owner = class.to_owned();
    code.file = file;
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let name_slot = code.anonymous_parameter("$enum$name", "Ljava/lang/String;", start);
    let ordinal_slot = code.anonymous_parameter("$enum$ordinal", "I", start);
    let slots: Vec<u16> = parameters
        .iter()
        .map(|(name, descriptor)| code.anonymous_parameter(name, descriptor, start))
        .collect();
    code.line(line);
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Var(op::ALOAD, i32::from(name_slot)));
    code.insn(Insn::Var(op::ILOAD, i32::from(ordinal_slot)));
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        "java/lang/Enum".to_owned(),
        "<init>".to_owned(),
        ENUM_CONSTRUCTOR_DESCRIPTOR.to_owned(),
        false,
    ));
    for ((_, descriptor), (slot, store)) in parameters.iter().zip(slots.iter().zip(stored)) {
        if let Some((field, field_descriptor)) = store {
            code.insn(Insn::Var(op::ALOAD, 0));
            code.load(descriptor, *slot);
            code.insn(Insn::Field(
                op::PUTFIELD,
                class.to_owned(),
                field.clone(),
                field_descriptor.clone(),
            ));
        }
    }
    // The body initializers run after the constructor properties are stored, on the enum's header
    // line for the return (as an ordinary class's constructor; fixture `enumbody15u14b15b`).
    let lambdas = if initializers.is_empty() {
        Vec::new()
    } else {
        initialize_properties(&mut code, class, facades, initializers, false)?;
        let lambdas = std::mem::take(&mut code.lambdas);
        code.line(line);
        lambdas
    };
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let method = MethodNode {
        access: op::ACC_PRIVATE | if vararg { op::ACC_VARARGS } else { 0 },
        name: "<init>".to_owned(),
        descriptor: descriptor.to_owned(),
        signature,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    };
    Ok((method, lambdas))
}

/// A body property of an enum (not a constructor property, not the synthetic `entries`).
pub(super) fn is_enum_body_property(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property.name != "entries" && property.constructor_parameter.is_none()
}

/// Whether an enum's body property is lowered: a public, final, non-const, non-lateinit, plain
/// property with no receiver, delegate, custom setter or `override`, whose field (when it has an
/// initializer) or getter is written. Other shapes are refused with row 15u14b15b.
pub(super) fn enum_body_property_lowered(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> bool {
    if property.constructor_parameter.is_some() {
        return true;
    }
    let initialized = checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == property.name);
    // A `@JvmField` property may be `protected` or `internal` too: its field has that visibility (`protected`) or is
    // public (`internal`), with no accessor (derived from kotlinc output, probe `b3`, row 15r44a5g1b1b3).
    let visible = property.visibility == Visibility::Public
        || (code::is_jvm_field(property)
            && matches!(
                property.visibility,
                Visibility::Protected | Visibility::Internal
            ));
    visible
        && property.modality == Modality::Final
        && !property.is_lateinit
        && !code::is_const_property(property)
        && property.receiver.is_none()
        && !overrides(property)
        && !code::has_custom_setter(property)
        && delegate_of(checked, &property.name).is_none()
        && property.declaration.is_some()
        && initialized.is_some_and(|initialized| {
            initialized.initializer.is_some() || initialized.getter.is_some()
        })
}

/// Whether an enum's body property has a backing field: it has an initializer.
pub(super) fn has_enum_body_field(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> bool {
    checked.property_initializers.iter().any(|initialized| {
        initialized.symbol.name == property.name && initialized.initializer.is_some()
    })
}

/// The metadata signature of an enum body property (`enum_body_property_lowered`): the flags of a
/// public property, as `class_node` writes them, with the getter and setter of a `var`.
pub(super) fn enum_body_property_signature(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Result<PropertySignature, String> {
    let descriptor = code::descriptor(&property.ty)?;
    let has_field = has_enum_body_field(checked, property);
    let has_constant = has_constant_initializer(checked, &property.name);
    let custom_getter = property
        .declaration
        .is_some_and(|declaration| declaration.getter.is_some());
    // A `@JvmField` property has no accessors: its metadata names none, writes its accessor flags (its visibility)
    // and `hasAnnotations` in its flags (derived from kotlinc output, probe `p2`, as `lower.rs` does for classes).
    let jvm_field = code::is_jvm_field(property);
    let accessor_visibility = visibility_bits(property.visibility) << 1;
    // A `@JvmField` property's flags carry its visibility (`512 | accessor_visibility`) instead of public's `518`.
    let visibility_flags = if jvm_field {
        512 | accessor_visibility
    } else {
        518
    };
    let flags = if property.is_var {
        visibility_flags | IS_VAR_BIT | HAS_SETTER_BIT
    } else if has_constant {
        HAS_CONSTANT_BIT | visibility_flags
    } else if jvm_field {
        visibility_flags
    } else {
        0
    };
    Ok(PropertySignature {
        receiver_outer_arguments: Vec::new(),
        delegate_method: None,
        type_parameter_offset: 0,
        type_parameters: Vec::new(),
        enum_constructor: false,
        declared: property
            .declaration
            .map_or(checked.line, |declaration| declaration.line),
        order: property
            .declaration
            .map_or(0, |declaration| declaration.order),
        has_field,
        field_name: None,
        explicit_accessor_flags: jvm_field,
        receiver: None,
        setter_flags: if jvm_field && property.is_var {
            accessor_visibility
        } else {
            code::setter_flags(property)
        },
        setter_parameter: code::setter_parameter_name(property),
        getter_flags: if jvm_field {
            accessor_visibility
        } else if custom_getter {
            0x40 | (visibility_bits(property.visibility) << 1)
        } else {
            0
        },
        arguments: code::type_argument_refs(&[], &[], &property.ty)?,
        outer_arguments: code::outer_type_argument_refs(&[], &[], &property.ty)?,
        type_parameter: None,
        // A body property's field descriptor is written when the class id does not map to it (`lower.rs`).
        field_descriptor: (has_field && field_descriptor_written(&property.ty, &descriptor))
            .then(|| descriptor.clone()),
        flags: if jvm_field { flags | 1 } else { flags },
        enhanced: property.ty.is_enhanced(),
        name: property.name.clone(),
        class_name: code::metadata_class(&property.ty)?,
        nullable: code::is_marked_nullable(&property.ty),
        alias: code::type_alias_ref(&[], &[], &property.ty)?,
        extension: property.ty.is_extension_function(),
        flexible: code::flexible_type_ref(&[], &[], &property.ty)?,
        backing_field_annotations: if jvm_field {
            vec![kt_metadata::MetaAnnotation::new("kotlin/jvm/JvmField")]
        } else {
            Vec::new()
        },
        jvm_flags: 0,
        getter_name: if jvm_field {
            String::new()
        } else {
            crate::mangle::getter_name(&property.name, &property.ty)
        },
        getter_descriptor: if jvm_field {
            String::new()
        } else {
            format!("(){descriptor}")
        },
        setter_name: if property.is_var && !jvm_field {
            crate::code::setter_name(&property.name)
        } else {
            String::new()
        },
        setter_descriptor: if property.is_var && !jvm_field {
            format!("({descriptor})V")
        } else {
            String::new()
        },
        annotations: Vec::new(),
        synthetic_method: None,
    })
}
