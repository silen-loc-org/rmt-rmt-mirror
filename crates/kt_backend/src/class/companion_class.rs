use super::*;

/// `public static C[] values() { return $VALUES.clone(); }`, cloned as `Object.clone` and cast.
pub(super) fn enum_values(class: &str, array: &str) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.insn(Insn::Field(
        op::GETSTATIC,
        class.to_owned(),
        "$VALUES".to_owned(),
        array.to_owned(),
    ));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/Object".to_owned(),
        "clone".to_owned(),
        "()Ljava/lang/Object;".to_owned(),
        false,
    ));
    code.insn(Insn::Type(op::CHECKCAST, array.to_owned()));
    code.return_value(array);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC,
        name: "values".to_owned(),
        descriptor: format!("(){array}"),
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

/// `public static C valueOf(String value) { return (C) Enum.valueOf(C.class, value); }`.
pub(super) fn enum_value_of(class: &str) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.anonymous_parameter("value", "Ljava/lang/String;", start);
    code.insn(Insn::Ldc(Constant::Class(class.to_owned())));
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "java/lang/Enum".to_owned(),
        "valueOf".to_owned(),
        "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;".to_owned(),
        false,
    ));
    code.insn(Insn::Type(op::CHECKCAST, class.to_owned()));
    code.return_value(&format!("L{class};"));
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC,
        name: "valueOf".to_owned(),
        descriptor: format!("(Ljava/lang/String;)L{class};"),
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

/// `public static EnumEntries<C> getEntries() { return $ENTRIES; }`, annotated `@NotNull`.
pub(super) fn enum_get_entries(class: &str, entries_descriptor: &str) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.insn(Insn::Field(
        op::GETSTATIC,
        class.to_owned(),
        "$ENTRIES".to_owned(),
        entries_descriptor.to_owned(),
    ));
    code.return_value(entries_descriptor);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC,
        name: "getEntries".to_owned(),
        descriptor: format!("(){entries_descriptor}"),
        signature: Some(format!("()Lkotlin/enums/EnumEntries<L{class};>;")),
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: vec![annotation("Lorg/jetbrains/annotations/NotNull;")],
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}

/// `private static C[] $values() { return new C[] { A, B, ... }; }`.
pub(super) fn enum_build_values(class: &str, entries: &[String], array: &str) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.push_int(i32::try_from(entries.len()).expect("too many entries"));
    code.insn(Insn::Type(op::ANEWARRAY, class.to_owned()));
    let slot = code.temporary(array);
    code.store(array, slot);
    for (index, entry) in entries.iter().enumerate() {
        code.load(array, slot);
        code.push_int(i32::try_from(index).expect("too many entries"));
        code.insn(Insn::Field(
            op::GETSTATIC,
            class.to_owned(),
            entry.clone(),
            format!("L{class};"),
        ));
        code.op(op::AASTORE);
    }
    code.load(array, slot);
    code.return_value(array);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL | op::ACC_SYNTHETIC,
        name: "$values".to_owned(),
        descriptor: format!("(){array}"),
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

/// `static { A = new C("A", 0); ...; $VALUES = $values(); $ENTRIES = EnumEntriesKt.enumEntries(...); }`,
/// with the line of the class declaration at its start.
/// The static initializer of an enum: each entry is made with its arguments, then the `$VALUES`
/// and `$ENTRIES`. Returns it with the lambda methods of the entries' arguments (named after
/// `_init_`, as kotlinc names them).
#[allow(clippy::too_many_arguments)]
pub(super) fn enum_initializer<'a>(
    class: &str,
    file: usize,
    line: u32,
    entry_lines: &[u32],
    entries: &[String],
    bodies: &[String],
    array: &str,
    entries_descriptor: &str,
    companion: Option<(&str, &str)>,
    companion_properties: Option<(&CheckedClass<'a>, &CheckedClass<'a>)>,
    arguments: &EnumArguments<'_, 'a>,
) -> Result<(MethodNode, Vec<MethodNode>, Vec<FieldNode>), String> {
    let mut code = Code::default();
    code.owner = class.to_owned();
    // The entries' inlined lines are mapped in the source map of the class's file.
    code.file = file;
    let start = code.new_label();
    code.mark(start);
    code.line(line);
    for (index, entry) in entries.iter().enumerate() {
        // An entry with a body is an instance of its own subclass, `Op$PLUS`.
        let owner = if bodies.contains(entry) {
            format!("{class}${entry}")
        } else {
            class.to_owned()
        };
        code.line(entry_lines.get(index).copied().unwrap_or(line));
        code.insn(Insn::Type(op::NEW, owner.clone()));
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(entry.clone())));
        code.push_int(i32::try_from(index).expect("too many entries"));
        // The arguments of an entry with a body are lowered in its subclass's constructor, not here.
        match arguments.calls.get(index).and_then(Option::as_ref) {
            Some(Expr::New {
                constructor, args, ..
            }) if !bodies.contains(entry) => {
                code.set_names(arguments.locals);
                let function = std::mem::replace(&mut code.function_name, "_init_".to_owned());
                // The temporaries of an entry's arguments (a `vararg`'s array) are dead once its constructor is
                // called, so the next entry's temporary takes the same slot (derived from kotlinc output, probe
                // `enumplain`: `A(1, 2)` and `C(3)` both `astore_0`).
                let saved = code.save_slots();
                let mask = code::arguments(&mut code, arguments.facades, constructor, args);
                code.function_name = function;
                if mask? != 0 {
                    return Err(format!(
                        "enum {class}: default arguments of an entry are not lowered yet"
                    ));
                }
                code.insn(Insn::Method(
                    op::INVOKESPECIAL,
                    owner.clone(),
                    "<init>".to_owned(),
                    arguments.constructor.to_owned(),
                    false,
                ));
                code.free_temporaries(saved);
            }
            _ => code.insn(Insn::Method(
                op::INVOKESPECIAL,
                owner.clone(),
                "<init>".to_owned(),
                ENUM_CONSTRUCTOR_DESCRIPTOR.to_owned(),
                false,
            )),
        }
        code.insn(Insn::Field(
            op::PUTSTATIC,
            class.to_owned(),
            entry.clone(),
            format!("L{class};"),
        ));
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        class.to_owned(),
        "$values".to_owned(),
        format!("(){array}"),
        false,
    ));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        class.to_owned(),
        "$VALUES".to_owned(),
        array.to_owned(),
    ));
    code.insn(Insn::Field(
        op::GETSTATIC,
        class.to_owned(),
        "$VALUES".to_owned(),
        array.to_owned(),
    ));
    code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Enum;".to_owned()));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/enums/EnumEntriesKt".to_owned(),
        "enumEntries".to_owned(),
        "([Ljava/lang/Enum;)Lkotlin/enums/EnumEntries;".to_owned(),
        false,
    ));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        class.to_owned(),
        "$ENTRIES".to_owned(),
        entries_descriptor.to_owned(),
    ));
    if let Some((companion, field)) = companion {
        code.insn(Insn::Type(op::NEW, companion.to_owned()));
        code.op(op::DUP);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            companion.to_owned(),
            "<init>".to_owned(),
            "(Lkotlin/jvm/internal/DefaultConstructorMarker;)V".to_owned(),
            false,
        ));
        code.insn(Insn::Field(
            op::PUTSTATIC,
            class.to_owned(),
            field.to_owned(),
            format!("L{companion};"),
        ));
    }
    // The companion's properties come after its instance, as in `companion_statics`: the enum's own static
    // fields are written by these steps (`bySymbol`), after `$ENTRIES` and the companion (derived from kotlinc
    // output, probe `r8` of row 15h246e: `Companion`, then `bySymbol = entries.associateBy { .. }`).
    let mut statics = Vec::new();
    if let (Some((outer, companion_checked)), Some((companion, _))) =
        (companion_properties, companion)
    {
        code.naming_owner = Some(companion.to_owned());
        code.static_initializer = true;
        super::companion_class::companion_property_steps(
            &mut code,
            outer,
            companion_checked,
            arguments.facades,
            &mut statics,
        )?;
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let lambdas = std::mem::take(&mut code.lambdas);
    Ok((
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
        },
        lambdas,
        statics,
    ))
}

/// The simple name of a class's companion object: `Companion` for an unnamed one.
/// The static method of the outer class for each `@JvmStatic` member of its companion: it reads the
/// companion from its field and calls the member on it, as kotlinc writes it.
pub(super) fn jvm_static_bridges<'a>(
    outer: &CheckedClass<'a>,
    companion: &CheckedClass<'a>,
    facades: &Module<'a>,
) -> Result<Vec<MethodNode>, String> {
    let outer_name = outer.symbol.id.internal_name();
    let companion_name = companion.symbol.id.internal_name();
    let field = companion_simple_name(&outer.symbol)
        .ok_or_else(|| format!("{outer_name}: a companion is expected"))?;
    // The bridges of the functions and the properties come in declaration order (each by its line).
    let mut declared: Vec<(u32, Vec<MethodNode>)> = Vec::new();
    // The `@JvmOverloads` wrappers of the companion are added after its functions, and copy their
    // `@JvmStatic`, so their bridges follow the bridges of the functions.
    let mut overloads = Vec::new();
    for function in &companion.functions {
        let symbol = &function.symbol;
        if !symbol.flags.jvm_static {
            continue;
        }
        let all: Vec<usize> = (0..symbol.params.len()).collect();
        declared.push((
            symbol.declaration.map_or(0, |declaration| declaration.line),
            vec![companion_bridge(
                outer,
                &companion_name,
                &field,
                symbol,
                &all,
            )?],
        ));
        if symbol.flags.jvm_overloads {
            let defaulted: Vec<usize> = function
                .body
                .defaults
                .iter()
                .enumerate()
                .filter_map(|(index, default)| default.as_ref().map(|_| index))
                .collect();
            for keep in (0..defaulted.len()).rev() {
                let kept: Vec<usize> = all
                    .iter()
                    .copied()
                    .filter(|index| !defaulted[keep..].contains(index))
                    .collect();
                overloads.push(companion_bridge(
                    outer,
                    &companion_name,
                    &field,
                    symbol,
                    &kept,
                )?);
            }
        }
    }
    for property in &companion.symbol.properties {
        // A private `@JvmStatic` property has no static accessors on the outer class (probe `b1`).
        if jvm_static_property(property) && property.visibility != Visibility::Private {
            declared.push((
                property
                    .declaration
                    .map_or(0, |declaration| declaration.line),
                property_static_bridges(outer, &companion_name, &field, property, facades)?,
            ));
        }
    }
    declared.sort_by_key(|(line, _)| *line);
    let mut bridges: Vec<MethodNode> = declared
        .into_iter()
        .flat_map(|(_, methods)| methods)
        .collect();
    bridges.extend(overloads);
    Ok(bridges)
}

/// The static getter (and setter, for a `var`) of the outer class for a `@JvmStatic` property of its
/// companion: it reads (writes) the companion's property through the companion's own accessor, on the
/// line of the declaration. The companion keeps its instance accessors, and `getX$annotations` holds the
/// annotation (`property_annotations_method`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStaticAnnotationLowering.kt
// Derived from kotlinc output (`jsp` probe, row 15r44a5b): the forwarders' line, `<set-?>` and no annotation on the method.
pub(super) fn property_static_bridges<'a>(
    outer: &CheckedClass<'_>,
    companion_name: &str,
    field: &str,
    property: &kt_front::symbols::PropertySymbol<'_>,
    facades: &Module<'a>,
) -> Result<Vec<MethodNode>, String> {
    let outer_name = outer.symbol.id.internal_name();
    let descriptor = code::descriptor(&property.ty)?;
    let line = property
        .declaration
        .map_or(0, |declaration| declaration.line);
    // An internal property's accessors carry the module suffix (`getQ$main`, probe `b1`).
    let suffix = if code::module_mangled(property) {
        format!("${}", facades.module_suffix())
    } else {
        String::new()
    };
    let getter = format!(
        "{}{suffix}",
        crate::mangle::getter_name(&property.name, &property.ty)
    );
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.insn(Insn::Field(
        op::GETSTATIC,
        outer_name.clone(),
        field.to_owned(),
        format!("L{companion_name};"),
    ));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        companion_name.to_owned(),
        getter.clone(),
        format!("(){descriptor}"),
        false,
    ));
    code.line(line);
    code.return_value(&descriptor);
    let end = code.new_label();
    code.mark(end);
    // A forwarder of an interface's companion is `public static` only: kotlinc writes no `final` there (derived from kotlinc output, fixture `jvmstaticiface15r44a5b3`).
    let forwarder_final = if facades.is_interface(&outer_name) {
        0
    } else {
        op::ACC_FINAL
    };
    let mut getter_node = method(
        op::ACC_PUBLIC | op::ACC_STATIC | forwarder_final,
        &getter,
        format!("(){descriptor}"),
        code,
        end,
        nullability(&property.ty)
            .map(annotation)
            .into_iter()
            .collect(),
        Vec::new(),
    );
    // The generic `Signature` of a type with type arguments, as the companion's own getter (row 15r44a5b2).
    getter_node.signature = generic_property_signature(&property.ty, &[], facades)?
        .map(|signature| format!("(){signature}"));
    let mut methods = vec![getter_node];
    if property.is_var {
        let setter_suffix = if code::setter_module_mangled(property) {
            format!("${}", facades.module_suffix())
        } else {
            String::new()
        };
        let setter = format!(
            "{}{setter_suffix}",
            crate::code::setter_name(&property.name)
        );
        let mut code = Code::default();
        let start = code.new_label();
        code.mark(start);
        code.insn(Insn::Field(
            op::GETSTATIC,
            outer_name,
            field.to_owned(),
            format!("L{companion_name};"),
        ));
        let slot = code.anonymous_parameter("<set-?>", &descriptor, start);
        code.load(&descriptor, slot);
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            companion_name.to_owned(),
            setter.clone(),
            format!("({descriptor})V"),
            false,
        ));
        code.line(line);
        code.op(op::RETURN);
        let end = code.new_label();
        code.mark(end);
        let mut setter_node = method(
            op::ACC_PUBLIC | op::ACC_STATIC | forwarder_final,
            &setter,
            format!("({descriptor})V"),
            code,
            end,
            Vec::new(),
            vec![
                nullability(&property.ty)
                    .map(annotation)
                    .into_iter()
                    .collect(),
            ],
        );
        setter_node.signature = generic_property_signature(&property.ty, &[], facades)?
            .map(|signature| format!("({signature})V"));
        methods.push(setter_node);
    }
    Ok(methods)
}

/// The synthetic `getX$annotations()V` of a `@JvmStatic` property of a companion: an empty static method
/// that holds the annotation (`kotlin/jvm/JvmStatic`), with the `Deprecated` attribute kotlinc writes on it.
// Derived from kotlinc output (`jsp` probe, row 15r44a5b).
pub(super) fn property_annotations_method(getter: &str, private: bool) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    // A private property's annotations method is private (kotlinc, probe `b1`: `private static getP$annotations`).
    let mut node = method(
        if private {
            op::ACC_PRIVATE
        } else {
            op::ACC_PUBLIC
        } | op::ACC_STATIC
            | op::ACC_SYNTHETIC
            | op::ACC_DEPRECATED,
        &format!("{getter}$annotations"),
        "()V".to_owned(),
        code,
        end,
        Vec::new(),
        Vec::new(),
    );
    node.visible_annotations = vec![annotation("Lkotlin/jvm/JvmStatic;")];
    node
}

/// The synthetic `getX$annotations()V` of a `@PublishedApi` property: a static method with the `kotlin/PublishedApi`
/// annotation, invisible at run time (kotlinc, fixture `publishedapi15u37i9`).
// Derived from kotlinc output (`publishedapi15u37i9`): `public static void getListeners$annotations()`, `Deprecated`,
// `RuntimeInvisibleAnnotations: kotlin.PublishedApi`.
pub(super) fn published_annotations_method(getter: &str, private: bool) -> MethodNode {
    let mut node = property_annotations_method(getter, private);
    node.visible_annotations = Vec::new();
    node.invisible_annotations = vec![annotation("Lkotlin/PublishedApi;")];
    node
}

/// The static method of the outer class for a `@JvmStatic` member of its companion (or for one of
/// its `@JvmOverloads` wrappers, which keeps the parameters `kept`): it reads the companion from its
/// field and calls the member on it, on the line where the declaration ends.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStaticAnnotationLowering.kt
pub(super) fn companion_bridge(
    outer: &CheckedClass<'_>,
    companion_name: &str,
    field: &str,
    symbol: &kt_front::symbols::FunctionSymbol<'_>,
    kept: &[usize],
) -> Result<MethodNode, String> {
    let outer_name = outer.symbol.id.internal_name();
    let full = code::function_descriptor(symbol)?;
    let return_descriptor = full[full
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned();
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.insn(Insn::Field(
        op::GETSTATIC,
        outer_name,
        field.to_owned(),
        format!("L{companion_name};"),
    ));
    let mut slots = Vec::new();
    let mut parameter_annotations = Vec::new();
    let mut parameters = String::new();
    for &index in kept {
        let value = &symbol.params[index];
        let parameter_descriptor = code::parameter_descriptor(value)?;
        let slot = code.anonymous_parameter(&value.name, &parameter_descriptor, start);
        parameters.push_str(&parameter_descriptor);
        slots.push((slot, parameter_descriptor));
        parameter_annotations.push(
            nullability(&value.ty)
                .map(annotation)
                .into_iter()
                .collect::<Vec<_>>(),
        );
    }
    let descriptor = format!("({parameters}){return_descriptor}");
    for (slot, parameter_descriptor) in &slots {
        code.load(parameter_descriptor, *slot);
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        companion_name.to_owned(),
        code::method_name(symbol),
        descriptor.clone(),
        false,
    ));
    if let Some(declaration) = symbol.declaration {
        code.line(declaration.end_line);
    }
    code.return_value(&return_descriptor);
    let end = code.new_label();
    code.mark(end);
    let is_interface = outer.symbol.kind == ClassKind::Interface;
    let mut invisible = Vec::new();
    for kind in crate::facade::jvm_annotation_order(symbol) {
        match kind {
            crate::facade::JvmAnnotation::Static => {}
            crate::facade::JvmAnnotation::Overloads => {
                invisible.push(annotation("Lkotlin/jvm/JvmOverloads;"));
            }
            crate::facade::JvmAnnotation::Name => {
                if let Some(jvm_name) = &symbol.jvm_name {
                    invisible.push(kt_asm::tree::AnnotationNode {
                        descriptor: "Lkotlin/jvm/JvmName;".to_owned(),
                        values: vec![(
                            "name".to_owned(),
                            kt_asm::annotation::AnnotationValue::String(jvm_name.clone()),
                        )],
                    });
                }
            }
        }
    }
    invisible.extend(nullability(&symbol.return_type).map(annotation));
    Ok(MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC | if is_interface { 0 } else { op::ACC_FINAL },
        name: code::method_name(symbol),
        descriptor,
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: vec![annotation("Lkotlin/jvm/JvmStatic;")],
        invisible_annotations: invisible,
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: parameter_annotations,
        code: Some(code.finish(end)),
    })
}

/// The companion's properties and `init` blocks, in declaration order, written into the static initializer `code`
/// of its outer class: each property's static field is pushed to `statics`. The outer class's `<clinit>` runs them
/// after the companion is made (`companion_statics`, or an enum's `enum_initializer` after its entries).
pub(super) fn companion_property_steps<'a>(
    code: &mut Code<'a>,
    outer: &CheckedClass<'a>,
    companion: &CheckedClass<'a>,
    facades: &Module<'a>,
    statics: &mut Vec<FieldNode>,
) -> Result<(), String> {
    let name = outer.symbol.id.internal_name();
    let companion_name = companion.symbol.id.internal_name();
    // The companion's properties and `init` blocks, in declaration order: the outer class's static
    // initializer runs them in that order (see `initialize_properties_and_inits`).
    enum CompanionStep<'b, 'a> {
        Property(&'b kt_front::check::CheckedProperty<'a>),
        Init(&'b kt_front::fir::Body<'a>),
    }
    let mut steps: Vec<(u32, u32, CompanionStep<'_, 'a>)> = companion
        .property_initializers
        .iter()
        .map(|initialized| {
            (
                initialized.order,
                initialized.line,
                CompanionStep::Property(initialized),
            )
        })
        .chain(
            companion
                .init_blocks
                .iter()
                .map(|(order, line, body)| (*order, *line, CompanionStep::Init(body))),
        )
        .collect();
    steps.sort_by_key(|(order, _, _)| *order);
    for index in 0..steps.len() {
        // The static initializer ends after its last step, with no line of its own (`None`).
        let next_line = steps.get(index + 1).map(|(_, line, _)| *line);
        let initialized = match &steps[index].2 {
            CompanionStep::Init(body) => {
                code.reference_scope = Some(companion_name.clone());
                let initialized = initialize_block(code, facades, body, next_line);
                code.reference_scope = None;
                initialized?;
                continue;
            }
            CompanionStep::Property(initialized) => *initialized,
        };
        let property = &initialized.symbol;
        // A computed property has no field: its getter is lowered with the companion's members.
        if initialized.initializer.is_none() && computed_property(companion, property) {
            continue;
        }
        if property.receiver.is_some() {
            return Err(format!(
                "companion {companion_name}: a property with a receiver is not lowered yet (row 15r44a5f)"
            ));
        }
        if code::is_const_property(property)
            && let Some(constant) = facades.const_value(&companion_name, &property.name)
        {
            let descriptor = code::descriptor(&property.ty)?;
            let private = property.visibility == Visibility::Private;
            statics.push(FieldNode {
                access: if private {
                    op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
                } else {
                    op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
                },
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
            continue;
        }
        // A companion's `observable` of an `Int` (row 15r44a1a2c2): the outer class holds the `ReadWriteProperty`
        // field, made in the outer static initializer as an object's is (`initialize_properties`). Derived from
        // kotlinc output (probe `compdeleg15r44a1a2c2`): `Holder.y$delegate` with `Signature` `<Object, Integer>`.
        if initialized
            .delegate_accessors
            .as_ref()
            .is_some_and(|accessors| accessors.interface)
        {
            statics.push(interface_delegate_field(property)?);
            initialize_properties(
                code,
                &name,
                facades,
                std::slice::from_ref(initialized),
                true,
            )?;
            continue;
        }
        // A companion's user-class delegate (`var y: Int by Counter()`) is the outer class's own static field, of the
        // delegate's class, built in the outer static initializer as the object's is (derived from kotlinc output,
        // probe `m2`: `private static final Counter y$delegate`, `new Counter` at the property's line).
        if initialized
            .delegate_accessors
            .as_ref()
            .is_some_and(|accessors| !accessors.interface)
        {
            statics.push(user_interface_delegate_field(initialized, facades)?);
            initialize_properties(
                code,
                &name,
                facades,
                std::slice::from_ref(initialized),
                true,
            )?;
            continue;
        }
        if let Some(delegate) = &initialized.delegate {
            delegate_descriptor(&property.name, delegate)?;
            let field = format!("{}$delegate", property.name);
            // The type argument of `Lazy<T>` is boxed: `Lazy<Ljava/lang/Integer;>` for an `Int` (derived from
            // kotlinc output, fixture `jvmstaticdel15r44a5b1`).
            let argument = match generic_property_signature(&property.ty, &[], facades)? {
                Some(signature) => signature,
                None => boxed_signature(&code::descriptor(&property.ty)?),
            };
            statics.push(FieldNode {
                access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
                name: field.clone(),
                descriptor: LAZY.to_owned(),
                signature: Some(format!("Lkotlin/Lazy<{argument}>;")),
                constant: None::<Constant>,
                visible_annotations: Vec::new(),
                invisible_annotations: vec![annotation(NOT_NULL)],
            });
            // The delegate is made by a lambda of the outer class, in its static initializer.
            code.line(initialized.line);
            code.set_names(&initialized.locals);
            code.lambda_count = 0;
            let function = std::mem::replace(
                &mut code.function_name,
                format!("{}_delegate", property.name),
            );
            let class_scope = code.class_scope.replace(property.name.clone());
            let pushed = code::expression(code, facades, delegate);
            code.class_scope = class_scope;
            code.function_name = function;
            let pushed = pushed?;
            if pushed != LAZY {
                if pushed == "Lkotlin/properties/ReadWriteProperty;" {
                    return Err(format!(
                        "{}: a `Delegates` property of a companion is not lowered yet (row 15r44a1a2c1)",
                        property.name
                    ));
                }
                return Err(format!(
                    "{}: the delegate does not have the type of the delegate field",
                    property.name
                ));
            }
            code.insn(Insn::Field(
                op::PUTSTATIC,
                name.clone(),
                field,
                LAZY.to_owned(),
            ));
            continue;
        }
        // A `lateinit var` of a companion has no initializer: its field is a static field of the outer class, public
        // or, when the property is private, private (derived from kotlinc output, probes `i1` (public, row 15r44a5i1)
        // and `priv` (private, row 15r44a5i1a)), with no nullability annotation and no store in the static initializer.
        // A public one's accessors read and write it directly; a private one's go through the outer class's
        // `access$getX$cp` and `access$setX$cp`. A `lateinit val` keeps the refusal below.
        if initialized.initializer.is_none()
            && property.is_lateinit
            && property.is_var
            && !facades.is_interface(&name)
        {
            statics.push(FieldNode {
                access: if property.visibility == Visibility::Private {
                    op::ACC_PRIVATE | op::ACC_STATIC
                } else {
                    op::ACC_PUBLIC | op::ACC_STATIC
                },
                name: property.name.clone(),
                descriptor: code::descriptor(&property.ty)?,
                signature: generic_property_signature(&property.ty, &[], facades)?,
                constant: None::<Constant>,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            });
            continue;
        }
        // A `var` of a companion without an initializer is assigned in an `init` block (`var n: Num; init { n = Num(3) }`):
        // its field is that of an initialized `var` (below, with the same access and nullability annotation), and the
        // assignment stores it in the outer class's static initializer. Derived from kotlinc output (probes `pub`, `priv`,
        // `intpub`, row 15r44a5i1b): `private static Num n` with `@NotNull`, `new Num; ...; putstatic n` in `<clinit>`.
        if initialized.initializer.is_none() && !property.is_var {
            return Err(format!(
                "companion {companion_name}: a property without an initializer is not lowered yet"
            ));
        }
        let descriptor = code::descriptor(&property.ty)?;
        let jvm_field = code::is_jvm_field(property);
        let mut invisible = Vec::new();
        if jvm_field {
            invisible.push(annotation("Lkotlin/jvm/JvmField;"));
        }
        invisible.extend(nullability(&property.ty).map(annotation));
        statics.push(FieldNode {
            access: if jvm_field {
                op::ACC_PUBLIC | op::ACC_STATIC | if property.is_var { 0 } else { op::ACC_FINAL }
            } else {
                op::ACC_PRIVATE | op::ACC_STATIC | if property.is_var { 0 } else { op::ACC_FINAL }
            },
            name: property.name.clone(),
            descriptor: descriptor.clone(),
            signature: generic_property_signature(&property.ty, &[], facades)?,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: invisible.clone(),
        });
        let Some(initializer) = &initialized.initializer else {
            continue;
        };
        // A property whose initializer is the JVM default of its type (`0`, `false`, `null`) is not
        // stored: the field already holds it (as `initialize_properties` does for the outer class).
        if matches!(initializer, Expr::Const { value, .. } if is_default_store(value, &property.ty))
        {
            continue;
        }
        code::mark_field_line(code, initializer);
        code.field_store_line = code::is_inline_call(initializer);
        // The initializer's lambdas name their parameters (`{ _, t -> .. }`: `<unused var>`, `t`).
        code.set_names(&initialized.locals);
        code.reference_scope = Some(companion_name.clone());
        let function = std::mem::replace(&mut code.function_name, property.name.clone());
        // A copy made by an inline call in the initializer is named `special` and enclosed by the
        // outer class's `<clinit>`, as a top-level property's is (`ZipkinTraces$special$$inlined$composite$1`).
        let copy = code
            .initializer_copy
            .replace(("special".to_owned(), "<clinit>".to_owned()));
        let descriptor_before = std::mem::replace(&mut code.function_descriptor, "()V".to_owned());
        code.stored_expansion =
            matches!(initializer, Expr::Call { function, .. } if function.flags.inline);
        let pushed = code::expression(code, facades, initializer);
        code.stored_expansion = false;
        code.function_descriptor = descriptor_before;
        code.initializer_copy = copy;
        code.function_name = function;
        code.reference_scope = None;
        let mut pushed = pushed?;
        if let Some(text) = code::platform_text(initializer)
            && pushed.starts_with('L')
            && !code::is_nullable(&property.ty)
        {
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
        // A primitive stored in a reference-typed companion property is boxed first (`val k: Any = 3` is
        // `iconst_3; Integer.valueOf; putstatic k`), as the outer class's properties are (`constructor_method.rs`).
        // Derived from kotlinc output (probe `d` of row 15u35a5aaa). Before this, the `int` was stored unboxed.
        if pushed.len() == 1 && descriptor.starts_with('L') {
            pushed = code::box_for(code, &pushed, &property.ty);
        }
        code::checkcast_parameter(code, initializer, &pushed, &property.ty)?;
        code::mark_field_store_line(code, initializer);
        code.insn(Insn::Field(
            op::PUTSTATIC,
            name.clone(),
            property.name.clone(),
            descriptor,
        ));
    }
    Ok(())
}

/// The statics that a companion's properties need in the outer class, for a companion that has
/// properties: a `private static final` field for each, typed as the property, an
/// `access$getX$cp` accessor for each (read by the companion's getters), and the `<clinit>` that
/// creates the companion, then each property from its initializer, at the initializer's line.
/// The field of a user-class delegate of a companion of an interface: `private static final Named q$delegate`,
/// `@NotNull`, no `Signature` (derived from kotlinc output, probe `ifacecompuser15r44a1a2c6c`).
pub(super) fn user_interface_delegate_field(
    initialized: &kt_front::check::CheckedProperty<'_>,
    facades: &Module<'_>,
) -> Result<FieldNode, String> {
    let delegate = initialized
        .delegate
        .as_ref()
        .ok_or_else(|| format!("{}: a delegate is missing", initialized.symbol.name))?;
    let descriptor = delegate_descriptor(&initialized.symbol.name, delegate)?;
    // A `Map` delegate's field has the delegate's generic type (`Map<String, Int>`), as kotlinc writes it (derived
    // from kotlinc output, probe `compmap15r44a1a5a2`).
    let signature = if descriptor == "Ljava/util/Map;" {
        generic_property_signature(&delegate.ty(), &[], facades)?
    } else {
        None
    };
    Ok(FieldNode {
        access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
        name: format!("{}$delegate", initialized.symbol.name),
        descriptor,
        signature,
        constant: None::<Constant>,
        visible_annotations: Vec::new(),
        invisible_annotations: vec![annotation(NOT_NULL)],
    })
}

/// The `ReadWriteProperty` field of a companion's `Delegates.observable` or `vetoable` property: `private static final`,
/// `Signature` `<Object, boxed type>`, `@NotNull` (derived from kotlinc output, probe `compdeleg15r44a1a2c2`). In an
/// interface's companion it is the companion's own field (probe `ifacecompdeleg15r44a1a2c6`).
pub(super) fn interface_delegate_field(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Result<FieldNode, String> {
    Ok(FieldNode {
        access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
        name: format!("{}$delegate", property.name),
        descriptor: READ_WRITE_PROPERTY.to_owned(),
        signature: Some(format!(
            "Lkotlin/properties/ReadWriteProperty<Ljava/lang/Object;{}>;",
            boxed_signature(&code::descriptor(&property.ty)?)
        )),
        constant: None::<Constant>,
        visible_annotations: Vec::new(),
        invisible_annotations: vec![annotation(NOT_NULL)],
    })
}

pub(super) fn companion_statics<'a>(
    outer: &CheckedClass<'a>,
    companion: &CheckedClass<'a>,
    facades: &Module<'a>,
    delegates: &[DelegatedRef],
) -> Result<(Vec<FieldNode>, Vec<MethodNode>, MethodNode), String> {
    let name = outer.symbol.id.internal_name();
    let companion_name = companion.symbol.id.internal_name();
    let field = companion_simple_name(&outer.symbol)
        .ok_or_else(|| format!("{name}: a companion is expected"))?;
    let mut statics = Vec::new();
    let accessors: Vec<MethodNode> = Vec::new();
    let mut code = Code::default();
    code.owner = name.clone();
    code.naming_owner = Some(companion_name.clone());
    code.static_initializer = true;
    // With the outer class's `$$delegatedProperties` in its static initializer, kotlinc writes no source map range for
    // the companion's `Delegates` copy there (derived from kotlinc output, probe `pc2` `a`, and `g`: an outer `Delegates`
    // property alone does the same). Without an array, the copy keeps its ranges (`e`, `compdeleg15r44a1a2c2`).
    code.drops_static_copy = !delegates.is_empty();
    // The initializers' inlined lines are mapped in the source map of the outer class's file.
    if let Origin::Source { file } = outer.symbol.origin {
        code.file = file;
    }
    let start = code.new_label();
    code.mark(start);
    // The outer class's `$$delegatedProperties` holds its properties and its member functions' local delegates in
    // source order (`class_delegated_refs`), as without a companion (probe `pc2`: `<v#0>` of `y`, in `C`).
    if !delegates.is_empty() {
        emit_delegated_refs(&mut code, &name, delegates);
    }
    facades.request_member(&companion_name, crate::access::Synthetic::CompanionMarker);
    code.insn(Insn::Type(op::NEW, companion_name.clone()));
    code.op(op::DUP);
    code.op(op::ACONST_NULL);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        companion_name.clone(),
        "<init>".to_owned(),
        "(Lkotlin/jvm/internal/DefaultConstructorMarker;)V".to_owned(),
        false,
    ));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        name.clone(),
        field,
        format!("L{companion_name};"),
    ));
    companion_property_steps(&mut code, outer, companion, facades, &mut statics)?;
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let mut ordered = std::mem::take(&mut code.lambdas);
    ordered.extend(accessors);
    let initializer = method(
        op::ACC_STATIC,
        "<clinit>",
        "()V".to_owned(),
        code,
        end,
        Vec::new(),
        Vec::new(),
    );
    Ok((statics, ordered, initializer))
}

pub fn companion_simple_name<'a>(symbol: &kt_front::symbols::ClassSymbol<'a>) -> Option<String> {
    symbol.companion.as_ref().map(|companion| {
        companion
            .relative
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_owned()
    })
}

/// The `InnerClasses` entry of a nested class: a public static final class named by its outer
/// class and its simple name.
pub fn inner_class_entry(class: &kt_front::names::ClassId) -> InnerClassNode {
    let simple = class
        .relative
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_owned();
    let outer = class.relative.rsplit_once('.').map(|(outer, _)| {
        kt_front::names::ClassId::new(class.package.clone(), outer).internal_name()
    });
    InnerClassNode {
        name: class.internal_name(),
        outer,
        inner: Some(simple),
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
    }
}

/// The `InnerClasses` entry of a nested class with the flags of its declaration: its visibility, and
/// `abstract` or `final` by its modality (an interface is abstract, an enum is an enum).
pub fn nested_entry(symbol: &kt_front::symbols::ClassSymbol) -> InnerClassNode {
    let visibility = match symbol.visibility {
        Visibility::Private | Visibility::PrivateToThis => op::ACC_PRIVATE,
        Visibility::Protected => op::ACC_PROTECTED,
        _ => op::ACC_PUBLIC,
    };
    let modality = match symbol.kind {
        ClassKind::Interface => op::ACC_ABSTRACT | op::ACC_INTERFACE,
        _ => match symbol.modality {
            Modality::Final => op::ACC_FINAL,
            Modality::Abstract | Modality::Sealed => op::ACC_ABSTRACT,
            Modality::Open => 0,
        },
    };
    let kind = if symbol.kind == ClassKind::Enum {
        op::ACC_ENUM
    } else {
        0
    };
    // An inner class is not static: it has its outer instance (`public final`, as kotlinc lists `In`).
    let static_flag = if symbol.is_inner { 0 } else { op::ACC_STATIC };
    InnerClassNode {
        access: visibility | static_flag | modality | kind,
        ..inner_class_entry(&symbol.id)
    }
}

/// `static { Outer.Companion = new Outer.Companion(null); }`, the static initializer of the outer
/// class, which calls the companion's synthetic constructor with a `null` marker. No line numbers.
/// The `<clinit>` of an interface: its `Companion` field is the companion's singleton.
pub(super) fn interface_companion_initializer<'a>(
    outer: &str,
    companion: &str,
    field: &str,
    companion_checked: Option<&CheckedClass<'a>>,
    facades: &Module<'a>,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    code.owner = outer.to_owned();
    code.function_descriptor = "()V".to_owned();
    let start = code.new_label();
    code.mark(start);
    code.insn(Insn::Field(
        op::GETSTATIC,
        companion.to_owned(),
        "$$INSTANCE".to_owned(),
        format!("L{companion};"),
    ));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        outer.to_owned(),
        field.to_owned(),
        format!("L{companion};"),
    ));
    if let Some(companion_checked) = companion_checked {
        if let Origin::Source { file } = companion_checked.symbol.origin {
            code.file = file;
        }
        for prop in &companion_checked.property_initializers {
            if code::is_jvm_field(&prop.symbol) {
                initialize_properties(&mut code, outer, facades, std::slice::from_ref(prop), true)?;
            }
        }
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let lambdas = std::mem::take(&mut code.lambdas);
    Ok((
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
        },
        lambdas,
    ))
}

/// The `<clinit>` of the companion of an interface: it creates the singleton `$$INSTANCE`, and
/// initializes any non-const, non-`@JvmField` backing fields owned by the companion.
pub(super) fn companion_singleton_initializer<'a>(
    companion: &str,
    checked: &CheckedClass<'a>,
    facades: &Module<'a>,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    code.owner = companion.to_owned();
    code.function_descriptor = "()V".to_owned();
    // The `Delegates` copies of this static initializer leave no ranges in the source map (`drops_static_copy`).
    code.drops_static_copy = true;
    if let Origin::Source { file } = checked.symbol.origin {
        code.file = file;
    }
    let start = code.new_label();
    code.mark(start);
    // The companion's `$$delegatedProperties` is built first, before the instance (derived from kotlinc output,
    // probe `ifacecompdeleg15r44a1a2c6`, as `object_initializer`).
    let delegates = user_delegate_entries(&checked.property_initializers)?;
    if !delegates.is_empty() {
        emit_delegated_properties(&mut code, companion, &delegates);
    }
    code.insn(Insn::Type(op::NEW, companion.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        companion.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        companion.to_owned(),
        "$$INSTANCE".to_owned(),
        format!("L{companion};"),
    ));
    for prop in &checked.property_initializers {
        if !code::is_jvm_field(&prop.symbol) {
            initialize_properties(
                &mut code,
                companion,
                facades,
                std::slice::from_ref(prop),
                true,
            )?;
        }
    }
    // A `<clinit>` that copies a `Delegates` property has no line table in kotlinc's output, as an object's
    // (`object_initializer`; probe `ifacecompdeleg15r44a1a2c6`).
    if !delegates.is_empty() {
        code.drop_all_lines();
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let lambdas = std::mem::take(&mut code.lambdas);
    Ok((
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
        },
        lambdas,
    ))
}

pub(super) fn companion_initializer(
    outer: &str,
    companion: &str,
    field: &str,
    facades: &Module<'_>,
    delegates: &[DelegatedRef],
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    if !delegates.is_empty() {
        emit_delegated_refs(&mut code, outer, delegates);
    }
    facades.request_member(companion, crate::access::Synthetic::CompanionMarker);
    code.insn(Insn::Type(op::NEW, companion.to_owned()));
    code.op(op::DUP);
    code.op(op::ACONST_NULL);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        companion.to_owned(),
        "<init>".to_owned(),
        "(Lkotlin/jvm/internal/DefaultConstructorMarker;)V".to_owned(),
        false,
    ));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        outer.to_owned(),
        field.to_owned(),
        format!("L{companion};"),
    ));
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

/// A companion object: a final class of its own, with a private constructor, its functions, the
/// synthetic constructor that the outer class calls with a `null` marker, and the `InnerClasses`
/// entry of itself. Its metadata has the companion kind.
pub(super) fn companion_class<'a>(
    checked: &CheckedClass<'a>,
    source_file: &str,
    facades: &Module<'a>,
    module: Option<&str>,
) -> Result<ClassNode, String> {
    let symbol = &checked.symbol;
    let name = symbol.id.internal_name();
    let private = symbol.visibility == Visibility::Private;
    let interface_outer = name
        .rsplit_once('$')
        .is_some_and(|(outer, _)| facades.is_interface(outer));
    // The `Delegates` properties of a companion of an interface keep their field, `$$delegatedProperties` and
    // copies in the companion (kotlinc's output, probe `ifacecompdeleg15r44a1a2c6`), lowered for `observable`
    // and `vetoable` (`companion_delegates_lowered`, checked before). A `private` one is not measured: refused.
    if interface_outer
        && checked.property_initializers.iter().any(|initialized| {
            initialized
                .delegate_accessors
                .as_ref()
                .is_some_and(|accessors| accessors.interface)
                && initialized.symbol.visibility == Visibility::Private
        })
    {
        return Err(format!(
            "class {name}: a `private` `Delegates` property of a companion of an interface is not lowered yet (row 15r44a1a2c6b)"
        ));
    }
    // A `private` user-class delegate of a companion of an interface is not measured: refused (row 15r44a1a5a1).
    if interface_outer
        && checked.property_initializers.iter().any(|initialized| {
            initialized.symbol.visibility == Visibility::Private
                && initialized
                    .delegate_accessors
                    .as_ref()
                    .is_some_and(|accessors| !accessors.interface)
        })
    {
        return Err(format!(
            "class {name}: a `private` user-class delegate of a companion of an interface is not lowered yet (row 15r44a1a5a1)"
        ));
    }
    // A `lazy` delegate of a companion of an interface is `private static final Lazy` in the companion itself
    // (derived from kotlinc output, probe `ifacecomplazy15r44a1a2c6a`). A user-class delegate is not measured: refused
    // (row 15r44a1a2c6a).
    if interface_outer
        && !companion_user_delegates_lowered(checked)
        && checked.property_initializers.iter().any(|initialized| {
            initialized
                .delegate_accessors
                .as_ref()
                .is_some_and(|accessors| !accessors.interface)
        })
    {
        return Err(format!(
            "class {name}: a user-class delegate of a companion of an interface is not lowered yet (row 15r44a1a2c6a)"
        ));
    }
    // The supertypes of a companion are `Any` and interfaces (`companion object : Factory<Foo>`), which the
    // companion class implements with its bridges (`override_bridges`).
    // A companion has at most one superclass other than `Any` (`companion object : Base()`), as the class's own
    // superclass is `superclass_type` (row 15r44a5d).
    let superclass_type = symbol.supertypes.iter().find(|ty| {
        matches!(
            ty,
            Type::Class { id, .. }
                if id.internal_name() != "kotlin/Any" && !facades.is_interface(&id.internal_name())
        )
    });
    let superclass = superclass_type.and_then(|ty| match ty {
        Type::Class { id, .. } => Some(id.internal_name()),
        _ => None,
    });
    let class_scope = class_type_scope(symbol)?;
    let (interfaces, interface_metadata) =
        interface_supertypes(&symbol.supertypes, facades, &class_scope)?;
    let signature = class_signature(
        "java/lang/Object",
        &symbol.supertypes,
        facades,
        &class_scope,
        &class_scope,
    )?;
    let super_name = superclass
        .clone()
        .unwrap_or_else(|| "java/lang/Object".to_owned());
    // The properties of a companion are backing fields of the outer class (`private static`), read and
    // written through its `access$getX$cp` and `access$setX$cp` accessors (`companion_statics`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/MoveCompanionObjectFieldsLowering.kt:MoveOrCopyCompanionObjectFieldsLowering.handle
    // A computed property (a custom getter and no initializer) has no field: its getter is a method of the
    // companion, which reads the outer class's fields (`computed_property`).
    // An extension property with a getter is a computed property of the companion (row 15r44a5f); a `var` one also
    // has a custom setter, which is written as its own method (row 15r44a5f1a).
    // A generic extension property (`val <T> List<T>.head2: T`) is computed too: its type is its own type parameter
    // (row 15r44a5f3), which only a computed property can have, since a companion of a non-generic class has no field of it.
    let value_properties = symbol.properties.iter().all(|property| {
        property.receiver.is_none()
            || (code::has_custom_getter(property)
                && (!property.is_var || code::has_custom_setter(property)))
    });
    // The properties of a companion may also be private delegated ones, whose delegates are in the
    // outer class.
    let delegated = !symbol.properties.is_empty()
        && symbol
            .properties
            .iter()
            .all(|property| delegate_of(checked, &property.name).is_some());
    if interface_outer
        && symbol.properties.iter().any(|property| {
            property.is_var
                && (code::has_custom_getter(property)
                    || code::has_custom_setter(property)
                    || code::private_setter(property))
        })
    {
        return Err(format!(
            "companion {name}: a custom accessor or a `private set` of a var of the companion of an interface is not lowered yet (row 15r44a5e1)"
        ));
    }
    if interface_outer
        && symbol
            .properties
            .iter()
            .any(|property| code::has_custom_getter(property))
    {
        return Err(format!(
            "companion {name}: a custom getter of a property of the companion of an interface is not lowered yet (row 15r44a5e1)"
        ));
    }
    if let Some(property) = symbol.properties.iter().find(|property| {
        jvm_static_property(property) && !jvm_static_supported(checked, property, interface_outer)
    }) {
        // A `private` delegated one needs the companion's `access$getX` and the outer class's private getter, which
        // is not lowered yet (derived from kotlinc output, probe `pa`).
        let row = if interface_outer {
            "15r44a5b3"
        } else if property.visibility == Visibility::Private
            && delegate_of(checked, &property.name).is_some()
        {
            "15r44a5b1b"
        } else {
            "15r44a5b1"
        };
        return Err(format!(
            "companion {name}: @JvmStatic on a companion property is not lowered yet (row {row})"
        ));
    }
    if !matches!(symbol.visibility, Visibility::Public | Visibility::Private | Visibility::Internal)
        || symbol.modality != Modality::Final
        || !symbol.type_params.is_empty()
        || !(symbol.properties.is_empty() || value_properties || delegated)
        || symbol.supertypes.iter().filter(|ty| matches!(ty, Type::Class { id, .. } if id.internal_name() != "kotlin/Any" && !facades.is_interface(&id.internal_name()))).count() > 1
    {
        return Err(format!(
            "companion {name}: only companions of a public final class, with plain properties and interfaces as supertypes, are lowered yet (row 15r44a5d)"
        ));
    }
    let outer = name
        .rsplit_once('$')
        .map(|(outer, _)| outer.to_owned())
        .unwrap_or_default();
    let [constructor] = symbol.constructors.as_slice() else {
        return Err(format!("companion {name}: one constructor is expected"));
    };
    if !constructor.params.is_empty() {
        return Err(format!(
            "companion {name}: constructor parameters are not lowered yet"
        ));
    }
    let mut methods = vec![
        constructor_method(
            &name,
            0,
            checked.start_line,
            checked.start_line,
            &[],
            "()V",
            &[],
            checked.super_call.as_ref(),
            &checked.super_locals,
            &[],
            &[],
            &[],
            facades,
            true,
            false,
            None,
            &[],
            &mut std::collections::HashMap::new(),
            &mut no_secondaries,
        )?
        .0,
    ];
    let mut const_fields = Vec::new();
    let mut property_signatures = Vec::new();
    let mut member_methods: Vec<((u32, u32), Vec<MethodNode>)> = Vec::new();
    let mut signatures = Vec::new();
    let mut lambdas = Vec::new();
    let mut overloads = Vec::new();
    let properties_first = {
        let first_property = symbol
            .properties
            .iter()
            .filter_map(|property| property.declaration.map(|d| d.line))
            .min();
        let first_function = checked
            .functions
            .iter()
            .filter_map(|function| function.symbol.declaration.map(|d| d.line))
            .min();
        matches!((first_property, first_function), (Some(p), Some(f)) if p < f)
    };
    for pass in 0..2 {
        if (pass == 0) == properties_first {
            for property in &symbol.properties {
                if code::is_const_property(property) {
                    let line = property
                        .declaration
                        .map_or(checked.line, |declaration| declaration.line);
                    if interface_outer
                        && property.visibility != Visibility::Private
                        && let Some(constant) = facades.const_value(&name, &property.name)
                    {
                        let descriptor = code::descriptor(&property.ty)?;
                        const_fields.push(FieldNode {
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
                    }
                    property_signatures.push(PropertySignature {
                        receiver_outer_arguments: Vec::new(),
                        outer_arguments: Vec::new(),
                        delegate_method: None,
                        type_parameter_offset: 0,
                        type_parameters: Vec::new(),
                        enum_constructor: false,
                        enhanced: false,
                        order: property
                            .declaration
                            .map_or(0, |declaration| declaration.order),
                        declared: line,
                        has_field: true,
                        receiver: None,
                        field_name: None,
                        explicit_accessor_flags: false,
                        setter_flags: 0,
                        setter_parameter: None,
                        getter_flags: 0,
                        arguments: Vec::new(),
                        type_parameter: None,
                        field_descriptor: None,
                        flags: (visibility_bits(property.visibility) << 1)
                            | 512
                            | (1 << 11)
                            | HAS_CONSTANT_BIT,
                        name: property.name.clone(),
                        class_name: code::metadata_class(&property.ty)?,
                        nullable: false,
                        alias: code::type_alias_ref(&[], &[], &property.ty)?,
                        extension: property.ty.is_extension_function(),
                        flexible: None,
                        backing_field_annotations: Vec::new(),
                        jvm_flags: 0,
                        getter_name: String::new(),
                        getter_descriptor: String::new(),
                        setter_name: String::new(),
                        setter_descriptor: String::new(),
                        annotations: Vec::new(),
                        synthetic_method: None,
                    });
                    continue;
                }
                if computed_property(checked, property) {
                    let descriptor = code::descriptor(&property.ty)?;
                    // An extension property's getter takes its receiver first; a receiver with type arguments is not lowered yet
                    // (row 15r44a5f1). Derived from kotlinc output, probe `f1`.
                    let receiver_descriptor = property
                        .receiver
                        .as_ref()
                        .map(code::descriptor)
                        .transpose()?;
                    // The property's own type parameters (`T` of `val <T> List<T>.head2`) are in scope of its types, as a
                    // member extension's are (`member_extension_scope`, row 15r44a5f3).
                    let class_scope = TypeScope::new();
                    let scope = member_extension_scope(property, &class_scope);
                    let receiver_parameter =
                        member_extension_receiver(property, &class_scope, &scope)?;
                    let mut getter = crate::mangle::getter_name(&property.name, &property.ty);
                    if code::module_mangled(property) {
                        getter = format!("{getter}${}", facades.module_suffix());
                    }
                    let line = property
                        .declaration
                        .map_or(checked.line, |declaration| declaration.line);
                    let initialized = checked
                        .property_initializers
                        .iter()
                        .find(|initialized| initialized.symbol.name == property.name);
                    let mut getter_method = getter_method(
                        &name,
                        line,
                        property,
                        &getter,
                        &descriptor,
                        initialized.and_then(|initialized| initialized.getter.as_ref()),
                        None,
                        initialized.map_or(&[], |initialized| initialized.locals.as_slice()),
                        None,
                        None,
                        facades,
                    )?;
                    // A receiver with type arguments is written in its generic form (`(Ljava/util/List<Ljava/lang/String;>;)`),
                    // then the value's signature or descriptor. Derived from kotlinc output (probes `h1`, `h3` of row 15r44a5f1;
                    // upstream not fetched), the same shape as `class/member_extension.rs:member_extension_getter_signature`.
                    // A generic property (`val <T> List<T>.head2: T`) also declares its own type parameters on the getter
                    // (`<T:Ljava/lang/Object;>(Ljava/util/List<+TT;>;)TT;`, derived from kotlinc output, probe `g2`),
                    // as `class/member_extension.rs:member_extension_getter_signature` does for a member.
                    getter_method.signature = match &property.receiver {
                        Some(_) => member_extension_getter_signature(
                            property,
                            &class_scope,
                            &descriptor,
                            facades,
                        )?,
                        None => generic_property_signature(&property.ty, &scope, facades)?
                            .map(|signature| format!("(){signature}")),
                    };
                    // A `var` with a custom setter and no field writes its setter from the body, its receiver first
                    // (`setLastOr(List, String)`), as a member extension's setter does (`class/lower.rs`). Its
                    // `Signature` is written when the receiver has type arguments or the value has a generic type.
                    // Derived from kotlinc output (probes `h2` and `g1` of row 15r44a5f1a; upstream not fetched).
                    let setter_method = if property.is_var {
                        let Some((setter, locals)) = initialized.and_then(|initialized| {
                            initialized
                                .setter
                                .as_ref()
                                .map(|setter| (setter, &initialized.locals))
                        }) else {
                            return Err(format!(
                                "companion {name}: a `var` extension property has no setter body"
                            ));
                        };
                        let mut method = custom_setter_method(
                            &name,
                            property,
                            &descriptor,
                            setter,
                            locals,
                            None,
                            facades,
                        )?;
                        // The own type parameters of a generic setter are declared as the getter's are (`member_extension.rs`).
                        method.signature = match &property.receiver {
                            Some(_) => member_extension_setter_signature(
                                property,
                                &class_scope,
                                &descriptor,
                                facades,
                            )?,
                            None => None,
                        };
                        Some(method)
                    } else {
                        None
                    };
                    let mut group = vec![getter_method];
                    group.extend(setter_method);
                    if jvm_static_property(property) {
                        group.push(property_annotations_method(
                            &getter,
                            property.visibility == Visibility::Private,
                        ));
                    }
                    member_methods.push((
                        member_key(line, property_order(checked, &property.name)),
                        group,
                    ));
                    let mut setter_name = crate::code::setter_name(&property.name);
                    if code::setter_module_mangled(property) {
                        setter_name = format!("{setter_name}${}", facades.module_suffix());
                    }
                    property_signatures.push(PropertySignature {
                        receiver_outer_arguments: Vec::new(),
                        delegate_method: None,
                        type_parameter_offset: 0,
                        enum_constructor: false,
                        enhanced: false,
                        order: property
                            .declaration
                            .map_or(0, |declaration| declaration.order),
                        declared: line,
                        has_field: false,
                        receiver: receiver_parameter,
                        field_name: None,
                        explicit_accessor_flags: false,
                        setter_flags: if property.is_var {
                            code::setter_flags(property)
                        } else {
                            0
                        },
                        setter_parameter: if property.is_var {
                            code::setter_parameter_name(property)
                        } else {
                            None
                        },
                        // A written getter is not the default: its flags are that and its visibility.
                        getter_flags: 0x40 | (visibility_bits(property.visibility) << 1),
                        arguments: code::type_argument_refs(&[], &scope, &property.ty)?,
                        outer_arguments: code::outer_type_argument_refs(&[], &scope, &property.ty)?,
                        type_parameter: code::type_parameter_reference(&[], &scope, &property.ty),
                        type_parameters: member_extension_type_parameters(
                            property,
                            &class_scope,
                            &scope,
                            facades,
                        )?,
                        field_descriptor: None,
                        // A public property's flags are the default (518), which kotlinc leaves out (`0`).
                        // A `@JvmStatic` property has annotations (`HAS_ANNOTATIONS`, bit 0), so its public default is `519`.
                        flags: (match property.visibility {
                            Visibility::Private => 514,
                            Visibility::Protected => 516,
                            Visibility::Internal => 512,
                            _ => {
                                if jvm_static_property(property) || property.is_var {
                                    518
                                } else {
                                    0
                                }
                            }
                        }) | i32::from(jvm_static_property(property))
                            // A `var` sets `IS_VAR` and `HAS_SETTER`, on the public default `518` (as `class/lower.rs`
                            // does). Derived from kotlinc output (probe `h2`: property flags `1798` = `518 | 256 | 1024`).
                            | if property.is_var {
                                IS_VAR_BIT | HAS_SETTER_BIT
                            } else {
                                0
                            },
                        name: property.name.clone(),
                        class_name: code::metadata_class(&property.ty)?,
                        nullable: code::is_marked_nullable(&property.ty),
                        alias: code::type_alias_ref(&[], &scope, &property.ty)?,
                        extension: property.ty.is_extension_function(),
                        flexible: code::flexible_type_ref(&[], &scope, &property.ty)?,
                        backing_field_annotations: Vec::new(),
                        jvm_flags: 0,
                        getter_name: getter.clone(),
                        getter_descriptor: format!(
                            "({}){descriptor}",
                            receiver_descriptor.as_deref().unwrap_or("")
                        ),
                        setter_name: if property.is_var {
                            setter_name
                        } else {
                            String::new()
                        },
                        setter_descriptor: if property.is_var {
                            format!(
                                "({}{descriptor})V",
                                receiver_descriptor.as_deref().unwrap_or("")
                            )
                        } else {
                            String::new()
                        },
                        annotations: if jvm_static_property(property) {
                            vec![kt_metadata::MetaAnnotation::new("kotlin/jvm/JvmStatic")]
                        } else {
                            Vec::new()
                        },
                        synthetic_method: jvm_static_property(property)
                            .then(|| format!("{getter}$annotations")),
                    });
                    continue;
                }
                if user_delegate(checked, &property.name).is_some() {
                    // An internal user-delegated property's getter carries the module suffix (`getN$main`; fixture `deleg15r44a1a6a`).
                    let mut getter = crate::mangle::getter_name(&property.name, &property.ty);
                    if code::module_mangled(property) {
                        getter = format!("{getter}${}", facades.module_suffix());
                    }
                    let descriptor = code::descriptor(&property.ty)?;
                    let line = property
                        .declaration
                        .map_or(checked.line, |declaration| declaration.line);
                    let index = user_delegate_index(checked, &property.name);
                    // A user-class delegate is the companion's own field, with its `getValue` and `setValue` called
                    // on it (derived from kotlinc output, probe `ifacecompuser15r44a1a2c6c`); a `Delegates` one is
                    // the outer class's `ReadWriteProperty` accessor.
                    // A `val` `Map` delegate of a companion is the outer class's field, read through its accessor and
                    // `MapsKt.getOrImplicitDefaultNullable` (derived from kotlinc output, probe `compmap15r44a1a5a2`).
                    let map_field = match user_delegate(checked, &property.name) {
                        Some(accessors) if accessors.map => {
                            Some(match delegate_of(checked, &property.name) {
                                Some(delegate) => delegate_descriptor(&property.name, delegate)?,
                                None => {
                                    return Err(format!(
                                        "{}: a delegate is missing",
                                        property.name
                                    ));
                                }
                            })
                        }
                        _ => None,
                    };
                    let user = match user_delegate(checked, &property.name) {
                        Some(accessors) if !accessors.interface && !accessors.map => {
                            let delegate =
                                delegate_of(checked, &property.name).ok_or_else(|| {
                                    format!("{}: a delegate is missing", property.name)
                                })?;
                            let field = delegate_descriptor(&property.name, delegate)?;
                            let (get, set) =
                                accessor_descriptors(accessors, &property.name, &descriptor)?;
                            Some((field, get, set))
                        }
                        _ => None,
                    };
                    let mut group = vec![if let Some(field) = map_field.as_ref() {
                        if !interface_outer {
                            facades.request_member_at(
                                &outer,
                                crate::access::Synthetic::CompanionField {
                                    field: format!("{}$delegate", property.name),
                                    descriptor: field.clone(),
                                },
                                line,
                                false,
                            );
                        }
                        delegated_map_getter(
                            &name,
                            line,
                            property,
                            &getter,
                            &descriptor,
                            field,
                            &format!("{}$delegate", property.name),
                            index,
                            true,
                            (!interface_outer).then_some(outer.as_str()),
                        )?
                    } else {
                        match &user {
                            Some((field, get, _)) => {
                                // The outer class's accessor of the field is requested here, as the getter reads it.
                                if !interface_outer {
                                    facades.request_member_at(
                                        &outer,
                                        crate::access::Synthetic::CompanionField {
                                            field: format!("{}$delegate", property.name),
                                            descriptor: field.clone(),
                                        },
                                        line,
                                        false,
                                    );
                                }
                                delegated_user_getter(
                                    &name,
                                    line,
                                    property,
                                    &getter,
                                    &descriptor,
                                    (field, get),
                                    &format!("{}$delegate", property.name),
                                    index,
                                    true,
                                    (!interface_outer).then_some(outer.as_str()),
                                )
                            }
                            None => companion_interface_getter(
                                &name,
                                &outer,
                                line,
                                property,
                                &getter,
                                &descriptor,
                                index,
                                interface_outer,
                                facades,
                            ),
                        }
                    }];
                    if property.is_var {
                        group.push(match (&user, &map_field) {
                            (None, Some(field)) => {
                                // A `var` `Map` delegate of a companion: the outer class's field, read by its accessor and
                                // written with `Map.put` (derived from kotlinc output, probe `compmapvar15r44a1a5a2a`).
                                if !interface_outer {
                                    facades.request_member_at(
                                        &outer,
                                        crate::access::Synthetic::CompanionField {
                                            field: format!("{}$delegate", property.name),
                                            descriptor: field.clone(),
                                        },
                                        line,
                                        false,
                                    );
                                }
                                delegated_map_setter(
                                    &name,
                                    line,
                                    property,
                                    &descriptor,
                                    field,
                                    &format!("{}$delegate", property.name),
                                    index,
                                    true,
                                    (!interface_outer).then_some(outer.as_str()),
                                )?
                            }
                            (Some((field, _, set)), _) => {
                                let Some(set) = set else {
                                    return Err(format!(
                                        "{}: a `var` has no setValue",
                                        property.name
                                    ));
                                };
                                if !interface_outer {
                                    facades.request_member_at(
                                        &outer,
                                        crate::access::Synthetic::CompanionField {
                                            field: format!("{}$delegate", property.name),
                                            descriptor: field.clone(),
                                        },
                                        line,
                                        false,
                                    );
                                }
                                delegated_user_setter(
                                    &name,
                                    line,
                                    property,
                                    &descriptor,
                                    field,
                                    set,
                                    &format!("{}$delegate", property.name),
                                    index,
                                    true,
                                    (!interface_outer).then_some(outer.as_str()),
                                )
                            }
                            (None, None) => companion_interface_setter(
                                &name,
                                &outer,
                                line,
                                property,
                                &descriptor,
                                index,
                                interface_outer,
                                facades,
                            ),
                        });
                    }
                    // A `@JvmStatic` delegated property's annotations method follows its accessors (kotlinc: `getO`,
                    // `setO`, `getO$annotations`; derived from kotlinc output, fixture `jvmstaticdel15r44a5b1`).
                    if jvm_static_property(property) {
                        group.push(property_annotations_method(
                            &getter,
                            property.visibility == Visibility::Private,
                        ));
                    }
                    member_methods.push((
                        member_key(line, property_order(checked, &property.name)),
                        group,
                    ));
                    property_signatures.push(PropertySignature {
                        receiver_outer_arguments: Vec::new(),
                        delegate_method: None,
                        type_parameter_offset: 0,
                        type_parameters: Vec::new(),
                        enum_constructor: false,
                        enhanced: false,
                        order: property
                            .declaration
                            .map_or(0, |declaration| declaration.order),
                        declared: line,
                        has_field: true,
                        receiver: None,
                        field_name: Some(format!("{}$delegate", property.name)),
                        arguments: code::type_argument_refs(&[], &[], &property.ty)?,
                        outer_arguments: code::outer_type_argument_refs(&[], &[], &property.ty)?,
                        type_parameter: None,
                        field_descriptor: Some(match (&map_field, &user) {
                            (Some(field), _) => field.clone(),
                            (None, Some((field, _, _))) => field.clone(),
                            (None, None) => READ_WRITE_PROPERTY.to_owned(),
                        }),
                        // A delegate's accessors are not the default: their flags are the not-default bit and their
                        // visibility, and the setter's `<set-?>` parameter is written (as the class's own delegates,
                        // `class_members`; derived from kotlinc output, probe `compdeleg15r44a1a2c2`).
                        // A `private set` takes the setter's visibility (probe `compset15r44a1a5a3`).
                        explicit_accessor_flags: false,
                        setter_flags: if property.is_var {
                            0x40 | (visibility_bits(
                                code::setter_visibility(property).unwrap_or(property.visibility),
                            ) << 1)
                        } else {
                            0
                        },
                        setter_parameter: property.is_var.then(|| "<set-?>".to_owned()),
                        getter_flags: 0x40 | (visibility_bits(property.visibility) << 1),
                        // A delegated property (`isDelegated`), with the `var` bits of a `var` and its visibility
                        // (a `private` one is `private`, derived from kotlinc output, probe `comppriv15r44a1a2c9`).
                        flags: 512
                            | (visibility_bits(property.visibility) << 1)
                            | (1 << 15)
                            | if property.is_var {
                                IS_VAR_BIT | HAS_SETTER_BIT
                            } else {
                                0
                            }
                            | i32::from(jvm_static_property(property)),
                        name: property.name.clone(),
                        class_name: code::metadata_class(&property.ty)?,
                        // The type as written: a `String?` is nullable in the metadata (row 15r44a1a2c7; derived
                        // from kotlinc output, probe `compnull15r44a1a2c7`).
                        nullable: code::is_marked_nullable(&property.ty),
                        alias: code::type_alias_ref(&[], &[], &property.ty)?,
                        extension: property.ty.is_extension_function(),
                        flexible: None,
                        backing_field_annotations: Vec::new(),
                        jvm_flags: 0,
                        getter_name: getter.clone(),
                        getter_descriptor: format!("(){descriptor}"),
                        setter_name: if property.is_var {
                            crate::code::setter_name(&property.name)
                        } else {
                            String::new()
                        },
                        setter_descriptor: if property.is_var {
                            format!("({descriptor})V")
                        } else {
                            String::new()
                        },
                        annotations: if jvm_static_property(property) {
                            vec![kt_metadata::MetaAnnotation::new("kotlin/jvm/JvmStatic")]
                        } else {
                            Vec::new()
                        },
                        synthetic_method: jvm_static_property(property)
                            .then(|| format!("{getter}$annotations")),
                    });
                    continue;
                }
                if let Some(delegate) = delegate_of(checked, &property.name) {
                    delegate_descriptor(&property.name, delegate)?;
                    let getter = crate::mangle::getter_name(&property.name, &property.ty);
                    let descriptor = code::descriptor(&property.ty)?;
                    let line = property
                        .declaration
                        .map_or(checked.line, |declaration| declaration.line);
                    let public = property.visibility != Visibility::Private;
                    let mut getter_method = companion_delegated_getter(
                        &name,
                        &outer,
                        line,
                        property,
                        &getter,
                        &descriptor,
                        public,
                        interface_outer,
                        facades,
                    );
                    getter_method.signature =
                        generic_property_signature(&property.ty, &[], facades)?
                            .map(|signature| format!("(){signature}"));
                    let mut group = vec![getter_method];
                    if jvm_static_property(property) {
                        group.push(property_annotations_method(
                            &getter,
                            property.visibility == Visibility::Private,
                        ));
                    }
                    member_methods.push((
                        member_key(line, property_order(checked, &property.name)),
                        group,
                    ));
                    property_signatures.push(PropertySignature {
                        receiver_outer_arguments: Vec::new(),
                        delegate_method: None,
                        type_parameter_offset: 0,
                        type_parameters: Vec::new(),
                        enum_constructor: false,
                        enhanced: false,
                        order: property
                            .declaration
                            .map_or(0, |declaration| declaration.order),
                        declared: line,
                        has_field: true,
                        receiver: None,
                        field_name: Some(format!("{}$delegate", property.name)),
                        arguments: code::type_argument_refs(&[], &[], &property.ty)?,
                        outer_arguments: code::outer_type_argument_refs(&[], &[], &property.ty)?,
                        type_parameter: None,
                        field_descriptor: Some(LAZY.to_owned()),
                        explicit_accessor_flags: false,
                        setter_flags: 0,
                        setter_parameter: None,
                        getter_flags: 0x40 | (visibility_bits(property.visibility) << 1),
                        // A delegated property (`isDelegated`), private or public.
                        flags: if property.visibility == Visibility::Private {
                            514
                        } else {
                            518
                        } | (1 << 15)
                            | i32::from(jvm_static_property(property)),
                        name: property.name.clone(),
                        class_name: code::metadata_class(&property.ty)?,
                        nullable: false,
                        alias: code::type_alias_ref(&[], &[], &property.ty)?,
                        extension: property.ty.is_extension_function(),
                        flexible: None,
                        backing_field_annotations: Vec::new(),
                        jvm_flags: 0,
                        getter_name: getter.clone(),
                        getter_descriptor: format!("(){descriptor}"),
                        setter_name: String::new(),
                        setter_descriptor: String::new(),
                        annotations: if jvm_static_property(property) {
                            vec![kt_metadata::MetaAnnotation::new("kotlin/jvm/JvmStatic")]
                        } else {
                            Vec::new()
                        },
                        synthetic_method: jvm_static_property(property)
                            .then(|| format!("{getter}$annotations")),
                    });
                    continue;
                }
                let descriptor = code::descriptor(&property.ty)?;
                let jvm_field = code::is_jvm_field(property);
                let private = property.visibility == Visibility::Private;
                let internal = property.visibility == Visibility::Internal;
                let mangled = code::module_mangled(property);
                let mut getter = crate::mangle::getter_name(&property.name, &property.ty);
                if mangled {
                    getter = format!("{getter}${}", facades.module_suffix());
                }
                let line = checked
                    .property_initializers
                    .iter()
                    .find(|initialized| initialized.symbol.name == property.name)
                    .map_or(checked.line, |initialized| initialized.line);
                if interface_outer && !jvm_field {
                    const_fields.push(FieldNode {
                        // A `var` of the companion of an interface is not final (kotlinc, probe `e`).
                        access: if property.is_var {
                            op::ACC_PRIVATE | op::ACC_STATIC
                        } else {
                            op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
                        },
                        name: property.name.clone(),
                        descriptor: descriptor.clone(),
                        signature: generic_property_signature(&property.ty, &[], facades)?,
                        constant: None::<Constant>,
                        visible_annotations: Vec::new(),
                        invisible_annotations: nullability(&property.ty)
                            .map(annotation)
                            .into_iter()
                            .collect(),
                    });
                }
                // A getter written with a body (`get() = field + 1`, or a private one) is lowered from it, reading
                // `field` through the outer class's `access$getX$cp` (row 15r44a5c; derived from kotlinc output,
                // probe `compgetinit15r44a5c`). A private property without a body has no getter.
                let custom_getter = checked
                    .property_initializers
                    .iter()
                    .find(|initialized| initialized.symbol.name == property.name)
                    .filter(|initialized| initialized.getter.is_some());
                // A private `@JvmStatic` property has no getter, only its annotations method (probe `b1`).
                if private && custom_getter.is_none() && !jvm_field && jvm_static_property(property)
                {
                    member_methods.push((
                        member_key(line, property_order(checked, &property.name)),
                        vec![property_annotations_method(&getter, true)],
                    ));
                }
                // A private `var` has a setter method only with a body (row 15r44a5a1, probes `a`, `c`): it is
                // private, and its store of the field is requested from the body, as a public one's is. A private
                // property with no getter still gets this group; the getter built below is then left out of it.
                let custom_setter_here = checked.property_initializers.iter().any(|initialized| {
                    initialized.symbol.name == property.name && initialized.setter.is_some()
                });
                let getter_here = !private || custom_getter.is_some();
                if (getter_here || custom_setter_here) && !jvm_field {
                    let mut getter_method = match custom_getter {
                        Some(initialized) => getter_method(
                            &name,
                            line,
                            property,
                            &getter,
                            &descriptor,
                            initialized.getter.as_ref(),
                            initialized.getter_field,
                            &initialized.locals,
                            Some(&outer),
                            None,
                            facades,
                        )?,
                        None => {
                            let mut code = if interface_outer {
                                let mut code = Code::default();
                                let start = code.new_label();
                                code.mark(start);
                                code.this_local(&name, start);
                                code.line(line);
                                code.insn(Insn::Field(
                                    op::GETSTATIC,
                                    name.clone(),
                                    property.name.clone(),
                                    descriptor.clone(),
                                ));
                                code.return_value(&descriptor);
                                code
                            } else if property.is_lateinit {
                                // The public field is read directly, checked as a `lateinit` getter's (probe `i1`).
                                let mut code = Code::default();
                                let start = code.new_label();
                                code.mark(start);
                                code.this_local(&name, start);
                                code.line(line);
                                code.insn(Insn::Field(
                                    op::GETSTATIC,
                                    outer.clone(),
                                    property.name.clone(),
                                    descriptor.clone(),
                                ));
                                code::lateinit_getter_return(
                                    &mut code,
                                    &property.name,
                                    &descriptor,
                                );
                                code
                            } else {
                                value_getter_code(&name, &outer, &property.name, &descriptor, line)
                            };
                            let end = code.new_label();
                            code.mark(end);
                            data::method(
                                op::ACC_PUBLIC | op::ACC_FINAL,
                                &getter,
                                format!("(){descriptor}"),
                                code,
                                end,
                                nullability(&property.ty)
                                    .map(annotation)
                                    .into_iter()
                                    .collect(),
                                Vec::new(),
                            )
                        }
                    };
                    getter_method.signature =
                        generic_property_signature(&property.ty, &[], facades)?
                            .map(|signature| format!("(){signature}"));
                    // The outer class's accessors of the field are requested when the getter and the setter are
                    // lowered, in the companion's member order (`SyntheticAccessorLowering`).
                    let mut group = if getter_here {
                        vec![getter_method]
                    } else {
                        Vec::new()
                    };
                    // A value class's companion accessors are written by the value class (`value.rs`).
                    // A public `lateinit` field is accessed directly, so the outer class has no `access$getX$cp` for it (probe `i1`).
                    let accessors_here = !interface_outer
                        && !code::is_value_class_name(&outer)
                        && !property.is_lateinit;
                    // A private `var` with a custom setter and no getter has no getter to request the accessor from: its
                    // store of the field is requested first, then the reads of the members after it (probes `a`, `c` of
                    // row 15r44a5a1: `setN$cp` before `getN$cp`).
                    if accessors_here && (getter_here || !custom_setter_here) {
                        facades.request_member_at(
                            &outer,
                            crate::access::Synthetic::CompanionField {
                                field: property.name.clone(),
                                descriptor: descriptor.clone(),
                            },
                            line,
                            false,
                        );
                    }
                    if accessors_here
                        && custom_setter_here
                        && (private || code::private_setter(property))
                    {
                        facades.request_member_at(
                            &outer,
                            crate::access::Synthetic::CompanionFieldSet {
                                field: property.name.clone(),
                                descriptor: descriptor.clone(),
                            },
                            line,
                            false,
                        );
                    }
                    if property.is_var && (!private || custom_setter_here) {
                        // A `private set` has no setter method, so its `access$setX$cp` is written only when the
                        // companion stores the field (requested from the store, `set_source_property`).
                        if !private && accessors_here && !code::private_setter(property) {
                            facades.request_member_at(
                                &outer,
                                crate::access::Synthetic::CompanionFieldSet {
                                    field: property.name.clone(),
                                    descriptor: descriptor.clone(),
                                },
                                line,
                                false,
                            );
                        }
                        // A setter written with a body is lowered from it, with `field` read and written through the
                        // outer class's accessors (row 15r44a5a). A `private set` without a body has no setter method.
                        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:SyntheticAccessorLowering
                        let custom = checked
                            .property_initializers
                            .iter()
                            .find(|initialized| initialized.symbol.name == property.name)
                            .and_then(|initialized| {
                                initialized
                                    .setter
                                    .as_ref()
                                    .map(|s| (s, &initialized.locals))
                            });
                        match custom {
                            Some((setter, locals)) => {
                                let mut method = custom_setter_method(
                                    &name,
                                    property,
                                    &descriptor,
                                    setter,
                                    locals,
                                    Some(&outer),
                                    facades,
                                )?;
                                method.signature =
                                    generic_property_signature(&property.ty, &[], facades)?
                                        .map(|signature| format!("({signature})V"));
                                group.push(method);
                            }
                            None if !code::private_setter(property) => {
                                let mut setter = companion_setter(
                                    &name,
                                    &outer,
                                    property,
                                    code::default_setter_line(property, line),
                                    &descriptor,
                                    facades,
                                );
                                // The setter's generic `Signature` as the class's own setters (`class_members`).
                                setter.signature =
                                    generic_property_signature(&property.ty, &[], facades)?
                                        .map(|signature| format!("({signature})V"));
                                group.push(setter);
                            }
                            None => {}
                        }
                    }
                    if jvm_static_property(property) {
                        group.push(property_annotations_method(&getter, false));
                    }
                    member_methods.push((
                        member_key(line, property_order(checked, &property.name)),
                        group,
                    ));
                }
                // A `var` never has `HAS_CONSTANT`; its setter is the one written when it is not private.
                let has_const_init =
                    has_constant_initializer(checked, &property.name) && !property.is_var;
                // A `lateinit` property has the `IS_LATEINIT` flag (row 15r44a5i1, probe `i1`).
                let var_bits = (if property.is_var {
                    IS_VAR_BIT | HAS_SETTER_BIT
                } else {
                    0
                }) | if property.is_lateinit {
                    LATEINIT_BIT
                } else {
                    0
                };
                // A `@JvmStatic` property's annotations are on its `getX$annotations` method (`property_annotations_method`).
                let jvm_static = jvm_static_property(property);
                let synthetic_method = (jvm_static || code::property_published_api(property))
                    .then(|| format!("{getter}$annotations"));
                property_signatures.push(PropertySignature {
                    receiver_outer_arguments: Vec::new(),
                    delegate_method: None,
                    type_parameter_offset: 0,
                    type_parameters: Vec::new(),
                    enum_constructor: false,
                    enhanced: false,
                    declared: property
                        .declaration
                        .map_or(0, |declaration| declaration.line),
                    order: property
                        .declaration
                        .map_or(0, |declaration| declaration.order),
                    has_field: true,
                    receiver: None,
                    field_name: None,
                    // A `@JvmField` `var` writes the default setter flags (it has no setter method).
                    // An `internal` `@JvmStatic` property's `0` accessor flags are written (derived from kotlinc
                    // output, probe `b1`; row 15r44a5b1a).
                    explicit_accessor_flags: jvm_static
                        && property.visibility == Visibility::Internal,
                    setter_flags: if jvm_field && property.is_var {
                        DEFAULT_FLAGS
                    } else if jvm_static && property.is_var {
                        visibility_bits(property.visibility) << 1
                    } else {
                        code::setter_flags(property)
                    },
                    // A setter with a body or a `private set` writes its `value` parameter (row 15r44a5a).
                    setter_parameter: code::setter_parameter_name(property),
                    // A property with annotations on its `getX$annotations` method writes its default accessors' flags.
                    // A written getter is not the default: its flags are that and its visibility (`0x40`, as the computed
                    // property's getter in `computed_property`).
                    // A `@JvmStatic` property's accessors are default ones of its visibility (probe `b1`: a private one is `2`).
                    getter_flags: if jvm_field {
                        DEFAULT_FLAGS
                    } else if jvm_static {
                        visibility_bits(property.visibility) << 1
                    } else if code::has_custom_getter(property) {
                        0x40 | (visibility_bits(property.visibility) << 1)
                    } else {
                        0
                    },
                    arguments: code::type_argument_refs(&[], &[], &property.ty)?,
                    outer_arguments: code::outer_type_argument_refs(&[], &[], &property.ty)?,
                    type_parameter: None,
                    // The field's descriptor is written when the value class erases to another type,
                    // when the type is an anonymous class, whose class id does not map to it, or when
                    // the class id maps to another descriptor (`field_descriptor_written`).
                    // Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:requiresPropertySignature
                    field_descriptor: (crate::mangle::is_value(&property.ty)
                        || (anonymous_class_type(&property.ty)
                            || local_class_type(&property.ty, facades))
                        || field_descriptor_written(&property.ty, &descriptor))
                    .then(|| descriptor.clone()),
                    // A `@JvmField` with a constant initializer (`"empty"`) also has `HAS_CONSTANT`.
                    flags: (if jvm_field {
                        519 | if has_const_init { HAS_CONSTANT_BIT } else { 0 }
                    } else if private {
                        514 | if has_const_init { HAS_CONSTANT_BIT } else { 0 }
                    } else if internal {
                        512 | if has_const_init { HAS_CONSTANT_BIT } else { 0 }
                    } else if has_const_init {
                        518 | HAS_CONSTANT_BIT
                    } else if property.is_var {
                        518
                    } else if jvm_static {
                        // A `@JvmStatic` `val` with no constant is not the default (`0`) once it has `HAS_ANNOTATIONS`:
                        // kotlinc writes `519` (derived from kotlinc output, fixture `jvmstaticgen15r44a5b2`).
                        518
                    } else {
                        0
                    }) | var_bits
                        // `HAS_ANNOTATIONS` (bit 0) when the property has annotations.
                        | i32::from(jvm_static),
                    name: property.name.clone(),
                    class_name: code::metadata_class(&property.ty)?,
                    nullable: code::is_marked_nullable(&property.ty),
                    alias: code::type_alias_ref(&[], &[], &property.ty)?,
                    extension: property.ty.is_extension_function(),
                    flexible: code::flexible_type_ref(&[], &[], &property.ty)?,
                    backing_field_annotations: if jvm_field {
                        vec![kt_metadata::MetaAnnotation {
                            class: "kotlin/jvm/JvmField".to_owned(),
                            arguments: Vec::new(),
                        }]
                    } else {
                        Vec::new()
                    },
                    jvm_flags: if jvm_field && interface_outer { 1 } else { 0 },
                    // A private property with a custom getter names it (`getZ()I`); one without has no getter.
                    getter_name: if (private && !code::has_custom_getter(property)) || jvm_field {
                        String::new()
                    } else {
                        getter
                    },
                    getter_descriptor: if (private && !code::has_custom_getter(property))
                        || jvm_field
                    {
                        String::new()
                    } else {
                        format!("(){descriptor}")
                    },
                    // A non-private `var` names its setter (`setN(I)V`); a private one, and a `private set`
                    // (no setter method), has none.
                    setter_name: if property.is_var
                        && !jvm_field
                        && (code::has_custom_setter(property)
                            || (!private && !code::private_setter(property)))
                    {
                        // An internal `var`'s setter carries the module suffix (`setQ$main`).
                        if code::setter_module_mangled(property) {
                            format!(
                                "{}${}",
                                code::setter_name(&property.name),
                                facades.module_suffix()
                            )
                        } else {
                            code::setter_name(&property.name)
                        }
                    } else {
                        String::new()
                    },
                    setter_descriptor: if property.is_var
                        && !jvm_field
                        && (code::has_custom_setter(property)
                            || (!private && !code::private_setter(property)))
                    {
                        format!("({descriptor})V")
                    } else {
                        String::new()
                    },
                    annotations: if jvm_static {
                        vec![kt_metadata::MetaAnnotation::new("kotlin/jvm/JvmStatic")]
                    } else {
                        Vec::new()
                    },
                    synthetic_method,
                });
            }
        } else {
            for function in &checked.functions {
                let line = function
                    .symbol
                    .declaration
                    .map_or(checked.line, |declaration| declaration.line);
                let (method, produced, signature) =
                    lower_function(function, facades, Some(&name), &Fields::default())?;
                overloads.extend(crate::facade::overload_methods(
                    function,
                    facades,
                    Some(&name),
                    &name,
                    &method,
                )?);
                let mut group = vec![method];
                lambdas.extend(produced);
                group.extend(crate::facade::default_method(
                    function,
                    facades,
                    Some(&name),
                )?);
                member_methods.push((member_key(line, Some(function.order)), group));
                signatures.push(signature);
            }
        }
    }
    member_methods.sort_by_key(|(key, _)| *key);
    methods.extend(member_methods.into_iter().flat_map(|(_, group)| group));
    // The bridges of the companion's overrides of its interfaces' members (`create()Object` of `create()LFoo;`).
    override_bridges(checked, &name, &mut methods, false)?;
    // The `@JvmOverloads` wrappers are added to the end of the companion's functions.
    methods.extend(overloads);
    methods.extend(lambdas);
    let mut fields = Vec::new();
    if interface_outer {
        // The companion of an interface is a singleton, which the interface's field refers to.
        fields.push(FieldNode {
            access: op::ACC_STATIC | op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: "$$INSTANCE".to_owned(),
            descriptor: format!("L{name};"),
            signature: None,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
        fields.extend(const_fields);
        let (clinit, clinit_lambdas) = companion_singleton_initializer(&name, checked, facades)?;
        methods.extend(clinit_lambdas);
        methods.push(clinit);
    } else {
        methods.push(sealed_marker_constructor(&name, &[], "()V")?);
    }
    // A companion's `Delegates` properties are listed in its own `$$delegatedProperties`, its first field,
    // built in its `<clinit>` after the synthetic constructor (derived from kotlinc output, probe
    // `compdeleg15r44a1a2c2`: `Holder$Companion.$$delegatedProperties`, `MutablePropertyReference1Impl`).
    // A `lazy` delegate of an interface's companion: `private static final Lazy<T> z$delegate`, after `$$INSTANCE`
    // (derived from kotlinc output, probe `ifacecomplazy15r44a1a2c6a`). Mixed with a `Delegates` property it is not
    // measured: refused.
    if interface_outer {
        let lazy_fields: Vec<_> = checked
            .property_initializers
            .iter()
            .filter(|initialized| {
                initialized.delegate.is_some() && initialized.delegate_accessors.is_none()
            })
            .collect();
        if !lazy_fields.is_empty() {
            let delegates_interface = checked.property_initializers.iter().any(|initialized| {
                initialized
                    .delegate_accessors
                    .as_ref()
                    .is_some_and(|accessors| accessors.interface)
            });
            if delegates_interface {
                return Err(format!(
                    "class {name}: a `lazy` delegate with a `Delegates` property of a companion of an interface is not lowered yet (row 15r44a1a2c6a)"
                ));
            }
            let first = fields
                .iter()
                .position(|field| field.name == "$$INSTANCE")
                .map_or(0, |index| index + 1);
            for (offset, initialized) in lazy_fields.into_iter().enumerate() {
                let descriptor = code::descriptor(&initialized.symbol.ty)?;
                fields.insert(
                    first + offset,
                    FieldNode {
                        access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
                        name: format!("{}$delegate", initialized.symbol.name),
                        descriptor: LAZY.to_owned(),
                        signature: Some(format!("Lkotlin/Lazy<{}>;", boxed_signature(&descriptor))),
                        constant: None::<Constant>,
                        visible_annotations: Vec::new(),
                        invisible_annotations: vec![annotation(NOT_NULL)],
                    },
                );
            }
        }
    }
    // The companion's `$$delegatedProperties` holds its properties and its member functions' local delegates in source
    // order (`class_delegated_refs`; derived from kotlinc output, probe `pc2` `d`: `z` of `g` is `<v#0>` in `C$Companion`).
    let delegates = class_delegated_refs(checked)?;
    if !delegates.is_empty() {
        let delegated_properties = FieldNode {
            access: op::ACC_STATIC | op::ACC_FINAL | 0x1000,
            name: DELEGATED_PROPERTIES.to_owned(),
            descriptor: DELEGATED_PROPERTIES_DESC.to_owned(),
            signature: Some("[Lkotlin/reflect/KProperty<Ljava/lang/Object;>;".to_owned()),
            constant: None,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        };
        if interface_outer {
            // In an interface's companion the order is `$$INSTANCE`, `$$delegatedProperties`, then each delegate's
            // field (derived from kotlinc output, probe `ifacecompdeleg15r44a1a2c6`); the `<clinit>` builds the
            // array before the instance (`companion_singleton_initializer`).
            fields.insert(1, delegated_properties);
            let mut at = 2;
            for initialized in &checked.property_initializers {
                match initialized.delegate_accessors.as_ref() {
                    Some(accessors) if accessors.interface => {
                        fields.insert(at, interface_delegate_field(&initialized.symbol)?);
                        at += 1;
                    }
                    Some(_) => {
                        fields.insert(at, user_interface_delegate_field(initialized, facades)?);
                        at += 1;
                    }
                    None => {}
                }
            }
        } else {
            fields.insert(0, delegated_properties);
            methods.push(delegated_refs_initializer(&name, &delegates));
        }
    }
    // The metadata names a nested class with a dot, such as `Counter.Companion`.
    // An internal companion is public in its class file and internal in its metadata (visibility 0).
    let companion_visibility = if private {
        PRIVATE_VISIBILITY
    } else if symbol.visibility == Visibility::Internal {
        0
    } else {
        DEFAULT_FLAGS
    };
    let interfaces_before_superclass = superclass_type.map_or(0, |superclass| {
        symbol
            .supertypes
            .iter()
            .take_while(|supertype| !std::ptr::eq(*supertype, superclass))
            .count()
    });
    let superclass_arguments = match superclass_type {
        Some(ty) => code::type_argument_refs(&[], &class_scope, ty)?,
        None => Vec::new(),
    };
    let (d1, d2) = encode_class(
        &name.replace('$', "."),
        companion_visibility + COMPANION_KIND,
        superclass.as_deref().unwrap_or("kotlin/Any"),
        &superclass_arguments,
        None,
        None,
        false,
        &interface_metadata,
        interfaces_before_superclass,
        Some(&ConstructorSignature {
            jvm_name: None,
            parameters: Vec::new(),
            parameter_outer_arguments: Vec::new(),
            descriptor: "()V".to_owned(),
            flags: PRIVATE_VISIBILITY,
            annotations: Vec::new(),
        }),
        &[],
        &property_signatures,
        &signatures,
        &[],
        &[],
        None,
        &symbol.nested,
        module,
        0,
        false,
        &[],
        None,
        &[],
        facades.inner_outers(),
        0,
        // The companion's member functions' local delegates (`class_local_variable`, as its outer class's), derived
        // from kotlinc output (probe `pc2` `d`: `z` of `g` is in `C$Companion`'s metadata).
        &checked
            .local_delegates
            .iter()
            .map(crate::facade::local_delegate_signature)
            .collect::<Result<Vec<_>, String>>()?,
    );
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: if private {
            op::ACC_FINAL | op::ACC_SUPER
        } else {
            op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER
        },
        name: name.clone(),
        signature,
        super_name: Some(super_name),
        interfaces,
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: vec![nested_entry(symbol)],
        visible_annotations: vec![metadata_annotation(CLASS_KIND, d1, d2)],
        invisible_annotations: Vec::new(),
        fields,
        methods,
    })
}
