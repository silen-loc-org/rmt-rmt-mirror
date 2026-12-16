//! The file facade of a source file: the class that holds its top-level functions, with the
//! `main(String[])` entry point kotlinc adds for a `main` function, and `kotlin.Metadata`.

use crate::module::Module;
use kt_asm::annotation::AnnotationValue;
use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{
    AnnotationNode, ClassNode, CodeNode, FieldNode, Insn, LocalVariableNode, MethodNode,
};
use kt_front::check::CheckedFunction;
use kt_front::check::CheckedProperty;
use kt_front::fir::{Capture, Expr, Statement};
use kt_front::symbols::{FunctionSymbol, Modality, Origin, Owner, Visibility};
use kt_metadata::{
    ABSTRACT_MODALITY, DEFAULT_FLAGS, FUNCTION_FLAG_INLINE, FunctionSignature, INFIX_FUNCTION,
    METADATA_VERSION, MetaAnnotation, MetaValue, OPEN_MODALITY, OPERATOR_FUNCTION,
    TypeAliasSignature, ValueParameter, encode_file_facade,
};
use std::rc::Rc;

const LAZY: &str = "Lkotlin/Lazy;";
/// The `ReadWriteProperty` of a top-level `var` delegated to `Delegates.observable` or `vetoable`.
const READ_WRITE: &str = "Lkotlin/properties/ReadWriteProperty;";
const DELEGATED_PROPERTIES: &str = "$$delegatedProperties";
const DELEGATED_PROPERTIES_DESC: &str = "[Lkotlin/reflect/KProperty;";

/// Whether a top-level property's delegate is a `kotlin.properties` interface (`Delegates.observable`,
/// `vetoable`), read through `ReadWriteProperty` and listed in `$$delegatedProperties`.
pub(crate) fn interface_delegate(property: &CheckedProperty<'_>) -> bool {
    property.delegate.is_some()
        && property
            .delegate_accessors
            .as_ref()
            .is_some_and(|accessors| accessors.interface)
}

/// The index of a top-level property in `$$delegatedProperties`: the non-`lazy` delegates in declaration
/// order (derived from kotlinc output, probe `d1`: `total` is 0, `flag` is 1).
fn delegated_index(properties: &[CheckedProperty<'_>], name: &str) -> usize {
    properties
        .iter()
        .filter(|property| interface_delegate(property))
        .position(|property| property.symbol.name == name)
        .unwrap_or(0)
}

use crate::code::{self, Code, Fields};

/// Class file version of Java 8, the default JVM target of kotlinc 2.4.
pub const JAVA_8_MAJOR_VERSION: i32 = 52;
/// `k` of `kotlin.Metadata`: 2 marks a file facade.
const FILE_FACADE_KIND: i32 = 2;
/// `xi` of `kotlin.Metadata` for a plain file facade.
const FILE_FACADE_EXTRA_FLAGS: i32 = 48;
/// `k` of `kotlin.Metadata` for a class.
pub const CLASS_KIND: i32 = 1;
/// The metadata kind of a synthetic class, such as `$DefaultImpls`.
const SYNTHETIC_CLASS_KIND: i32 = 3;
/// The `xi` flags that kotlinc writes into the metadata of `$DefaultImpls`.
const DEFAULT_IMPLS_EXTRA_FLAGS: i32 = 816;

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

/// A `@Deprecated` annotation of a function: the annotation in the class file and in the metadata.
#[derive(Clone)]
pub struct Deprecation {
    pub(crate) class_file: AnnotationNode,
    pub meta: MetaAnnotation,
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
fn alias_annotations_method(alias: &str, deprecation: &Deprecation) -> MethodNode {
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
fn alias_ref(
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
    if local_user && properties.iter().any(interface_delegate) {
        return Err(
            "a file with a top-level `Delegates` property and a local user delegate is not lowered yet (row 15u35a1b)"
                .to_owned(),
        );
    }
    if local_user && local_delegates.iter().any(|local| !local.user) {
        return Err(
            "a file with a local `lazy` delegate and a local user delegate is not lowered yet (row 15u35a1b)"
                .to_owned(),
        );
    }
    if properties.iter().any(interface_delegate) || local_user {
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
            // and a setter that call it with `null` as `thisRef` (derived from kotlinc output, probe `d1`).
            if property.symbol.receiver.is_some() {
                return Err(format!(
                    "{}: a top-level extension `Delegates` property is not lowered yet (row 15r44a1a2d2)",
                    property.symbol.name
                ));
            }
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
            let index = delegated_index(properties, &property.symbol.name);
            members.push((
                key,
                vec![
                    delegated_interface_accessor(facade, property, &descriptor, index, false)?,
                    delegated_interface_accessor(facade, property, &descriptor, index, true)?,
                ],
            ));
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
            fields.push(FieldNode {
                // A `var`'s field is not final.
                access: if lateinit_public {
                    op::ACC_PUBLIC | op::ACC_STATIC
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
                    nullability(&property.symbol.ty)
                        .map(annotation)
                        .into_iter()
                        .collect()
                },
            });
        }
        // A private property has no getter; with a custom setter it has the setter alone, private
        // (kotlinc, fixture `privset15r19k`).
        // A private property with a custom getter has the getter as well (kotlinc, derived from kotlinc output,
        // probe of `private var top = 3 get() = field * 2`).
        if property.symbol.visibility != Visibility::Private
            || computed
            || code::has_custom_getter(&property.symbol)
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
                    None => property_setter(facade, property, &descriptor),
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
    // `h$lambda$0`; derived from kotlinc output, `UriKt`).
    let (mut locals, others): (Vec<_>, Vec<_>) = lambdas
        .into_iter()
        .partition(|method| facades.is_local_function_method(facade, &method.name));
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
            // A private `ReadWriteProperty` delegate keeps its getter and setter, which the metadata lists (probe `rf`).
            let hidden = private && !interface_delegate(property);
            let is_const = code::is_const_property(&property.symbol);
            Ok(kt_metadata::PackagePropertySignature {
                flexible: code::flexible_type_ref(&[], &scope, &property.symbol.ty)?,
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
                type_parameters,
                private,
                // A `private set` of a wider property: the not-default flags and the `value` parameter
                // (kotlinc `DescriptorSerializer.propertyProto`, as for a member, `class.rs`).
                // A `Delegates` `var`'s setter is not the default: its flags are the not-default bit and its visibility
                // (as the class's delegate setter, derived from kotlinc output, probe `d1`).
                setter_flags: if interface_delegate(property) && property.symbol.is_var {
                    0x40 | (crate::class::visibility_bits(property.symbol.visibility) << 1)
                } else {
                    code::setter_flags(&property.symbol)
                },
                // A `var` delegated to a `ReadWriteProperty` writes its setter's parameter `<set-?>`, as the class's
                // setter does (derived from kotlinc output, probe `d1`).
                setter_parameter: if interface_delegate(property) && property.symbol.is_var {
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
                constant: !property.symbol.is_var && has_literal_initializer(property),
                is_const,
                internal: property.symbol.visibility == Visibility::Internal,
                mutable: property.symbol.is_var,
                lateinit: property.symbol.is_lateinit,
                setter: (property.symbol.is_var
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
                } else {
                    0
                },
                delegated: property.delegate.is_some(),
                delegate_descriptor: interface_delegate(property).then(|| READ_WRITE.to_owned()),
                getter: ((!hidden
                    || code::has_custom_getter(&property.symbol)
                    || property.delegate.is_some())
                    && !is_const)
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

/// The static getter of a top-level property that is not private: `getX()` returns the field.
/// The getter (`setter` false) or the setter of a top-level `var` delegated to a `ReadWriteProperty`: the
/// delegate's `getValue` or `setValue` with `null` as `thisRef` and `$$delegatedProperties[index]` as the
/// property (derived from kotlinc output, probe `d1`, `getTotal`, `setTotal`). The value is cast from, or
/// boxed to, `Object` as the class's accessors do (`class::interface_value_cast`).
fn delegated_interface_accessor(
    facade: &str,
    property: &CheckedProperty<'_>,
    descriptor: &str,
    index: usize,
    setter: bool,
) -> Result<MethodNode, String> {
    crate::class::interface_value_cast(&property.symbol.name, descriptor)?;
    let mut code = Code::default();
    code.owner = facade.to_owned();
    let start = code.new_label();
    code.mark(start);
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
    code.insn(Insn::Field(
        op::GETSTATIC,
        facade.to_owned(),
        format!("{}$delegate", property.symbol.name),
        READ_WRITE.to_owned(),
    ));
    code.op(op::ACONST_NULL);
    code.insn(Insn::Field(
        op::GETSTATIC,
        facade.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    if let Some(slot) = slot {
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
    } else {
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
    let end = code.new_label();
    code.mark(end);
    let (name, method_descriptor) = match slot {
        Some(_) => (
            crate::code::setter_name(&property.symbol.name),
            format!("({descriptor})V"),
        ),
        None => (
            crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty),
            format!("(){descriptor}"),
        ),
    };
    let annotation_class = nullability(&property.symbol.ty).filter(|_| !private);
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
        invisible_parameter_annotations: match slot {
            Some(_) => annotation_class
                .map(|class| vec![vec![annotation(class)]])
                .unwrap_or_default(),
            None => Vec::new(),
        },
        code: Some(code.finish(end)),
    })
}

/// The `$$delegatedProperties` array of a file facade's `Delegates` properties, built first in the static
/// initializer: a `MutablePropertyReference0Impl` (flags `1`, a top-level property) for each, in declaration
/// order (derived from kotlinc output, probe `d1`).
fn emit_delegated_properties(
    code: &mut Code<'_>,
    facade: &str,
    properties: &[CheckedProperty<'_>],
) {
    let delegated: Vec<&CheckedProperty<'_>> = properties
        .iter()
        .filter(|property| interface_delegate(property))
        .collect();
    code.push_int(delegated.len() as i32);
    code.insn(Insn::Type(
        op::ANEWARRAY,
        "kotlin/reflect/KProperty".to_owned(),
    ));
    code.insn(Insn::Var(op::ASTORE, 0));
    for (index, property) in delegated.iter().enumerate() {
        let signature = format!(
            "{}(){}",
            crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty),
            code::descriptor(&property.symbol.ty).unwrap_or_default()
        );
        code.insn(Insn::Var(op::ALOAD, 0));
        code.push_int(index as i32);
        code.insn(Insn::Type(
            op::NEW,
            "kotlin/jvm/internal/MutablePropertyReference0Impl".to_owned(),
        ));
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::Class(facade.to_owned())));
        code.insn(Insn::Ldc(Constant::String(property.symbol.name.clone())));
        code.insn(Insn::Ldc(Constant::String(signature)));
        code.push_int(1);
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            "kotlin/jvm/internal/MutablePropertyReference0Impl".to_owned(),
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

/// The `$$delegatedProperties` array of the file's local user delegates, built first in the static initializer:
/// a `PropertyReference0Impl` (a `val`) or `MutablePropertyReference0Impl` (a `var`) for each, in declaration
/// order, flags `1`, named after the local with the signature `<v#N>`, where `N` is the local's index among the
/// file's local delegated properties (derived from kotlinc output, probe `w`: `a` `<v#0>`, `b` `<v#1>`, `c` `<v#2>`).
fn emit_local_delegated_properties(
    code: &mut Code<'_>,
    facade: &str,
    locals: &[kt_front::check::LocalDelegate],
) {
    let users: Vec<(usize, &kt_front::check::LocalDelegate)> = locals
        .iter()
        .enumerate()
        .filter(|(_, local)| local.user)
        .collect();
    code.push_int(users.len() as i32);
    code.insn(Insn::Type(
        op::ANEWARRAY,
        "kotlin/reflect/KProperty".to_owned(),
    ));
    code.insn(Insn::Var(op::ASTORE, 0));
    for (index, (position, local)) in users.iter().enumerate() {
        let class = if local.mutable {
            "kotlin/jvm/internal/MutablePropertyReference0Impl"
        } else {
            "kotlin/jvm/internal/PropertyReference0Impl"
        };
        code.insn(Insn::Var(op::ALOAD, 0));
        code.push_int(index as i32);
        code.insn(Insn::Type(op::NEW, class.to_owned()));
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::Class(facade.to_owned())));
        code.insn(Insn::Ldc(Constant::String(local.name.clone())));
        code.insn(Insn::Ldc(Constant::String(format!("<v#{position}>"))));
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
fn delegated_property_getter<'a>(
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
fn has_literal_initializer(property: &CheckedProperty<'_>) -> bool {
    matches!(
        property.initializer,
        Some(Expr::Const { ref value, .. }) if !matches!(value, kt_front::fir::Constant::Null)
    )
}

/// `public static final void setX(T value)`: a `value` that is not null is checked as `<set-?>`, then
/// stored in the field.
fn property_setter<'a>(
    facade: &str,
    property: &CheckedProperty<'a>,
    descriptor: &str,
) -> MethodNode {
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
    // The store's line follows the check, as kotlinc numbers it.
    code.line(property.line);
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
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
        name: code::setter_name(&property.symbol.name),
        descriptor: format!("({descriptor})V"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: nullability
            .map(|annotation_class| vec![vec![annotation(annotation_class)]])
            .unwrap_or_default(),
        code: Some(code.finish(end)),
    }
}

/// The setter of a top-level `var` written with a block: a static method whose body is the block, with `field`
/// as the file's static field and the parameter in slot 0. A `private set` is `private static` (kotlinc,
/// fixture `topprivsetbody15r19h`), derived from kotlinc output.
fn custom_property_setter<'a>(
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
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations,
        code: Some(code.finish(end)),
    })
}

fn property_getter<'a>(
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
            code.line(property.line);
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
            invisible_annotations: nullability(&property.symbol.ty)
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
fn generic_property_signature(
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
        kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Array" => Err(
            "a top-level property of an array of generic elements is not lowered yet (row 15u35m2a)".to_owned(),
        ),
        kt_front::types::Type::Class { args, .. } if !args.is_empty() => {
            code::supertype_generic(ty, scope, None).map(Some)
        }
        _ if code::scoped_type_parameter(ty, scope).is_some() => {
            code::generic_descriptor(ty, scope).map(Some)
        }
        _ => Ok(None),
    }
}

/// Lambda methods of a declaration, by the declaration's line.
/// The lambdas of each declaration, keyed by its line and then its position in the file's tokens
/// (`order`), which orders the declarations on one line.
type LambdaGroups = Vec<((u32, u32), Vec<MethodNode>)>;

/// The static initializer of the file facade: each property's initializer, in declaration order,
/// stored in its field.
fn property_initializer<'a>(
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
    if properties.iter().any(interface_delegate) {
        emit_delegated_properties(&mut code, facade, properties);
    }
    if local_delegates.iter().any(|local| local.user) {
        emit_local_delegated_properties(&mut code, facade, local_delegates);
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
            let pushed = code::expression(&mut code, facades, delegate);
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
            if pushed != LAZY && !(pushed == READ_WRITE && interface_delegate(property)) {
                return Err(format!(
                    "{}: the delegate does not have the type of the delegate field",
                    property.symbol.name
                ));
            }
            code.insn(Insn::Field(
                op::PUTSTATIC,
                facade.to_owned(),
                format!("{}$delegate", property.symbol.name),
                pushed,
            ));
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
    // probe `d1`, as an object's does, fixture `delegprop15r44a1a5`).
    if properties.iter().any(interface_delegate) {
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

fn strings(values: Vec<String>) -> AnnotationValue {
    AnnotationValue::Array(values.into_iter().map(AnnotationValue::String).collect())
}

const OBJECT: &str = "Ljava/lang/Object;";
const NOT_NULL: &str = "Lorg/jetbrains/annotations/NotNull;";
const NULLABLE: &str = "Lorg/jetbrains/annotations/Nullable;";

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
fn this_capture_type(facades: &Module<'_>, class: &str) -> kt_front::types::Type {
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

/// The static `$default` method of an interface's member with defaults: it throws for a call of
/// `$default` with a marker (a super call), computes the defaults the mask asks for, and calls the
/// member through the interface.
pub fn interface_default_method<'a>(
    interface: &str,
    function: &CheckedFunction<'a>,
    facades: &Module<'a>,
) -> Result<Option<MethodNode>, String> {
    let symbol = &function.symbol;
    if !function.body.defaults.iter().any(Option::is_some) {
        return Ok(None);
    }
    let descriptor = code::function_descriptor(symbol)?;
    let return_descriptor = &descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..];
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    if let Some(declaration) = symbol.declaration {
        code.line(declaration.line);
    }
    let receiver = code.temporary(&format!("L{interface};"));
    let mut slots = Vec::new();
    for value in &symbol.params {
        let parameter_descriptor = code::parameter_descriptor(value)?;
        let slot = code.temporary(&parameter_descriptor);
        slots.push((slot, parameter_descriptor));
    }
    let mask = code.temporary("I");
    let marker = code.temporary(OBJECT);
    code.end_parameters();
    let super_call = code.new_label();
    code.load(OBJECT, marker);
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
    code.load(&format!("L{interface};"), receiver);
    for (slot, parameter_descriptor) in &slots {
        code.load(parameter_descriptor, *slot);
    }
    let method_name = code::method_name(symbol);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        interface.to_owned(),
        method_name.clone(),
        descriptor.clone(),
        true,
    ));
    code.return_value(return_descriptor);
    let end = code.new_label();
    code.mark(end);
    let parameters = &descriptor[..descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")];
    Ok(Some(MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC,
        name: format!("{method_name}$default"),
        descriptor: format!(
            "(L{interface};{}I{OBJECT}){return_descriptor}",
            &parameters[1..]
        ),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }))
}

/// The `@JvmOverloads` methods of a function with defaults, as kotlinc's
/// `JvmOverloadsAnnotationLowering` adds them to the end of the class: for `i` from the count of
/// defaulted parameters down to 0, the overload keeps the parameters without a default and the
/// first `i` defaulted ones, checks them, and calls the `$default` method with placeholders and the
/// mask of the others. It copies the annotations of the function (and so its `@JvmStatic`), its
/// parameter annotations and its generic `Signature`, without line numbers.
///
/// `instance` is the class of a member (`None` for a top-level function of the facade `owner`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmOverloadsAnnotationLowering.kt:generateWrappers
pub fn overload_methods<'a>(
    function: &CheckedFunction<'a>,
    facades: &Module<'a>,
    instance: Option<&str>,
    owner: &str,
    original: &MethodNode,
) -> Result<Vec<MethodNode>, String> {
    let symbol = &function.symbol;
    if !symbol.flags.jvm_overloads || !function.body.defaults.iter().any(Option::is_some) {
        return Ok(Vec::new());
    }
    // A `@JvmStatic` member of an object is static; one of a companion is an instance method.
    let member = instance
        .filter(|class| !(symbol.flags.jvm_static && facades.companion_of(class).is_none()));
    let descriptor = code::function_descriptor(symbol)?;
    let close = descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis");
    let return_descriptor = descriptor[close + 1..].to_owned();
    let parameters = &descriptor[1..close];
    let defaulted: Vec<usize> = function
        .body
        .defaults
        .iter()
        .enumerate()
        .filter_map(|(index, default)| default.as_ref().map(|_| index))
        .collect();
    let signature_parts = original
        .signature
        .as_deref()
        .map(split_method_signature)
        .transpose()?;
    let receiver_offset = usize::from(symbol.receiver.is_some());
    let method_name = code::method_name(symbol);
    let mut methods = Vec::new();
    for keep in (0..defaulted.len()).rev() {
        let omitted = &defaulted[keep..];
        let kept: Vec<usize> = (0..symbol.params.len())
            .filter(|index| !omitted.contains(index))
            .collect();
        let mut code = Code::default();
        let start = code.new_label();
        code.mark(start);
        if let Some(class) = member {
            code.this_local(class, start);
        }
        let mut checks = Vec::new();
        let mut kept_descriptor = String::new();
        let receiver = match &symbol.receiver {
            Some(ty) => {
                let receiver_descriptor = code::descriptor(ty)?;
                let slot = code.anonymous_parameter(
                    &format!("$this${}", symbol.name),
                    &receiver_descriptor,
                    start,
                );
                kept_descriptor.push_str(&receiver_descriptor);
                // A non-null `kotlin.Result` receiver is not checked either, as its parameter is not (derived from
                // kotlinc output, probe p4: `keep(Object)` has `@NotNull` and no `checkNotNullParameter`).
                if nullability(ty) == Some(NOT_NULL) && !unboxed_result(ty) {
                    checks.push((slot, "<this>".to_owned()));
                }
                Some((slot, receiver_descriptor))
            }
            None => None,
        };
        let mut slots = Vec::new();
        for &index in &kept {
            let value = &symbol.params[index];
            let parameter_descriptor = code::parameter_descriptor(value)?;
            let slot = code.anonymous_parameter(&value.name, &parameter_descriptor, start);
            kept_descriptor.push_str(&parameter_descriptor);
            // A non-null `kotlin.Result` parameter is checked by no `Intrinsics` call (its underlying type is `Any?`),
            // though it keeps its `@NotNull` (derived from kotlinc output, probe `h1`).
            if nullability(&value.ty) == Some(NOT_NULL) && !unboxed_result(&value.ty) {
                checks.push((slot, value.name.clone()));
            }
            slots.push((index, slot, parameter_descriptor));
        }
        if symbol.visibility != Visibility::Private {
            for (slot, name) in &checks {
                code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
                code.insn(Insn::Ldc(Constant::String(name.clone())));
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNullParameter".to_owned(),
                    "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                    false,
                ));
            }
        }
        let mut call_descriptor = String::from("(");
        if let Some(class) = member {
            code.insn(Insn::Var(op::ALOAD, 0));
            call_descriptor.push_str(&format!("L{class};"));
        }
        if let Some((slot, receiver_descriptor)) = &receiver {
            code.load(receiver_descriptor, *slot);
        }
        for (index, value) in symbol.params.iter().enumerate() {
            match slots.iter().find(|(kept_index, _, _)| *kept_index == index) {
                Some((_, slot, parameter_descriptor)) => code.load(parameter_descriptor, *slot),
                None => code::placeholder(&mut code, &code::parameter_descriptor(value)?)?,
            }
        }
        let mask: u32 = omitted.iter().map(|index| 1 << index).sum();
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        call_descriptor.push_str(parameters);
        call_descriptor.push_str(&format!("I{OBJECT}){return_descriptor}"));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.to_owned(),
            format!("{method_name}$default"),
            call_descriptor,
            false,
        ));
        code.return_value(&return_descriptor);
        let end = code.new_label();
        code.mark(end);
        let visibility = original.access & (op::ACC_PUBLIC | op::ACC_PRIVATE | op::ACC_PROTECTED);
        let is_static = member.is_none();
        let access = visibility | op::ACC_FINAL | if is_static { op::ACC_STATIC } else { 0 };
        let signature = signature_parts.as_ref().map(|(head, types, tail)| {
            let mut text = head.clone();
            if receiver_offset == 1 {
                text.push_str(&types[0]);
            }
            for &index in &kept {
                text.push_str(&types[index + receiver_offset]);
            }
            text.push_str(tail);
            text
        });
        let parameter_annotations = if original.invisible_parameter_annotations.is_empty() {
            Vec::new()
        } else {
            (0..receiver_offset)
                .chain(kept.iter().map(|index| index + receiver_offset))
                .map(|index| {
                    original
                        .invisible_parameter_annotations
                        .get(index)
                        .cloned()
                        .unwrap_or_default()
                })
                .collect()
        };
        methods.push(MethodNode {
            access,
            name: method_name.clone(),
            descriptor: format!("({kept_descriptor}){return_descriptor}"),
            signature,
            exceptions: original.exceptions.clone(),
            visible_annotations: original.visible_annotations.clone(),
            invisible_annotations: original.invisible_annotations.clone(),
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            invisible_parameter_annotations: parameter_annotations,
            code: Some(code.finish(end)),
        });
    }
    Ok(methods)
}

/// Whether a value class type is passed unboxed on the JVM, so that the method's descriptor differs
/// from the one the metadata reads off the Kotlin signature, where a value class is its own class
/// (`Duration?` is `Lkotlin/time/Duration;` in both: only the mangled name is written).
// (derived from kotlinc output: `fun String.ttl(d: Duration?)` writes the name alone)
fn unboxed_value(ty: &kt_front::types::Type) -> bool {
    match ty {
        kt_front::types::Type::Class { id, .. } if crate::mangle::is_value(ty) => {
            code::descriptor(ty).is_ok_and(|d| d != format!("L{};", id.internal_name()))
        }
        _ => false,
    }
}

/// Splits a method `Signature` into its head (type parameters and `(`), its parameter types and its
/// tail (`)` and the result).
pub(crate) fn split_method_signature(
    signature: &str,
) -> Result<(String, Vec<String>, String), String> {
    let open = signature
        .find('(')
        .ok_or_else(|| format!("{signature}: a method signature is expected"))?;
    let bytes = signature.as_bytes();
    let mut types = Vec::new();
    let mut index = open + 1;
    while bytes.get(index) != Some(&b')') {
        let start = index;
        index = signature_type_end(bytes, index)
            .ok_or_else(|| format!("{signature}: a malformed signature"))?;
        types.push(signature[start..index].to_owned());
    }
    Ok((
        signature[..=open].to_owned(),
        types,
        signature[index..].to_owned(),
    ))
}

/// The end of the signature type that starts at `index`.
fn signature_type_end(bytes: &[u8], mut index: usize) -> Option<usize> {
    while *bytes.get(index)? == b'[' {
        index += 1;
    }
    match *bytes.get(index)? {
        b'L' | b'T' => {
            let mut depth = 0;
            loop {
                match *bytes.get(index)? {
                    b'<' => depth += 1,
                    b'>' => depth -= 1,
                    b';' if depth == 0 => return Some(index + 1),
                    _ => {}
                }
                index += 1;
            }
        }
        _ => Some(index + 1),
    }
}

/// The `$default` method of `DefaultImpls`: it passes its arguments on to the interface's
/// `$default` method.
pub fn default_impls_forwarder<'a>(
    interface: &str,
    function: &CheckedFunction<'a>,
) -> Result<Option<MethodNode>, String> {
    let symbol = &function.symbol;
    if !function.body.defaults.iter().any(Option::is_some) {
        return Ok(None);
    }
    let descriptor = code::function_descriptor(symbol)?;
    let return_descriptor = &descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..];
    let parameters = &descriptor[..descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")];
    let forwarded = format!(
        "(L{interface};{}I{OBJECT}){return_descriptor}",
        &parameters[1..]
    );
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    if let Some(declaration) = symbol.declaration {
        code.line(declaration.line);
    }
    let mut slot = 0;
    let mut loads = Vec::new();
    loads.push((format!("L{interface};"), slot));
    slot += 1;
    for value in &symbol.params {
        let parameter_descriptor = code::parameter_descriptor(value)?;
        loads.push((parameter_descriptor.clone(), slot));
        slot += if matches!(parameter_descriptor.as_str(), "J" | "D") {
            2
        } else {
            1
        };
    }
    loads.push(("I".to_owned(), slot));
    loads.push((OBJECT.to_owned(), slot + 1));
    for (descriptor, slot) in &loads {
        code.load(descriptor, *slot);
    }
    let method_name = code::method_name(symbol);
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        interface.to_owned(),
        format!("{method_name}$default"),
        forwarded.clone(),
        true,
    ));
    if let Some(declaration) = symbol.declaration
        && declaration.end_line > declaration.line
    {
        code.line(declaration.end_line);
    }
    code.return_value(return_descriptor);
    let end = code.new_label();
    code.mark(end);
    Ok(Some(MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC,
        name: format!("{method_name}$default"),
        descriptor: forwarded,
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }))
}

/// The `Signature` attribute of a function whose parameters or return type have type arguments,
/// such as `(Ljava/util/List<Ljava/lang/String;>;)Ljava/util/List<Ljava/lang/String;>;`.
/// Whether a type has `Nothing` as one of its type arguments, at any depth.
fn mentions_nothing_argument(ty: &kt_front::types::Type) -> bool {
    match ty {
        kt_front::types::Type::Class { args, .. } => args.iter().any(|argument| match argument {
            kt_front::types::TypeArg::Type(_, argument) => {
                code::is_nothing(argument) || mentions_nothing_argument(argument)
            }
            kt_front::types::TypeArg::Star => false,
        }),
        _ => false,
    }
}

/// Whether a type is a non-null `kotlin.Result`, which is passed unboxed as its `Object`.
fn unboxed_result(ty: &kt_front::types::Type) -> bool {
    matches!(ty, kt_front::types::Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Result")
}

/// A parameter, receiver or return type of a signature: a non-null `Result` is its `Object`.
fn top_level_signature<'a>(
    scope: &[(kt_front::types::TypeParamId, String)],
    ty: &kt_front::types::Type,
    parameter: bool,
    module: &Module<'a>,
) -> Result<String, String> {
    if unboxed_result(ty) {
        return Ok("Ljava/lang/Object;".to_owned());
    }
    generic_type(scope, ty, parameter, module)
}

fn generic_signature<'a>(
    symbol: &FunctionSymbol<'a>,
    names: &[(kt_front::types::TypeParamId, String)],
    scope: &[(kt_front::types::TypeParamId, String)],
    captured: &[(kt_front::types::Type, bool)],
    module: &Module<'a>,
    boxed_result: bool,
) -> Result<Option<String>, String> {
    // A non-null `kotlin.Result` is passed as its underlying `Object`, so its type arguments are not in
    // the signature (derived from kotlinc output: `fun h(): Result<Int>` has no `Signature`).
    let generic = |ty: &kt_front::types::Type| {
        !unboxed_result(ty)
            && (code::has_type_arguments(ty) || code::scoped_type_parameter(ty, scope).is_some())
    };
    // A shared local's `Ref$ObjectRef<T>` cell has a type argument; `Ref$IntRef` has none (row 15r44g3).
    let captured_generic = |(ty, shared): &(kt_front::types::Type, bool)| {
        if *shared {
            code::shared_signature(ty, None).is_ok_and(|signature| signature.is_some())
        } else {
            generic(ty)
        }
    };
    // A `vararg` is generic when its element type is generic (`vararg formData: Pair<String, String?>`).
    let generic_parameter = |value: &kt_front::symbols::ValueParam| match &value.vararg_element {
        Some(element) => generic(element),
        None => generic(&value.ty),
    };
    // The values a local function captures are its leading parameters, and make it generic like its
    // own parameters (`f$check` captures a `(String) -> Boolean`).
    if names.is_empty()
        && !symbol.params.iter().any(generic_parameter)
        && !captured.iter().any(captured_generic)
        && !symbol.receiver.as_ref().is_some_and(generic)
        && !generic(&symbol.return_type)
    {
        return Ok(None);
    }
    // A result with `Nothing` as a type argument (`BD<String, Nothing>`) has no `Signature`, as kotlinc writes it.
    if names.is_empty() && mentions_nothing_argument(&symbol.return_type) {
        return Ok(None);
    }
    let mut text = String::new();
    if !names.is_empty() {
        text.push('<');
        for (id, name) in names {
            text.push_str(&type_parameter_signature(
                name,
                &module.type_param_bounds(*id),
                scope,
                module,
            )?);
        }
        text.push('>');
    }
    text.push('(');
    for (ty, shared) in captured {
        if *shared {
            let value = generic_type(scope, ty, true, module)?;
            match code::shared_signature(ty, Some(value))? {
                Some(signature) => text.push_str(&signature),
                None => text.push_str(&code::captured_descriptor(ty, true)?),
            }
        } else {
            text.push_str(&generic_type(scope, ty, true, module)?);
        }
    }
    if let Some(receiver) = &symbol.receiver {
        text.push_str(&top_level_signature(scope, receiver, true, module)?);
    }
    for value in &symbol.params {
        text.push_str(&match &value.vararg_element {
            Some(element) if generic(element) => {
                format!("[{}", generic_type(scope, element, true, module)?)
            }
            Some(_) => code::parameter_descriptor(value)?,
            None => top_level_signature(scope, &value.ty, true, module)?,
        });
    }
    text.push(')');
    // An override of a generic member returns the wrapper of its primitive result, and its `Signature` says so too
    // (derived from kotlinc output, probe `t7`: `apply(Pair<Int, Int>)Ljava/lang/Integer;` with the signature
    // `(Lkotlin/Pair<...>;)Ljava/lang/Integer;`).
    let result = top_level_signature(scope, &symbol.return_type, false, module)?;
    text.push_str(&if boxed_result {
        crate::lambda::boxed(&result)
    } else {
        result
    });
    Ok(Some(text))
}

/// A JVM annotation of a function declaration that the backend writes itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum JvmAnnotation {
    Static,
    Overloads,
    Name,
}

/// The JVM annotations of a function in the order of its declaration, as kotlinc copies a
/// declaration's annotations into the class file and the metadata (`@JvmStatic @JvmName
/// @JvmOverloads` keeps that order).
pub(crate) fn jvm_annotation_order(symbol: &FunctionSymbol<'_>) -> Vec<JvmAnnotation> {
    let flagged = |kind: JvmAnnotation| match kind {
        JvmAnnotation::Static => symbol.flags.jvm_static,
        JvmAnnotation::Overloads => symbol.flags.jvm_overloads,
        JvmAnnotation::Name => symbol.jvm_name.is_some(),
    };
    let mut order = Vec::new();
    if let Some(declaration) = symbol.declaration {
        for annotation in &declaration.modifiers.annotations {
            if annotation.target.is_some() {
                continue;
            }
            let kind = match annotation.simple_name() {
                Some("JvmStatic") => JvmAnnotation::Static,
                Some("JvmOverloads") => JvmAnnotation::Overloads,
                Some("JvmName") => JvmAnnotation::Name,
                _ => continue,
            };
            if flagged(kind) && !order.contains(&kind) {
                order.push(kind);
            }
        }
    }
    for kind in [
        JvmAnnotation::Static,
        JvmAnnotation::Overloads,
        JvmAnnotation::Name,
    ] {
        if flagged(kind) && !order.contains(&kind) {
            order.push(kind);
        }
    }
    order
}

/// A type in a `Signature`: a type parameter of the function is `T<name>;`, else its generic form.
fn generic_type(
    scope: &[(kt_front::types::TypeParamId, String)],
    ty: &kt_front::types::Type,
    parameter: bool,
    module: &Module<'_>,
) -> Result<String, String> {
    if parameter {
        code::parameter_generic_descriptor(ty, scope, module)
    } else {
        code::return_generic_descriptor(ty, scope, module)
    }
}

/// Whether the metadata writes the JVM method descriptor of a function: when a parameter or the
/// return type is a type parameter (its erasure is not in the Kotlin type), or an array.
fn erases_type_parameter(
    symbol: &FunctionSymbol<'_>,
    scope: &[(kt_front::types::TypeParamId, String)],
) -> bool {
    let array = |ty: &kt_front::types::Type| matches!(ty, kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Array");
    // The `Array<out Int>` of a primitive `vararg` is an `IntArray` on the JVM, which needs no signature.
    let primitive_vararg = |value: &kt_front::symbols::ValueParam| {
        value
            .vararg_element
            .as_ref()
            .is_some_and(|element| code::descriptor(element).is_ok_and(|d| d.len() == 1))
    };
    // A platform type's class is its lower bound's (kotlinc's `classId` of a flexible type).
    // Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:requiresFunctionSignature
    let lower = |ty: &kt_front::types::Type| match ty {
        kt_front::types::Type::Flexible(lower, _) => lower.as_ref().clone(),
        other => other.clone(),
    };
    let return_type = lower(&symbol.return_type);
    // A non-null `Result` is its `Object` on the JVM, which the Kotlin type does not say (derived from kotlinc
    // output, probe `h1`: `g(r: Result<Int>)` has the signature `(Ljava/lang/Object;)I` in the metadata).
    code::scoped_type_parameter(&return_type, scope).is_some()
        || array(&return_type)
        || unboxed_result(&return_type)
        || symbol.receiver.as_ref().is_some_and(|receiver| {
            code::scoped_type_parameter(receiver, scope).is_some() || array(receiver)
        })
        || symbol.params.iter().any(|value| {
            code::scoped_type_parameter(&value.ty, scope).is_some()
                || (array(&value.ty) && !primitive_vararg(value))
                || unboxed_result(&value.ty)
        })
}

/// The reference that the metadata makes to a type parameter: a parameter of the class by its
/// index, or a parameter of the function by its name.
fn type_parameter_name(
    class_scope: &[(kt_front::types::TypeParamId, String)],
    scope: &[(kt_front::types::TypeParamId, String)],
    ty: &kt_front::types::Type,
) -> Option<kt_metadata::TypeParamRef> {
    code::type_parameter_reference(class_scope, scope, ty)
}

/// The names of the type parameters of a function, which must be unbounded: a bound is not
/// lowered yet.
/// The type parameters of the enclosing class (or function) that a local function's signature mentions,
/// in the order the signature first names them: its captured values, its receiver, its parameters, its
/// result. Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDeclarationsLowering.kt:createTransformedSimpleFunction
/// (`closure.capturedTypeParameters` copied into the lifted function). The order and the body-only
/// mentions are derived from kotlinc output (probes `p7`, `p12`, `p13`): `f$two(A, Int)` takes `<A>` only,
/// and `f$r(B)` whose body names `A` takes `<B, A>`. A mention in the body alone, or through a called
/// local, is not counted yet (rows 15u42a3a1, 15u42a3a2).
fn mentioned_class_params(
    class_scope: &[(kt_front::types::TypeParamId, String)],
    symbol: &FunctionSymbol<'_>,
    captures: &[Capture],
) -> Vec<(kt_front::types::TypeParamId, String)> {
    use kt_front::types::{Type, TypeArg};
    fn walk(
        ty: &Type,
        scope: &[(kt_front::types::TypeParamId, String)],
        out: &mut Vec<(kt_front::types::TypeParamId, String)>,
    ) {
        match ty {
            Type::Param { id, .. } => {
                if let Some(entry) = scope.iter().find(|(param, _)| param == id)
                    && !out.iter().any(|(param, _)| param == id)
                {
                    out.push(entry.clone());
                }
            }
            Type::Class { args, meta, .. } => {
                for arg in args.iter().chain(meta.outer_args()) {
                    if let TypeArg::Type(_, inner) = arg {
                        walk(inner, scope, out);
                    }
                }
            }
            Type::Flexible(lower, upper) => {
                walk(lower, scope, out);
                walk(upper, scope, out);
            }
            Type::Error => {}
        }
    }
    let mut out = Vec::new();
    for capture in captures {
        if let Capture::Local { ty, .. } = capture {
            walk(ty, class_scope, &mut out);
        }
    }
    if let Some(receiver) = &symbol.receiver {
        walk(receiver, class_scope, &mut out);
    }
    for value in &symbol.params {
        match &value.vararg_element {
            Some(element) => walk(element, class_scope, &mut out),
            None => walk(&value.ty, class_scope, &mut out),
        }
    }
    walk(&symbol.return_type, class_scope, &mut out);
    out
}

fn type_parameter_names<'a>(symbol: &FunctionSymbol<'a>) -> Result<Vec<String>, String> {
    if symbol.type_params.is_empty() {
        return Ok(Vec::new());
    }
    let declaration = symbol
        .declaration
        .ok_or_else(|| format!("{}: a generic function needs its declaration", symbol.name))?;
    if declaration.type_parameters.len() != symbol.type_params.len() {
        return Err(format!(
            "{}: the type parameters do not match the declaration",
            symbol.name
        ));
    }
    Ok(declaration
        .type_parameters
        .iter()
        .map(|parameter| parameter.name.clone())
        .collect())
}

/// The type parameters of a property by id and name.
type PropertyScope = Vec<(kt_front::types::TypeParamId, String)>;

/// The names of a property's own type parameters with their ids, the scope that its types refer to them
/// by (`<T>` of `val <T> List<T>.middle`).
fn property_scope<'a>(
    symbol: &kt_front::symbols::PropertySymbol<'a>,
) -> Result<(Vec<String>, PropertyScope), String> {
    let names = property_type_parameter_names(symbol)?;
    let scope = symbol
        .type_params
        .iter()
        .copied()
        .zip(names.iter().cloned())
        .collect();
    Ok((names, scope))
}

/// The names of a property's own type parameters, in declaration order (`<T>` of `val <T> List<T>.middle`).
fn property_type_parameter_names<'a>(
    symbol: &kt_front::symbols::PropertySymbol<'a>,
) -> Result<Vec<String>, String> {
    if symbol.type_params.is_empty() {
        return Ok(Vec::new());
    }
    let declaration = symbol
        .declaration
        .ok_or_else(|| format!("{}: a generic property needs its declaration", symbol.name))?;
    if declaration.type_parameters.len() != symbol.type_params.len() {
        return Err(format!(
            "{}: the type parameters do not match the declaration",
            symbol.name
        ));
    }
    Ok(declaration
        .type_parameters
        .iter()
        .map(|parameter| parameter.name.clone())
        .collect())
}

/// Whether a bound is `Any` (or `Any?`), which kotlinc leaves out of the metadata and writes as
/// `Ljava/lang/Object;` in a `Signature`.
fn is_any_bound(bound: &kt_front::types::Type) -> bool {
    matches!(bound, kt_front::types::Type::Class { id, .. } if id.internal_name() == "kotlin/Any")
}

/// A type parameter in a `Signature`: the name, `:` and the first bound that is a class (neither an
/// interface nor a type parameter; `Any` is `Ljava/lang/Object;`), then `:` and each interface or
/// type-parameter bound in declaration order. Without a class bound the class bound is empty
/// (`T::LI;`); without any bound it is `Ljava/lang/Object;`.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/state/KotlinTypeMapper.kt:writeFormalTypeParameter
pub(crate) fn type_parameter_signature(
    name: &str,
    bounds: &[kt_front::types::Type],
    scope: &[(kt_front::types::TypeParamId, String)],
    module: &Module<'_>,
) -> Result<String, String> {
    if bounds.is_empty() {
        return Ok(format!("{name}:Ljava/lang/Object;"));
    }
    let interface = |bound: &kt_front::types::Type| {
        matches!(bound, kt_front::types::Type::Class { id, .. } if module.is_interface(&id.internal_name()))
            || matches!(bound, kt_front::types::Type::Param { .. })
    };
    let mut signature = format!("{name}:");
    if let Some(class) = bounds.iter().find(|bound| !interface(bound)) {
        if is_any_bound(class) {
            signature.push_str("Ljava/lang/Object;");
        } else {
            signature.push_str(&code::generic_argument_descriptor(class, scope, module)?);
        }
    }
    for bound in bounds.iter().filter(|bound| interface(bound)) {
        signature.push(':');
        signature.push_str(&code::generic_argument_descriptor(bound, scope, module)?);
    }
    Ok(signature)
}

/// Whether a bound is the implicit default `Any?`, which kotlinc omits from metadata upper bounds.
/// An explicit non-null `: Any` bound is written in metadata.
fn is_default_any_bound(bound: &kt_front::types::Type) -> bool {
    matches!(
        bound,
        kt_front::types::Type::Class {
            id,
            nullable: true,
            ..
        } if id.internal_name() == "kotlin/Any"
    )
}

/// The upper bounds of a type parameter as the metadata writes them, without the default `Any?`.
pub(crate) fn metadata_bounds(
    bounds: &[kt_front::types::Type],
    class_scope: &[(kt_front::types::TypeParamId, String)],
    scope: &[(kt_front::types::TypeParamId, String)],
    written: bool,
) -> Result<Vec<kt_metadata::TypeSignature>, String> {
    bounds
        .iter()
        .filter(|bound| written || !is_default_any_bound(bound))
        .map(|bound| code::type_signature_ref(class_scope, scope, bound))
        .collect()
}

/// A function's method, the lambda methods made by its body (which the class lists after its
/// entry point), and its metadata signature.
pub fn lower_function<'a>(
    function: &CheckedFunction<'a>,
    facades: &Module<'a>,
    instance: Option<&str>,
    fields: &Fields,
) -> Result<(MethodNode, Vec<MethodNode>, FunctionSignature), String> {
    let symbol = &function.symbol;
    facades.note_generated(symbol);
    let _function = facades.enter_function(symbol);
    let deprecation = deprecation(symbol)?;
    let names = type_parameter_names(symbol)?;
    let mut scope = fields.type_params.clone();
    scope.extend(
        symbol
            .type_params
            .iter()
            .copied()
            .zip(names.iter().cloned()),
    );
    // A local function that takes its member's `this` has the class's type parameters as its own: kotlinc
    // copies all of them, in declaration order (`<A, B>` for `Pair2<A, B>`, probe `lf3`). A local with
    // type parameters of its own is refused (not measured).
    let takes_this = fields
        .local_captures
        .iter()
        .any(|capture| matches!(capture, Capture::This));
    let implicit: Vec<(kt_front::types::TypeParamId, String)> = match fields.local_this.as_deref() {
        Some(class) if takes_this => {
            if !symbol.type_params.is_empty() {
                return Err(format!(
                    "{}: a local function with type parameters that takes `this` is not lowered yet",
                    symbol.name
                ));
            }
            facades.class_type_scope(class)
        }
        // A local function without type parameters of its own takes the class's type parameters that its
        // signature mentions, as its own (`inOrder$walk` takes `<T>` for `T` in its captured `ArrayList<T>`).
        // A local of a top-level generic function takes the function's type parameters the same way
        // (its scope is `fields.type_params`, probe `p5`).
        _ if fields.local_name.is_some() && symbol.type_params.is_empty() => {
            let scope = match fields.local_this.as_deref() {
                Some(class) => facades.class_type_scope(class),
                None => fields.type_params.clone(),
            };
            mentioned_class_params(&scope, symbol, &fields.local_captures)
        }
        _ => Vec::new(),
    };
    scope.extend(implicit.iter().cloned());
    let declared: Vec<(kt_front::types::TypeParamId, String)> = symbol
        .type_params
        .iter()
        .copied()
        .zip(names.iter().cloned())
        .collect();
    let type_params = if implicit.is_empty() {
        declared
    } else {
        implicit
    };

    let descriptor = with_local_captures(
        &code::function_descriptor(symbol)?,
        &fields.local_captures,
        fields.local_this.as_deref().unwrap_or_default(),
    )?;
    // A member of a value class is static, and its `this` is its first parameter, of the underlying
    // descriptor (derived from kotlinc output: `Flags.has-impl(II)Z`, `Cents.plus-Xx5qc34(JJ)J`).
    let descriptor = match &fields.value_underlying {
        Some(underlying) => format!("({underlying}{}", &descriptor[1..]),
        None => descriptor,
    };
    // The result of an override of a generic member is boxed when it is a primitive.
    let returned = descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned();
    let boxed_result = fields.boxed_return && crate::lambda::boxed(&returned) != returned;
    let descriptor = if boxed_result {
        let close = descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis");
        format!(
            "{}{}",
            &descriptor[..=close],
            crate::lambda::boxed(&descriptor[close + 1..])
        )
    } else {
        descriptor
    };
    // A `@JvmStatic` member of a class is a static method of it, without a receiver.
    // A `@JvmStatic` member of a companion is an instance method of the companion; the outer class has
    // its static method.
    let is_static = fields.value_underlying.is_some()
        || (instance.is_some_and(|class| facades.companion_of(class).is_none())
            && symbol.flags.jvm_static);
    let open = instance.is_some() && !is_static && symbol.modality == Modality::Open;
    let effective_visibility = if fields.protected_override {
        Visibility::Protected
    } else {
        symbol.visibility
    };
    let private = effective_visibility == Visibility::Private || fields.local_name.is_some();
    let abstract_member = instance.is_some() && !is_static && symbol.modality == Modality::Abstract;
    let return_descriptor = &descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..];

    // A local function of a function is a private static method of the file's facade, or of the
    // class of a member, named after the function and its own name (`f$g`), lowered before the body,
    // which calls it.
    let mut local_methods = Vec::new();
    let mut local_lambdas = Vec::new();
    if let Origin::Source { file } = &symbol.origin
        && let Some(Expr::Block { statements, .. }) = &function.body.body
    {
        for statement in statements {
            let Statement::Function {
                function: local,
                body,
                captures,
                ..
            } = statement
            else {
                continue;
            };
            let Owner::Local(key) = local.owner else {
                continue;
            };
            let owner = match instance {
                Some(class) => class.to_owned(),
                None => facades.get(*file).cloned().unwrap_or_default(),
            };
            // The type parameters of a top-level generic function, which its locals see (a member's locals see
            // the class's through `local_this`).
            let enclosing_params: crate::code::TypeScope = if instance.is_none() {
                let names = type_parameter_names(&function.symbol)?;
                function
                    .symbol
                    .type_params
                    .iter()
                    .copied()
                    .zip(names)
                    .collect()
            } else {
                Vec::new()
            };
            // A local of a local function is named from the function's own name (`main$g$h`, not `g$h`), as
            // kotlinc names it from its enclosing local class's name (derived from kotlinc output, `s15u31b`).
            let enclosing = fields
                .local_name
                .clone()
                .unwrap_or_else(|| symbol.name.clone());
            let name = format!("{enclosing}${}", local.name);
            // The local's names are in the enclosing body's table, as it is checked in place.
            let checked = CheckedFunction {
                symbol: Rc::clone(local),
                order: 0,
                body: body.clone(),
                parameter_aliases: Vec::new(),
                return_alias: None,
            };
            // The `this` of a member is a parameter of the local function (kotlinc, probe `dfs$visit`).
            // Only a local of a member is lowered this way; `this` in a top-level function has no class.
            if captures.iter().any(|capture| match capture {
                Capture::Local { .. } => false,
                Capture::This => instance.is_none(),
                Capture::Receiver { .. } => true,
            }) {
                return Err(format!(
                    "{}: a local function that takes a receiver or `this` is not lowered yet",
                    local.name
                ));
            }
            let fields = Fields {
                local_name: Some(name.clone()),
                local_owner: Some(owner.clone()),
                local_captures: captures.clone(),
                local_this: instance.map(str::to_owned),
                type_params: enclosing_params,
                ..Fields::default()
            };
            // Registered before its body is lowered, so that a call of the local inside its own
            // body (a recursive local function) finds the method.
            facades.register_local(key, &owner, &name, captures.clone());
            // kotlinc generates a local function after the enclosing method and `main`, so its inlined lines
            // are numbered when the class's methods are in order (row 15u45b4ba, as for a lambda method).
            let lines = match &symbol.origin {
                Origin::Source { file } => Some((*file, facades.begin_lambda_lines(*file))),
                _ => None,
            };
            let lowered = lower_function(&checked, facades, None, &fields);
            if let Some((file, lines)) = lines {
                let (method_name, method_descriptor) = match &lowered {
                    Ok((method, _, _)) => (method.name.clone(), method.descriptor.clone()),
                    Err(_) => (name.clone(), String::new()),
                };
                facades.end_lambda_lines(file, lines, &method_name, &method_descriptor);
            }
            let (method, produced, _) = lowered?;
            // kotlinc writes the local functions before the body's lambdas, and their lambdas after.
            local_methods.push(method);
            local_lambdas.extend(produced);
        }
    }

    let mut code = Code::default();
    code.set_names(&function.body.locals);
    code.type_names = scope.clone();
    code.owner = match (instance, &symbol.origin) {
        (Some(class), _) => class.to_owned(),
        (None, _) if fields.local_owner.is_some() => fields.local_owner.clone().unwrap_or_default(),
        (None, Origin::Source { file }) => facades.get(*file).cloned().unwrap_or_default(),
        (None, _) => String::new(),
    };
    code.function_name = fields
        .local_name
        .clone()
        .unwrap_or_else(|| symbol.name.clone());
    code.function_descriptor = descriptor.clone();
    code.returns_non_null = matches!(
        symbol.return_type,
        kt_front::types::Type::Class {
            nullable: false,
            ..
        }
    );
    code.returns_result = matches!(
        &symbol.return_type,
        kt_front::types::Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Result"
    );
    if let Origin::Source { file } = &symbol.origin {
        code.file = *file;
    }
    let start = code.new_label();
    code.mark(start);
    if let Some(owner) = instance.filter(|_| !is_static) {
        code.this_local(owner, start);
        code.captured_fields = fields.captured.clone();
        code.captured_types = fields.captured_types.clone();
        code.outer_field = fields.outer.clone();
        code.outer_chain = fields.outer_chain.clone();
        code.anonymous_class = fields.anonymous_class;
        code.receiver_fields = fields.receivers.clone();
    }
    if symbol.receiver.is_some() {
        code.receiver_name = Some(symbol.name.clone());
    }
    let mut parameter_annotations = Vec::new();
    if let Some(underlying) = &fields.value_underlying {
        let slot = code.anonymous_parameter("arg0", underlying, start);
        code.value_this = Some((slot, underlying.clone()));
        // The receiver is written without a `@NotNull` (derived from kotlinc output: `Row3.get-impl([II)I`).
        parameter_annotations.push(Vec::new());
    }
    for capture in &fields.local_captures {
        // The enclosing member's `this` is the parameter `this$0` (kotlinc names it so); the body reads
        // `this` from its slot, as a member's `this` is read.
        if let Capture::This = capture {
            let class = fields.local_this.clone().unwrap_or_default();
            let slot = code.anonymous_parameter("this$0", &format!("L{class};"), start);
            code.this_class = Some(class.to_owned());
            code.this_slot = Some(slot);
            parameter_annotations.push(Vec::new());
        }
        if let Capture::Local {
            id,
            name,
            ty,
            shared,
        } = capture
        {
            // A shared local's parameter is its `Ref` cell, read and written through its `element`.
            // A shared local's cell parameter is named as the local (`c`). A captured parameter of
            // the enclosing function is `$p`; a captured `val` or `var` keeps its name (`memo`),
            // as kotlinc names them (probes `m`, `n`, `o`, `i`, `e` of row 15u31: `main$g(int, int)`
            // reads `k`, its lambda `main$g$lambda$0` reads `$k`).
            let descriptor = code::captured_descriptor(ty, *shared)?;
            let captured_parameter = function
                .body
                .locals
                .get(*id as usize)
                .is_some_and(|local| local.kind == kt_front::fir::LocalKind::Parameter);
            let parameter = if *shared || !captured_parameter {
                name.clone()
            } else {
                format!("${name}")
            };
            let slot = code.anonymous_parameter(&parameter, &descriptor, start);
            code.alias(*id, slot, &descriptor);
            if *shared {
                code.shared_locals.insert(*id);
                code.types.insert(*id, ty.clone());
            }
            parameter_annotations.push(Vec::new());
        }
    }
    // A function mangled for a value class parameter is lowered as its replacement, whose
    // receiver keeps the old receiver's name (`$this$maxAge`), which its check names, while the
    // local variable table names the receiver after the mangled function, with `-` as `_u2d`
    // (`$this$maxAge_u2dHG0u8IE`).
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/MemoizedInlineClassReplacements.kt:createMethodReplacement
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:getNameForReceiverParameter
    let mangled_receiver = symbol
        .receiver
        .as_ref()
        .filter(|_| fields.local_name.is_none())
        .and_then(|receiver| {
            crate::mangle::suffix(
                std::iter::once(receiver).chain(symbol.params.iter().map(|param| &param.ty)),
                &kt_front::types::Type::unit(),
            )
        })
        .map(|suffix| format!("{}-{suffix}", symbol.name).replace('-', "_u2d"));
    if let Some(receiver) = &symbol.receiver {
        let slot = code.anonymous_parameter(
            &format!(
                "$this${}",
                // kotlinc writes a `$` of a local function's name as `_u24`.
                match &mangled_receiver {
                    Some(mangled) => mangled.clone(),
                    None => fields
                        .local_name
                        .as_deref()
                        .map_or_else(|| symbol.name.clone(), |name| name.replace('$', "_u24")),
                }
            ),
            &code::descriptor(receiver)?,
            start,
        );
        code.receiver = Some(slot);
        parameter_annotations.push(nullability(receiver).map(annotation).into_iter().collect());
    }
    for (value, id) in symbol.params.iter().zip(&function.body.parameters) {
        let parameter_descriptor = code::parameter_descriptor(value)?;
        code.parameter(*id, &parameter_descriptor, start);
        parameter_annotations.push(
            nullability(&value.ty)
                .map(annotation)
                .into_iter()
                .collect::<Vec<_>>(),
        );
    }
    if let Some(receiver) = symbol
        .receiver
        .as_ref()
        .filter(|_| !abstract_member && !private)
        && nullability(receiver) == Some(NOT_NULL)
        && !unboxed_result(receiver)
    {
        let slot = code.receiver.expect("the receiver has a slot");
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Ldc(Constant::String(if mangled_receiver.is_some() {
            format!("$this${}", symbol.name)
        } else {
            "<this>".to_owned()
        })));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    for (value, id) in symbol
        .params
        .iter()
        .zip(&function.body.parameters)
        .filter(|_| !abstract_member && !private)
    {
        if nullability(&value.ty) == Some(NOT_NULL) && !unboxed_result(&value.ty) {
            let (slot, _) = code.slot_of(*id)?;
            code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            code.insn(Insn::Ldc(Constant::String(value.name.clone())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }

    if symbol.flags.inline {
        code.public_inline = symbol.visibility == Visibility::Public;
        // An inline function's own method starts with the marker of its expansions, set to 0.
        let slot = code.temporary("I");
        code.push_int(0);
        code.store("I", slot);
        let marker_start = code.here();
        code.name_local(&format!("$i$f${}", symbol.name), "I", slot, marker_start);
    }
    // An expression body whose call's arguments are reordered into temporaries is a `Block` ending
    // with the call's value: it returns that value, where a block body ends with its `return`.
    let value_block = return_descriptor != "V"
        && matches!(&function.body.body, Some(Expr::Block { statements, .. })
            if matches!(statements.last(), Some(Statement::Expr(value))
                if !code::is_nothing(&value.ty()) && !code::ends_with_finally_return(value)));
    // A `tailrec` function's body starts at a loop head, which its tail calls jump to after storing
    // their arguments into the parameters (kotlinc's `TailrecLowering`; `tailrec.rs`).
    if let Some(body) = function.body.body.as_ref().filter(|_| symbol.flags.tailrec) {
        let calls = crate::tailrec::tail_calls(body, symbol, function.body.return_key)?;
        if !calls.is_empty() {
            if symbol.flags.inline {
                return Err(
                    "a `tailrec` inline function: kotlinc rejects the recursion of an inline function (row 15u14b7e)"
                        .to_owned(),
                );
            }
            let mut slots = Vec::new();
            // The dispatch receiver of a member is not assignable: kotlinc copies it to a variable
            // before the loop head, and the body and the tail calls read that copy (derived from
            // kotlinc output, fixture `tailrec15u14b7c`; `TailrecLowering`'s `createTmpVariable`).
            if let (Some(class), false) = (instance, is_static) {
                // The copy is at the method's start, on the declaration's line (kotlinc's first line entry).
                if let Some(declaration) = symbol.declaration {
                    code.line(declaration.line);
                }
                let descriptor = format!("L{class};");
                let this = code.this_slot.unwrap_or(0);
                let copy = code.temporary(&descriptor);
                code.load(&descriptor, this);
                code.store(&descriptor, copy);
                code.this_slot = Some(copy);
                slots.push((copy, descriptor));
            }
            let head = code.new_label();
            code.mark(head);
            if let (Some(receiver), Some(slot)) = (symbol.receiver.as_ref(), code.receiver) {
                slots.push((slot, code::descriptor(receiver)?));
            }
            for id in &function.body.parameters {
                slots.push(code.slot_of(*id)?);
            }
            code.tailrec = Some(crate::tailrec::TailRec {
                head,
                calls,
                slots,
                return_descriptor: return_descriptor.to_string(),
                lowered: 0,
                breaks: Vec::new(),
                parameters: function.body.parameters.clone(),
                defaults: function.body.defaults.clone(),
                member: instance.is_some() && !is_static,
            });
        }
    }
    match &function.body.body {
        Some(Expr::Block {
            statements,
            end_line,
            line,
            ..
        }) if !value_block => {
            code::statements_in_order(&mut code, facades, statements, Some(*end_line))?;
            if return_descriptor == "V" {
                // A `tailrec` function's body is the loop's body: its end is a `break` to the loop's
                // end, which is the return. kotlinc keeps the `goto` even when the return follows it,
                // on the line of the body's start (derived from kotlinc output, fixture `tailrec15u14b7a`).
                // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/TailrecLowering.kt:lowerTailRecursionCalls
                if code.tailrec.is_some() {
                    let mapped = code.map_line(*line);
                    code.line_mark(mapped);
                    let loop_end = code.new_label();
                    code.insn(Insn::Jump(op::GOTO, loop_end));
                    code.mark(loop_end);
                    if let Some(tail) = code.tailrec.as_mut() {
                        tail.breaks.push(loop_end);
                    }
                }
                // After an `if` without `else` whose branch is a value that is dropped (a call
                // that is not `Unit`), the end is on the last line without an entry of its own
                // (derived from kotlinc output: `{ if (s != null) l.add(s) }`).
                let dropped_branch = matches!(statements.last(), Some(Statement::Expr(Expr::If {
                    otherwise: None,
                    then,
                    ..
                })) if code::descriptor(&then.ty()).is_ok_and(|d| d != "V")
                    && !then.ty().is_class(&kt_front::types::kotlin("Unit")));
                if dropped_branch {
                    code.line(*end_line);
                } else {
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:setExtraLineNumberForVoidReturningFunction
                    let mapped = code.map_line(*end_line);
                    code.line_mark(mapped);
                }
                code.op(op::RETURN);
            }
        }
        Some(expression) => {
            // An unbound class reference marks no line: the body's line is the return's (`= T::class`).
            // A bound one (`= x::class`) marks its line at its first instruction, as a call does.
            let marks = !code::is_unbound_class(expression);
            if marks {
                code.line(expression.line());
            }
            let platform_check = return_descriptor != "V"
                && !code::is_nothing(&expression.ty())
                && !code::is_nullable(&symbol.return_type)
                && code::platform_text_in(facades, expression).is_some();
            let check = platform_check.then(|| code::PlatformCheck::begin(&mut code));
            // A library expansion's generic value is checked before its cast (`library::expand`).
            code.checked_before_cast = false;
            if platform_check
                && matches!(expression, Expr::Call { function, .. } if function.flags.inline)
                && let Some(text) = code::platform_text(expression)
            {
                code.check_before_cast = Some((code.library_depth + 1, text));
            }
            // A `Unit` object of a function that returns `void` is not loaded (`fun u(): Unit = Unit`,
            // derived from kotlinc output, row 15r19q5).
            let pushed = if return_descriptor == "V" && code::is_unit_object(expression) {
                "V".to_owned()
            } else if let Some((condition, then, otherwise, line)) = code::unit_if_parts(expression)
                && return_descriptor == "V"
            {
                // `fun pick(c: Boolean): Unit = if (c) Unit else Unit`: the branches are statements and the
                // function returns `void` (derived from kotlinc output, probe `r19a`: `ifeq 4; 4: return`).
                code::unit_if_branches(
                    &mut code, facades, condition, then, otherwise, line, false,
                )?;
                "V".to_owned()
            } else {
                // A platform wrapper returned for a nullable wrapper (`fun f(s: String): Int? = Integer.getInteger(s)`) is
                // returned as it is: kotlinc has no check and no unboxing (derived from kotlinc output, probe `y25`:
                // `invokestatic getInteger; areturn`).
                code.boxed_store = code::is_nullable(&symbol.return_type)
                    && return_descriptor.starts_with('L')
                    && matches!(expression, Expr::Call { function, .. } if matches!(function.origin, kt_front::symbols::Origin::Java) && function.name != "valueOf")
                    && matches!(expression.ty(), kt_front::types::Type::Flexible(..))
                    && code::descriptor(&expression.ty())
                        .is_ok_and(|prim| crate::lambda::boxed(&prim) == return_descriptor);
                code.return_value_at =
                    std::ptr::from_ref::<kt_front::fir::Expr<'_>>(expression) as usize;
                code.returned_expansion =
                    matches!(expression, Expr::Call { function, .. } if function.flags.inline);
                let lowered =
                    code::expression_returning(&mut code, facades, expression, return_descriptor);
                code.returned_expansion = false;
                code.return_value_at = 0;
                code.boxed_store = false;
                lowered?
            };
            // A non-null `kotlin.Result` body of a function that does not return `Result` is boxed by its `box-impl`
            // (`fun f(r: Result<String>): Any = r` is `aload_0; box-impl; areturn`; derived from kotlinc output, row 15u39c2).
            let pushed = if return_descriptor != "V"
                && crate::code::is_non_null_result(&expression.ty())
                && !crate::code::is_non_null_result(&symbol.return_type)
            {
                crate::code::box_for(&mut code, &pushed, &expression.ty())
            } else {
                pushed
            };
            // A `Unit` body of a function whose descriptor is `Object` (an override of a generic member with `Unit` as
            // its type argument, `Transformer<Any, Unit>`) returns the `Unit` object (derived from kotlinc output, probe
            // `t11`: `getstatic kotlin/Unit.INSTANCE; areturn`; rmt wrote a bare `areturn`, a VerifyError).
            let pushed = if return_descriptor == "Ljava/lang/Object;"
                && pushed == "V"
                && symbol
                    .return_type
                    .is_class(&kt_front::types::kotlin("Unit"))
            {
                code.insn(Insn::Field(
                    op::GETSTATIC,
                    "kotlin/Unit".to_owned(),
                    "INSTANCE".to_owned(),
                    "Lkotlin/Unit;".to_owned(),
                ));
                "Lkotlin/Unit;".to_owned()
            } else {
                pushed
            };
            code.check_before_cast = None;
            let checked_before_cast = std::mem::take(&mut code.checked_before_cast);
            let check = check.map(|check| check.end(&mut code));
            if !marks {
                code.line(expression.line());
            }
            // A platform value checked at the return has no closing line after its check, as
            // kotlinc writes it (`Throwable.asString` of `BiDiMappingKt`).
            let mut platform_checked = false;
            // A body that never returns (`= error(..)`) ends with its `athrow`: no return follows.
            if code::is_nothing(&expression.ty()) || checked_before_cast {
            } else if return_descriptor != "V"
                && (pushed.starts_with('L') || pushed.starts_with('['))
                && (return_descriptor.starts_with('L') || return_descriptor.starts_with('['))
                && !code::is_nullable(&symbol.return_type)
                && let Some(text) = code::platform_text_in(facades, expression)
            {
                // The check marks the value's line, written again after an inline call's
                // expansion (which leaves no last line).
                if matches!(expression, Expr::Call { function, .. } if function.flags.inline) {
                    code.line_again(expression.line());
                }
                match &check {
                    Some(check) => {
                        // A kept temporary leaves the inner line last: the return marks the value's
                        // line again.
                        let return_line = code.last_line();
                        if check.emit(&mut code, text)
                            && let Some(line) = return_line
                        {
                            code.raw_line(line);
                        }
                    }
                    None => {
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
                }
                // A platform value of a reified class (`E::class.java.name`) returned from a reified function is cast to
                // the return class after its check (derived from kotlinc output, probes `q1` `a1`, `a2`, `a6`: `inline fun
                // <reified E : Any> a1(): String = E::class.java.name` is `dup; ldc; checkNotNullExpressionValue;
                // checkcast String; areturn`); a non-reified `Class<T>` value is not (`a3`, `a5`).
                if symbol.type_params.iter().any(|id| facades.is_reified(*id))
                    && platform_on_reified_class(expression)
                    && return_descriptor.starts_with('L')
                    && return_descriptor != "Ljava/lang/Object;"
                {
                    code.insn(Insn::Type(
                        op::CHECKCAST,
                        return_descriptor[1..return_descriptor.len() - 1].to_owned(),
                    ));
                }
                platform_checked = true;
            }
            if code::is_nothing(&expression.ty()) {
            } else if return_descriptor == "V" {
                // A void body whose value is an inline call's `Unit` (`= with(s) { call() }`): the `Unit` push
                // goes, and two `nop`s stay, the first on the closing line of the call, the second on its
                // own line, then the `return` on the closing line (derived from kotlinc output).
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/PopBackwardPropagationTransformer.kt:transform
                if (pushed == "Lkotlin/Unit;" || pushed == "V")
                    && matches!(expression, Expr::Call { function, .. } if function.flags.inline)
                    && code.drop_last_unit_push()
                {
                    let labels = code.take_end_labels();
                    let pending = code.take_line_at_labels(&labels);
                    code::closing_line_of(&mut code, expression);
                    code.op(op::NOP);
                    code.restore_end_labels(labels);
                    code.restore_line_entry(pending);
                    code.op(op::NOP);
                    code::closing_line_of(&mut code, expression);
                    code.op(op::RETURN);
                } else {
                    // An expression body that ends with an inline call (`= println(..)`) has kotlinc's last line
                    // reset, so the implicit return writes the body's line again (`w14`, derived from kotlinc output).
                    if code.line_reset_at == Some(code.line_count()) && expression.line() != 0 {
                        let mapped = code.map_line(expression.line());
                        code.line_mark(mapped);
                    }
                    code::closing_line_of(&mut code, expression);
                    code.op(op::RETURN);
                }
            } else if crate::code::is_any_value_class(&expression.ty())
                && !crate::code::is_non_null_result(&expression.ty())
                && !crate::code::same_value_class(&symbol.return_type, &expression.ty())
                && !matches!(symbol.return_type, kt_front::types::Type::Param { .. })
                && !crate::code::value_boxed_as(&expression.ty(), return_descriptor)
                && !crate::code::is_boxed_nullable_primitive(&expression.ty())
            {
                // A value class body of a function that returns another type (`fun f(l: Label?): Any? = l`) is boxed
                // by kotlinc, which is not lowered yet (row 15u40f).
                return Err(format!(
                    "{}: a value class body of a function that returns another type is not boxed yet (row 15u40f)",
                    symbol.name
                ));
            } else if crate::code::value_boxed_as(&expression.ty(), return_descriptor) {
                // A value class body returned as another reference type (`fun f(q: Qty): Any = q`) is boxed by its
                // `box-impl` and returned, as kotlinc does (derived from kotlinc output, probe grid, row 15u40f).
                crate::code::box_checked(&mut code, &pushed, &expression.ty());
                code::closing_line_of(&mut code, expression);
                code.return_value(return_descriptor);
            } else if pushed == return_descriptor {
                // After a platform check, the closing line is written only when it is another line
                // than the check's (`Sha.hmac`'s `run { }` ends on its own line).
                let before = code.line_count();
                // A body that is a `Char.code` read has its return's line written again, as the implicit
                // `return` of kotlinc's expression body does (`line_return`). A binary operation on it
                // writes that line at the operation instead, which is not done here.
                if code.char_code_reset_at == Some(code.line_count())
                    && matches!(expression, Expr::GetProperty { .. })
                {
                    code.line_return(expression.line());
                }
                // An unsigned operation's expansion resets the last line, which its return writes again (probe `p1`).
                if code::unsigned_operation(expression)
                    && code.line_reset_at == Some(code.line_count())
                {
                    code.line_again(expression.line());
                }
                code::closing_line_of(&mut code, expression);
                if platform_checked {
                    code.drop_repeated_line(before);
                }
                code.return_value(return_descriptor);
            } else if pushed.starts_with('[') && return_descriptor.starts_with('[') {
                // An array of another element class is cast to the declared return array (`toTypedArray()`
                // of a `List<String>` for `Array<String>`).
                code.insn(Insn::Type(op::CHECKCAST, return_descriptor.to_owned()));
                code::closing_line_of(&mut code, expression);
                code.return_value(return_descriptor);
            } else if pushed.starts_with('L') && return_descriptor.starts_with('L') {
                // A value of a subclass or an implementation is cast to the declared return type.
                let expanded = matches!(expression, Expr::Call { function, .. } if function.flags.inline)
                    && code.line_reset_at == Some(code.line_count());
                let casts = code.insn_count();
                code::checkcast_parameter(&mut code, expression, &pushed, &symbol.return_type)?;
                // After an inline call's expansion, whose value is cast, the return writes the
                // call's line even when it repeats the last one (derived from kotlinc output:
                // `RoutingHandler.match`, `= routes.minOf { .. }`).
                if expanded && code.insn_count() != casts && expression.line() != 0 {
                    let mapped = code.map_line(expression.line());
                    code.line_mark(mapped);
                    code.line_after_expansion = false;
                }
                code::closing_line_of(&mut code, expression);
                code.return_value(return_descriptor);
            } else if !pushed.starts_with('L')
                && (return_descriptor == crate::lambda::boxed(&pushed)
                    || return_descriptor == "Ljava/lang/Object;")
            {
                // A primitive result of a member that overrides a generic member is boxed.
                crate::lambda::box_value(&mut code, &pushed);
                code::closing_line_of(&mut code, expression);
                code.return_value(return_descriptor);
            } else if !return_descriptor.starts_with('L')
                && pushed == crate::lambda::boxed(return_descriptor)
                && matches!(expression.ty(), kt_front::types::Type::Flexible(..))
            {
                // A platform `Int!` body is checked and unboxed for a primitive result (row 15r35aq9).
                code::unbox_platform_operand(
                    &mut code,
                    pushed.clone(),
                    expression,
                    return_descriptor,
                    true,
                )?;
                code::closing_line_of(&mut code, expression);
                code.return_value(return_descriptor);
            } else if pushed == "Ljava/lang/Object;"
                && matches!(return_descriptor, "I" | "J" | "F" | "D")
                && (code::is_erased_property(expression) || code::is_erased_call(expression))
            {
                // An erased value of a type parameter read as a primitive result (`= W(3).v` of a `W<Int>`):
                // `checkcast Number; intValue; ireturn`, as a `val` of that type is read (row 15u38u5f, the
                // inner class of row 15u38u5 too).
                let read = code::erased_number_read_checked(
                    &mut code,
                    facades,
                    expression,
                    &pushed,
                    return_descriptor,
                    true,
                );
                debug_assert_eq!(read, return_descriptor);
                code::closing_line_of(&mut code, expression);
                code.return_value(return_descriptor);
            } else {
                return Err(format!(
                    "{}: the body does not have the declared type",
                    symbol.name
                ));
            }
        }
        None if abstract_member => {}
        None => return Err(format!("{}: a body is required", symbol.name)),
    }
    if let Some(tail) = code.tailrec.as_ref()
        && tail.lowered != tail.calls.len()
    {
        return Err("a tail call of a `tailrec` function is not lowered (row 15u14b7)".to_owned());
    }
    let end = code.new_label();
    code.mark(end);
    // The getters of local delegated properties come first in `code.lambdas` (row 15u35a2): a member's are noted
    // so the class writes them before its lambdas.
    if let Some(class) = instance {
        for getter in &code.lambdas[..code.delegate_getters] {
            facades.note_delegate_getter(class, &getter.name);
        }
    }
    let mut lambdas = local_methods;
    lambdas.append(&mut code.lambdas);
    // The lambdas of the local functions follow those of the default values, which the `$default`
    // method writes after the body's (derived from kotlinc output: `FallbackCacheControl`).
    if function.body.defaults.iter().any(Option::is_some)
        && !instance.is_some_and(|class| facades.is_interface(class) || facades.is_anonymous(class))
    {
        facades.hold_trailing_lambdas(Rc::as_ptr(symbol) as usize, local_lambdas);
    } else {
        lambdas.extend(local_lambdas);
    }
    let code_node = code.finish(end);

    // kotlinc writes no nullability annotations on the members of an anonymous object, nor of a local
    // class (derived from kotlinc output, probes `lc1`, `k2`: `Tick.next` and `Tick.label` have none).
    // (derived from kotlinc output: an enum entry's body is annotated, `E$A.toString` of probe `en1`.)
    let annotated = !instance.is_some_and(|class| {
        (facades.is_anonymous(class) && !facades.is_enum_entry_body(class))
            || facades.is_declared_local(class)
    });
    // A function with a reified type parameter is synthetic, and kotlinc does not annotate it.
    let reified = symbol.type_params.iter().any(|id| facades.is_reified(*id));
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/FunctionCodegen.kt:calculateMethodFlags
    // (`@JvmSynthetic` gives `ACC_SYNTHETIC`; derived from kotlinc output: `hidden()` has `0x1019` and no `@NotNull`).
    let synthetic = reified || symbol.flags.jvm_synthetic;
    if !annotated || synthetic {
        parameter_annotations.clear();
    }
    // A boxed result of an override of a generic member is never null.
    let return_annotations: Vec<AnnotationNode> = nullability(&symbol.return_type)
        .or(boxed_result.then_some(NOT_NULL))
        .filter(|_| annotated)
        .filter(|_| !private)
        .filter(|_| !synthetic)
        .map(annotation)
        .into_iter()
        .collect();
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/FunctionCodegen.kt:calculateMethodFlags
    // (`ACC_VARARGS` only when the last parameter is the `vararg`)
    let varargs = if symbol
        .params
        .last()
        .is_some_and(|value| value.vararg_element.is_some())
    {
        op::ACC_VARARGS
    } else {
        0
    };
    // A `vararg` of a reference element has a signature in the metadata; a primitive one (`IntArray`) does not,
    // as kotlinc's `requiresFunctionSignature` leaves it out (derived from kotlinc output: `forvararg15u7a`, `spreadprim15u30`).
    let has_vararg = symbol.params.iter().any(|value| {
        value.vararg_element.is_some()
            && !value
                .vararg_element
                .as_ref()
                .is_some_and(|element| code::descriptor(element).is_ok_and(|d| d.len() == 1))
    });
    let jvm_descriptor = descriptor.clone();
    let jvm_method_name = code::method_name(symbol);
    let explicit_jvm_name = symbol.jvm_name.clone();
    let value_mangled = explicit_jvm_name.is_none()
        && crate::mangle::suffix(
            symbol
                .receiver
                .iter()
                .chain(symbol.params.iter().map(|p| &p.ty)),
            &kt_front::types::Type::unit(),
        )
        .is_some();
    let mangled = (jvm_method_name != symbol.name).then_some(jvm_method_name.clone());
    // The JVM annotations of the declaration (`@JvmStatic`, `@JvmOverloads`, `@JvmName`) are written
    // in source order, in the class file (the invisible ones) and in the metadata.
    let mut invisible_annotations = Vec::new();
    let mut meta_annotations = Vec::new();
    for kind in jvm_annotation_order(symbol) {
        match kind {
            JvmAnnotation::Static => {
                if instance.is_some() {
                    meta_annotations.push(MetaAnnotation::new("kotlin/jvm/JvmStatic"));
                }
            }
            JvmAnnotation::Overloads => {
                invisible_annotations.push(annotation("Lkotlin/jvm/JvmOverloads;"));
                meta_annotations.push(MetaAnnotation::new("kotlin/jvm/JvmOverloads"));
            }
            JvmAnnotation::Name => {
                if let Some(ref jvm_name) = explicit_jvm_name {
                    invisible_annotations.push(AnnotationNode {
                        descriptor: "Lkotlin/jvm/JvmName;".to_owned(),
                        values: vec![(
                            "name".to_owned(),
                            kt_asm::annotation::AnnotationValue::String(jvm_name.clone()),
                        )],
                    });
                    meta_annotations.push(MetaAnnotation {
                        class: "kotlin/jvm/JvmName".to_owned(),
                        arguments: vec![("name".to_owned(), MetaValue::String(jvm_name.clone()))],
                    });
                }
            }
        }
    }
    // `@PublishedApi` (binary retention) is in the class file, before the return's `@NotNull`, and
    // in the metadata (derived from kotlinc output: `PathKt.map`).
    if symbol.declaration.is_some_and(|declaration| {
        declaration.modifiers.annotations.iter().any(|annotation| {
            annotation.target.is_none() && annotation.simple_name() == Some("PublishedApi")
        })
    }) {
        invisible_annotations.push(annotation("Lkotlin/PublishedApi;"));
        meta_annotations.push(MetaAnnotation::new("kotlin/PublishedApi"));
    }
    invisible_annotations.extend(return_annotations);
    if let Some(deprecation) = &deprecation {
        meta_annotations.push(deprecation.meta.clone());
    }
    let any_override = if symbol.flags.is_override {
        any_member_flags(&symbol.name, &descriptor)
    } else {
        0
    };
    // The values a local function captures are its leading parameters, in the `Signature` as in its
    // descriptor.
    let mut captured_types: Vec<(kt_front::types::Type, bool)> = Vec::new();
    for capture in &fields.local_captures {
        match capture {
            Capture::Local { ty, shared, .. } => captured_types.push((ty.clone(), *shared)),
            Capture::This => {
                let class = fields.local_this.as_deref().unwrap_or_default();
                captured_types.push((this_capture_type(facades, class), false));
            }
            Capture::Receiver { .. } => {}
        }
    }
    let method = MethodNode {
        access: varargs
            | if symbol.flags.synchronized {
                op::ACC_SYNCHRONIZED
            } else {
                0
            }
            | if deprecation.is_some() {
                op::ACC_DEPRECATED
            } else {
                0
            }
            | if synthetic { op::ACC_SYNTHETIC } else { 0 }
            | if abstract_member {
                // Kotlin: the abstract member keeps its visibility (`protected abstract fun` is
                // `ACC_PROTECTED | ACC_ABSTRACT`, derived from kotlinc output: `sweep y34`).
                (if effective_visibility == Visibility::Protected {
                    op::ACC_PROTECTED
                } else {
                    op::ACC_PUBLIC
                }) | op::ACC_ABSTRACT
            } else if is_static {
                if private {
                    op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
                } else if fields.value_underlying.is_some() && symbol.flags.is_override {
                    // An override in a value class is not final (derived from kotlinc output: `Heading.toString-impl`).
                    op::ACC_PUBLIC | op::ACC_STATIC
                } else {
                    op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
                }
            } else if instance.is_some() {
                let vis = if private {
                    op::ACC_PRIVATE
                } else if effective_visibility == Visibility::Protected {
                    op::ACC_PROTECTED
                } else {
                    op::ACC_PUBLIC
                };
                if private || !open {
                    vis | op::ACC_FINAL
                } else {
                    vis
                }
            } else if private {
                op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
            } else {
                op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
            },
        name: fields.local_name.clone().unwrap_or(jvm_method_name),
        descriptor,
        signature: generic_signature(
            symbol,
            &type_params,
            &scope,
            &captured_types,
            facades,
            boxed_result,
        )?,
        exceptions: symbol
            .flags
            .throws
            .iter()
            .map(|id| code::jvm_name(&id.internal_name()))
            .collect(),
        visible_annotations: if symbol.flags.jvm_static && instance.is_some() {
            vec![annotation("Lkotlin/jvm/JvmStatic;")]
        } else if let Some(deprecation) = &deprecation {
            vec![deprecation.class_file.clone()]
        } else {
            Vec::new()
        },
        invisible_annotations,
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: if !private
            && parameter_annotations.iter().any(|a| !a.is_empty())
        {
            parameter_annotations
        } else {
            Vec::new()
        },
        code: if abstract_member {
            None
        } else {
            Some(code_node)
        },
    };
    let signature = FunctionSignature {
        // An inner class's `fields.type_params` already has the outer class's parameters (they come first), so only
        // the enclosing classes of a class that is not inner add theirs (probe `p5`: `R` is `TP#1` after `T`).
        type_parameter_offset: fields.type_params.len() as u32
            + instance.map_or(0, |class| {
                if facades.is_inner(class) {
                    0
                } else {
                    code::enclosing_type_parameter_count(class)
                }
            }),
        annotations: meta_annotations,
        order: symbol
            .declaration
            .map_or(0, |declaration| declaration.order),
        declared: symbol.declaration.map_or(0, |declaration| declaration.line),
        receiver: symbol
            .receiver
            .as_ref()
            .map(|receiver| -> Result<ValueParameter, String> {
                Ok(ValueParameter {
                    noinline: false,
                    crossinline: false,
                    name: "<this>".to_owned(),
                    class_name: code::metadata_class(receiver)?,
                    nullable: code::is_marked_nullable(receiver),
                    type_parameter: type_parameter_name(&fields.type_params, &scope, receiver),
                    arguments: code::type_argument_refs(&fields.type_params, &scope, receiver)?,
                    declares_default: false,
                    alias: code::type_alias_ref(&fields.type_params, &scope, receiver)?,
                    extension: receiver.is_extension_function(),
                    vararg_element: None,
                    flexible: None,
                })
            })
            .transpose()?,
        name: symbol.name.clone(),
        type_parameters: names
            .iter()
            .zip(&symbol.type_params)
            .map(|(name, id)| {
                Ok(kt_metadata::TypeParameterSignature {
                    name: name.clone(),
                    reified: facades.is_reified(*id),
                    upper_bounds: metadata_bounds(
                        &facades.type_param_bounds(*id),
                        &fields.type_params,
                        &scope,
                        facades.written_bounds(*id),
                    )?,
                })
            })
            .collect::<Result<_, String>>()?,
        parameters: symbol
            .params
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let alias = match code::type_alias_ref(&fields.type_params, &scope, &value.ty)? {
                    Some(alias) => Some(alias),
                    None => function
                        .parameter_aliases
                        .get(index)
                        .cloned()
                        .flatten()
                        .map(|alias| alias_ref(&alias, &fields.type_params, &scope))
                        .transpose()?,
                };
                Ok(ValueParameter {
                    noinline: value.noinline,
                    crossinline: value.crossinline,
                    name: value.name.clone(),
                    class_name: match &value.vararg_element {
                        Some(element) => code::vararg_class_name(element),
                        None => code::metadata_class(&value.ty)?,
                    },
                    nullable: code::is_marked_nullable(&value.ty),
                    type_parameter: type_parameter_name(&fields.type_params, &scope, &value.ty),
                    arguments: match &value.vararg_element {
                        Some(element) if code::is_primitive_vararg(element) => Vec::new(),
                        Some(element) => code::type_args_refs(
                            &fields.type_params,
                            &scope,
                            &[kt_front::types::TypeArg::Type(
                                kt_front::types::Variance::Invariant,
                                element.clone(),
                            )],
                        )?,
                        None => code::type_argument_refs(&fields.type_params, &scope, &value.ty)?,
                    },
                    declares_default: value.has_default,
                    alias,
                    extension: value.ty.is_extension_function(),
                    vararg_element: match &value.vararg_element {
                        Some(element) => Some(Box::new(code::type_signature_ref(
                            &fields.type_params,
                            &scope,
                            element,
                        )?)),
                        None => None,
                    },
                    flexible: None,
                })
            })
            .collect::<Result<_, String>>()?,
        return_type: code::metadata_class(&symbol.return_type)?,
        return_arguments: code::type_argument_refs(
            &fields.type_params,
            &scope,
            &symbol.return_type,
        )?,
        return_nullable: code::is_marked_nullable(&symbol.return_type),
        return_type_parameter: type_parameter_name(
            &fields.type_params,
            &scope,
            &symbol.return_type,
        ),
        return_alias: match code::type_alias_ref(&fields.type_params, &scope, &symbol.return_type)?
        {
            Some(alias) => Some(alias),
            None => function
                .return_alias
                .as_ref()
                .map(|alias| alias_ref(alias, &fields.type_params, &scope))
                .transpose()?,
        },
        return_extension: symbol.return_type.is_extension_function(),
        return_flexible: code::flexible_type_ref(&fields.type_params, &scope, &symbol.return_type)?,
        jvm_descriptor: (has_vararg
            || erases_type_parameter(symbol, &scope)
            // A member of a value class is a static `-impl` method, whose descriptor the metadata names (derived
            // from kotlinc output: `Cents.isNegative-impl(J)Z`).
            || fields.value_underlying.is_some()
            || (value_mangled
                && symbol
                    .receiver
                    .iter()
                    .chain(symbol.params.iter().map(|p| &p.ty))
                    .any(unboxed_value))
            // A nullable value class result is not mangled; its signature is written only when its JVM result is
            // the underlying reference, not the boxed class (row 15u40k1d: `Handle?` over `Long` no, `Name?` over `String` yes).
            // A nullable `kotlin.Result` is returned as its box (`Lkotlin/Result;`, the class itself), so it needs no
            // signature (derived from kotlinc output, probe `k`: `fun <T> k(xs: List<Result<T>>): Result<T>?`, row 15u39c8a).
            || (crate::mangle::is_value(&symbol.return_type)
                && match &symbol.return_type {
                    kt_front::types::Type::Class { id, nullable: true, .. } if id.internal_name() == "kotlin/Result" => false,
                    kt_front::types::Type::Class { id, nullable: true, .. } => {
                        crate::code::value_class_underlying(id)
                            .is_some_and(|underlying| underlying.starts_with('L') || underlying.starts_with('['))
                    }
                    _ => true,
                })
            // A local or anonymous class's `ClassId` does not map to its JVM name, so a signature
            // that names one is written.
            // Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:requiresFunctionSignature
            || symbol
                .receiver
                .iter()
                .chain(symbol.params.iter().map(|p| &p.ty))
                .chain(std::iter::once(&symbol.return_type))
                .any(|ty| {
                    ty.class_id().is_some_and(|id| {
                        facades.is_anonymous(&id.internal_name())
                            || facades.is_declared_local(&id.internal_name())
                    })
                })
            || boxed_result
            || platform_wrapper_result(&symbol.return_type)
            || nullable_primitive(&symbol.return_type)
            // An atomic's JVM class is not the one the metadata's class mapper gives it (`AtomicInt` is
            // `AtomicInteger`), so the signature is written.
            // Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:requiresFunctionSignature
            || symbol
                .receiver
                .iter()
                .chain(symbol.params.iter().map(|p| &p.ty))
                .chain(std::iter::once(&symbol.return_type))
                .any(|ty| {
                    ty.class_id()
                        .is_some_and(|id| id.package == "kotlin.concurrent.atomics")
                })
            || (symbol
                .declaration
                .is_some_and(|decl| decl.return_type.is_none())
                && symbol.return_type.is_unexpanded_alias())
            || symbol
                .params
                .iter()
                .any(|value| nullable_primitive(&value.ty)))
        .then_some(jvm_descriptor),
        jvm_name: mangled,
        definitely_not_null: symbol.return_type.contains_definitely_not_null()
            || symbol
                .params
                .iter()
                .any(|value| value.ty.contains_definitely_not_null())
            || symbol
                .receiver
                .as_ref()
                .is_some_and(|receiver| receiver.contains_definitely_not_null()),
        version_requirement: symbol.flags.inline
            && symbol.params.iter().any(|value| {
                value.vararg_element.is_none() && crate::lambda::is_function_type(&value.ty)
            }),
        flags: visibility_flags(effective_visibility)
            | if abstract_member {
                ABSTRACT_MODALITY
            } else if open || (fields.value_underlying.is_some() && symbol.flags.is_override) {
                // An override in a value class is open in the metadata (derived from kotlinc output, `Heading.toString`).
                OPEN_MODALITY
            } else {
                0
            }
            | if symbol.flags.inline {
                FUNCTION_FLAG_INLINE as i32
            } else {
                0
            }
            // `Flags.IS_TAILREC` (bit 11, after the inline bit; `kt_metadata` `function_flags::is_tailrec`), as
            // kotlinc writes it for every `tailrec` function (derived from kotlinc output, fixture `tailrec15u14b7`).
            | if symbol.flags.tailrec {
                1 << 11
            } else {
                0
            }
            | any_override
            // An override of a function type's `invoke` is an operator with a used result; a declared
            // operator (or override of one) is an operator.
            | if symbol.flags.infix {
                INFIX_FUNCTION
            } else {
                0
            }
            // An `invoke` that overrides a function type's is an operator; a source member that overrides a generic
            // member with a boxed result is not (derived from kotlinc output, probe `gen`: `next(): Int` of `Source<Int>`).
            | if (fields.boxed_return && symbol.name == "invoke")
                || symbol.flags.operator
                || fields.inherited_operator
            {
                OPERATOR_FUNCTION
            } else {
                0
            }
            | fields.library_return_status,
    };
    Ok((method, lambdas, signature))
}

/// The function flags of an override of `toString`, `hashCode` or `equals` of `Any`: its return
/// value is `MustUse` (`ReturnValueStatus.MUST_USE`, bit 16), and `equals` is an `operator`, which
/// its overrides inherit (bit 8). Zero for any other function.
fn any_member_flags(name: &str, descriptor: &str) -> i32 {
    const MUST_USE_RETURN_VALUE: i32 = 1 << 16;
    const OPERATOR: i32 = 1 << 8;
    match (name, descriptor) {
        ("toString", "()Ljava/lang/String;") | ("hashCode", "()I") => MUST_USE_RETURN_VALUE,
        ("equals", "(Ljava/lang/Object;)Z") | ("iterator", "()Ljava/util/Iterator;") => {
            MUST_USE_RETURN_VALUE | OPERATOR
        }
        ("getValue", desc) if desc.contains("Lkotlin/reflect/KProperty;)") => {
            MUST_USE_RETURN_VALUE | OPERATOR
        }
        ("compareTo", desc) if desc.ends_with(")I") => MUST_USE_RETURN_VALUE | OPERATOR,
        _ => 0,
    }
}

/// `public static synthetic void main(String[] args) { FacadeKt.main(); }`, with the parameter as
/// a local variable over the whole method.
fn entry_point(facade: &str) -> MethodNode {
    let code = CodeNode {
        inline_refs: Vec::new(),
        slot_overflow: false,
        label_count: 2,
        insns: vec![
            Insn::Label(0),
            Insn::Method(
                op::INVOKESTATIC,
                facade.to_owned(),
                "main".to_owned(),
                "()V".to_owned(),
                false,
            ),
            Insn::Op(op::RETURN),
            Insn::Label(1),
        ],
        handlers: Vec::new(),
        lines: Vec::new(),
        locals: vec![LocalVariableNode {
            name: "args".to_owned(),
            descriptor: "[Ljava/lang/String;".to_owned(),
            signature: None,
            start: 0,
            end: 1,
            index: 0,
        }],
    };
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC,
        name: "main".to_owned(),
        descriptor: "([Ljava/lang/String;)V".to_owned(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code),
    }
}

/// `k` of `kotlin.Metadata` for the facade of a multifile class, which holds the names of its parts.
const MULTIFILE_FACADE_KIND: i32 = 4;
/// `k` of `kotlin.Metadata` for a multifile part: a file's declarations, with the facade in `xs`.
const MULTIFILE_PART_KIND: i32 = 5;

/// Makes `class` a part of the multifile class `facade`: final, super and synthetic, its metadata
/// kind 5 with the facade's internal name in `xs`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/GenerateMultifileFacades.kt:generateMultifileFacades
// (the part keeps its class, flagged synthetic; the facade is `JVM_MULTIFILE_CLASS`). Shape derived from kotlinc
// output: `p/q/Util__MainKt` has `k=5`, `xs="p/q/Util"` after `d2`, and flags `0x1030`.
pub fn multifile_part(class: &mut ClassNode, facade: &str) {
    class.access = op::ACC_FINAL | op::ACC_SUPER | op::ACC_SYNTHETIC;
    if let Some(metadata) = class.visible_annotations.first_mut() {
        for (name, value) in &mut metadata.values {
            if name == "k" {
                *value = AnnotationValue::Int(MULTIFILE_PART_KIND);
            }
        }
        metadata
            .values
            .push(("xs".to_owned(), AnnotationValue::String(facade.to_owned())));
    }
}

/// The stubs of a multifile facade for a part: each public static method of the part, with the
/// part's descriptor and annotations, that calls the part's method with its parameters and returns
/// its value. The stubs are on line 1, the file's first line.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/GenerateMultifileFacades.kt:createMultifileDelegateIfNeeded
// (a public member of a part gets a delegate in the facade; derived from kotlinc output for `greet()`,
// `public static final` with `invokestatic p/q/Util__MainKt.greet`, `@NotNull` kept, line 1).
pub fn multifile_stubs(part: &ClassNode) -> Vec<MethodNode> {
    part.methods
        .iter()
        .filter(|method| {
            method.access & op::ACC_PUBLIC != 0
                && method.access & op::ACC_STATIC != 0
                && !method.name.contains('$')
                && method.name != "<clinit>"
        })
        .map(|method| {
            let mut insns = vec![Insn::Label(0)];
            let (mut slot, ret) = (0, return_opcode(&method.descriptor));
            let mut locals = Vec::new();
            for kind in parameter_loads(&method.descriptor) {
                insns.push(Insn::Var(kind, slot));
                // The parameters keep the part's names, over the whole stub.
                if let Some(local) = method
                    .code
                    .as_ref()
                    .and_then(|code| code.locals.iter().find(|local| local.index == slot))
                {
                    locals.push(LocalVariableNode {
                        name: local.name.clone(),
                        descriptor: local.descriptor.clone(),
                        signature: local.signature.clone(),
                        start: 0,
                        end: 1,
                        index: slot,
                    });
                }
                slot += if kind == op::LLOAD || kind == op::DLOAD {
                    2
                } else {
                    1
                };
            }
            insns.push(Insn::Method(
                op::INVOKESTATIC,
                part.name.clone(),
                method.name.clone(),
                method.descriptor.clone(),
                false,
            ));
            insns.push(Insn::Op(ret));
            insns.push(Insn::Label(1));
            MethodNode {
                access: method.access,
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: method.invisible_annotations.clone(),
                // The parameters keep the part's annotations (`@NotNull` / `@Nullable` on a `String`).
                visible_parameter_annotations: method.visible_parameter_annotations.clone(),
                invisible_parameter_annotations: method.invisible_parameter_annotations.clone(),
                annotable_parameters: method.annotable_parameters,
                code: Some(CodeNode {
                    inline_refs: Vec::new(),
                    slot_overflow: false,
                    label_count: 2,
                    insns,
                    handlers: Vec::new(),
                    lines: vec![(0, 1)],
                    locals,
                }),
            }
        })
        .collect()
}

/// Calls of a part's public functions go to its facade, from any class of the module, as kotlinc has
/// them (`invokestatic p/q/Util.greet`, also from the other parts). A part's private functions and
/// lambdas, whose names carry a `$`, stay on the part.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/GenerateMultifileFacades.kt:UpdateFunctionCallSites.visitCall
// (a call to a function with a delegate in the facade is redirected to it, in any file). Derived from kotlinc
// output: `main()` and the part's entry point call `p/q/Util.greet` and `p/q/Util.main`.
pub fn multifile_calls_to_facade(
    class: &mut ClassNode,
    parts: &std::collections::HashMap<String, String>,
) {
    for method in &mut class.methods {
        let Some(code) = &mut method.code else {
            continue;
        };
        for insn in &mut code.insns {
            if let Insn::Method(op::INVOKESTATIC, owner, name, _, _) = insn
                && let Some(facade) = parts.get(owner.as_str())
                && !name.contains('$')
            {
                *owner = facade.clone();
            }
        }
    }
}

/// The load instruction of each parameter of a method descriptor, in order.
fn parameter_loads(descriptor: &str) -> Vec<i32> {
    let bytes = descriptor.as_bytes();
    let mut loads = Vec::new();
    let mut index = 1;
    while index < bytes.len() && bytes[index] != b')' {
        let mut array = false;
        while bytes[index] == b'[' {
            array = true;
            index += 1;
        }
        let load = if array {
            op::ALOAD
        } else {
            match bytes[index] {
                b'J' => op::LLOAD,
                b'F' => op::FLOAD,
                b'D' => op::DLOAD,
                b'L' => op::ALOAD,
                _ => op::ILOAD,
            }
        };
        if bytes[index] == b'L' {
            while bytes[index] != b';' {
                index += 1;
            }
        }
        loads.push(load);
        index += 1;
    }
    loads
}

/// The return instruction of a method descriptor.
fn return_opcode(descriptor: &str) -> i32 {
    match descriptor
        .rsplit(')')
        .next()
        .and_then(|ret| ret.bytes().next())
    {
        Some(b'V') => op::RETURN,
        Some(b'J') => op::LRETURN,
        Some(b'F') => op::FRETURN,
        Some(b'D') => op::DRETURN,
        Some(b'L' | b'[') => op::ARETURN,
        _ => op::IRETURN,
    }
}

/// The facade of a multifile class: public final, holding the stubs, and its `kotlin.Metadata`
/// with the parts (`k=4`, `d1` the parts' internal names, no `d2`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/GenerateMultifileFacades.kt:generateMultifileFacades
// Derived from kotlinc output: `p/q/Util` has flags `0x0031`, `k=4`, `xi=48`, `d1=["p/q/Util__MainKt"]`.
pub fn multifile_facade(
    facade: &str,
    source_file: Option<&str>,
    parts: &[String],
    methods: Vec<MethodNode>,
    fields: Vec<FieldNode>,
) -> ClassNode {
    let metadata = AnnotationNode {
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
            ("k".to_owned(), AnnotationValue::Int(MULTIFILE_FACADE_KIND)),
            (
                "xi".to_owned(),
                AnnotationValue::Int(FILE_FACADE_EXTRA_FLAGS),
            ),
            ("d1".to_owned(), strings(parts.to_vec())),
        ],
    };
    ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER,
        name: facade.to_owned(),
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: source_file.map(str::to_owned),
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: Vec::new(),
        visible_annotations: vec![metadata],
        invisible_annotations: Vec::new(),
        fields,
        methods,
    }
}

/// The metadata flags of a visibility: the default, `DEFAULT_FLAGS`, is public. Internal is 0 and
/// private is 2, as the old codegen writes them.
fn visibility_flags(visibility: Visibility) -> i32 {
    match visibility {
        Visibility::Private => 2,
        Visibility::Protected => 4,
        Visibility::Internal => 0,
        _ => DEFAULT_FLAGS,
    }
}

/// Whether a type is a nullable primitive class (`Int?`): the JVM boxes it, which Kotlin's type does
/// not say, so kotlinc writes the JVM signature of a function that has one.
/// A result that is the platform type of a Java wrapper of a primitive (`Int!` of `Integer.valueOf`),
/// which the class file declares as the wrapper, so its signature is written.
fn platform_wrapper_result(ty: &kt_front::types::Type) -> bool {
    matches!(
        ty,
        kt_front::types::Type::Flexible(lower, _)
            if matches!(lower.as_ref(), kt_front::types::Type::Class { id, nullable: false, .. }
                if id.package == "kotlin"
                    && matches!(id.relative.as_str(), "Int" | "Long" | "Boolean" | "Char" | "Double" | "Float" | "Short" | "Byte"))
    )
}

pub(crate) fn nullable_primitive(ty: &kt_front::types::Type) -> bool {
    matches!(
        ty,
        kt_front::types::Type::Class { id, nullable: true, .. }
            if id.package == "kotlin"
                && matches!(
                    id.relative.as_str(),
                    "Int" | "Long" | "Boolean" | "Char" | "Double" | "Float" | "Short" | "Byte"
                )
    )
}

/// Whether a value is read from the class of a reified type parameter (`E::class.java.name`, `E::class.java.getName()`):
/// its receiver chain ends at a class literal of a type parameter.
pub(crate) fn platform_on_reified_class(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::ClassLiteral {
            class: kt_front::types::Type::Param { .. },
            bound: None,
            ..
        } => true,
        Expr::GetProperty {
            dispatch: Some(receiver),
            ..
        }
        | Expr::GetProperty {
            extension: Some(receiver),
            ..
        }
        | Expr::Call {
            dispatch: Some(receiver),
            ..
        } => platform_on_reified_class(receiver),
        _ => false,
    }
}
