use super::*;

use super::map_delegate::{
    DelegateHolder, MAP, delegate_holder, map_field, map_getter, map_holder, map_property_delegate,
    map_setter, user_holder,
};

/// The facade's internal name from its package and simple name: `MainKt` in package `p` is
/// `p/MainKt`.
/// The metadata of a local delegated property (`val numbers by lazy { .. }`): the type its getter returns (`List<Int>`).
/// Used by the file facade's `local_delegated_properties` and a class's `class_local_variable` (row 15u35a2a).
pub(crate) fn local_delegate_signature(
    local: &kt_front::check::LocalDelegate,
) -> Result<kt_metadata::LocalDelegatedSignature, String> {
    let ty = &local.ty;
    Ok(kt_metadata::LocalDelegatedSignature {
        mutable: local.mutable,
        name: local.name.clone(),
        ty: kt_metadata::ValueParameter {
            noinline: false,
            crossinline: false,
            name: String::new(),
            class_name: code::metadata_class(ty)?,
            nullable: code::is_marked_nullable(ty),
            type_parameter: None,
            arguments: code::type_argument_refs(&[], &[], ty)?,
            declares_default: false,
            alias: code::type_alias_ref(&[], &[], ty)?,
            extension: ty.is_extension_function(),
            vararg_element: None,
            flexible: None,
        },
    })
}

pub fn facade_name(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_owned()
    } else {
        format!("{}/{name}", package.replace('.', "/"))
    }
}

/// The `@Deprecated` annotation of a declaration, as kotlinc writes it.
pub fn deprecation(symbol: &FunctionSymbol<'_>) -> Result<Option<Deprecation>, String> {
    let Some(declaration) = symbol.declaration else {
        return Ok(None);
    };
    let Some(deprecated) = kt_front::deprecation::deprecated(&declaration.modifiers)? else {
        return Ok(None);
    };
    Ok(Some(deprecation_of(deprecated)))
}

/// The annotation of a `@Deprecated` declaration in the class file and in the metadata.
pub fn deprecation_of(deprecated: kt_front::deprecation::Deprecated) -> Deprecation {
    let mut values = vec![(
        "message".to_owned(),
        AnnotationValue::String(deprecated.message.clone()),
    )];
    let mut arguments = vec![("message".to_owned(), MetaValue::String(deprecated.message))];
    if let Some((expression, imports)) = deprecated.replace_with {
        values.push((
            "replaceWith".to_owned(),
            AnnotationValue::Annotation(
                "Lkotlin/ReplaceWith;".to_owned(),
                vec![
                    (
                        "expression".to_owned(),
                        AnnotationValue::String(expression.clone()),
                    ),
                    (
                        "imports".to_owned(),
                        AnnotationValue::Array(
                            imports
                                .iter()
                                .cloned()
                                .map(AnnotationValue::String)
                                .collect(),
                        ),
                    ),
                ],
            ),
        ));
        arguments.push((
            "replaceWith".to_owned(),
            MetaValue::Annotation(MetaAnnotation {
                class: "kotlin/ReplaceWith".to_owned(),
                arguments: vec![
                    ("expression".to_owned(), MetaValue::String(expression)),
                    (
                        "imports".to_owned(),
                        MetaValue::Array(imports.into_iter().map(MetaValue::String).collect()),
                    ),
                ],
            }),
        ));
    }
    Deprecation {
        class_file: AnnotationNode {
            descriptor: "Lkotlin/Deprecated;".to_owned(),
            values,
        },
        meta: MetaAnnotation {
            class: "kotlin/Deprecated".to_owned(),
            arguments,
        },
    }
}

/// `public static synthetic void Name$annotations()`: the method of an annotated typealias, with the
/// `Deprecated` attribute and the annotation, and no code but its return.
pub(super) fn alias_annotations_method(alias: &str, deprecation: &Deprecation) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC | op::ACC_DEPRECATED,
        name: format!("{alias}$annotations"),
        descriptor: "()V".to_owned(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: vec![deprecation.class_file.clone()],
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}

/// The metadata reference of a typealias use, with the type arguments it gives.
pub(super) fn alias_ref(
    alias: &kt_front::check::AliasUse,
    class_scope: &[(kt_front::types::TypeParamId, String)],
    scope: &[(kt_front::types::TypeParamId, String)],
) -> Result<kt_metadata::AliasRef, String> {
    Ok(kt_metadata::AliasRef {
        class_name: alias.class_name.clone(),
        nullable: false,
        arguments: code::type_args_refs(class_scope, scope, &alias.args)?,
    })
}

/// The class of one file facade. `facades` holds the facade of every source file of the module,
/// for the calls between files.
#[allow(clippy::too_many_arguments)]
pub fn class<'a>(
    facade: &str,
    source_file: &str,
    functions: &[CheckedFunction<'a>],
    properties: &[CheckedProperty<'a>],
    facades: &Module<'a>,
    module: Option<&str>,
    type_aliases: &[TypeAliasSignature],
    alias_deprecations: &[(String, Deprecation)],
    local_delegates: &[kt_front::check::LocalDelegate],
) -> Result<ClassNode, String> {
    let mut fields = Vec::new();
    // Delegated top-level properties of one name (`val String.tag by ..`, `val Int.tag by ..`) get numbered fields
    // (`facade.rs`, `delegate_field_name`). Only user delegates that own their field are lowered together (row
    // 15r44a1a7a1a); a `Lazy`, `Delegates` or `Map` one among them, or a `by` a property of the file, is refused.
    for property in properties
        .iter()
        .filter(|property| property.delegate.is_some())
    {
        let same = properties
            .iter()
            .filter(|other| other.delegate.is_some() && other.symbol.name == property.symbol.name)
            .count();
        if same < 2 {
            continue;
        }
        if !user_delegate(property) {
            return Err(format!(
                "{}: delegated top-level properties of one name with a `Delegates`, `lazy` or `Map` delegate are not lowered yet (row 15r44a1a7a1a2)",
                property.symbol.name
            ));
        }
        if matches!(
            user_holder(property, properties),
            DelegateHolder::Property(_)
        ) {
            return Err(format!(
                "{}: delegated top-level properties of one name, one `by` a property of the file, are not lowered yet (row 15r44a1a7a1a1)",
                property.symbol.name
            ));
        }
    }
    let mut methods = Vec::new();
    // The getters and functions are emitted in the order of their declarations, as kotlinc emits them.
    // Keyed by the declaration's line, then its `order` (declarations on one line are written in source order).
    let mut members: Vec<((u32, u32), Vec<MethodNode>)> = Vec::new();
    // The lambdas, by the declaration they come from: kotlinc lowers the declarations in source
    // order, so a property's initializer lambda sits among the functions' (`first$lambda$0`,
    // `handler$lambda$0`, `second$lambda$0`).
    let mut lambda_groups: LambdaGroups = Vec::new();
    // The `$$delegatedProperties` array of the `Delegates` properties is the first field (derived from kotlinc
    // output, probe `d1`). A user delegate of a local `var` or `val` shares it (row 15u35a1).
    let local_user = local_delegates.iter().any(|local| local.user);
    if properties.iter().any(listed_delegate) || local_user {
        fields.push(FieldNode {
            access: op::ACC_STATIC | op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: DELEGATED_PROPERTIES.to_owned(),
            descriptor: DELEGATED_PROPERTIES_DESC.to_owned(),
            signature: Some("[Lkotlin/reflect/KProperty<Ljava/lang/Object;>;".to_owned()),
            constant: None,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
    }
    // kotlinc lowers the declarations in source order, and each lowering registers the SMAP files of its
    // inline calls (Y08Kt: `initials` registers `_Collections.kt` before the `vowelCount` getter registers
    // `_Strings.kt`), so the properties and the functions are lowered together, by declaration key.
    enum Declaration<'p, 'a> {
        Property(&'p CheckedProperty<'a>),
        Function(&'p CheckedFunction<'a>),
    }
    let mut signatures = Vec::new();
    let mut overloads = Vec::new();
    let mut declarations: Vec<((u32, u32), Declaration<'_, '_>)> = properties
        .iter()
        .map(|property| {
            let key = (
                property
                    .symbol
                    .declaration
                    .map_or(0, |declaration| declaration.line),
                property
                    .symbol
                    .declaration
                    .map_or(0, |declaration| declaration.order),
            );
            (key, Declaration::Property(property))
        })
        .chain(functions.iter().map(|function| {
            let key = (
                function
                    .symbol
                    .declaration
                    .map_or(0, |declaration| declaration.line),
                function
                    .symbol
                    .declaration
                    .map_or(0, |declaration| declaration.order),
            );
            (key, Declaration::Function(function))
        }))
        .collect();
    declarations.sort_by_key(|(key, _)| *key);
    for (_, declaration) in declarations {
        let property = match declaration {
            Declaration::Property(property) => property,
            Declaration::Function(function) => {
                let (method, produced, signature) =
                    lower_function(function, facades, None, &Fields::default())
                        .map_err(|error| format!("{}: {error}", function.symbol.name))?;
                let line = function
                    .symbol
                    .declaration
                    .map_or(0, |declaration| declaration.line);
                let key = (
                    line,
                    function
                        .symbol
                        .declaration
                        .map_or(0, |declaration| declaration.order),
                );
                overloads.extend(overload_methods(function, facades, None, facade, &method)?);
                let mut group = vec![method];
                let mut function_lambdas = produced;
                // The lambdas of the default values follow the facade's functions, as the body's do.
                let mut defaults = default_method_with(function, facades, None, group.first())?;
                if !defaults.is_empty() {
                    group.push(defaults.remove(0));
                    function_lambdas.extend(defaults);
                }
                lambda_groups.push((key, function_lambdas));
                members.push((key, group));
                signatures.push(signature);
                continue;
            }
        };
        let descriptor = code::descriptor(&property.symbol.ty)?;
        let line = property
            .symbol
            .declaration
            .map_or(0, |declaration| declaration.line);
        let key = (
            line,
            property
                .symbol
                .declaration
                .map_or(0, |declaration| declaration.order),
        );
        if interface_delegate(property) {
            // A `Delegates.observable` or `vetoable` `var` keeps its `ReadWriteProperty` in a field, with a getter
            // and a setter that call it with `null` as `thisRef` (derived from kotlinc output, probe `d1`). An
            // extension's accessors take the receiver, boxed, as `thisRef` (kotlinc output, probe `p1`:
            // `getTwice(I)I` boxes `$this$twice` with `Integer.valueOf`, `setValue(Integer, KProperty, Integer)`).
            fields.push(FieldNode {
                access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
                name: format!("{}$delegate", property.symbol.name),
                descriptor: READ_WRITE.to_owned(),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                // The `ReadWriteProperty` is not null, as the `Lazy` is (derived from kotlinc output, probe `d1`).
                invisible_annotations: vec![annotation(NOT_NULL)],
            });
            // A `val` has a getter only (derived from kotlinc output, probes `q1` and `p3`: `getTop` calls `getValue`,
            // and no `setTop` is written).
            let index = property.delegate_index;
            let mut accessors = vec![delegated_accessor(
                facade,
                property,
                &descriptor,
                index,
                false,
                None,
            )?];
            if property.symbol.is_var {
                accessors.push(delegated_accessor(
                    facade,
                    property,
                    &descriptor,
                    index,
                    true,
                    None,
                )?);
            }
            members.push((key, accessors));
            continue;
        }
        if map_delegate(property) {
            // A `Map` delegate (row 15r44a1a7a3): a `by map` keeps the map in a `name$delegate` field; a `by` a property
            // reads that property's field, and gets a private `getName$delegate()` (`facade/map_delegate.rs`).
            if property.symbol.receiver.is_some() {
                return Err(format!(
                    "{}: a top-level extension `Map` delegate is not lowered yet (row 15r44a1a7a3a)",
                    property.symbol.name
                ));
            }
            let holder = map_holder(property, properties)?;
            let index = property.delegate_index;
            let mut group = Vec::new();
            if matches!(holder, DelegateHolder::Field) {
                fields.push(map_field(property));
            }
            group.push(map_getter(facade, property, &descriptor, index, &holder)?);
            if property.symbol.is_var {
                group.push(map_setter(facade, property, &descriptor, index, &holder)?);
            }
            if matches!(holder, DelegateHolder::Property(_)) {
                group.push(map_property_delegate(facade, property, &holder, MAP)?);
            }
            members.push((key, group));
            continue;
        }
        if let Some(field) = user_delegate_descriptor(property)? {
            // A user delegate keeps its instance in a field of the delegate's class, and its accessors call `getValue`
            // and `setValue` on it with `null` as `thisRef` (derived from kotlinc output, probe `pval`: `getTop` loads
            // `top$delegate`, `aconst_null`, `$$delegatedProperties[0]`, `invokevirtual Plain.getValue`).
            // A private extension user delegate is not measured (its accessors are private static, as the lazy one's,
            // row 15r44a1a2d1c); a public one is lowered as a member of the facade (row 15r44a1a7a1, probes `pext` to `pext4`).
            if property.symbol.receiver.is_some()
                && property.symbol.visibility == Visibility::Private
            {
                return Err(format!(
                    "{}: a private top-level extension user delegate is not lowered yet (row 15r44a1a7a1b)",
                    property.symbol.name
                ));
            }
            let accessors = property.delegate_accessors.as_ref().ok_or_else(|| {
                format!(
                    "{}: a user delegate without its accessors",
                    property.symbol.name
                )
            })?;
            // A `by` a plain top-level property of this file has no field of its own: the accessors read that
            // property's field, and a private `getX$delegate()` returns it (derived from kotlinc output, probe `pvar`).
            let holder = user_holder(property, properties);
            let delegate_name = delegate_field_name(property, properties);
            if matches!(holder, DelegateHolder::Field) {
                fields.push(FieldNode {
                    access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
                    name: delegate_name.clone(),
                    descriptor: field.clone(),
                    signature: None,
                    constant: None,
                    visible_annotations: Vec::new(),
                    // The delegate is not null, as the `Lazy` is (derived from kotlinc output, probe `pval`).
                    invisible_annotations: vec![annotation(NOT_NULL)],
                });
            }
            let index = property.delegate_index;
            let owner_field = match &holder {
                DelegateHolder::Field => delegate_name.clone(),
                DelegateHolder::Property(name) => name.clone(),
            };
            let user = Some((owner_field.as_str(), field.as_str(), accessors));
            let mut group = vec![delegated_accessor(
                facade,
                property,
                &descriptor,
                index,
                false,
                user,
            )?];
            if property.symbol.is_var {
                group.push(delegated_accessor(
                    facade,
                    property,
                    &descriptor,
                    index,
                    true,
                    user,
                )?);
            }
            if matches!(holder, DelegateHolder::Property(_)) {
                group.push(map_property_delegate(facade, property, &holder, &field)?);
            }
            members.push((key, group));
            continue;
        }
        if property.delegate.is_some() {
            // A delegated property keeps its delegate in a `Lazy` field, and reads it through `getValue`.
            fields.push(FieldNode {
                access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
                name: format!("{}$delegate", property.symbol.name),
                descriptor: LAZY.to_owned(),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                // The `Lazy` is not null, as kotlinc annotates it.
                invisible_annotations: vec![annotation(NOT_NULL)],
            });
            // A private delegated property has a private static getter too, which the file's reads call
            // (derived from kotlinc output, probe `privlazy15r44a1a2d1b`).
            if property.symbol.visibility == Visibility::Private
                && property.symbol.receiver.is_some()
            {
                return Err(format!(
                    "{}: a private top-level extension delegated property is not lowered yet (row 15r44a1a2d1c)",
                    property.symbol.name
                ));
            }
            members.push((
                key,
                vec![delegated_property_getter(
                    facade,
                    property,
                    &descriptor,
                    facades,
                )?],
            ));
            continue;
        }
        // A `const val` has a static final `ConstantValue` field, no getter and no `<clinit>` store.
        if code::is_const_property(&property.symbol)
            && let Some(constant) = facades.const_value(facade, &property.symbol.name)
        {
            let private = property.symbol.visibility == Visibility::Private;
            fields.push(FieldNode {
                access: if private {
                    op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
                } else {
                    op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
                },
                name: property.symbol.name.clone(),
                descriptor: descriptor.clone(),
                signature: None,
                constant: Some(constant),
                visible_annotations: Vec::new(),
                invisible_annotations: if private {
                    Vec::new()
                } else {
                    nullability(&property.symbol.ty)
                        .map(annotation)
                        .into_iter()
                        .collect()
                },
            });
            continue;
        }
        // A property written with `get() = expr` and no initializer has no field: its getter computes the value.
        let computed = property.getter.is_some() && property.initializer.is_none();
        if !computed {
            // A non-private `lateinit` field is public, with no nullability annotation (fixture `lateinit15r19m`).
            let lateinit_public =
                property.symbol.is_lateinit && property.symbol.visibility != Visibility::Private;
            // A `@JvmField` property's field is public, with the `kotlin/jvm/JvmField` annotation before the
            // nullability one (derived from kotlinc output, probes `c1`, `c2`: `public static final int top`).
            let jvm_field = code::is_jvm_field(&property.symbol);
            fields.push(FieldNode {
                // A `var`'s field is not final.
                access: if lateinit_public || jvm_field && property.symbol.is_var {
                    op::ACC_PUBLIC | op::ACC_STATIC
                } else if jvm_field {
                    op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
                } else if property.symbol.is_var {
                    op::ACC_PRIVATE | op::ACC_STATIC
                } else {
                    op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
                },
                name: property.symbol.name.clone(),
                descriptor: descriptor.clone(),
                signature: generic_property_signature(&property.symbol.ty, &[])?,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: if property.symbol.is_lateinit {
                    Vec::new()
                } else {
                    jvm_field
                        .then(|| annotation("Lkotlin/jvm/JvmField;"))
                        .into_iter()
                        .chain(nullability(&property.symbol.ty).map(annotation))
                        .collect()
                },
            });
        }
        // A private property has no getter; with a custom setter it has the setter alone, private
        // (kotlinc, fixture `privset15r19k`).
        // A private property with a custom getter has the getter as well (kotlinc, derived from kotlinc output,
        // probe of `private var top = 3 get() = field * 2`).
        // A `@JvmField` property has no accessors (derived from kotlinc output, probes `c1`, `c2`).
        let jvm_field = code::is_jvm_field(&property.symbol);
        if !jvm_field
            && (property.symbol.visibility != Visibility::Private
                || computed
                || code::has_custom_getter(&property.symbol))
        {
            let (getter, getter_lambdas) = property_getter(facade, property, &descriptor, facades)?;
            lambda_groups.push((key, getter_lambdas));
            let mut group = vec![getter];
            // A `private set` has no setter method (kotlinc writes none for a default private setter).
            // A setter written with a body is a method even when private (row 15r19j).
            if property.symbol.is_var
                && (property.symbol.visibility != Visibility::Private || property.setter.is_some())
                && (!code::private_setter(&property.symbol) || property.setter.is_some())
            {
                group.push(match &property.setter {
                    Some(setter) => {
                        custom_property_setter(facade, property, setter, &descriptor, facades)?
                    }
                    None => property_setter(facade, property, &descriptor)?,
                });
            }
            members.push((key, group));
        } else if let Some(setter) = &property.setter {
            let group = vec![custom_property_setter(
                facade,
                property,
                setter,
                &descriptor,
                facades,
            )?];
            members.push((key, group));
        }
    }
    members.sort_by_key(|(key, _)| *key);
    methods.extend(members.into_iter().flat_map(|(_, group)| group));
    // The static initializer is the last method; its lambdas are among the others, by declaration line.
    let mut initializer = None;
    if properties.iter().any(|property| {
        (!code::is_const_property(&property.symbol) && property.initializer.is_some())
            || property.delegate.is_some()
    }) || local_user
    {
        let (method, groups) = property_initializer(facade, properties, local_delegates, facades)?;
        lambda_groups.extend(groups);
        initializer = Some(method);
    }
    lambda_groups.sort_by_key(|(key, _)| *key);
    let lambdas: Vec<MethodNode> = lambda_groups
        .into_iter()
        .flat_map(|(_, group)| group)
        .collect();
    // The local functions of all the functions come before all the lambdas: kotlinc lifts the local
    // functions of the whole file first (`f$g` of a later function before an earlier one's
    // `h$lambda$0`; derived from kotlinc output, `UriKt`). The getters of local delegated properties are
    // lifted the same way, so they come before the lambdas of the file too, a top-level `by lazy` lambda
    // among them in its declaration's place (derived from kotlinc output, probes `a`..`f`, row 15u35a5a).
    let (mut locals, others): (Vec<_>, Vec<_>) = lambdas.into_iter().partition(|method| {
        facades.is_local_function_method(facade, &method.name)
            || facades.is_delegate_getter(facade, &method.name)
    });
    locals.extend(others);
    let lambdas = locals;
    // The `@JvmOverloads` wrappers are added to the end of the facade's functions.
    methods.extend(overloads);
    // An annotated typealias has a synthetic method that holds its annotation, as kotlinc writes it.
    for (alias, deprecation) in alias_deprecations {
        methods.push(alias_annotations_method(alias, deprecation));
    }
    // A `main()` without parameters gets the entry point that takes the arguments; a `main(args)` is
    // the entry point itself.
    if functions
        .iter()
        .any(|function| function.symbol.name == "main" && function.symbol.params.is_empty())
    {
        methods.push(entry_point(facade));
    }
    methods.extend(lambdas);
    methods.extend(initializer);
    let property_signatures = properties
        .iter()
        .map(|property| {
            let (names, scope) = property_scope(&property.symbol)?;
            let type_parameters = names
                .into_iter()
                .zip(&property.symbol.type_params)
                .map(|(name, id)| {
                    Ok(kt_metadata::TypeParameterSignature {
                        name,
                        reified: false,
                        upper_bounds: metadata_bounds(
                            &facades.type_param_bounds(*id),
                            &[],
                            &scope,
                            facades.written_bounds(*id),
                        )?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let descriptor = code::descriptor(&property.symbol.ty)?;
            let receiver_desc = property
                .symbol
                .receiver
                .as_ref()
                .map(code::descriptor)
                .transpose()?;
            let getter_descriptor = match &receiver_desc {
                Some(recv) => format!("({recv}){descriptor}"),
                None => format!("(){descriptor}"),
            };
            let receiver = property
                .symbol
                .receiver
                .as_ref()
                .map(|recv| -> Result<ValueParameter, String> {
                    Ok(ValueParameter {
                        noinline: false,
                        crossinline: false,
                        name: "<this>".to_owned(),
                        class_name: code::metadata_class(recv)?,
                        nullable: code::is_marked_nullable(recv),
                        type_parameter: type_parameter_name(&[], &scope, recv),
                        arguments: code::type_argument_refs(&[], &scope, recv)?,
                        declares_default: false,
                        alias: code::type_alias_ref(&[], &scope, recv)?,
                        extension: recv.is_extension_function(),
                        vararg_element: None,
                        flexible: None,
                    })
                })
                .transpose()?;
            let private = property.symbol.visibility == Visibility::Private;
            // A private `ReadWriteProperty` or user delegate keeps its getter and setter, which the metadata lists
            // (probes `rf`, `pprivate`).
            let hidden = private && !listed_delegate(property);
            let is_const = code::is_const_property(&property.symbol);
            Ok(kt_metadata::PackagePropertySignature {
                flexible: code::flexible_type_ref(&[], &scope, &property.symbol.ty)?,
                // The outer type's arguments of an inner class of a generic class (`outer_type`, probe `p5` of row 15u20j1b).
                ty_outer_arguments: code::outer_type_argument_refs(
                    &[],
                    &scope,
                    &property.symbol.ty,
                )?,
                // The field's descriptor is written when the class id does not map to it (`Array<Any?>`),
                // as a class's is (`class::field_descriptor_written`).
                // Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:requiresPropertySignature
                field_descriptor: crate::class::field_descriptor_written(
                    &property.symbol.ty,
                    &descriptor,
                )
                .then(|| descriptor.clone()),
                name: property.symbol.name.clone(),
                ty: kt_metadata::ValueParameter {
                    noinline: false,
                    crossinline: false,
                    name: String::new(),
                    class_name: code::metadata_class(&property.symbol.ty)?,
                    nullable: code::is_marked_nullable(&property.symbol.ty),
                    type_parameter: type_parameter_name(&[], &scope, &property.symbol.ty),
                    arguments: code::type_argument_refs(&[], &scope, &property.symbol.ty)?,
                    declares_default: false,
                    alias: code::type_alias_ref(&[], &scope, &property.symbol.ty)?,
                    extension: property.symbol.ty.is_extension_function(),
                    vararg_element: None,
                    flexible: None,
                },
                receiver,
                // The outer type's arguments of an extension receiver that is an inner class of a generic class
                // (derived from kotlinc output, probe `proprecv` of row 15u20j1e1, as `lower_function` writes them).
                receiver_outer_arguments: match &property.symbol.receiver {
                    Some(receiver) => code::outer_type_argument_refs(&[], &scope, receiver)?,
                    None => Vec::new(),
                },
                type_parameters,
                private,
                // A `private set` of a wider property: the not-default flags and the `value` parameter
                // (kotlinc `DescriptorSerializer.propertyProto`, as for a member, `class.rs`).
                // A `Delegates` `var`'s setter is not the default: its flags are the not-default bit and its visibility
                // (as the class's delegate setter, derived from kotlinc output, probe `d1`).
                setter_flags: if listed_delegate(property) && property.symbol.is_var {
                    0x40 | (crate::class::visibility_bits(property.symbol.visibility) << 1)
                } else if code::is_jvm_field(&property.symbol) && property.symbol.is_var {
                    // A `@JvmField` `var` has no setter: its default accessor flags are its visibility.
                    crate::class::visibility_bits(property.symbol.visibility) << 1
                } else {
                    code::setter_flags(&property.symbol)
                },
                // A `var` delegated to a `ReadWriteProperty` writes its setter's parameter `<set-?>`, as the class's
                // setter does (derived from kotlinc output, probe `d1`).
                setter_parameter: if listed_delegate(property) && property.symbol.is_var {
                    Some("<set-?>".to_owned())
                } else {
                    code::setter_parameter_name(&property.symbol)
                },
                declared: property
                    .symbol
                    .declaration
                    .map_or(0, |declaration| declaration.line),
                order: property
                    .symbol
                    .declaration
                    .map_or(0, |declaration| declaration.order),
                // `HAS_CONSTANT` only for a type that can be a `const val` (`class/enum_class.rs`, `can_be_used_for_const_val`):
                // `val plain: Any? = 5` has none (derived from kotlinc output, probe `h6`, row 15u35a5aaa).
                constant: !property.symbol.is_var
                    && has_literal_initializer(property)
                    && crate::class::can_be_used_for_const_val(&property.symbol.ty),
                is_const,
                internal: property.symbol.visibility == Visibility::Internal,
                mutable: property.symbol.is_var,
                lateinit: property.symbol.is_lateinit,
                setter: (property.symbol.is_var
                    && !code::is_jvm_field(&property.symbol)
                    && (!hidden || code::has_custom_setter(&property.symbol))
                    && (!code::private_setter(&property.symbol)
                        || code::has_custom_setter(&property.symbol)))
                .then(|| {
                    (
                        code::setter_name(&property.symbol.name),
                        format!("({}{descriptor})V", receiver_desc.as_deref().unwrap_or("")),
                    )
                }),
                has_field: !(property.getter.is_some() && property.initializer.is_none()),
                getter_flags: if property.getter.is_some() || property.delegate.is_some() {
                    0x40 | (crate::class::visibility_bits(property.symbol.visibility) << 1)
                } else if code::is_jvm_field(&property.symbol) {
                    crate::class::visibility_bits(property.symbol.visibility) << 1
                } else {
                    0
                },
                jvm_field: code::is_jvm_field(&property.symbol),
                delegated: property.delegate.is_some(),
                delegate_name: delegate_field_name(property, properties),
                delegate_descriptor: if interface_delegate(property) {
                    Some(READ_WRITE.to_owned())
                } else if map_delegate(property) {
                    Some(MAP.to_owned())
                } else {
                    user_delegate_descriptor(property)?
                },
                // A `by` a top-level property has no field: its synthetic `getX$delegate()` is written instead
                // (`facade/map_delegate.rs`, probes `pm2`, `pvar`).
                delegate_method: match delegate_holder(property, properties)? {
                    Some(DelegateHolder::Property(_)) => Some((
                        format!(
                            "{}$delegate",
                            crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty)
                        ),
                        "()Ljava/lang/Object;".to_owned(),
                    )),
                    _ => None,
                },
                getter: ((!hidden
                    || code::has_custom_getter(&property.symbol)
                    || property.delegate.is_some())
                    && !is_const
                    && !code::is_jvm_field(&property.symbol))
                .then(|| {
                    (
                        crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty),
                        getter_descriptor,
                    )
                }),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    // The local delegated properties (`val numbers by lazy { .. }`): the file facade's `local_delegated_properties`,
    // with the type their getter returns (`List<Int>`).
    let local_delegates = local_delegates
        .iter()
        .map(local_delegate_signature)
        .collect::<Result<Vec<_>, String>>()?;
    let (d1, d2) = encode_file_facade(
        &signatures,
        &property_signatures,
        type_aliases,
        &local_delegates,
        module,
        facades.inner_outers(),
    );
    let metadata = metadata_annotation(FILE_FACADE_KIND, d1, d2);
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER,
        name: facade.to_owned(),
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: Vec::new(),
        visible_annotations: vec![metadata],
        invisible_annotations: Vec::new(),
        fields,
        methods,
    })
}

/// The call of a user delegate's accessor: `invokeinterface` when the delegate's type is an interface, `invokevirtual`
/// for a class or an abstract class (derived from kotlinc output, probes `pif` and `pabs`: `Rule.getValue` is
/// `invokeinterface Rule.getValue`, `Base.getValue` is `invokevirtual Base.getValue`).
fn user_call_opcode(accessors: &kt_front::check::DelegateAccessors<'_>) -> i32 {
    if accessors.owner_interface {
        op::INVOKEINTERFACE
    } else {
        op::INVOKEVIRTUAL
    }
}

/// The getter (`setter` false) or the setter of a top-level property delegated to a `ReadWriteProperty` (`user` is
/// `None`), or to a user class (`user` is its field's descriptor and accessors): the delegate's `getValue` or
/// `setValue` with `null` as `thisRef` and `$$delegatedProperties[index]` as the property (derived from kotlinc
/// output, probes `d1` for `Delegates`, `pval` and `pvar` for a user class). A `ReadWriteProperty` takes and returns
/// `Object`, so the value is cast from, or boxed to, `Object` as the class's accessors do
/// (`class::interface_value_cast`); a user class takes the property's own types (`class::user_getter_result`).
pub(super) fn delegated_accessor(
    facade: &str,
    property: &CheckedProperty<'_>,
    descriptor: &str,
    index: usize,
    setter: bool,
    user: Option<(&str, &str, &kt_front::check::DelegateAccessors<'_>)>,
) -> Result<MethodNode, String> {
    if user.is_none() {
        crate::class::interface_value_cast(&property.symbol.name, descriptor)?;
    }
    let mut code = Code::default();
    code.owner = facade.to_owned();
    let start = code.new_label();
    code.mark(start);
    // An extension's receiver is the first parameter, `$this$name`, checked for `null` as `delegated_property_getter`
    // checks it (derived from kotlinc output, probes `pext2`: `getTag(String)` checks `<this>`, then passes the receiver
    // as `thisRef`).
    let receiver = property.symbol.receiver.as_ref();
    let receiver_desc = receiver.map(code::descriptor).transpose()?;
    if let (Some(recv), Some(recv_desc)) = (receiver, &receiver_desc) {
        code.anonymous_parameter(&format!("$this${}", property.symbol.name), recv_desc, start);
        // A primitive receiver is not checked (probe `pext`: `getTag(int)` has no `checkNotNullParameter`).
        if !code::is_nullable(recv) && (recv_desc.starts_with('L') || recv_desc.starts_with('[')) {
            code.insn(Insn::Var(op::ALOAD, 0));
            code.insn(Insn::Ldc(Constant::String("<this>".to_owned())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    let slot = setter.then(|| code.anonymous_parameter("<set-?>", descriptor, start));
    // A private property's accessors have no parameter null check and no nullability annotation (derived from
    // kotlinc output, probe `rf`, as row 15b's private functions).
    let private = property.symbol.visibility == Visibility::Private;
    if let Some(slot) = slot {
        // The null check of a non-null reference value has no line (as in `property_setter`).
        if !private
            && nullability(&property.symbol.ty) == Some(NOT_NULL)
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
    }
    code.line(property.line);
    // The delegate is read from its own `name$delegate` field, or from the top-level property it is `by` (`user`'s
    // first item, `DelegateHolder::Property`; probe `pvar`).
    let field = user.map_or(READ_WRITE, |(_, field, _)| field);
    let owner_field = user.map_or_else(
        || format!("{}$delegate", property.symbol.name),
        |(owner, _, _)| owner.to_owned(),
    );
    code.insn(Insn::Field(
        op::GETSTATIC,
        facade.to_owned(),
        owner_field,
        field.to_owned(),
    ));
    match receiver_desc.as_deref() {
        // The receiver is `thisRef`, boxed when it is primitive (probe `pext2`: `Integer.valueOf` for an `Int`).
        Some(recv) => {
            code.load(recv, 0);
            crate::lambda::box_value(&mut code, recv);
        }
        None => code.op(op::ACONST_NULL),
    }
    code.insn(Insn::Field(
        op::GETSTATIC,
        facade.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    match (slot, user) {
        (Some(slot), Some((_, field, accessors))) => {
            let (_, set) =
                crate::class::accessor_descriptors(accessors, &property.symbol.name, descriptor)?;
            let set = set.ok_or_else(|| {
                format!(
                    "{}: a user delegate without `setValue`",
                    property.symbol.name
                )
            })?;
            code.load(descriptor, slot);
            // A generic `setValue` takes `Object`: a primitive value is boxed first, and a `Number` parameter gets
            // `checkcast Number` after it (`class::delegated_user_setter`, probes `v1`, `v9`).
            let parameter = crate::lambda::parameter_descriptors(&set)[2];
            if parameter != descriptor {
                crate::lambda::box_value(&mut code, descriptor);
                if parameter != "Ljava/lang/Object;" {
                    code.insn(Insn::Type(
                        op::CHECKCAST,
                        crate::class::delegate_owner(parameter),
                    ));
                }
            }
            // A user interface's `setValue` is an `invokeinterface` (`owner_interface`, row 15r44a1a7a2a).
            code.insn(Insn::Method(
                user_call_opcode(accessors),
                crate::class::delegate_owner(field),
                "setValue".to_owned(),
                set,
                accessors.owner_interface,
            ));
            code.op(op::RETURN);
        }
        (None, Some((_, field, accessors))) => {
            let (get, _) =
                crate::class::accessor_descriptors(accessors, &property.symbol.name, descriptor)?;
            code.insn(Insn::Method(
                user_call_opcode(accessors),
                crate::class::delegate_owner(field),
                "getValue".to_owned(),
                get.clone(),
                accessors.owner_interface,
            ));
            crate::class::user_getter_result(&mut code, &get, descriptor);
            code.return_value(descriptor);
        }
        (Some(slot), None) => {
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
        }
        (None, None) => {
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "kotlin/properties/ReadWriteProperty".to_owned(),
                "getValue".to_owned(),
                "(Ljava/lang/Object;Lkotlin/reflect/KProperty;)Ljava/lang/Object;".to_owned(),
                true,
            ));
            crate::lambda::unbox_result(&mut code, descriptor)?;
            code.return_value(descriptor);
        }
    }
    let end = code.new_label();
    code.mark(end);
    let recv = receiver_desc.clone().unwrap_or_default();
    let (name, method_descriptor) = match slot {
        Some(_) => (
            crate::code::setter_name(&property.symbol.name),
            format!("({recv}{descriptor})V"),
        ),
        None => (
            crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty),
            format!("({recv}){descriptor}"),
        ),
    };
    let annotation_class = nullability(&property.symbol.ty).filter(|_| !private);
    // The parameters' nullability annotations: the receiver's (when it is written), then the setter's value's. A list
    // of no annotations is left out.
    let receiver_annotation = receiver
        .and_then(nullability)
        .map(annotation)
        .into_iter()
        .collect::<Vec<_>>();
    let value_annotation = slot
        .and(annotation_class)
        .map(|class| vec![annotation(class)])
        .unwrap_or_default();
    let mut parameter_annotations = Vec::new();
    if receiver.is_some() {
        parameter_annotations.push(receiver_annotation);
    }
    if slot.is_some() {
        parameter_annotations.push(value_annotation);
    }
    let parameter_annotations = if parameter_annotations.iter().all(Vec::is_empty) {
        Vec::new()
    } else {
        parameter_annotations
    };
    // A private property's accessors are private static methods too (derived from kotlinc output, probe `rf`).
    let access = if property.symbol.visibility == Visibility::Private {
        op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
    } else {
        op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
    };
    Ok(MethodNode {
        access,
        name,
        descriptor: method_descriptor,
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: match slot {
            None => annotation_class.map(annotation).into_iter().collect(),
            Some(_) => Vec::new(),
        },
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: parameter_annotations,
        code: Some(code.finish(end)),
    })
}

/// One entry of a file facade's `$$delegatedProperties`: a `Delegates` property, or a local user delegate with its
/// position among the file's local user delegates.
enum FileDelegate<'p, 'a> {
    Property(&'p CheckedProperty<'a>),
    Local(usize, &'p kt_front::check::LocalDelegate),
}

/// The `$$delegatedProperties` array of a file facade: the `Delegates` properties and the local user delegates,
/// built first in the static initializer, each at its index (`CheckedProperty::delegate_index`,
/// `LocalDelegate::index`), which the checker counts across both kinds in source order (row 15u35a1ba; derived from
/// kotlinc output, probes `pa` and `pb`: `topObs` declared first is 0, local `a` 1, `c` 2; declared after `main`,
/// `a` 0, `c` 1, `topObs` 2). A top-level property is a `MutablePropertyReference0Impl` named by the property, with
/// its getter's signature (`getTopObs()I`), flags `1`. A local is a `PropertyReference0Impl` (a `val`) or
/// `MutablePropertyReference0Impl` (a `var`), named after the local with the signature `<v#N>`, where `N` is the
/// local's index among the file's local delegates, `lazy` included (derived from kotlinc output, probe `w`: `a`
/// `<v#0>`, `b` `<v#1>`, `c` `<v#2>`; `lazymix15u35a1b`).
pub(super) fn emit_file_delegated_properties(
    code: &mut Code<'_>,
    facade: &str,
    properties: &[CheckedProperty<'_>],
    locals: &[kt_front::check::LocalDelegate],
) {
    let mut entries: Vec<(usize, FileDelegate<'_, '_>)> = properties
        .iter()
        .filter(|property| listed_delegate(property))
        .map(|property| (property.delegate_index, FileDelegate::Property(property)))
        .collect();
    entries.extend(
        // `<v#N>` counts every local delegate of the file, `lazy` included (row 15u35a1b).
        locals
            .iter()
            .enumerate()
            .filter(|(_, local)| local.user)
            .map(|(position, local)| (local.index, FileDelegate::Local(position, local))),
    );
    entries.sort_by_key(|(index, _)| *index);
    code.push_int(entries.len() as i32);
    code.insn(Insn::Type(
        op::ANEWARRAY,
        "kotlin/reflect/KProperty".to_owned(),
    ));
    code.insn(Insn::Var(op::ASTORE, 0));
    for (index, entry) in entries {
        code.insn(Insn::Var(op::ALOAD, 0));
        code.push_int(index as i32);
        let (class, name, signature) = match entry {
            FileDelegate::Property(property) => {
                // A `val` user delegate is a `PropertyReference0Impl` (probe `pval`); a `var` is mutable. An extension's
                // getter takes its receiver, so it is a `PropertyReference1Impl` with the receiver in the signature
                // (probe `pext2`: `getTag(Ljava/lang/String;)Ljava/lang/String;`, `getCount(I)I`).
                let receiver = property
                    .symbol
                    .receiver
                    .as_ref()
                    .map(|recv| code::descriptor(recv).unwrap_or_default());
                let arity = if receiver.is_some() { "1" } else { "0" };
                let class = format!(
                    "kotlin/jvm/internal/{}PropertyReference{arity}Impl",
                    if property.symbol.is_var {
                        "Mutable"
                    } else {
                        ""
                    }
                );
                (
                    class,
                    property.symbol.name.clone(),
                    format!(
                        "{}({}){}",
                        crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty),
                        receiver.unwrap_or_default(),
                        code::descriptor(&property.symbol.ty).unwrap_or_default()
                    ),
                )
            }
            FileDelegate::Local(position, local) => (
                if local.mutable {
                    "kotlin/jvm/internal/MutablePropertyReference0Impl"
                } else {
                    "kotlin/jvm/internal/PropertyReference0Impl"
                }
                .to_owned(),
                local.name.clone(),
                format!("<v#{position}>"),
            ),
        };
        code.insn(Insn::Type(op::NEW, class.to_owned()));
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::Class(facade.to_owned())));
        code.insn(Insn::Ldc(Constant::String(name)));
        code.insn(Insn::Ldc(Constant::String(signature)));
        code.push_int(1);
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            class.to_owned(),
            "<init>".to_owned(),
            "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;I)V".to_owned(),
            false,
        ));
        code.op(op::AASTORE);
    }
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        facade.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
}

/// The getter of a delegated top-level property: an extension's receiver is checked and is the first
/// parameter, and the value is the `getValue` of the `Lazy` field.
pub(super) fn delegated_property_getter<'a>(
    facade: &str,
    property: &CheckedProperty<'a>,
    descriptor: &str,
    facades: &Module<'a>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    code.owner = facade.to_owned();
    let start = code.new_label();
    code.mark(start);
    let mut parameters = String::new();
    let mut parameter_annotations = Vec::new();
    if let Some(receiver) = &property.symbol.receiver {
        let receiver_descriptor = code::descriptor(receiver).unwrap_or_default();
        // The receiver is the parameter `$this$<name>`, annotated with its nullability.
        code.anonymous_parameter(
            &format!("$this${}", property.symbol.name),
            &receiver_descriptor,
            start,
        );
        parameter_annotations.push(
            nullability(receiver)
                .map(annotation)
                .into_iter()
                .collect::<Vec<_>>(),
        );
        if !code::is_nullable(receiver) {
            code.insn(Insn::Var(op::ALOAD, 0));
            code.insn(Insn::Ldc(Constant::String("<this>".to_owned())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
        parameters = receiver_descriptor;
    }
    code.line(property.line);
    code.insn(Insn::Field(
        op::GETSTATIC,
        facade.to_owned(),
        format!("{}$delegate", property.symbol.name),
        LAZY.to_owned(),
    ));
    crate::class::delegate_value(&mut code, property.line, descriptor, None);
    let end = code.new_label();
    code.mark(end);
    // The generic signature of the value (and of the receiver), as a getter has it.
    let signature = if let Some(ret_sig) = generic_property_signature(&property.symbol.ty, &[])? {
        let recv_sig = match &property.symbol.receiver {
            Some(recv) => code::parameter_generic_descriptor(recv, &[], facades)?,
            None => String::new(),
        };
        Some(format!("({recv_sig}){ret_sig}"))
    } else if let Some(recv) = &property.symbol.receiver
        && code::has_type_arguments(recv)
    {
        let recv_sig = code::parameter_generic_descriptor(recv, &[], facades)?;
        Some(format!("({recv_sig}){descriptor}"))
    } else {
        None
    };
    // A private getter is `private static final` with no nullability annotation (kotlinc, probe `privlazy15r44a1a2d1b`).
    let private = property.symbol.visibility == Visibility::Private;
    Ok(MethodNode {
        access: if private {
            op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
        } else {
            op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
        },
        name: crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty),
        descriptor: format!("({parameters}){descriptor}"),
        signature,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: nullability(&property.symbol.ty)
            .filter(|_| !private)
            .map(annotation)
            .into_iter()
            .collect(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: if parameter_annotations.iter().any(|a| !a.is_empty()) {
            parameter_annotations
        } else {
            Vec::new()
        },
        code: Some(code.finish(end)),
    })
}

/// Whether a property's initializer is a literal other than `null`, which kotlinc records as a
/// constant (`hasConstant`).
pub(super) fn has_literal_initializer(property: &CheckedProperty<'_>) -> bool {
    matches!(
        property.initializer,
        Some(Expr::Const { ref value, .. }) if !matches!(value, kt_front::fir::Constant::Null)
    )
}

/// `public static final void setX(T value)`: a `value` that is not null is checked as `<set-?>`, then
/// stored in the field.
pub(super) fn property_setter<'a>(
    facade: &str,
    property: &CheckedProperty<'a>,
    descriptor: &str,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
    let nullability = nullability(&property.symbol.ty);
    let checked = nullability == Some(NOT_NULL)
        && (descriptor.starts_with('L') || descriptor.starts_with('['));
    if checked {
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
    // The store's line follows the check, as kotlinc numbers it; a setter written with its own visibility
    // is on its own line (`code::default_setter_line`).
    code.line(code::default_setter_line(&property.symbol, property.line));
    code.load(descriptor, slot);
    code.insn(Insn::Field(
        op::PUTSTATIC,
        facade.to_owned(),
        property.symbol.name.clone(),
        descriptor.to_owned(),
    ));
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    // The value's generic form, as the getter's return has it (`([Ljava/util/List<Ljava/lang/String;>;)V`).
    // Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:serializeProperty
    // (the setter's method signature is written with the property; the value's generic form derived from kotlinc output, row 15h258a)
    let signature =
        generic_property_signature(&property.symbol.ty, &[])?.map(|value| format!("({value})V"));
    Ok(MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
        name: code::setter_name(&property.symbol.name),
        descriptor: format!("({descriptor})V"),
        signature,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: nullability
            .map(|annotation_class| vec![vec![annotation(annotation_class)]])
            .unwrap_or_default(),
        code: Some(code.finish(end)),
    })
}

/// The setter of a top-level `var` written with a block: a static method whose body is the block, with `field`
/// as the file's static field and the parameter in slot 0. A `private set` is `private static` (kotlinc,
/// fixture `topprivsetbody15r19h`), derived from kotlinc output.
pub(super) fn custom_property_setter<'a>(
    facade: &str,
    property: &CheckedProperty<'a>,
    setter: &kt_front::check::CheckedSetter<'a>,
    descriptor: &str,
    facades: &Module<'a>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.set_names(&property.locals);
    // An extension property's setter takes the receiver first, as its getter does: `$this$name`, checked
    // as `<this>` and read by the body's implicit receiver (fixture `r15u37k3_ext_var_setter`, derived from
    // kotlinc output: `setCents(LMoney;I)V`, the same checks as the getter's).
    let receiver_desc = property
        .symbol
        .receiver
        .as_ref()
        .map(code::descriptor)
        .transpose()?;
    let mut parameter_annotations = Vec::new();
    if let (Some(receiver_ty), Some(receiver_desc)) = (&property.symbol.receiver, &receiver_desc) {
        let local_name = format!("$this${}", property.symbol.name);
        let receiver_slot = code.anonymous_parameter(&local_name, receiver_desc, start);
        code.receiver = Some(receiver_slot);
        parameter_annotations.push(
            nullability(receiver_ty)
                .map(annotation)
                .into_iter()
                .collect::<Vec<_>>(),
        );
        if property.symbol.visibility != Visibility::Private
            && nullability(receiver_ty) == Some(NOT_NULL)
        {
            code.insn(Insn::Var(op::ALOAD, i32::from(receiver_slot)));
            code.insn(Insn::Ldc(Constant::String("<this>".to_owned())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    code.parameter(setter.value, descriptor, start);
    let slot = code
        .slots
        .get(&setter.value)
        .map(|(slot, _)| *slot)
        .ok_or_else(|| format!("{}: the setter's value has no slot", property.symbol.name))?;
    let value_name = code
        .names
        .get(&setter.value)
        .cloned()
        .unwrap_or_else(|| "value".to_owned());
    let nullability = nullability(&property.symbol.ty);
    if nullability == Some(NOT_NULL) && (descriptor.starts_with('L') || descriptor.starts_with('['))
    {
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Ldc(Constant::String(value_name)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    code.backing_field = Some(code::BackingField {
        local: setter.field,
        owner: facade.to_owned(),
        name: property.symbol.name.clone(),
        descriptor: descriptor.to_owned(),
        is_static: true,
        companion_outer: None,
    });
    let pushed = code::setter_body(&mut code, facades, &setter.body)?;
    let pushed = code::setter_body_value(&mut code, pushed);
    if pushed != "V" {
        return Err(format!(
            "{}: the custom setter's block does not return Unit",
            property.symbol.name
        ));
    }
    code::setter_end_line(&mut code, &setter.body, setter.expression);
    code.return_value("V");
    code.backing_field = None;
    let end = code.new_label();
    code.mark(end);
    // The setter's `Signature` names an extension receiver with type arguments, as the getter's does. Derived from
    // kotlinc output (probe `innerextvar15u20j1e1`: a `var` of `Outer<String>.In` has `(LOuter<Ljava/lang/String;>.In;I)V`).
    let (names, scope) = property_scope(&property.symbol)?;
    let value_sig = generic_property_signature(&property.symbol.ty, &scope)?;
    let signature = match &property.symbol.receiver {
        // A top-level `var` of a generic type (`Array<List<String>>`, `List<String>`) has the value's `Signature` too
        // (`([Ljava/util/List<Ljava/lang/String;>;)V`; derived from kotlinc output, probe `p3` of row 15h258a).
        None if value_sig.is_some() => {
            Some(format!("({})V", value_sig.as_deref().unwrap_or_default()))
        }
        Some(receiver) if code::has_type_arguments(receiver) => {
            let mut text = String::new();
            if !names.is_empty() {
                text.push('<');
                for (name, id) in names.iter().zip(&property.symbol.type_params) {
                    text.push_str(&type_parameter_signature(
                        name,
                        &facades.type_param_bounds(*id),
                        &scope,
                        facades,
                    )?);
                }
                text.push('>');
            }
            let recv_sig = code::parameter_generic_descriptor(receiver, &scope, facades)?;
            text.push_str(&format!(
                "({recv_sig}{})V",
                value_sig.as_deref().unwrap_or(descriptor)
            ));
            Some(text)
        }
        _ => None,
    };
    let private =
        code::private_setter(&property.symbol) || property.symbol.visibility == Visibility::Private;
    let value_annotations: Vec<_> = nullability.map(annotation).into_iter().collect();
    let invisible_parameter_annotations = if receiver_desc.is_some() {
        parameter_annotations.push(value_annotations);
        parameter_annotations
    } else {
        nullability
            .map(|annotation_class| vec![vec![annotation(annotation_class)]])
            .unwrap_or_default()
    };
    Ok(MethodNode {
        access: if private {
            op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
        } else {
            op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
        },
        name: code::setter_name(&property.symbol.name),
        descriptor: format!("({}{descriptor})V", receiver_desc.as_deref().unwrap_or("")),
        signature,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations,
        code: Some(code.finish(end)),
    })
}

pub(super) fn property_getter<'a>(
    facade: &str,
    property: &CheckedProperty<'a>,
    descriptor: &str,
    facades: &Module<'a>,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    let name = crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty);
    let receiver_desc = property
        .symbol
        .receiver
        .as_ref()
        .map(code::descriptor)
        .transpose()?;
    let method_descriptor = match &receiver_desc {
        Some(receiver) => format!("({receiver}){descriptor}"),
        None => format!("(){descriptor}"),
    };
    let start = code.new_label();
    code.mark(start);
    let mut parameter_annotations = Vec::new();
    if let (Some(receiver_ty), Some(receiver_desc)) = (&property.symbol.receiver, &receiver_desc) {
        let local_name = format!("$this${}", property.symbol.name);
        let slot = code.anonymous_parameter(&local_name, receiver_desc, start);
        code.receiver = Some(slot);
        parameter_annotations.push(
            nullability(receiver_ty)
                .map(annotation)
                .into_iter()
                .collect::<Vec<_>>(),
        );
        if property.symbol.visibility != Visibility::Private
            && nullability(receiver_ty) == Some(NOT_NULL)
        {
            code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            code.insn(Insn::Ldc(Constant::String("<this>".to_owned())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    // A getter whose block has its own statements returns from its own `return`s (fixture `getmulti15r19l`).
    // A `lateinit` getter returns its checked field itself (fixture `lateinit15r19m`).
    let block_getter = matches!(&property.getter, Some(Expr::Block { .. }))
        || (property.symbol.is_lateinit && property.getter.is_none());
    match &property.getter {
        Some(Expr::Block { statements, .. }) => {
            code.owner = facade.to_owned();
            code.function_name = format!("_get_{}_", property.symbol.name);
            code.accessor_marker = Some(property.symbol.name.clone());
            code.enclosing_method = Some(name.clone());
            code.function_descriptor = method_descriptor.clone();
            if let Origin::Source { file } = &property.symbol.origin {
                code.file = *file;
            }
            code.set_names(&property.locals);
            code.initializer_copy = Some(("special".to_owned(), name.clone()));
            code.backing_field = property.getter_field.map(|local| code::BackingField {
                local,
                owner: facade.to_owned(),
                name: property.symbol.name.clone(),
                descriptor: descriptor.to_owned(),
                is_static: true,
                companion_outer: None,
            });
            let lowered = code::block_statements(&mut code, facades, statements);
            code.backing_field = None;
            lowered?;
        }
        // A getter written as an expression reads the file's static field as `field` (fixture `topget15r19k`).
        Some(getter) => {
            code.owner = facade.to_owned();
            code.function_name = format!("_get_{}_", property.symbol.name);
            code.accessor_marker = Some(property.symbol.name.clone());
            code.enclosing_method = Some(name.clone());
            code.function_descriptor = method_descriptor.clone();
            if let Origin::Source { file } = &property.symbol.origin {
                code.file = *file;
            }
            code.set_names(&property.locals);
            code.initializer_copy = Some(("special".to_owned(), name.clone()));
            code.line(getter.line());
            code.backing_field = property.getter_field.map(|local| code::BackingField {
                local,
                owner: facade.to_owned(),
                name: property.symbol.name.clone(),
                descriptor: descriptor.to_owned(),
                is_static: true,
                companion_outer: None,
            });
            let pushed = code::expression(&mut code, facades, getter)?;
            code.backing_field = None;
            if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L')) {
                return Err(format!(
                    "{}: the getter does not have the type of the property",
                    property.symbol.name
                ));
            }
            // A value of another class (a `$default` call of a supertype's member returning `Lens` for
            // a `BiLens` property) is cast to the property's class, as a function's return is.
            if pushed != descriptor {
                code::checkcast_parameter(&mut code, getter, &pushed, &property.symbol.ty)?;
            }
        }
        _ => {
            code.line(code::default_getter_line(&property.symbol, property.line));
            code.insn(Insn::Field(
                op::GETSTATIC,
                facade.to_owned(),
                property.symbol.name.clone(),
                descriptor.to_owned(),
            ));
            if property.symbol.is_lateinit {
                code::lateinit_getter_return(&mut code, &property.symbol.name, descriptor);
            }
        }
    }
    if !block_getter {
        code.return_value(descriptor);
    }
    let end = code.new_label();
    code.mark(end);
    // The getter is a method of its own: its type parameters are declared on it, as a function's are
    // (`<T:Ljava/lang/Object;>(Ljava/util/List<+TT;>;)TT;` for `val <T> List<T>.middle: T?`; derived from
    // kotlinc output, sweep `a36`).
    let (names, scope) = property_scope(&property.symbol)?;
    let ret_sig = generic_property_signature(&property.symbol.ty, &scope)?;
    let receiver_generic = property
        .symbol
        .receiver
        .as_ref()
        .is_some_and(code::has_type_arguments);
    let signature = if names.is_empty() && ret_sig.is_none() && !receiver_generic {
        None
    } else {
        let mut text = String::new();
        if !names.is_empty() {
            text.push('<');
            for (name, id) in names.iter().zip(&property.symbol.type_params) {
                text.push_str(&type_parameter_signature(
                    name,
                    &facades.type_param_bounds(*id),
                    &scope,
                    facades,
                )?);
            }
            text.push('>');
        }
        let recv_sig = match &property.symbol.receiver {
            Some(recv) => code::parameter_generic_descriptor(recv, &scope, facades)?,
            None => String::new(),
        };
        text.push_str(&format!("({recv_sig})"));
        text.push_str(ret_sig.as_deref().unwrap_or(descriptor));
        Some(text)
    };
    let private = property.symbol.visibility == Visibility::Private;
    let lambdas = std::mem::take(&mut code.lambdas);
    Ok((
        MethodNode {
            access: if private {
                op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
            } else {
                op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
            },
            name,
            descriptor: method_descriptor,
            signature,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            // A private getter has no nullability annotation (derived from kotlinc output, probe `p5` of row 15h258a).
            invisible_annotations: nullability(&property.symbol.ty)
                .filter(|_| !private)
                .map(annotation)
                .into_iter()
                .collect(),
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            invisible_parameter_annotations: if !private
                && parameter_annotations.iter().any(|a| !a.is_empty())
            {
                parameter_annotations
            } else {
                Vec::new()
            },
            code: Some(code.finish(end)),
        },
        lambdas,
    ))
}

/// The `Signature` of a property's type when the type has type arguments, such as
/// `Ljava/util/List<Ljava/lang/String;>;`.
pub(super) fn generic_property_signature(
    ty: &kt_front::types::Type,
    scope: &[(kt_front::types::TypeParamId, String)],
) -> Result<Option<String>, String> {
    match ty {
        // An `Array` is an array descriptor, which is generic only with a generic element (`code::has_type_arguments`,
        // as a class's property has it); kotlinc writes no `Signature` for `Array<String>` or `Array<Any?>`.
        // Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:requiresPropertySignature
        kt_front::types::Type::Class { id, .. }
            if id.internal_name() == "kotlin/Array" && !code::has_type_arguments(ty) =>
        {
            Ok(None)
        }
        // An array of generic elements is written with its element's generic form (`[Lkotlin/Pair<Ljava/lang/Integer;Ljava/lang/Integer;>;`),
        // on the field and on the getter (derived from kotlinc output, row 15h258a).
        kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Array" => {
            code::generic_descriptor(ty, scope).map(Some)
        }
        kt_front::types::Type::Class { args, .. } if !args.is_empty() => {
            code::supertype_generic(ty, scope, None).map(Some)
        }
        // An inner class of a generic class is generic with its outer type's arguments (`LOuter<Ljava/lang/String;>.In;`,
        // derived from kotlinc output, probe `p5` of row 15u20j1b).
        kt_front::types::Type::Class { .. } if !ty.outer_args().is_empty() => {
            code::generic_descriptor(ty, scope).map(Some)
        }
        _ if code::scoped_type_parameter(ty, scope).is_some() => {
            code::generic_descriptor(ty, scope).map(Some)
        }
        _ => Ok(None),
    }
}

/// The static initializer of the file facade: each property's initializer, in declaration order,
/// stored in its field.
pub(super) fn property_initializer<'a>(
    facade: &str,
    properties: &[CheckedProperty<'a>],
    local_delegates: &[kt_front::check::LocalDelegate],
    facades: &Module<'a>,
) -> Result<(MethodNode, LambdaGroups), String> {
    let mut code = Code::default();
    // The lambdas of each property, by the property's line.
    let mut groups: LambdaGroups = Vec::new();
    let mut group_line = (0, 0);
    code.owner = facade.to_owned();
    code.function_descriptor = "()V".to_owned();
    let start = code.new_label();
    code.mark(start);
    if properties.iter().any(listed_delegate) || local_delegates.iter().any(|local| local.user) {
        emit_file_delegated_properties(&mut code, facade, properties, local_delegates);
    }
    if let Some(file) = properties
        .iter()
        .find_map(|property| match property.symbol.origin {
            Origin::Source { file } => Some(file),
            _ => None,
        })
    {
        code.file = file;
    }
    for property in properties {
        if !code.lambdas.is_empty() {
            groups.push((group_line, std::mem::take(&mut code.lambdas)));
        }
        group_line = (
            property
                .symbol
                .declaration
                .map_or(0, |declaration| declaration.line),
            property
                .symbol
                .declaration
                .map_or(0, |declaration| declaration.order),
        );
        if code::is_const_property(&property.symbol) {
            continue;
        }
        if let Some(delegate) = &property.delegate {
            // The delegate's line stays even when its value starts on another line at the same
            // place (derived from kotlinc output: `val Header.ACCEPT_CHARSET by lazyOf(\n
            // Header.mapWithNewMeta(..` writes lines 18 and 19 at offset 0).
            let before = code.line_count();
            code.line(delegate.line());
            let pinned = code.pinned_line;
            if code.line_count() > before {
                code.pinned_line = Some(code.line_count() - 1);
            }
            let saved = code.save_slots();
            code.set_names(&property.locals);
            code.lambda_count = 0;
            // A `Delegates.observable` delegate has no lambda class, so its markers are named after the property
            // (`$i$a$-observable-MainKt$total$2`), not `total_delegate` (derived from kotlinc output, probe `d1`).
            let function = std::mem::replace(
                &mut code.function_name,
                if interface_delegate(property) {
                    property.symbol.name.clone()
                } else {
                    format!("{}_delegate", property.symbol.name)
                },
            );
            // The copy's markers count from the property's own (`$2`: the first number is taken by the delegate).
            let saved_markers = code.method_markers;
            if interface_delegate(property) {
                let base = code.marker_base();
                code.marker_counts.insert(base, 1);
            }
            // Its classes are named after the property (`MainKt$X$2`) and enclosed by the facade alone.
            code.class_scope = Some(property.symbol.name.clone());
            code.scope_enclosing = Some(None);
            // A `Delegates.observable` copy is named `special`, enclosed by the static initializer (derived from
            // kotlinc output, probe `d1`: `MainKt$special$$inlined$observable$1`, `EnclosingMethod` `<clinit>`).
            let copy = interface_delegate(property).then(|| {
                code.initializer_copy
                    .replace(("special".to_owned(), "<clinit>".to_owned()))
            });
            // The copy's expansions are recorded as the copy's, so the source map leaves them out.
            facades.set_copying(code.file, copy.is_some());
            let pushed = code::expression(&mut code, facades, delegate);
            facades.set_copying(code.file, false);
            if let Some(copy) = copy {
                code.method_markers = saved_markers;
                code.initializer_copy = copy;
                // The copy's value has no `nop` before the static store (derived from kotlinc output, probe `d1`:
                // `checkcast; putstatic`, where a class's constructor has `checkcast; nop; putfield`).
                code.drop_last_optional_nop();
            }
            code.pinned_line = pinned;
            code.class_scope = None;
            code.scope_enclosing = None;
            code.function_name = function;
            let pushed = pushed?;
            // The field's type is the delegate's: `Lazy`, the `ReadWriteProperty` or the user delegate's class.
            let expected = match user_delegate_descriptor(property)? {
                Some(field) => field,
                None if interface_delegate(property) => READ_WRITE.to_owned(),
                None if map_delegate(property) => MAP.to_owned(),
                None => LAZY.to_owned(),
            };
            if pushed != expected {
                return Err(format!(
                    "{}: the delegate does not have the type of the delegate field",
                    property.symbol.name
                ));
            }
            // A `by` a property has no field: its value is read and popped (derived from kotlinc output, probe `pm2`).
            let by_property = matches!(
                delegate_holder(property, properties)?,
                Some(DelegateHolder::Property(_))
            );
            if by_property {
                code.op(op::POP);
            } else {
                code.insn(Insn::Field(
                    op::PUTSTATIC,
                    facade.to_owned(),
                    delegate_field_name(property, properties),
                    pushed,
                ));
            }
            code.free_temporaries(saved);
            continue;
        }
        let Some(initializer) = &property.initializer else {
            continue;
        };
        // A `null` initializer is what the field holds already, and so is a primitive field's `0`,
        // `false` or `0.0`: kotlinc leaves those out (checked with kotlinc 2.4.21 on `Int`, `Boolean`,
        // `Long`, `Double`, `Char`, `Float`, `Short`, `String?`). A boxed `Int?` field stores its `0`.
        let default = match initializer {
            Expr::Const {
                value: kt_front::fir::Constant::Null,
                ..
            } => true,
            Expr::Const { value, .. } => {
                code::descriptor(&property.symbol.ty)?.len() == 1
                    && match value {
                        kt_front::fir::Constant::Boolean(value) => !value,
                        kt_front::fir::Constant::Int(value) => *value == 0,
                        kt_front::fir::Constant::Long(value) => *value == 0,
                        kt_front::fir::Constant::Short(value) => *value == 0,
                        kt_front::fir::Constant::Byte(value) => *value == 0,
                        kt_front::fir::Constant::Char(value) => *value == 0,
                        kt_front::fir::Constant::Double(value) => value.to_bits() == 0,
                        kt_front::fir::Constant::Float(value) => value.to_bits() == 0,
                        _ => false,
                    }
            }
            _ => false,
        };
        if default {
            continue;
        }
        code::mark_field_line(&mut code, initializer);
        code.field_store_line = code::is_inline_call(initializer);
        let descriptor = code::descriptor(&property.symbol.ty)?;
        let saved = code.save_slots();
        code.set_names(&property.locals);
        code.lambda_count = 0;
        // The markers of an initializer are numbered per property (`$byScore$1`, `$byRankOr$1`), not with the
        // method's counter that the initializers before it advanced. Derived from kotlinc output: probe `15u43c3`.
        code.method_markers = 0;
        let function = std::mem::replace(&mut code.function_name, property.symbol.name.clone());
        let copy = code
            .initializer_copy
            .replace(("special".to_owned(), "<clinit>".to_owned()));
        // Its classes are named after the property (`MainKt$x$1`) and enclosed by the facade alone.
        code.class_scope = Some(property.symbol.name.clone());
        code.scope_enclosing = Some(None);
        // An inline call stored in a top-level property is marked with its line again after the
        // expansion's return, as a field of a class is (`code.stored_expansion`).
        code.stored_expansion =
            matches!(initializer, Expr::Call { function, .. } if function.flags.inline);
        let pushed = code::expression(&mut code, facades, initializer);
        code.stored_expansion = false;
        code.class_scope = None;
        code.scope_enclosing = None;
        code.initializer_copy = copy;
        code.function_name = function;
        let mut pushed = pushed?;
        // A primitive stored in a property of a reference type is boxed to its wrapper first, then cast to the
        // declared supertype as below: `val plain: Any? = 5` is `iconst_5; Integer.valueOf; putstatic`, and
        // `val n: Number = 5` adds `checkcast Number`. Derived from kotlinc output (probe `h6`, row 15u35a5aaa).
        if pushed.len() == 1 && descriptor.starts_with('L') {
            pushed = code::box_for(&mut code, &pushed, &property.symbol.ty);
        }
        // A class value stored in a property of a declared supertype is cast to it, as a field of a class or an
        // object is (`class.rs`, `initialize_properties_and_inits`): `val plain: X = object : X { }` is
        // `checkcast X; putstatic plain`. Derived from kotlinc output, probe `15u44e1b` (`MainKt.<clinit>`).
        if pushed.starts_with('L') && descriptor.starts_with('L') && pushed != descriptor {
            code::checkcast_parameter(&mut code, initializer, &pushed, &property.symbol.ty)?;
            pushed = descriptor.clone();
        }
        if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L')) {
            return Err(format!(
                "{}: the initializer does not have the type of the property",
                property.symbol.name
            ));
        }
        code::mark_field_store_line(&mut code, initializer);
        code.insn(Insn::Field(
            op::PUTSTATIC,
            facade.to_owned(),
            property.symbol.name.clone(),
            descriptor,
        ));
        code.free_temporaries(saved);
    }
    // A static initializer that builds `$$delegatedProperties` has no line table (derived from kotlinc output,
    // probe `d1`, as an object's does, fixture `delegprop15r44a1a5`). The array holds the `Delegates` properties
    // and the local user delegates alike (`emit_file_delegated_properties`), so a top-level `by lazy` beside a
    // local user delegate has none either (probe `g`, row 15u35a5aa: kotlinc writes no `line 10: 26` in `<clinit>`).
    if properties.iter().any(listed_delegate) || local_delegates.iter().any(|local| local.user) {
        code.drop_all_lines();
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    if !code.lambdas.is_empty() {
        groups.push((group_line, std::mem::take(&mut code.lambdas)));
    }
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
        groups,
    ))
}

/// The `kotlin.Metadata` annotation of a class file: its kind, its metadata version, and the
/// `d1`/`d2` strings that encode the declarations.
/// The `kotlin.Metadata` of a class kotlinc generates for a default-method implementation (the
/// `$DefaultImpls` of an interface): a synthetic class kind with no data.
pub fn synthetic_metadata_annotation() -> AnnotationNode {
    AnnotationNode {
        descriptor: "Lkotlin/Metadata;".to_owned(),
        values: vec![
            (
                "mv".to_owned(),
                AnnotationValue::Array(
                    METADATA_VERSION
                        .iter()
                        .map(|v| AnnotationValue::Int(*v))
                        .collect(),
                ),
            ),
            ("k".to_owned(), AnnotationValue::Int(SYNTHETIC_CLASS_KIND)),
            (
                "xi".to_owned(),
                AnnotationValue::Int(DEFAULT_IMPLS_EXTRA_FLAGS),
            ),
        ],
    }
}

pub fn metadata_annotation(kind: i32, d1: Vec<String>, d2: Vec<String>) -> AnnotationNode {
    AnnotationNode {
        descriptor: "Lkotlin/Metadata;".to_owned(),
        values: vec![
            (
                "mv".to_owned(),
                AnnotationValue::Array(
                    METADATA_VERSION
                        .iter()
                        .map(|v| AnnotationValue::Int(*v))
                        .collect(),
                ),
            ),
            ("k".to_owned(), AnnotationValue::Int(kind)),
            (
                "xi".to_owned(),
                AnnotationValue::Int(FILE_FACADE_EXTRA_FLAGS),
            ),
            ("d1".to_owned(), strings(d1)),
            ("d2".to_owned(), strings(d2)),
        ],
    }
}

pub(super) fn strings(values: Vec<String>) -> AnnotationValue {
    AnnotationValue::Array(values.into_iter().map(AnnotationValue::String).collect())
}

/// The annotation that kotlinc puts on a reference: `NotNull`, or `Nullable` when it admits `null`.
pub fn nullability(ty: &kt_front::types::Type) -> Option<&'static str> {
    // A Java platform type (`Type::Flexible`) carries no `@NotNull`/`@Nullable` annotation.
    if matches!(ty, kt_front::types::Type::Flexible(..)) {
        return None;
    }
    // An explicitly nullable type parameter (`T?`) is `Nullable`; an unmarked one with a non-null
    // bound is `NotNull`; an unmarked one with a nullable bound has no annotation.
    if let kt_front::types::Type::Param { nullable, .. } = ty {
        if *nullable {
            return Some(NULLABLE);
        }
        return (!code::is_nullable(ty)).then_some(NOT_NULL);
    }
    // A function that returns `Nothing` returns `java.lang.Void`, a non-null reference.
    if code::is_nothing(ty) {
        return Some(NOT_NULL);
    }
    if !code::descriptor(ty).is_ok_and(|d| d.starts_with('L') || d.starts_with('[')) {
        return None;
    }
    Some(if code::is_nullable(ty) {
        NULLABLE
    } else {
        NOT_NULL
    })
}

pub fn annotation(descriptor: &str) -> AnnotationNode {
    AnnotationNode {
        descriptor: descriptor.to_owned(),
        values: Vec::new(),
    }
}

/// A top-level function: its parameters are checked for `null` (`Intrinsics.checkNotNullParameter`)
/// and annotated, its body is lowered, and its metadata signature is returned.
/// The descriptor of a local function that takes values of the code around it: they are its first
/// parameters, before the receiver and the declared ones. A shared local's parameter is its `Ref`
/// cell (row 15r44g3).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDeclarationsLowering.kt:createTransformedValueParameters
pub fn with_local_captures(
    descriptor: &str,
    captures: &[Capture],
    this_class: &str,
) -> Result<String, String> {
    let mut prefix = String::new();
    for capture in captures {
        match capture {
            Capture::Local { ty, shared, .. } => {
                prefix.push_str(&code::captured_descriptor(ty, *shared)?);
            }
            // The `this` of the enclosing member is a parameter of the local function, in the order of
            // its first use with the other captured values (`L<class>;`).
            Capture::This => prefix.push_str(&format!("L{this_class};")),
            Capture::Receiver { .. } => {}
        }
    }
    Ok(format!("({prefix}{}", &descriptor[1..]))
}

/// The type of the `this` of the class `class` that a local function of one of its members captures: the
/// class with its own type parameters as arguments (`Graph<T>`, the `Signature` writes `LGraph<TT;>;`).
pub(super) fn this_capture_type(facades: &Module<'_>, class: &str) -> kt_front::types::Type {
    use kt_front::types::{Type, TypeArg, TypeMeta, Variance};
    let scope = facades.class_type_scope(class);
    let (package, relative) = match class.rfind('/') {
        Some(index) => (class[..index].replace('/', "."), &class[index + 1..]),
        None => (String::new(), class),
    };
    Type::Class {
        id: kt_front::names::ClassId::new(package, relative.replace('$', ".")),
        args: scope
            .iter()
            .map(|(id, _)| {
                TypeArg::Type(
                    Variance::Invariant,
                    Type::Param {
                        id: *id,
                        nullable: false,
                        meta: TypeMeta::default(),
                    },
                )
            })
            .collect(),
        nullable: false,
        extension: false,
        meta: TypeMeta::default(),
    }
}

/// The `$default` method of a top-level function with defaults: it takes the arguments, an `int`
/// mask of the parameters that were left out, and a `null` marker. Each defaulted parameter whose
/// bit is set takes its default value, then the function is called. kotlinc makes it public unless
/// the function is private, and writes no line numbers or local variable names for it.
pub fn default_method<'a>(
    function: &CheckedFunction<'a>,
    facades: &Module<'a>,
    instance: Option<&str>,
) -> Result<Vec<MethodNode>, String> {
    default_method_with(function, facades, instance, None)
}

/// The `$default` method of a function whose own method is `original`: the `$default` of an inline
/// function inlines it (`default_method`).
pub fn default_method_with<'a>(
    function: &CheckedFunction<'a>,
    facades: &Module<'a>,
    instance: Option<&str>,
    original: Option<&MethodNode>,
) -> Result<Vec<MethodNode>, String> {
    let symbol = &function.symbol;
    if !function.body.defaults.iter().any(Option::is_some) {
        return Ok(Vec::new());
    }
    let owner = match (instance, &symbol.owner, symbol.origin) {
        (Some(class), _, _) => class.to_owned(),
        (None, Owner::Package { .. }, Origin::Source { file }) => facades
            .get(file)
            .ok_or_else(|| format!("{}: the file of the function is unknown", symbol.name))?
            .clone(),
        _ => {
            return Err(format!(
                "{}: the file of the function is unknown",
                symbol.name
            ));
        }
    };
    let descriptor = code::function_descriptor(symbol)?;
    let return_descriptor = &descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..];
    let parameters_part = &descriptor[..descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")];
    // A `@JvmStatic` member of an object is static; one of a companion is an instance method of the
    // companion, so its `$default` takes the companion first (kotlinc, measured on `jvm15g9f`).
    let member = instance
        .filter(|class| !(symbol.flags.jvm_static && facades.companion_of(class).is_none()));
    let default_descriptor = match member {
        Some(class) => format!(
            "(L{class};{}I{OBJECT}){return_descriptor}",
            &parameters_part[1..]
        ),
        None => format!("{parameters_part}I{OBJECT}){return_descriptor}"),
    };
    let mut code = Code::default();
    code.set_names(&function.body.locals);
    code.owner = owner.clone();
    code.function_name = symbol.name.clone();
    code.enclosing_method = Some(format!("{}$default", code::method_name(symbol)));
    code.function_descriptor = default_descriptor;
    if let Origin::Source { file } = &symbol.origin {
        code.file = *file;
    }
    let start = code.new_label();
    code.mark(start);
    if let Some(declaration) = symbol.declaration {
        code.line(declaration.line);
    }
    // A member's `$default` method takes the receiver first, as a static method.
    // A static member's `$default` method has no receiver.
    let receiver = match member {
        Some(class) => {
            let slot = code.temporary(&format!("L{class};"));
            code.this_class = Some(class.to_owned());
            code.this_slot = Some(slot);
            Some(slot)
        }
        None => None,
    };
    // An extension's receiver is the first parameter after the instance, and is what `this` reads in the
    // defaults.
    let extension = match &symbol.receiver {
        Some(ty) => {
            let descriptor = code::descriptor(ty)?;
            let slot = code.temporary(&descriptor);
            code.receiver = Some(slot);
            Some((slot, descriptor))
        }
        None => None,
    };
    let mut slots = Vec::new();
    for (value, id) in symbol.params.iter().zip(&function.body.parameters) {
        let parameter_descriptor = code::parameter_descriptor(value)?;
        let slot = code.temporary(&parameter_descriptor);
        code.alias(*id, slot, &parameter_descriptor);
        slots.push((slot, parameter_descriptor));
    }
    let mask = code.temporary("I");
    let marker = code.temporary("Ljava/lang/Object;");
    code.end_parameters();
    if member.is_some() && symbol.modality != kt_front::symbols::Modality::Final {
        let super_call = code.new_label();
        code.load("Ljava/lang/Object;", marker);
        code.insn(Insn::Jump(op::IFNULL, super_call));
        code.insn(Insn::Type(
            op::NEW,
            "java/lang/UnsupportedOperationException".to_owned(),
        ));
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(format!(
            "Super calls with default arguments not supported in this target, function: {}",
            symbol.name
        ))));
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            "java/lang/UnsupportedOperationException".to_owned(),
            "<init>".to_owned(),
            "(Ljava/lang/String;)V".to_owned(),
            false,
        ));
        code.op(op::ATHROW);
        code.mark(super_call);
    }
    let decl_line = symbol.declaration.map(|d| d.line);
    for (index, default) in function.body.defaults.iter().enumerate() {
        let Some(default) = default else {
            continue;
        };
        let (slot, parameter_descriptor) = &slots[index];
        let unchanged = code.new_label();
        code.load("I", mask);
        code.push_int(1 << index);
        code.op(op::IAND);
        code.insn(Insn::Jump(op::IFEQ, unchanged));
        code.line(default.line());
        let non_null = symbol
            .params
            .get(index)
            .is_some_and(|parameter| !code::is_nullable(&parameter.ty));
        let pushed =
            code::default_value(&mut code, facades, default, parameter_descriptor, non_null)?;
        if pushed != *parameter_descriptor
            && !(pushed.starts_with('L') && parameter_descriptor.starts_with('L'))
        {
            return Err(format!(
                "{}: the default of a parameter does not have its type",
                symbol.name
            ));
        }
        if pushed != *parameter_descriptor
            && pushed.starts_with('L')
            && parameter_descriptor.starts_with('L')
            && parameter_descriptor != OBJECT
            && !matches!(
                default,
                Expr::Const {
                    value: kt_front::fir::Constant::Null,
                    ..
                }
            )
            && let Some(target) = parameter_descriptor
                .strip_prefix('L')
                .and_then(|s| s.strip_suffix(';'))
        {
            code.insn(Insn::Type(op::CHECKCAST, target.to_owned()));
        }
        code.store(parameter_descriptor, *slot);
        code.mark(unchanged);
        if let Some(line) = decl_line {
            code.line_mark(line);
        }
    }
    let method_name = code::method_name(symbol);
    // The `$default` method of an inline function has the function's code itself after the defaults, as
    // kotlinc inlines the function into it: its locals as they are, and its parameters named for
    // the `$default` method over the whole method (the receiver `$this$name_u24default`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmDefaultArgumentStubGenerator.kt
    if symbol.flags.inline
        && member.is_none()
        && let Some(CodeNode {
            label_count,
            insns,
            handlers,
            lines,
            locals,
            ..
        }) = original.and_then(|original| original.code.as_ref())
    {
        let prefix_end = code.new_label();
        code.mark(prefix_end);
        let lambdas = std::mem::take(&mut code.lambdas);
        let prefix = code.finish(prefix_end);
        let base = prefix.label_count;
        let shift = |label: usize| label + base;
        let mut all = prefix.insns;
        all.extend(insns.iter().map(|insn| match insn {
            Insn::Label(label) => Insn::Label(shift(*label)),
            Insn::Jump(opcode, target) => Insn::Jump(*opcode, shift(*target)),
            Insn::TableSwitch {
                min,
                max,
                default,
                labels,
            } => Insn::TableSwitch {
                min: *min,
                max: *max,
                default: shift(*default),
                labels: labels.iter().map(|label| shift(*label)).collect(),
            },
            Insn::LookupSwitch {
                default,
                keys,
                labels,
            } => Insn::LookupSwitch {
                default: shift(*default),
                keys: keys.clone(),
                labels: labels.iter().map(|label| shift(*label)).collect(),
            },
            other => other.clone(),
        }));
        // The copy's references to nested classes that only inlined bodies made stay without an
        // `InnerClasses` entry, as the original's do.
        let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for name in insns.iter().flat_map(crate::referenced_names) {
            if name.contains('$') {
                *counts.entry(name).or_default() += 1;
            }
        }
        for (name, count) in counts {
            if facades.inlined_reference_count(&owner, &name) >= count {
                for _ in 0..count {
                    facades.note_inlined_reference(&owner, &name);
                }
            }
        }
        let mut all_lines = prefix.lines;
        all_lines.extend(lines.iter().map(|(label, line)| (shift(*label), *line)));
        let mut all_handlers = prefix.handlers;
        all_handlers.extend(handlers.iter().map(|handler| {
            let mut handler = handler.clone();
            handler.start = shift(handler.start);
            handler.end = shift(handler.end);
            handler.handler = shift(handler.handler);
            handler
        }));
        let first = insns.iter().find_map(|insn| match insn {
            Insn::Label(label) => Some(*label),
            _ => None,
        });
        let parameter_slots = u32::from(extension.is_some()) + slots.len() as u32;
        let all_locals: Vec<LocalVariableNode> = locals
            .iter()
            .map(|local| {
                let mut local = local.clone();
                let parameter =
                    (local.index as u32) < parameter_slots && Some(local.start) == first;
                local.start = if parameter { start } else { shift(local.start) };
                local.end = shift(local.end);
                if parameter && extension.is_some() && local.index == 0 {
                    local.name = format!(
                        "$this${}",
                        format!("{method_name}$default").replace('$', "_u24")
                    );
                }
                local
            })
            .collect();
        let private = symbol.visibility == Visibility::Private;
        let mut methods = vec![MethodNode {
            access: if private {
                op::ACC_STATIC | op::ACC_SYNTHETIC
            } else {
                op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC
            },
            name: format!("{method_name}$default"),
            descriptor: format!("{parameters_part}I{OBJECT}){return_descriptor}"),
            signature: None,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            invisible_parameter_annotations: Vec::new(),
            code: Some(CodeNode {
                inline_refs: Vec::new(),
                slot_overflow: false,
                label_count: base + label_count,
                insns: all,
                handlers: all_handlers,
                lines: all_lines,
                locals: all_locals,
            }),
        }];
        methods.extend(lambdas);
        methods.extend(facades.take_trailing_lambdas(Rc::as_ptr(symbol) as usize));
        return Ok(methods);
    }
    if let Some(receiver) = receiver {
        code.load(&format!("L{owner};"), receiver);
    }
    if let Some((slot, descriptor)) = &extension {
        code.load(descriptor, *slot);
    }
    for (slot, parameter_descriptor) in &slots {
        code.load(parameter_descriptor, *slot);
    }
    // A private member is called with `invokespecial`, as kotlinc calls private members (derived
    // from kotlinc output: `makeRequest$default`).
    match member {
        Some(_) => code.insn(Insn::Method(
            if symbol.visibility == Visibility::Private {
                op::INVOKESPECIAL
            } else {
                op::INVOKEVIRTUAL
            },
            owner.clone(),
            method_name.clone(),
            descriptor.clone(),
            false,
        )),
        None => code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.clone(),
            method_name.clone(),
            descriptor.clone(),
            false,
        )),
    }
    code.return_value(return_descriptor);
    let end = code.new_label();
    code.mark(end);
    let parameters = &descriptor[..descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")];
    let parameters = match member {
        Some(class) => format!("(L{class};{}", &parameters[1..]),
        None => parameters.to_owned(),
    };
    let private = symbol.visibility == Visibility::Private;
    // The lambdas of the default values are methods of the class, after the `$default` method.
    let lambdas = std::mem::take(&mut code.lambdas);
    let mut methods = vec![MethodNode {
        access: if private {
            op::ACC_STATIC | op::ACC_SYNTHETIC
        } else {
            op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC
        },
        name: format!("{method_name}$default"),
        descriptor: format!("{parameters}I{OBJECT}){return_descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }];
    methods.extend(lambdas);
    methods.extend(facades.take_trailing_lambdas(Rc::as_ptr(symbol) as usize));
    Ok(methods)
}
