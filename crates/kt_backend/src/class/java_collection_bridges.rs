use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn constructor_default_method<'a>(
    class: &str,
    file: usize,
    locals: &[kt_front::fir::Local],
    line: u32,
    end_line: u32,
    parameters: &[&kt_front::symbols::ValueParam],
    defaults: &[Option<kt_front::fir::Expr<'a>>],
    facades: &Module<'a>,
    outer: Option<&str>,
    private: bool,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    // The synthetic constructor has no local variable table: its slots are plain temporaries. Its
    // lambdas are methods of the class named after the constructor (`_init_$lambda$0`).
    let mut code = Code::default();
    code.owner = class.to_owned();
    code.file = file;
    code.function_name = "_init_".to_owned();
    code.set_names(locals);
    let start = code.new_label();
    code.mark(start);
    let _this = code.temporary(&format!("L{class};"));
    // An inner class's `$default` constructor takes the outer instance first, which it passes on
    // (derived from kotlinc output, probe `f1`: `Outer$In(Outer, String, int, DefaultConstructorMarker)`).
    let outer_slot = outer.map(|outer| code.temporary(&format!("L{outer};")));
    // A default that reads the outer instance (`base` of `Outer` in `constructor(a: String = base.toString())`) loads
    // the outer parameter: the instance has no `this$0` yet (derived from kotlinc output, probe `fd`: the `$default`
    // starts `aload_1; invokevirtual Outer.getBase`).
    if let (Some(outer), Some(slot)) = (outer, outer_slot) {
        code.outer_hoist = Some((outer.to_owned(), slot, format!("L{outer};")));
    }
    let outer_descriptor = outer.map(|outer| format!("L{outer};")).unwrap_or_default();
    let mut slots = Vec::new();
    for (index, parameter) in parameters.iter().enumerate() {
        let parameter_descriptor = code::descriptor(&parameter.ty)?;
        let slot = code.temporary(&parameter_descriptor);
        code.alias(index_id(index), slot, &parameter_descriptor);
        slots.push((slot, parameter_descriptor));
    }
    let mask = code.temporary("I");
    let _marker = code.temporary("Lkotlin/jvm/internal/DefaultConstructorMarker;");
    code.end_parameters();
    code.line(line);
    // A default that is an inline call (`linkedMapOf()`) ends its expansion before the next check or the
    // call of the constructor, which kotlinc marks again (derived from kotlinc output: sweep `y35`,
    // `Tag(String, Map, int, DefaultConstructorMarker)` has `line 2: 17` at the `this(..)` call; probes `q1`, `q6`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
    let mut after_expansion = false;
    for (index, default) in defaults.iter().enumerate() {
        let Some(default) = default else {
            continue;
        };
        let (slot, parameter_descriptor) = &slots[index];
        let unchanged = code.new_label();
        mark_after_expansion(&mut code, line, &mut after_expansion);
        code.load("I", mask);
        code.push_int(1 << index);
        code.op(op::IAND);
        code.insn(Insn::Jump(op::IFEQ, unchanged));
        code.line(default.line());
        let non_null = parameters
            .get(index)
            .is_some_and(|parameter| !code::is_nullable(&parameter.ty));
        let pushed =
            code::default_value(&mut code, facades, default, parameter_descriptor, non_null)?;
        if pushed != *parameter_descriptor
            && !(pushed.starts_with('L') && parameter_descriptor.starts_with('L'))
        {
            return Err(format!(
                "{class}: the default of a parameter does not have its type"
            ));
        }
        if let Some(parameter) = parameters.get(index) {
            code::checkcast_parameter(&mut code, default, &pushed, &parameter.ty)?;
        }
        code.store(parameter_descriptor, *slot);
        code.mark(unchanged);
        after_expansion |=
            matches!(default, kt_front::fir::Expr::Call { function, .. } if function.flags.inline);
    }
    mark_after_expansion(&mut code, line, &mut after_expansion);
    code.insn(Insn::Var(op::ALOAD, 0));
    if let Some(slot) = outer_slot {
        code.load(&outer_descriptor, slot);
    }
    for (slot, parameter_descriptor) in &slots {
        code.load(parameter_descriptor, *slot);
    }
    // A class whose constructor is marked by a value class parameter (private, with a public constructor that takes
    // the marker) calls that marked constructor with `null`, not the private one (derived from kotlinc output,
    // probe row 15u42b `Box(Email, Int = 0)`: `Box(String, int, int, DefaultConstructorMarker)` calls
    // `<init>(String, int, DefaultConstructorMarker)`).
    // A private constructor is not marked (row 15u40j1), so its `$default` calls it with its plain descriptor.
    let marked = !private
        && crate::mangle::constructor_marked(parameters.iter().map(|parameter| &parameter.ty));
    let called_descriptor = if marked {
        code.op(op::ACONST_NULL);
        format!(
            "({outer_descriptor}{}Lkotlin/jvm/internal/DefaultConstructorMarker;)V",
            slots.iter().map(|(_, d)| d.as_str()).collect::<String>()
        )
    } else {
        format!(
            "({outer_descriptor}{})V",
            slots.iter().map(|(_, d)| d.as_str()).collect::<String>()
        )
    };
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.to_owned(),
        "<init>".to_owned(),
        called_descriptor,
        false,
    ));
    code.line(end_line);
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let descriptor = format!(
        "({outer_descriptor}{}I{})V",
        slots.iter().map(|(_, d)| d.as_str()).collect::<String>(),
        "Lkotlin/jvm/internal/DefaultConstructorMarker;"
    );
    let lambdas = std::mem::take(&mut code.lambdas);
    // A `$default` of a private constructor is package-private and synthetic, not public (derived from kotlinc output,
    // probe row 15u40j2: `E(int, int, int, DefaultConstructorMarker)` has flags `0x1000`, and the companion calls it).
    let access = if private {
        op::ACC_SYNTHETIC
    } else {
        op::ACC_PUBLIC | op::ACC_SYNTHETIC
    };
    Ok((
        MethodNode {
            access,
            name: "<init>".to_owned(),
            descriptor,
            signature: None,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            invisible_parameter_annotations: Vec::new(),
            code: Some(code.finish(end)),
        },
        lambdas,
    ))
}

/// The constructor parameters that are also properties, by their index.
pub(super) fn parameters_of_properties<'p, 'a>(
    parameters: &[&kt_front::symbols::ValueParam],
    properties: &'p [std::rc::Rc<kt_front::symbols::PropertySymbol<'a>>],
) -> Vec<(usize, &'p kt_front::symbols::PropertySymbol<'a>)> {
    properties
        .iter()
        .filter_map(|property| {
            parameters
                .iter()
                .position(|parameter| parameter.name == property.name)
                .map(|index| (index, property.as_ref()))
        })
        .collect()
}

/// The constructor of an anonymous object: package-private, it stores its captured values in their
/// fields, then calls `super()`, at the object's line.
/// The call of the superclass constructor from a constructor: the superclass's own, a sealed one's
/// synthetic one, or `Object`'s when the class has no superclass call.
pub(super) fn super_constructor_call<'a>(
    code: &mut Code<'a>,
    line: u32,
    super_call: Option<&Expr<'a>>,
    super_locals: &[kt_front::fir::Local],
    super_outer: Option<(u16, &str)>,
    facades: &Module<'a>,
) -> Result<(), String> {
    code.insn(Insn::Var(op::ALOAD, 0));
    match super_call {
        Some(Expr::New {
            constructor,
            args,
            captured,
            outer: front_outer,
            ..
        }) => {
            let owner_class = match &constructor.owner {
                Owner::Class(class) => class.clone(),
                _ => return Err("a superclass constructor of a class is expected".to_owned()),
            };
            // An inner superclass takes the outer instance first, which must be this class's own outer class
            // (derived from kotlinc output, probe `e1`: `class B : A(5)` in `Outer`, `open inner class A`).
            let inner_super = facades.is_inner(&owner_class.internal_name());
            let outer_argument = if inner_super {
                let outer = code::outer_class_name(&owner_class)?;
                // The outer instance is this class's own outer slot: the front end's outer class, or a subclass of
                // it (`class Base : Outer<String> { inner class Sub : In(7) }`, row 15u20j1e1a), which is cast to
                // the outer class. Derived from kotlinc output, probe `sup`: `aload_0; aload_1; checkcast Outer;
                // bipush 7; invokespecial Outer$In.<init>(LOuter;I)V`. Another receiver is refused (row 15u20e1).
                let front = front_outer
                    .as_ref()
                    .and_then(|value| value.ty().class_id().map(|id| id.internal_name()));
                let (slot, own) = super_outer
                    .filter(|(_, own)| *own == outer || front.as_deref() == Some(*own))
                    .ok_or_else(|| {
                        format!(
                            "a superclass {} that is an inner class of another class is not lowered yet (row 15u20e1)",
                            owner_class.internal_name()
                        )
                    })?;
                code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
                if own != outer.as_str() {
                    code.insn(Insn::Type(op::CHECKCAST, outer.clone()));
                }
                Some(outer)
            } else {
                None
            };
            // A superclass that is a capturing local class takes its captured locals first, read from this
            // object's constructor parameters (derived from kotlinc output, probe `k1`: an anonymous object of a
            // local `open class A` that reads `k` and `g` calls `A.<init>(I, Function0, I)` after `aload_0;
            // iload_1; aload_2; iconst_1`, the object's constructor `(I, Function0)`).
            let mut captured_descriptors = String::new();
            if !captured.is_empty() && outer_argument.is_some() {
                return Err(format!(
                    "{owner_class}: a superclass that is an inner local class and captures locals is not lowered yet (row 15u37d4d1d)",
                    owner_class = owner_class.internal_name()
                ));
            }
            for value in captured {
                captured_descriptors.push_str(&code::descriptor(&value.ty())?);
                crate::code::expression(code, facades, value)?;
            }
            // A lambda among the arguments of the superclass call is named after the constructor.
            code.set_names(super_locals);
            let function = std::mem::replace(&mut code.function_name, "_init_".to_owned());
            code.reference_unnamed = true;
            let mask =
                code::arguments_with_lines(code, facades, constructor, args, line, false, false);
            code.reference_unnamed = false;
            code.function_name = function;
            let mask = mask?;
            // The JVM class of a built-in superclass (`kotlin.Number` is `java/lang/Number`, probe `15u42a6b3a` p).
            let owner = code::jvm_name(&owner_class.internal_name());
            let super_descriptor = code::function_descriptor(constructor)?;
            let close = super_descriptor
                .rfind(')')
                .expect("a descriptor has a closing parenthesis")
                + 1;
            let parameters = match &outer_argument {
                Some(outer) => format!("(L{outer};{}", &super_descriptor[1..close]),
                None => format!("({captured_descriptors}{}", &super_descriptor[1..close]),
            };
            let sealed_marker =
                constructor.visibility == Visibility::Private || facades.is_sealed(&owner);
            if inner_super && (mask != 0 || sealed_marker) {
                return Err(format!(
                    "a superclass {owner} that is an inner class, with default arguments or a sealed constructor, is not lowered yet (row 15u20e1)"
                ));
            }
            if mask != 0 {
                code.line(line);
                // The superclass's synthetic constructor takes the mask and a `null` marker.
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
            } else if sealed_marker {
                // A sealed superclass has a private constructor; its subclasses call the synthetic
                // constructor that takes a `DefaultConstructorMarker`, passed as `null`.
                code.op(op::ACONST_NULL);
                code.line(line);
                code.insn(Insn::Method(
                    op::INVOKESPECIAL,
                    owner,
                    "<init>".to_owned(),
                    format!(
                        "{}{MARKER_DESCRIPTOR})V",
                        &parameters[..parameters.len() - 1]
                    ),
                    false,
                ));
            } else {
                code.line(line);
                code.insn(Insn::Method(
                    op::INVOKESPECIAL,
                    owner,
                    "<init>".to_owned(),
                    format!("{parameters}V"),
                    false,
                ));
            }
        }
        _ => code.insn(Insn::Method(
            op::INVOKESPECIAL,
            "java/lang/Object".to_owned(),
            "<init>".to_owned(),
            "()V".to_owned(),
            false,
        )),
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn anonymous_constructor<'a>(
    class: &str,
    file: usize,
    public_inline: bool,
    line: u32,
    captured: &[AnonymousParameter],
    delegate_inits: &[(String, String, &kt_front::check::CheckedDelegate<'a>)],
    super_call: Option<&Expr<'a>>,
    initializers: &[kt_front::check::CheckedProperty<'a>],
    init_blocks: &[(u32, u32, kt_front::fir::Body<'a>)],
    enum_entry: Option<&str>,
    facades: &Module<'a>,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    code.owner = class.to_owned();
    // The initializers' lambdas are numbered with the object's other lambdas, as its methods' are (derived from
    // kotlinc output, probe `pa6`: `v_delegate$lambda$0` and `s_delegate$lambda$1` in one anonymous object).
    code.anonymous_class = true;
    // The initializers' inlined lines are numbered in the object's own file.
    code.file = file;
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let slots: Vec<u16> = captured
        .iter()
        .map(|parameter| {
            code.anonymous_parameter(&parameter.parameter, &parameter.descriptor, start)
        })
        .collect();
    // An enum entry's body with initializers takes the entry's name and ordinal, and calls the enum's constructor
    // with them (derived from kotlinc output, `E$A.<init>(String, int)` of probe `en1`, fixture `enumbody15u14b15d`).
    let enum_slots = enum_entry.map(|_| {
        (
            code.anonymous_parameter("$enum$name", "Ljava/lang/String;", start),
            code.anonymous_parameter("$enum$ordinal", "I", start),
        )
    });
    let signature = captured
        .iter()
        .any(|parameter| parameter.generic.is_some())
        .then(|| {
            let parameters: String = captured
                .iter()
                .map(|parameter| {
                    parameter
                        .generic
                        .as_deref()
                        .unwrap_or(&parameter.descriptor)
                })
                .collect();
            format!("({parameters})V")
        });
    for (parameter, slot) in captured.iter().zip(&slots) {
        if let Some(local) = parameter.local {
            code.alias(local, *slot, &parameter.descriptor);
        }
    }
    for (parameter, slot) in captured.iter().zip(slots.iter().copied()) {
        if let Some(field) = &parameter.field {
            code.insn(Insn::Var(op::ALOAD, 0));
            code.load(&parameter.descriptor, slot);
            code.insn(Insn::Field(
                op::PUTFIELD,
                class.to_owned(),
                field.clone(),
                parameter.descriptor.clone(),
            ));
        }
    }
    // A captured `this` (`this$0`) is read from its parameter in the constructor's initializers: kotlinc loads
    // `$receiver` (`aload_1; invokevirtual Span.getFrom`), not the field (derived from kotlinc output, probe `anon15u35j`).
    for (parameter, slot) in captured.iter().zip(&slots) {
        if parameter.outer_this {
            code.inline_this = Some((*slot, parameter.descriptor.clone()));
        }
    }
    code.line(line);
    match (enum_entry, enum_slots) {
        (Some(enum_name), Some((name_slot, ordinal_slot))) => {
            code.insn(Insn::Var(op::ALOAD, 0));
            code.load("Ljava/lang/String;", name_slot);
            code.load("I", ordinal_slot);
            code.op(op::ACONST_NULL);
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                enum_name.to_owned(),
                "<init>".to_owned(),
                "(Ljava/lang/String;ILkotlin/jvm/internal/DefaultConstructorMarker;)V".to_owned(),
                false,
            ));
        }
        _ => super_constructor_call(&mut code, line, super_call, &[], None, facades)?,
    }
    // A delegate is evaluated from the captured values, and stored in its field.
    for (field_name, field_desc, delegate) in delegate_inits {
        let receiver = captured
            .iter()
            .zip(&slots)
            .find_map(|(parameter, slot)| parameter.receiver.map(|key| (key, *slot)));
        let saved_receiver = code.receiver.take();
        let saved_key = code.receiver_key.take();
        if let Some((key, slot)) = receiver {
            code.receiver = Some(slot);
            code.receiver_key = Some(key);
        }
        code.insn(Insn::Var(op::ALOAD, 0));
        let pushed = code::expression(&mut code, facades, &delegate.expr);
        code.receiver = saved_receiver;
        code.receiver_key = saved_key;
        let pushed = pushed?;
        if pushed != *field_desc && !(pushed.starts_with('L') && field_desc.starts_with('L')) {
            return Err(format!(
                "{field_name}: the delegate does not have the type of its field"
            ));
        }
        code.insn(Insn::Field(
            op::PUTFIELD,
            class.to_owned(),
            field_name.clone(),
            field_desc.clone(),
        ));
    }
    code.function_descriptor = format!(
        "({})V",
        captured
            .iter()
            .map(|p| p.descriptor.as_str())
            .collect::<String>()
    );
    initialize_properties_and_inits(
        &mut code,
        class,
        facades,
        initializers,
        init_blocks,
        false,
        Some(line),
        &mut no_secondaries,
    )?;
    code.line(line);
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let lambdas = std::mem::take(&mut code.lambdas);
    let descriptor: String = if enum_entry.is_some() {
        "Ljava/lang/String;I".to_owned()
    } else {
        captured.iter().map(|p| p.descriptor.as_str()).collect()
    };
    let constructor = MethodNode {
        access: if public_inline { op::ACC_PUBLIC } else { 0 },
        name: "<init>".to_owned(),
        descriptor: format!("({descriptor})V"),
        signature,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    };
    Ok((constructor, lambdas))
}

/// The metadata of a secondary constructor: its value parameters (a `vararg` has its element class),
/// its JVM descriptor, and its visibility.
pub(super) fn secondary_signature<'a>(
    checked: &kt_front::check::CheckedConstructor<'a>,
    class_scope: &TypeScope,
    outer: Option<&str>,
) -> Result<ConstructorSignature, String> {
    let symbol = &checked.symbol;
    let parameters = symbol
        .params
        .iter()
        .map(|parameter| {
            // A `vararg` is an `Array` of its element, which is also its element class.
            let (class_name, arguments, vararg_element) = match &parameter.vararg_element {
                Some(element) => (
                    code::vararg_class_name(element),
                    if code::is_primitive_vararg(element) {
                        Vec::new()
                    } else {
                        code::type_args_refs(
                            class_scope,
                            class_scope,
                            &[kt_front::types::TypeArg::Type(
                                kt_front::types::Variance::Invariant,
                                element.clone(),
                            )],
                        )?
                    },
                    Some(Box::new(code::type_signature_ref(
                        class_scope,
                        class_scope,
                        element,
                    )?)),
                ),
                None => (
                    code::metadata_class(&parameter.ty)?,
                    code::type_argument_refs(class_scope, class_scope, &parameter.ty)?,
                    None,
                ),
            };
            Ok(ValueParameter {
                noinline: parameter.noinline,
                crossinline: parameter.crossinline,
                name: parameter.name.clone(),
                class_name,
                nullable: code::is_marked_nullable(&parameter.ty),
                type_parameter: code::type_parameter_reference(
                    class_scope,
                    class_scope,
                    &parameter.ty,
                ),
                arguments,
                declares_default: parameter.has_default,
                alias: code::type_alias_ref(class_scope, class_scope, &parameter.ty)?,
                extension: parameter.ty.is_extension_function(),
                vararg_element,
                flexible: None,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(ConstructorSignature {
        jvm_name: None,
        parameters,
        // A parameter of an inner class of a generic class is written with its outer type's arguments (row 15u20j1d).
        parameter_outer_arguments: symbol
            .params
            .iter()
            .map(|parameter| match &parameter.vararg_element {
                Some(_) => Ok(Vec::new()),
                None => code::outer_type_argument_refs(class_scope, class_scope, &parameter.ty),
            })
            .collect::<Result<_, String>>()?,
        descriptor: {
            let descriptor = code::function_descriptor(symbol)?;
            let rest = format!("{}V", &descriptor[..=descriptor.rfind(')').unwrap_or(0)]);
            // An inner class's secondary constructor takes the outer instance first (derived from kotlinc
            // output: `Outer$In.<init>(LOuter;)V` is `(LOuter;)V` in the metadata).
            match outer {
                Some(outer) => format!("(L{outer};{}", &rest[1..]),
                // A secondary constructor marked by a value class parameter has the marker in its descriptor, as the
                // primary constructor does (derived from kotlinc output, probe 15u40j4: `d2` `(IILkotlin/...Marker;)V`).
                None if super::constructor_method::marks_constructor(symbol) => {
                    crate::access::marked_constructor(&rest)
                }
                None => rest,
            }
        },
        // A secondary constructor carries the flag that tells it from the primary one.
        flags: SECONDARY_CONSTRUCTOR_FLAG
            + match symbol.visibility {
                Visibility::Private => PRIVATE_VISIBILITY,
                Visibility::Protected => PROTECTED_VISIBILITY,
                Visibility::Internal => INTERNAL_VISIBILITY,
                _ => DEFAULT_FLAGS,
            },
        annotations: Vec::new(),
    })
}

/// A companion's property with a custom getter and no initializer (`val n: Int get() = count`): it has no
/// backing field, and its getter is a method of the companion.
/// Whether a property is annotated `@JvmStatic` (kotlinc writes static accessors on its outer class, not lowered yet).
pub(super) fn jvm_static_property(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property.declaration.is_some_and(|declaration| {
        declaration.modifiers.annotations.iter().any(|annotation| {
            annotation.target.is_none() && annotation.simple_name() == Some("JvmStatic")
        })
    })
}

/// Whether a `@JvmStatic` property of a companion is lowered: a plain property (a backing field, no receiver,
/// not `const`, `@JvmField` or delegated) of a class, not of an interface's companion. A type with type
/// arguments gets the generic `Signature` of its forwarders (`property_static_bridges`, row 15r44a5b2).
pub(super) fn jvm_static_supported(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
    interface_outer: bool,
) -> bool {
    property.receiver.is_none()
        // kotlinc rejects a non-public `@JvmStatic` member of an interface's companion (`private`).
        && (!interface_outer || property.visibility == Visibility::Public)
        && !code::is_const_property(property)
        && !code::is_jvm_field(property)
        && (!code::has_custom_getter(property) || computed_property(checked, property))
        // An `internal` property's accessors carry the module name and are written with `0` flags (row 15r44a5b1a).
        && !code::has_custom_setter(property)
        && !code::private_setter(property)
        // A private delegated one is refused (row 15r44a5b1b).
        && !(property.visibility == Visibility::Private && delegate_of(checked, &property.name).is_some())
}

pub(super) fn computed_property(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> bool {
    code::has_custom_getter(property)
        && checked
            .property_initializers
            .iter()
            .find(|initialized| initialized.symbol.name == property.name)
            .is_some_and(|initialized| initialized.initializer.is_none())
}

/// The setter of a companion's `var`: it passes its value to the outer class's static setter
/// `access$setX$cp`, as its getter reads through `access$getX$cp`.
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:SyntheticAccessorLowering
pub(super) fn companion_setter<'a>(
    companion: &str,
    outer: &str,
    property: &kt_front::symbols::PropertySymbol<'_>,
    line: u32,
    descriptor: &str,
    facades: &Module<'a>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(companion, start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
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
    code.load(descriptor, slot);
    // The companion of an interface owns its field: it stores it with `putstatic` (kotlinc, probe `e`). A public
    // `lateinit` field of the outer class is stored the same way (probe `i1`).
    if facades.is_interface(outer) || property.is_lateinit {
        // The interface's companion owns its field; a `lateinit` field is the outer class's.
        let owner = if facades.is_interface(outer) {
            companion
        } else {
            outer
        };
        code.insn(Insn::Field(
            op::PUTSTATIC,
            owner.to_owned(),
            property.name.clone(),
            descriptor.to_owned(),
        ));
    } else {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer.to_owned(),
            crate::access::companion_field_setter_accessor(&property.name),
            format!("({descriptor})V"),
            false,
        ));
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let mut setter = crate::code::setter_name(&property.name);
    if code::setter_module_mangled(property) {
        setter = format!("{setter}${}", facades.module_suffix());
    }
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_FINAL,
        name: setter,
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
    }
}

/// The body of a value class companion's getter: the value of the outer class's static field, read
/// through its `access$getX$cp` accessor.
pub(super) fn value_getter_code<'a>(
    class: &str,
    outer: &str,
    property: &str,
    descriptor: &str,
    line: u32,
) -> Code<'a> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        outer.to_owned(),
        format!("access$get{}$cp", capitalize_name(property)),
        format!("(){descriptor}"),
        false,
    ));
    code.return_value(descriptor);
    code
}

pub(super) fn capitalize_name(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The bridges of the members that override a generic supertype member and erase differently: each
/// answers to the supertype's erasure, as kotlinc writes it.
/// Whether an `override` member with no explicit `public` modifier inherits `protected` visibility
/// from its overridden superclass member (e.g. `ThreadLocal.initialValue()`).
pub(super) fn inherits_protected_visibility(
    checked: &CheckedClass<'_>,
    function: &CheckedFunction<'_>,
) -> bool {
    if !function.symbol.flags.is_override {
        return false;
    }
    if function
        .symbol
        .declaration
        .is_some_and(|decl| decl.modifiers.has("public"))
    {
        return false;
    }
    checked.overrides.iter().any(|(own, overridden)| {
        std::rc::Rc::ptr_eq(own, &function.symbol) && overridden.visibility == Visibility::Protected
    })
}

/// Whether an `override` member returns a primitive for a generic member it overrides (`override fun next(): Int` of
/// `Source<Int>.next(): T`): the member's JVM return is the wrapper, and the erased bridge is the generic one (derived
/// from kotlinc output, probe `y36`: `public Integer next()` and `Object next()` bridging to it).
pub(crate) fn overrides_generic_primitive(
    checked: &CheckedClass<'_>,
    function: &CheckedFunction<'_>,
) -> bool {
    function.symbol.flags.is_override
        && matches!(function.symbol.return_type, Type::Class { .. })
        // A value class result is its underlying value, which a bridge boxes; it is not a wrapper (fixture `bridge15u40c`).
        && !crate::code::is_value_class_type(&function.symbol.return_type)
        && crate::code::descriptor(&function.symbol.return_type)
            .is_ok_and(|d| matches!(d.as_str(), "I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S"))
        && checked.overrides.iter().any(|(own, overridden)| {
            std::rc::Rc::ptr_eq(own, &function.symbol)
                && matches!(overridden.return_type, Type::Param { .. })
        })
}

/// The `ReturnValueStatus` flags (bits 16-17) of an `override` member of a Kotlin library class or interface.
/// It inherits the status of the first library function it overrides (kotlinc
/// `FirMustUseReturnValueStatusComponent.computeMustUseReturnValueForCallable`: an inherited ExplicitlyIgnorable
/// stays, otherwise MustUse). The status is read from the library metadata (`FunctionFlags.return_value_status`).
/// A library member with no status there (builtin `Function1.invoke`) gets MustUse, as before the status was read.
/// Derived from kotlinc output (probe `retst15u42a6b3baa`): `MutableEntry.setValue` is ExplicitlyIgnorable (bit 17),
/// `Iterator.next`, `Comparable.compareTo`, `MutableIterator.remove` are MustUse (bit 16). Java members carry none
/// (`Runnable.run`). A source member, as overridden, carries none (`Src.f`, `SrcI.f`).
pub(super) fn library_return_status(
    checked: &CheckedClass<'_>,
    function: &CheckedFunction<'_>,
) -> i32 {
    if !function.symbol.flags.is_override {
        return 0;
    }
    checked
        .overrides
        .iter()
        .filter(|(own, _)| std::rc::Rc::ptr_eq(own, &function.symbol))
        .map(|(_, overridden)| overridden)
        .find(|overridden| {
            matches!(
                overridden.origin,
                kt_front::symbols::Origin::Kotlin | kt_front::symbols::Origin::Builtin
            )
        })
        .map_or(0, |overridden| match overridden.flags.return_value_status {
            2 => RETURN_VALUE_STATUS_IGNORABLE,
            // Unspecified in the metadata of a builtin (`Function1.invoke`, read without flags): kotlinc
            // still writes MustUse for these, as it did before the status was read.
            _ => RETURN_VALUE_STATUS,
        })
}

/// Whether an `override` member inherits the `operator` modifier from its overridden function.
pub(super) fn inherits_operator(
    checked: &CheckedClass<'_>,
    function: &CheckedFunction<'_>,
) -> bool {
    function.symbol.flags.is_override
        && checked.overrides.iter().any(|(own, overridden)| {
            std::rc::Rc::ptr_eq(own, &function.symbol) && overridden.flags.operator
        })
}

pub(crate) fn override_bridges(
    checked: &CheckedClass<'_>,
    name: &str,
    methods: &mut Vec<MethodNode>,
    interface: bool,
) -> Result<(), String> {
    override_bridges_grouped(checked, name, methods, interface, &mut Vec::new())
}

/// `override_bridges`, recording each override's declaration key and the index where its bridges start in
/// `methods`, so a caller can merge them with the property bridges in declaration order.
pub(super) fn override_bridges_grouped(
    checked: &CheckedClass<'_>,
    name: &str,
    methods: &mut Vec<MethodNode>,
    interface: bool,
    groups: &mut Vec<((u32, u32), usize)>,
) -> Result<(), String> {
    // The special `remove(I)R` of an overridden `removeAt` (the Java `remove(int)`) comes before the erased
    // `removeAt(I)Object` bridge of the Kotlin member, as kotlinc orders them (probe `absbag15u42a6b3baaba`).
    let mut overrides: Vec<_> = checked.overrides.iter().collect();
    overrides.sort_by_key(|(own, overridden)| {
        !(own.name == "removeAt" && code::method_name(overridden) == "remove")
    });
    for (own, overridden) in overrides {
        groups.push((
            declaration_key(own.declaration.map(|d| (d.line, d.order))),
            methods.len(),
        ));
        let mut target = code::function_descriptor(own)?;
        // An override of a generic member returns the wrapper of its primitive result (`overrides_generic_primitive`).
        // A value class result is its underlying value, not a wrapper: the bridge boxes it (`box-impl`).
        // The overridden member is seen substituted (`get` of `AbstractMutableList<Int>` returns `Int`), so a
        // generic result is also told by its erasure, `Object` (derived from kotlinc output, `Va` of `<Int>`).
        let erased_object_result =
            code::function_descriptor(overridden)?.ends_with(")Ljava/lang/Object;");
        if (matches!(overridden.return_type, Type::Param { .. }) || erased_object_result)
            && !code::is_value_class_type(&own.return_type)
        {
            let close = target.rfind(')').unwrap_or(0);
            let result = target[close + 1..].to_owned();
            if matches!(
                result.as_str(),
                "I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S"
            ) {
                target = format!("{}{}", &target[..=close], crate::lambda::boxed(&result));
            }
        }
        let erased = code::function_descriptor(overridden)?;
        // The bridge has the overridden member's name, not the override's: an override that takes a value
        // class is mangled (`map-nM0gMns(String)`), its bridge is `map(Object)`, as kotlinc writes it (derived
        // from kotlinc 2.4.21 output, `class Parse : Mapper<Raw, Int>` with `Raw` a value class).
        let method = code::method_name(overridden);
        if erased == target
            || methods
                .iter()
                .any(|known| known.name == method && known.descriptor == erased)
        {
            continue;
        }
        // A bridge that takes a value class parameter unboxes it (`checkcast Raw; unbox-impl`), and one that returns
        // a value class boxes its result (`box-impl`) (derived from kotlinc 2.4.21 output, fixture `bridge15u40c`: `SkuHandler`
        // bridges `handle(Object)` and `get()Object` of `Handler<Sku>`, `QtyHandler` of `Handler<Qty>`).
        // A nullable value class over a reference (`Sku?` is its `String`) is unboxed by a null check: the bridge is
        // marked with `?` and unboxed by `nullable_unbox` (row 15u40c2). A nullable one over a primitive is its box, so
        // it is only cast (`checkcast Qty`).
        let unboxed: Vec<Option<String>> = own
            .params
            .iter()
            .map(|p| match &p.ty {
                Type::Class {
                    id,
                    nullable: false,
                    ..
                } if code::value_class_underlying(id).is_some() => Some(id.internal_name()),
                Type::Class {
                    id, nullable: true, ..
                } if code::value_class_underlying(id).is_some_and(|d| d.starts_with('L')) => {
                    Some(format!("?{}", id.internal_name()))
                }
                _ => None,
            })
            .collect();
        let boxed_result = code::is_value_class_type(&own.return_type).then_some(&own.return_type);
        // The bridge's parameters are copies of the overridden member's (`copyParametersWithErasure(this, bridge.overridden)`
        // in upstream `BridgeLowering.kt:addBridge`), so their local names are the overridden member's: `p0`, `p1` for a Java one.
        // An override of `removeAt` (the Kotlin member of `AbstractMutableList`) keeps its own parameter name `index`:
        // the Java `remove(int)` it overrides has none (derived from kotlinc output, probe `absbag15u42a6b3baaba`).
        // The same holds for the bridges of the other members of `AbstractMutableList` (`get(I)Object`).
        let list_subclass = checked.symbol.supertypes.iter().any(|ty| {
            matches!(ty, Type::Class { id, .. } if id.internal_name() == "kotlin/collections/AbstractMutableList")
        });
        let param_names: Vec<String> = if list_subclass {
            own.params.iter().map(|p| p.name.clone()).collect()
        } else {
            overridden.params.iter().map(|p| p.name.clone()).collect()
        };
        // The bridge is on the line where the class starts, its first annotation's.
        // The bridge calls the override by its own JVM name: mangled when it takes or returns a value class.
        // An override of `removeAt` (the Java `remove(int)` of `AbstractMutableList`, final there) gets the
        // bridge `removeAt(I)Object` calling `removeAt`, and the special bridge `remove(I)R` (see
        // `remove_at_special_bridge`); the erased `remove(I)Object` is not written.
        let removes_at =
            own.name == "removeAt" && method == "remove" && erased == "(I)Ljava/lang/Object;";
        let invoke = if removes_at {
            "removeAt".to_owned()
        } else if unboxed.iter().any(Option::is_some)
            || own.params.iter().any(|p| code::is_any_value_class(&p.ty))
            || boxed_result.is_some()
            || code::is_any_value_class(&own.return_type)
        {
            code::method_name(own)
        } else {
            method.clone()
        };
        let bridge_name = if removes_at {
            "removeAt".to_owned()
        } else {
            method.clone()
        };
        let mut bridge = override_bridge_with(
            name,
            checked.start_line,
            &bridge_name,
            &invoke,
            &erased,
            &target,
            &param_names,
            interface,
            &unboxed,
            boxed_result,
        )?;
        // It declares the overridden member's `@Throws` (derived from kotlinc output).
        bridge.exceptions = overridden
            .flags
            .throws
            .iter()
            .map(|id| code::jvm_name(&id.internal_name()))
            .collect();
        if removes_at {
            // The `removeAt(I)Object` bridge is written by the removeAt special path already.
            // An `Int` result is unboxed (`intValue`): the substituted `remove(I)I` of `AbstractMutableList<Int>`.
            let int_result = matches!(&own.return_type, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Int");
            let result = if int_result {
                "I".to_owned()
            } else {
                result_of(&code::function_descriptor(own)?).to_owned()
            };
            methods.extend(remove_at_special_bridge(
                name,
                checked.start_line,
                "removeAt",
                &target,
                &result,
                &param_names,
            )?);
        } else {
            methods.push(bridge);
        }
    }
    Ok(())
}

/// The final special bridges of a declared override of `Number.toInt()` and the other conversions: the Java
/// members `intValue()I` (calls `toInt()I`), `longValue()J`, `floatValue()F`, `doubleValue()D`, `byteValue()B`
/// and `shortValue()S`. The override keeps the Kotlin name; the bridge is named as the Java `Number` member.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (`addSpecialBridge`); the Java names from core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/SpecialGenericSignatures.kt
// (`NAME_AND_SIGNATURE_TO_JVM_REPRESENTATION_NAME_MAP`). Flags, order and the bridge's target derived from kotlinc output
// (probe `15u42a6b3a` p: `intValue` is `invokevirtual toInt:()I`, a final bridge after the class's own methods).
pub(super) fn number_bridges(
    checked: &CheckedClass<'_>,
    class: &str,
    inherits_number: bool,
    methods: &mut Vec<MethodNode>,
) -> Result<(), String> {
    // A subclass of a source class that is a `Number` inherits the bridges (probe `15u42a6b3a` p, `B : A()`, `E : D()`).
    if inherits_number {
        return Ok(());
    }
    for (own, overridden) in &checked.overrides {
        let Owner::Class(id) = &overridden.owner else {
            continue;
        };
        if id.internal_name() != "kotlin/Number" {
            continue;
        }
        let Some((bridge, descriptor)) = code::number_value_method(&overridden.name) else {
            continue;
        };
        let target = code::function_descriptor(own)?;
        if target != descriptor
            || methods
                .iter()
                .any(|m| m.name == bridge && m.descriptor == target)
        {
            continue;
        }
        let name = code::method_name(own);
        methods.extend(special_bridges(
            class,
            checked.start_line,
            (bridge, &name),
            &target,
            &target,
            &[],
            None,
        )?);
    }
    Ok(())
}

/// The members of `Number` that an abstract class extending it does not declare: the abstract `toDouble()D`,
/// `toFloat()F`, `toLong()J`, `toInt()I`, `toShort()S` and `toByte()B`, each followed by its final bridge
/// (`doubleValue`, ...). `toChar` is open in `Number`, so it gets no abstract member and no bridge.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (fake overrides of the abstract built-in members, then `addSpecialBridge`). Member order, after the class's own bridges,
// derived from kotlinc output (probe `15u42a6b3a` p, `abstract class A : Number()` and `abstract class D`).
pub(super) fn number_abstract_members(
    checked: &CheckedClass<'_>,
    class: &str,
    direct_number: bool,
    methods: &mut Vec<MethodNode>,
) -> Result<(), String> {
    let symbol = &checked.symbol;
    if symbol.modality != Modality::Abstract
        || symbol.kind != kt_front::symbols::ClassKind::Class
        || !direct_number
    {
        return Ok(());
    }
    for name in [
        "toDouble", "toFloat", "toLong", "toInt", "toShort", "toByte",
    ] {
        if symbol
            .functions
            .iter()
            .any(|f| f.name == name && f.params.is_empty())
        {
            continue;
        }
        let Some((bridge, descriptor)) = code::number_value_method(name) else {
            continue;
        };
        methods.push(abstract_method(name, descriptor));
        methods.extend(special_bridges(
            class,
            checked.start_line,
            (bridge, name),
            descriptor,
            descriptor,
            &[],
            None,
        )?);
    }
    Ok(())
}

/// The final special bridges of a declared override of `CharSequence.length` and `CharSequence.get`: the
/// Java members `length()I` (calls `getLength()I`) and `charAt(I)C` (calls `get(I)C`). Their arguments
/// are primitive, so no check is made (`special_bridges` with no default). Properties first, then
/// functions, each in declaration order.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (`addSpecialBridge`); the Java names of the built-in members from
// core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinSpecialProperties.kt (`length` is
// `length()`) and core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinMethodsWithSpecialGenericSignature.kt
// (`charAt` for `get`). Flags, order and parameter names derived from kotlinc output (probe `15u42a6b3` cs).
pub(super) fn char_sequence_bridges(
    checked: &CheckedClass<'_>,
    class: &str,
    inherits_char_sequence: bool,
    methods: &mut Vec<MethodNode>,
) -> Result<(), String> {
    // A subclass of a source class that implements `CharSequence` inherits the bridges (probe `15u42a6b3` a, `B : A()`).
    if inherits_char_sequence {
        return Ok(());
    }
    let is_char_sequence = |owner: &Owner| matches!(owner, Owner::Class(id) if id.internal_name() == "kotlin/CharSequence");
    for (own, overridden) in &checked.property_overrides {
        if overridden.name != "length" || !is_char_sequence(&overridden.owner) {
            continue;
        }
        let target = format!("(){}", code::descriptor(&own.ty)?);
        if target != "()I"
            || methods
                .iter()
                .any(|m| m.name == "length" && m.descriptor == target)
        {
            continue;
        }
        let getter = code::getter_name(&own.name);
        let bridges = special_bridges(
            class,
            checked.start_line,
            ("length", &getter),
            &target,
            &target,
            &[],
            None,
        )?;
        methods.extend(bridges);
    }
    for (own, overridden) in &checked.overrides {
        if overridden.name != "get" || !is_char_sequence(&overridden.owner) {
            continue;
        }
        let target = code::function_descriptor(own)?;
        if target != "(I)C"
            || methods
                .iter()
                .any(|m| m.name == "charAt" && m.descriptor == target)
        {
            continue;
        }
        let names: Vec<String> = own.params.iter().map(|p| p.name.clone()).collect();
        let bridges = special_bridges(
            class,
            checked.start_line,
            ("charAt", &code::method_name(own)),
            &target,
            &target,
            &names,
            None,
        )?;
        methods.extend(bridges);
    }
    Ok(())
}

/// The members of `CharSequence` that an abstract class implementing it does not declare: the abstract
/// `get(I)C` and `getLength()I`, each followed by its special bridge (`charAt`, `length`). Nothing for a
/// subclass of a source class that already implements `CharSequence` (it inherits the bridges).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (fake overrides of the abstract built-in members, then `addSpecialBridge`). The member set (`get`, `length`;
// not `subSequence`, which has no special bridge) and the order derived from kotlinc output (probe `15u42a6b3` a).
pub(super) fn char_sequence_abstract_members(
    checked: &CheckedClass<'_>,
    class: &str,
    inherits_char_sequence: bool,
    facades: &Module<'_>,
) -> Result<Vec<MethodNode>, String> {
    let symbol = &checked.symbol;
    if symbol.modality != Modality::Abstract
        || symbol.kind != kt_front::symbols::ClassKind::Class
        || inherits_char_sequence
        || !crate::code::implements_char_sequence(facades, class)
    {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let line = checked.start_line;
    if !symbol
        .functions
        .iter()
        .any(|f| f.name == "get" && f.params.len() == 1)
    {
        out.push(abstract_method("get", "(I)C"));
        out.extend(special_bridges(
            class,
            line,
            ("charAt", "get"),
            "(I)C",
            "(I)C",
            &["index".to_owned()],
            None,
        )?);
    }
    if !symbol
        .properties
        .iter()
        .any(|p| p.name == "length" && p.receiver.is_none())
    {
        out.push(abstract_method("getLength", "()I"));
        out.extend(special_bridges(
            class,
            line,
            ("length", "getLength"),
            "()I",
            "()I",
            &[],
            None,
        )?);
    }
    Ok(out)
}

/// An abstract public method without code, as an abstract class's stub of a built-in member.
pub(super) fn abstract_method(name: &str, descriptor: &str) -> MethodNode {
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_ABSTRACT,
        name: name.to_owned(),
        descriptor: descriptor.to_owned(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: None,
    }
}

/// Bridges for `override val` property getters whose erased return type is narrower than the
/// overridden property's erased return type (`HttpTransaction.getResponse(): Response` overriding
/// `ProtocolTransaction<ProtocolResponse>.getResponse(): Object`).
pub(super) fn property_override_bridges(
    checked: &CheckedClass<'_>,
    name: &str,
    methods: &mut Vec<MethodNode>,
    groups: &mut Vec<((u32, u32), usize)>,
) -> Result<(), String> {
    for (own, overridden) in &checked.property_overrides {
        groups.push((property_declaration_key(own), methods.len()));
        let target = format!(
            "(){}",
            generic_getter_descriptor(checked, own, code::descriptor(&own.ty)?)
        );
        let erased = format!("(){}", code::descriptor(&overridden.ty)?);
        let method = code::getter_name(&own.name);
        if erased == target
            || methods
                .iter()
                .any(|known| known.name == method && known.descriptor == erased)
        {
            continue;
        }
        methods.push(override_bridge(
            name,
            checked.line,
            &method,
            &erased,
            &target,
            &[],
            false,
        )?);
    }
    // A `var` that overrides a `var` of a type parameter (`override var item: Int` of `Box<Int>`) has a setter whose
    // parameter is the primitive, and a bridge takes `Object` and casts it (`checkNotNull`-free `checkcast Number;
    // intValue` as `override_bridge_with` writes it). Derived from kotlinc output, probe `15u42a6b3ba`: `IntBox.setItem(Object)V`
    // after `getItem()Object`. The setter keeps its own descriptor.
    for (own, overridden) in &checked.property_overrides {
        if !own.is_var || !overridden.is_var || !matches!(overridden.ty, Type::Param { .. }) {
            continue;
        }
        groups.push((property_declaration_key(own), methods.len()));
        let own_descriptor = code::descriptor(&own.ty)?;
        let target = format!("({own_descriptor})V");
        let erased = "(Ljava/lang/Object;)V".to_owned();
        let method = code::setter_name(&own.name);
        if target == erased
            || code::private_setter(own)
            || methods
                .iter()
                .any(|known| known.name == method && known.descriptor == erased)
        {
            continue;
        }
        methods.push(override_bridge(
            name,
            checked.line,
            &method,
            &erased,
            &target,
            &["<set-?>".to_owned()],
            false,
        )?);
    }
    Ok(())
}

/// The position of a member's declaration in its file (`line`, then the `fun`/`val` token index). A member without a
/// declaration sorts last.
pub(super) fn declaration_key(declaration: Option<(u32, u32)>) -> (u32, u32) {
    declaration.unwrap_or((u32::MAX, u32::MAX))
}

/// `declaration_key` of a property. A primary constructor's `val` parameter comes before the class body's members on
/// its line (`order` 0), as kotlinc declares it first (derived from kotlinc output, sweep `s15u42a6b3b`: `class F(override
/// val key: String) : Map.Entry<..>` has `getKey()Object` before `getValue()Object`).
pub(super) fn property_declaration_key(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> (u32, u32) {
    match (property.declaration, property.constructor_parameter) {
        (Some(declaration), _) => (declaration.line, declaration.order),
        (None, Some(parameter)) => (parameter.line, 0),
        (None, None) => (u32::MAX, u32::MAX),
    }
}

/// The bridges of a class's function and property overrides, in declaration order: `groups` holds each override's
/// key and the index where its bridges start in `methods[start..]`. Bridges of one member stay together, and a
/// member's getter bridge comes before its setter bridge (stable sort).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:lower
// (`bridgeTargets` from `irClass.functions` in declaration order; a property accessor is a function in its property's position).
pub(super) fn order_bridges_by_declaration(
    methods: &mut Vec<MethodNode>,
    start: usize,
    groups: &[((u32, u32), usize)],
) {
    let total = methods.len();
    let mut ranges: Vec<((u32, u32), usize, usize)> = groups
        .iter()
        .enumerate()
        .map(|(i, &(key, begin))| {
            let end = groups.get(i + 1).map_or(total, |next| next.1);
            (key, begin, end)
        })
        .collect();
    ranges.sort_by_key(|range| range.0);
    let tail: Vec<MethodNode> = methods.drain(start..).collect();
    for (_, begin, end) in ranges {
        methods.extend(tail[begin - start..end - start].iter().cloned());
    }
}

/// The bridge of an override whose erasure differs from the overridden member's: it takes the
/// overridden erasure's parameters, casts each to the override's, and returns the override's result.
/// In an interface, the bridge is a default method that calls the override through the interface.
pub(super) fn override_bridge(
    class: &str,
    line: u32,
    name: &str,
    erased: &str,
    target: &str,
    param_names: &[String],
    interface: bool,
) -> Result<MethodNode, String> {
    override_bridge_with(
        class,
        line,
        name,
        name,
        erased,
        target,
        param_names,
        interface,
        &[],
        None,
    )
}

/// A bridge's argument of a nullable value class over a reference (`Sku?`, the bridge's `Object` cast to `Sku`): `checkcast
/// Sku; dup; ifnull null; unbox-impl; goto end; null: pop; aconst_null; end:`, as kotlinc writes it (derived from kotlinc
/// output, probe `c2`, `SkuHandler.handle(Object)` of `Handler<Sku?>`; row 15u40c2).
pub(crate) fn nullable_unbox(code: &mut Code<'_>, value: &str, underlying: &str) {
    let null = code.new_label();
    let end = code.new_label();
    code.insn(Insn::Type(op::CHECKCAST, value.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNULL, null));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        value.to_owned(),
        "unbox-impl".to_owned(),
        format!("(){underlying}"),
        false,
    ));
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(null);
    code.op(op::POP);
    code.op(op::ACONST_NULL);
    code.mark(end);
}

/// `override_bridge` for an override that takes value classes or returns one: `unboxed[i]` is the value class of the
/// override's parameter `i` (unboxed by `checkcast; unbox-impl`), and `boxed_result` is the value class result, boxed by
/// `box-impl`. Derived from kotlinc 2.4.21 output (fixture `bridge15u40c`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn override_bridge_with(
    class: &str,
    line: u32,
    name: &str,
    invoke: &str,
    erased: &str,
    target: &str,
    param_names: &[String],
    interface: bool,
    unboxed: &[Option<String>],
    boxed_result: Option<&Type>,
) -> Result<MethodNode, String> {
    let parameters = descriptor_parameters(erased);
    let target_parameters = descriptor_parameters(target);
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    let mut slots = Vec::new();
    for (index, parameter) in parameters.iter().enumerate() {
        let fallback = format!("p{}", index + 1);
        let local_name = param_names
            .get(index)
            .map(String::as_str)
            .unwrap_or(&fallback);
        slots.push(code.anonymous_parameter(local_name, parameter, start));
    }
    code.insn(Insn::Var(op::ALOAD, 0));
    for (index, ((slot, parameter), wanted)) in slots
        .iter()
        .zip(&parameters)
        .zip(&target_parameters)
        .enumerate()
    {
        code.load(parameter, *slot);
        if let Some(Some(value)) = unboxed.get(index)
            && let Some(nullable) = value.strip_prefix('?')
        {
            nullable_unbox(&mut code, nullable, wanted);
        } else if let Some(Some(value)) = unboxed.get(index) {
            // The argument is cast to the value class, then unboxed by its `unbox-impl`, as kotlinc writes it (derived from
            // kotlinc 2.4.21 output, fixture `bridge15u40c`; upstream `BridgeLowering.kt` was not fetched).
            code.insn(Insn::Type(op::CHECKCAST, value.clone()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                value.clone(),
                "unbox-impl".to_owned(),
                format!("(){wanted}"),
                false,
            ));
        } else if parameter != wanted {
            match wanted
                .strip_prefix('L')
                .and_then(|rest| rest.strip_suffix(';'))
            {
                Some(internal) => {
                    code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
                }
                // A primitive parameter of the override is read from the erased `Object` with its wrapper's accessor (derived
                // from kotlinc output, `IntAcc.add(Object)` of `Acc<Int>`: `checkcast Number; intValue; invokevirtual add(I)`;
                // `Boolean` and `Character` are cast to their own wrapper). The bridge's body delegates to the override
                // (`Kotlin: compiler/ir/backend.jvm/lower/BridgeLowering.kt:addBridge`).
                None => match wanted.as_str() {
                    "Z" => {
                        code.insn(Insn::Type(op::CHECKCAST, "java/lang/Boolean".to_owned()));
                        code.insn(Insn::Method(
                            op::INVOKEVIRTUAL,
                            "java/lang/Boolean".to_owned(),
                            "booleanValue".to_owned(),
                            "()Z".to_owned(),
                            false,
                        ));
                    }
                    "C" => {
                        code.insn(Insn::Type(op::CHECKCAST, "java/lang/Character".to_owned()));
                        code.insn(Insn::Method(
                            op::INVOKEVIRTUAL,
                            "java/lang/Character".to_owned(),
                            "charValue".to_owned(),
                            "()C".to_owned(),
                            false,
                        ));
                    }
                    "I" | "J" | "D" | "F" | "S" | "B" => {
                        let method = match wanted.as_str() {
                            "I" => "intValue",
                            "J" => "longValue",
                            "D" => "doubleValue",
                            "F" => "floatValue",
                            "S" => "shortValue",
                            _ => "byteValue",
                        };
                        code.insn(Insn::Type(op::CHECKCAST, "java/lang/Number".to_owned()));
                        code.insn(Insn::Method(
                            op::INVOKEVIRTUAL,
                            "java/lang/Number".to_owned(),
                            method.to_owned(),
                            format!("(){wanted}"),
                            false,
                        ));
                    }
                    _ => {
                        return Err(format!(
                            "a bridge of a primitive parameter {wanted} is not lowered yet"
                        ));
                    }
                },
            }
        }
    }
    code.insn(Insn::Method(
        if interface {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        },
        class.to_owned(),
        invoke.to_owned(),
        target.to_owned(),
        interface,
    ));
    let target_ret = &target[target.rfind(')').unwrap_or(0) + 1..];
    let erased_ret = &erased[erased.rfind(')').unwrap_or(0) + 1..];
    if let Some(ty) = boxed_result {
        code::box_for(&mut code, target_ret, ty);
    } else if target_ret != erased_ret
        && erased_ret != "Ljava/lang/Object;"
        && let Some(internal) = erased_ret
            .strip_prefix('L')
            .and_then(|rest| rest.strip_suffix(';'))
    {
        code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
    }
    // An override that returns `Unit` (`void`) of a generic member whose result is erased (`Transformer<Any, Unit>`)
    // returns the `Unit` object from its bridge (derived from kotlinc output, probe `t11`: `invokevirtual; getstatic
    // kotlin/Unit.INSTANCE; areturn`).
    if target_ret == "V" && erased_ret.starts_with('L') {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "kotlin/Unit".to_owned(),
            "INSTANCE".to_owned(),
            "Lkotlin/Unit;".to_owned(),
        ));
    }
    code.return_value(erased_ret);
    let end = code.new_label();
    code.mark(end);
    Ok(method(
        op::ACC_PUBLIC | op::ACC_BRIDGE | op::ACC_SYNTHETIC,
        name,
        erased.to_owned(),
        code,
        end,
        Vec::new(),
        Vec::new(),
    ))
}

/// The value a special bridge returns when its first argument is not of the member's parameter
/// type (`containsKey(Object)` of a `Map<String, V>` answers `false` to an `Int`), for the members
/// of the built-in collections whose JVM signature takes `Object` where Kotlin takes the type
/// parameter. Only the members of `Map` are listed yet.
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinMethodsWithSpecialGenericSignature.kt
// (`SpecialSignatureInfo`, `TypeSafeBarrierDescription`: `FALSE` for `containsKey`/`containsValue`,
// `NULL` for `get`)
pub(super) fn special_generic_default(function: &FunctionSymbol<'_>) -> Option<i32> {
    let Owner::Class(owner) = &function.owner else {
        return None;
    };
    if function.params.len() != 1 {
        return None;
    }
    let owner = owner.internal_name();
    match (owner.as_str(), function.name.as_str()) {
        ("kotlin/collections/Map", "containsKey" | "containsValue") => Some(op::ICONST_0),
        ("kotlin/collections/Map", "get") => Some(op::ACONST_NULL),
        // `contains` of `Collection` answers `false`, `indexOf` and `lastIndexOf` of `List` `-1`.
        (
            "kotlin/collections/Collection" | "kotlin/collections/List" | "kotlin/collections/Set",
            "contains",
        ) => Some(op::ICONST_0),
        ("kotlin/collections/List", "indexOf" | "lastIndexOf") => Some(op::ICONST_M1),
        // `MutableCollection.remove(element)` answers `false` (`Collection.remove` is not special).
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SpecialBridgeMethods.kt:specialMethodsWithDefaults
        ("kotlin/collections/MutableCollection", "remove") => Some(op::ICONST_0),
        _ => None,
    }
}

/// The Java method of a built-in property (`Map.size` is `size()`, `keys` is `keySet()`).
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinSpecialProperties.kt
pub(super) fn special_property_method(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Option<&'static str> {
    let Owner::Class(owner) = &property.owner else {
        return None;
    };
    let owner = owner.internal_name();
    match (owner.as_str(), property.name.as_str()) {
        (
            "kotlin/collections/Collection" | "kotlin/collections/List" | "kotlin/collections/Set",
            "size",
        ) => Some("size"),
        ("kotlin/collections/Map", _) => map_property_method(&property.name),
        _ => None,
    }
}

pub(super) fn map_property_method(name: &str) -> Option<&'static str> {
    match name {
        "size" => Some("size"),
        "keys" => Some("keySet"),
        "values" => Some("values"),
        "entries" => Some("entrySet"),
        _ => None,
    }
}

pub(super) fn special_bridges(
    class: &str,
    line: u32,
    (bridge_name, target_name): (&str, &str),
    unsubstituted: &str,
    target: &str,
    param_names: &[String],
    default: Option<SpecialDefault>,
) -> Result<Vec<MethodNode>, String> {
    let target_parameters = descriptor_parameters(target);
    let substituted = match &default {
        Some(default) => {
            let mut parameters = target_parameters.clone();
            for parameter in parameters.iter_mut().take(default.checked) {
                OBJECT_DESCRIPTOR.clone_into(parameter);
            }
            format!("({}){}", parameters.concat(), result_of(target))
        }
        None => target.to_owned(),
    };
    let mut signatures = Vec::new();
    if unsubstituted != substituted {
        signatures.push((unsubstituted.to_owned(), op::ACC_SYNTHETIC));
    }
    if substituted != target || bridge_name != target_name {
        signatures.push((substituted, 0));
    }
    let mut out = Vec::new();
    for (descriptor, synthetic) in signatures {
        let parameters = descriptor_parameters(&descriptor);
        let mut code = Code::default();
        let start = code.new_label();
        code.mark(start);
        code.this_local(class, start);
        code.line(line);
        let mut slots = Vec::new();
        for (index, parameter) in parameters.iter().enumerate() {
            let fallback = format!("p{index}");
            let local_name = param_names.get(index).unwrap_or(&fallback);
            slots.push(code.anonymous_parameter(local_name, parameter, start));
        }
        if let Some(default) = &default {
            for (slot, wanted) in slots.iter().zip(&target_parameters).take(default.checked) {
                // A primitive parameter (`containsValue(int)` of `Map<K, Int>`) is checked against its
                // wrapper: `instanceof Integer`. Derived from kotlinc output (`mapabs15u42a6b2baa`).
                let internal = match wanted.as_str() {
                    "I" => "java/lang/Integer",
                    "J" => "java/lang/Long",
                    "D" => "java/lang/Double",
                    "F" => "java/lang/Float",
                    "S" => "java/lang/Short",
                    "B" => "java/lang/Byte",
                    "C" => "java/lang/Character",
                    "Z" => "java/lang/Boolean",
                    _ => match wanted.strip_prefix('L').and_then(|w| w.strip_suffix(';')) {
                        Some(internal) => internal,
                        None => continue,
                    },
                };
                if wanted == OBJECT_DESCRIPTOR {
                    continue;
                }
                let checked = code.new_label();
                code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
                if let Some(check) = default.mutable_check {
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        "kotlin/jvm/internal/TypeIntrinsics".to_owned(),
                        check.to_owned(),
                        "(Ljava/lang/Object;)Z".to_owned(),
                        false,
                    ));
                } else if default.null_accepted
                    && wanted.starts_with('L')
                    && BOXED_PRIMITIVES.contains(&internal)
                {
                    // A boxed primitive element (`ArrayList<Int>`) accepted by `remove(element)` is
                    // `x == null || x is Int` (`dup; ifnonnull; pop; iconst_1; goto; instanceof`).
                    // Derived from kotlinc output (`probe-15u42a6b` I): `contains`, `indexOf` and
                    // `String` `remove` check with `instanceof` alone.
                    let instance = code.new_label();
                    let decided = code.new_label();
                    code.op(op::DUP);
                    code.insn(Insn::Jump(op::IFNONNULL, instance));
                    code.op(op::POP);
                    code.op(op::ICONST_1);
                    code.insn(Insn::Jump(op::GOTO, decided));
                    code.mark(instance);
                    code.insn(Insn::Type(op::INSTANCEOF, internal.to_owned()));
                    code.mark(decided);
                } else {
                    code.insn(Insn::Type(op::INSTANCEOF, internal.to_owned()));
                }
                code.insn(Insn::Jump(op::IFNE, checked));
                match default.value {
                    SpecialValue::Constant(opcode) => code.op(opcode),
                    SpecialValue::SecondArgument => {
                        code.load(&parameters[1], slots[1]);
                        // A primitive default (`getOrDefault(Object, int)`) answers the boxed value (`Integer.valueOf`).
                        crate::lambda::box_value(&mut code, &parameters[1]);
                    }
                }
                code.return_value(result_of(&descriptor));
                code.mark(checked);
            }
        }
        code.insn(Insn::Var(op::ALOAD, 0));
        for ((slot, parameter), wanted) in slots.iter().zip(&parameters).zip(&target_parameters) {
            code.load(parameter, *slot);
            if parameter != wanted {
                match wanted.strip_prefix('L').and_then(|w| w.strip_suffix(';')) {
                    Some(internal) => code.insn(Insn::Type(op::CHECKCAST, internal.to_owned())),
                    // A primitive parameter is read from the erased `Object` with its wrapper's accessor
                    // (`checkcast Number; intValue`; `Boolean`, `Character` their own). Derived from kotlinc
                    // output (`mapabs15u42a6b2baa`, `containsValue(Object)`).
                    None => {
                        let (wrapper, method) = match wanted.as_str() {
                            "Z" => ("java/lang/Boolean", "booleanValue"),
                            "C" => ("java/lang/Character", "charValue"),
                            "I" => ("java/lang/Number", "intValue"),
                            "J" => ("java/lang/Number", "longValue"),
                            "D" => ("java/lang/Number", "doubleValue"),
                            "F" => ("java/lang/Number", "floatValue"),
                            "S" => ("java/lang/Number", "shortValue"),
                            "B" => ("java/lang/Number", "byteValue"),
                            _ => {
                                return Err(format!(
                                    "a special bridge of a primitive parameter {wanted} is not lowered yet"
                                ));
                            }
                        };
                        code.insn(Insn::Type(op::CHECKCAST, wrapper.to_owned()));
                        code.insn(Insn::Method(
                            op::INVOKEVIRTUAL,
                            wrapper.to_owned(),
                            method.to_owned(),
                            format!("(){wanted}"),
                            false,
                        ));
                    }
                }
            }
        }
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class.to_owned(),
            target_name.to_owned(),
            target.to_owned(),
            false,
        ));
        code.return_value(result_of(&descriptor));
        let end = code.new_label();
        code.mark(end);
        out.push(method(
            op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_BRIDGE | synthetic,
            bridge_name,
            descriptor,
            code,
            end,
            Vec::new(),
            Vec::new(),
        ));
    }
    Ok(out)
}

/// The special bridge of an overridden `removeAt` (the Java `remove(int)` of `AbstractMutableList`): a
/// final `remove(I)R` with the substituted return type `R` (`I` for `Int`, unboxed from the `Integer`
/// that `removeAt` returns; `Ljava/lang/String;` for `String`), calling `removeAt` virtually. The erased
/// `remove(I)Object` is not written: `AbstractMutableList` declares `remove(int)` final, so a same-descriptor
/// override fails at load (`IncompatibleClassChangeError`). Derived from kotlinc output (`javap` of a
/// `class Box : AbstractMutableList<Int>` and of `<String>`, probe `15u45d`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (a special bridge of a fake override with a final superclass method of the same erasure is not created)
pub(super) fn remove_at_special_bridge(
    class: &str,
    line: u32,
    target_name: &str,
    target: &str,
    result: &str,
    param_names: &[String],
) -> Result<Vec<MethodNode>, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    let fallback = "p0".to_owned();
    let name = param_names.first().unwrap_or(&fallback);
    let slot = code.anonymous_parameter(name, "I", start);
    code.insn(Insn::Var(op::ALOAD, 0));
    code.load("I", slot);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        class.to_owned(),
        target_name.to_owned(),
        target.to_owned(),
        false,
    ));
    if result == "I" {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/Integer".to_owned(),
            "intValue".to_owned(),
            "()I".to_owned(),
            false,
        ));
    } else if result != result_of(target)
        && let Some(internal) = result.strip_prefix('L').and_then(|r| r.strip_suffix(';'))
    {
        code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
    }
    code.return_value(result);
    let end = code.new_label();
    code.mark(end);
    Ok(vec![method(
        op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_BRIDGE,
        "remove",
        format!("(I){result}"),
        code,
        end,
        Vec::new(),
        Vec::new(),
    )])
}

/// A type with every type parameter replaced by `Any?`, type arguments included (`MutableCollection<V>` is
/// `MutableCollection<Any?>`): the erasure of a generic return type.
pub(super) fn erase_type_parameters(ty: &Type) -> Type {
    match ty {
        Type::Param { .. } => Type::nullable_any(),
        Type::Class {
            id,
            args,
            nullable,
            extension,
            meta,
        } => Type::Class {
            id: id.clone(),
            args: args
                .iter()
                .map(|arg| match arg {
                    TypeArg::Star => TypeArg::Star,
                    TypeArg::Type(variance, ty) => {
                        TypeArg::Type(*variance, erase_type_parameters(ty))
                    }
                })
                .collect(),
            nullable: *nullable,
            extension: *extension,
            meta: meta.clone(),
        },
        Type::Flexible(lower, upper) => Type::Flexible(
            Box::new(erase_type_parameters(lower)),
            Box::new(erase_type_parameters(upper)),
        ),
        Type::Error => Type::Error,
    }
}

/// The arguments of a built-in class as a member's signature takes them: a type parameter's primitive
/// argument is boxed (`V` = `Long` is `java.lang.Long`), taken as nullable, which maps it to the
/// boxed class and leaves the generic signature unchanged (derived from kotlinc output).
pub(super) fn boxed_substitution(
    substitution: &kt_front::check::lookup::Substitution,
) -> kt_front::check::lookup::Substitution {
    substitution
        .iter()
        .map(|(param, arg)| {
            let arg = match arg {
                kt_front::types::TypeArg::Type(variance, ty) => {
                    kt_front::types::TypeArg::Type(*variance, ty.clone().with_nullable(true))
                }
                kt_front::types::TypeArg::Star => kt_front::types::TypeArg::Star,
            };
            (*param, arg)
        })
        .collect()
}

/// The bridges of the built-in collection members that a class inherits from a Java superclass
/// (`lookup::java_collection_special_members`, `class C : LinkedHashMap<K, V>()`): for each, a
/// bridge of the member's signature as the class sees it (`get(Pair)CachedResponse`, `getSize()`)
/// that calls the superclass's Java method with `invokespecial` and casts its result, unless the
/// two are the same; then the special bridges to it (`special_bridges`: `get(Object)Object`,
/// `get(Object)CachedResponse`, `size()`). The first bridge has the Java member's parameter names
/// (`p0`), the special bridges the built-in's.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (`getSpecialBridgeTargetAddingExtraBridges`: a non-final fake override gets `superBridge`,
// `isFinal = false`, `argumentsToCheck = 0`, then `unsubstitutedSpecialBridge`, then the special
// bridge) and compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/caches/BridgeLoweringCache.kt:computeSpecialBridge
// (the substituted signature: the checked arguments erased to `Any?`, the substituted return type).
pub(super) fn java_collection_bridges(
    class: &str,
    superclass: &str,
    line: u32,
    checked: &CheckedClass<'_>,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<Vec<MethodNode>, String> {
    let mut out = Vec::new();
    for member in &checked.java_special_members {
        // A type parameter's primitive argument is boxed in the signature (`V` = `Long` is
        // `java.lang.Long`): the arguments are taken as nullable, which maps them to the boxed
        // class and leaves the generic signature unchanged (derived from kotlinc output).
        let substitution = boxed_substitution(&member.substitution);
        // The special bridges of a property get the substituted signature; the bridge that calls the
        // superclass's getter gets the erased one (see the property arm).
        let mut special_signature: Option<String> = None;
        let renamed = member
            .function
            .as_ref()
            .is_some_and(|function| function.name != member.java_name);
        let (name, descriptor, signature, kotlin_names, default, unsubstituted) = match (
            &member.function,
            &member.property,
        ) {
            (Some(function), _) => {
                let symbol = substituted_function(function, &substitution);
                let boxed_descriptor = code::function_descriptor(&symbol)?;
                // A non-null type argument as a parameter stays primitive (`containsValue(int)` of `Map<K, Int>`),
                // the result is boxed (`getOrDefault(String, int)` answers `Integer`). Derived from kotlinc
                // output (`mapabs15u42a6b2baa`).
                // Only a stdlib `AbstractMap` superclass is handled so far: a Java superclass (`HashMap`) keeps the
                // wrapper (`containsValue(Integer)`), and so does a `List` or `Set` element. Derived from kotlinc output.
                let map_owner = kt_front::check::lookup::is_stdlib_abstract_collection(superclass)
                    && matches!(&function.owner, Owner::Class(owner)
                        if matches!(owner.internal_name().as_str(), "kotlin/collections/Map" | "kotlin/collections/MutableMap"));
                let descriptor = if map_owner {
                    let raw_symbol = substituted_function(function, &member.substitution);
                    let raw_descriptor = code::function_descriptor(&raw_symbol)?;
                    format!(
                        "({}){}",
                        descriptor_parameters(&raw_descriptor).concat(),
                        result_of(&boxed_descriptor)
                    )
                } else {
                    boxed_descriptor.clone()
                };
                let signature =
                    member_generic_signature(&symbol, &descriptor, class_scope, facades)?;
                let names: Vec<String> = symbol.params.iter().map(|p| p.name.clone()).collect();
                // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SpecialBridgeMethods.kt
                // (`specialMethodsWithDefaults`)
                // `MutableCollection.remove(element)` answers `false`, `Map.remove(key)` `null`.
                let collection_default = special_generic_default(function);
                let (value, checked_count, unsubstituted) =
                    match (function.name.as_str(), function.params.len()) {
                        ("remove", 1) if collection_default.is_some() => (
                            SpecialValue::Constant(collection_default.unwrap_or(op::ICONST_0)),
                            1,
                            false,
                        ),
                        ("get" | "remove", 1) => (SpecialValue::Constant(op::ACONST_NULL), 1, true),
                        ("getOrDefault", 2) => (SpecialValue::SecondArgument, 1, true),
                        ("remove", 2) => (SpecialValue::Constant(op::ICONST_0), 2, false),
                        _ => (
                            SpecialValue::Constant(collection_default.unwrap_or(op::ICONST_0)),
                            1,
                            false,
                        ),
                    };
                let unsubstituted = unsubstituted.then(|| {
                    format!(
                        "({}){OBJECT_DESCRIPTOR}",
                        OBJECT_DESCRIPTOR.repeat(symbol.params.len())
                    )
                });
                let default = SpecialDefault {
                    value,
                    checked: checked_count,
                    mutable_check: None,
                    null_accepted: function.name == "remove" && collection_default.is_some(),
                };
                // The Kotlin name: `removeAt` is the bridge of the Java `remove(int)`, and has no
                // checked argument (no special default). Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SpecialBridgeMethods.kt:specialMethods
                let default = (function.name != "removeAt").then_some(default);
                (
                    function.name.clone(),
                    descriptor,
                    signature,
                    names,
                    default,
                    unsubstituted,
                )
            }
            (None, Some(property)) => {
                let ty = kt_front::session::substitute(&property.ty, &substitution);
                let descriptor = format!("(){}", code::descriptor(&ty)?);
                special_signature = generic_property_signature(&ty, class_scope, facades)?
                    .map(|signature| format!("(){signature}"));
                // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:addBridge
                // (`returnType = bridge.overridden.returnType.eraseTypeParameters()`) and the special bridge
                // `addSpecialBridge` (`substitutedReturnType`): the getter that calls the superclass (`getValues`)
                // erases every type parameter of the substituted type, its arguments included (`Collection<Object>`
                // for `V`, `Integer` stays for a concrete argument). `values()` keeps the substituted type.
                let erased = erase_type_parameters(&ty);
                let signature = generic_property_signature(&erased, class_scope, facades)?
                    .map(|signature| format!("(){signature}"));
                (
                    crate::mangle::getter_name(&property.name, &property.ty),
                    descriptor,
                    signature,
                    Vec::new(),
                    None,
                    None,
                )
            }
            (None, None) => continue,
        };
        let special = match &default {
            Some(default) => {
                let mut parameters = descriptor_parameters(&descriptor);
                for parameter in parameters.iter_mut().take(default.checked) {
                    OBJECT_DESCRIPTOR.clone_into(parameter);
                }
                format!("({}){}", parameters.concat(), result_of(&descriptor))
            }
            None => descriptor.clone(),
        };
        if name == member.java_name && descriptor == special {
            continue;
        }
        let java_name = member.java_name.as_str();
        let java_descriptor = member.java_descriptor.as_str();
        let (target_name, target) = if name == java_name && descriptor == java_descriptor {
            (java_name.to_owned(), java_descriptor.to_owned())
        } else {
            let mut code = Code::default();
            let start = code.new_label();
            code.mark(start);
            code.this_local(class, start);
            code.line(line);
            // A stdlib superclass (`AbstractList`) is read from metadata: its bridge has the built-in's
            // parameter names (`element`), a Java superclass's are `p0` (derived from kotlinc output,
            // `coll15u42a6b2b`).
            let builtin_names = kt_front::check::lookup::is_stdlib_abstract_collection(superclass);
            let mut slots = Vec::new();
            for (index, parameter) in descriptor_parameters(&descriptor).iter().enumerate() {
                let name = match kotlin_names.get(index) {
                    Some(kotlin) if builtin_names => kotlin.clone(),
                    _ => format!("p{index}"),
                };
                slots.push((
                    code.anonymous_parameter(&name, parameter, start),
                    parameter.clone(),
                ));
            }
            code.insn(Insn::Var(op::ALOAD, 0));
            let java_parameters = descriptor_parameters(java_descriptor);
            for (index, (slot, parameter)) in slots.iter().enumerate() {
                code.load(parameter, *slot);
                // The Java method erases a primitive argument of a type parameter to its wrapper
                // (`containsValue(int)` calls `containsValue(Object)` with `Integer.valueOf`). Derived from kotlinc
                // output (`mapabs15u42a6b2baa`).
                if java_parameters
                    .get(index)
                    .is_some_and(|java| java.starts_with('L'))
                {
                    crate::lambda::box_value(&mut code, parameter);
                }
            }
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                superclass.to_owned(),
                java_name.to_owned(),
                java_descriptor.to_owned(),
                false,
            ));
            let result = result_of(&descriptor);
            if result != result_of(java_descriptor)
                && let Some(internal) = result.strip_prefix('L').and_then(|r| r.strip_suffix(';'))
            {
                code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
            }
            code.return_value(result);
            let end = code.new_label();
            code.mark(end);
            let mut bridge = method(
                op::ACC_PUBLIC | op::ACC_BRIDGE,
                &name,
                descriptor.clone(),
                code,
                end,
                Vec::new(),
                Vec::new(),
            );
            // A renamed member (`removeAt`, the bridge of `remove(int)`) has no generic signature here: the
            // special bridge carries it (kotlinc output, `probe-15u42a6b` L).
            if !renamed {
                bridge.signature.clone_from(&signature);
            }
            out.push(bridge);
            (name.clone(), descriptor.clone())
        };
        let mut bridges = special_bridges(
            class,
            line,
            (java_name, &target_name),
            unsubstituted.as_deref().unwrap_or(&special),
            &target,
            &kotlin_names,
            default,
        )?;
        if member.property.is_some() {
            for bridge in &mut bridges {
                bridge.signature.clone_from(&special_signature);
            }
        } else if renamed {
            for bridge in &mut bridges {
                bridge.signature.clone_from(&signature);
            }
        }
        out.extend(bridges);
    }
    Ok(out)
}
