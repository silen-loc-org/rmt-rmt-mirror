use super::*;

/// The `Signature` of the getter of a member extension property of a class (`val <T> List<T>.middle: T?` in
/// `class Holder`): its own type parameters are declared on it, as a top-level extension property's getter declares
/// them, then its receiver's generic form, then its value's. The class's type parameters are in scope as well.
/// Derived from kotlinc output (fixture `r15u37l2_class_generic_ext`, `getMiddle`), the same shape as
/// `facade/class.rs:property_getter` writes for a top-level property (sweep `a36`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/state/KotlinTypeMapper.kt:mapSignature
pub(super) fn member_extension_getter_signature(
    property: &kt_front::symbols::PropertySymbol<'_>,
    class_scope: &TypeScope,
    descriptor: &str,
    facades: &Module<'_>,
) -> Result<Option<String>, String> {
    let Some(receiver) = &property.receiver else {
        return Ok(None);
    };
    // The property's own type parameters, named as they are declared (`<T>` of `val <T> List<T>.middle`).
    let names = own_type_parameter_names(property);
    let scope = member_extension_scope(property, class_scope);
    let return_signature = generic_property_signature(&property.ty, &scope, facades)?;
    let receiver_generic = code::has_type_arguments(receiver);
    if names.is_empty() && return_signature.is_none() && !receiver_generic {
        return Ok(None);
    }
    let mut text = type_parameter_prefix(property, &names, &scope, facades)?;
    text.push('(');
    text.push_str(&code::parameter_generic_descriptor(
        receiver, &scope, facades,
    )?);
    text.push(')');
    text.push_str(return_signature.as_deref().unwrap_or(descriptor));
    Ok(Some(text))
}

/// The `Signature` of the setter of a member extension property with a custom setter (`var <T> List<T>.middle`):
/// its own type parameters, its receiver's generic form, then its value's (or the value's descriptor). Derived from
/// kotlinc output (probe `pc`, `setTotal`: `(Ljava/util/List<Ljava/lang/Integer;>;I)V`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/state/KotlinTypeMapper.kt:mapSignature
pub(super) fn member_extension_setter_signature(
    property: &kt_front::symbols::PropertySymbol<'_>,
    class_scope: &TypeScope,
    descriptor: &str,
    facades: &Module<'_>,
) -> Result<Option<String>, String> {
    let Some(receiver) = &property.receiver else {
        return Ok(None);
    };
    let names = own_type_parameter_names(property);
    let scope = member_extension_scope(property, class_scope);
    let value_signature = generic_property_signature(&property.ty, &scope, facades)?;
    let receiver_generic = code::has_type_arguments(receiver);
    if names.is_empty() && value_signature.is_none() && !receiver_generic {
        return Ok(None);
    }
    let mut text = type_parameter_prefix(property, &names, &scope, facades)?;
    text.push('(');
    text.push_str(&code::parameter_generic_descriptor(
        receiver, &scope, facades,
    )?);
    text.push_str(value_signature.as_deref().unwrap_or(descriptor));
    text.push_str(")V");
    Ok(Some(text))
}

/// The `<T:...>` prefix of a member extension property's accessor `Signature`, empty without own type parameters.
fn type_parameter_prefix(
    property: &kt_front::symbols::PropertySymbol<'_>,
    names: &[String],
    scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<String, String> {
    let mut text = String::new();
    if !names.is_empty() {
        text.push('<');
        for (name, id) in names.iter().zip(&property.type_params) {
            text.push_str(&crate::facade::type_parameter_signature(
                name,
                &facades.type_param_bounds(*id),
                scope,
                facades,
            )?);
        }
        text.push('>');
    }
    Ok(text)
}

/// The scope a member extension property's types are written in: the class's type parameters, then the
/// property's own (`T` of `val <T> List<T>.middle`).
pub(super) fn member_extension_scope(
    property: &kt_front::symbols::PropertySymbol<'_>,
    class_scope: &TypeScope,
) -> TypeScope {
    let mut scope = class_scope.clone();
    scope.extend(
        property
            .type_params
            .iter()
            .copied()
            .zip(own_type_parameter_names(property)),
    );
    scope
}

/// The names of a member extension property's own type parameters, in declaration order.
fn own_type_parameter_names(property: &kt_front::symbols::PropertySymbol<'_>) -> Vec<String> {
    match property.declaration {
        Some(declaration) if !property.type_params.is_empty() => declaration
            .type_parameters
            .iter()
            .map(|parameter| parameter.name.clone())
            .collect(),
        _ => Vec::new(),
    }
}

/// Refuses a generic member extension property of a generic class: its own type parameters would be numbered
/// after the class's, which is not measured yet (child row 15u37l2d).
pub(super) fn check_member_extension(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Result<(), String> {
    if property.receiver.is_none() {
        return Ok(());
    }
    // Measured (row 15u37l2g): a public or private property, final or open, with a getter body; a `var` has a
    // setter body, which is written as its own setter (`setTotal(List, int)`). Delegated, protected, internal and
    // abstract ones are refused.
    let plain = matches!(
        property.visibility,
        kt_front::symbols::Visibility::Public | kt_front::symbols::Visibility::Private
    ) && matches!(
        property.modality,
        kt_front::symbols::Modality::Final | kt_front::symbols::Modality::Open
    ) && property.declaration.is_some_and(|declaration| {
        let setter = if property.is_var {
            declaration
                .setter
                .as_ref()
                .is_some_and(|setter| setter.body.is_some())
        } else {
            declaration.setter.is_none()
        };
        setter
            && declaration.delegate.is_none()
            && declaration
                .getter
                .as_ref()
                .is_some_and(|getter| getter.body.is_some())
    });
    if !plain {
        return Err(format!(
            "{}: a member extension property that is delegated, protected, internal or abstract is not lowered yet (row 15u37l2g)",
            property.name
        ));
    }
    // A generic `var` writes its setter's type parameters in a different string order than kotlinc (probe `pk`,
    // `setFirst`: kotlinc numbers the property's name before its type parameter, rmt the setter's value type first).
    if property.is_var && !property.type_params.is_empty() {
        return Err(format!(
            "{}: a generic var member extension property is not lowered yet (row 15u37l2l)",
            property.name
        ));
    }
    Ok(())
}

/// The receiver of a member extension property as the metadata writes it (`<this>`, field 5 of `Property`).
pub(super) fn member_extension_receiver(
    property: &kt_front::symbols::PropertySymbol<'_>,
    class_scope: &TypeScope,
    scope: &TypeScope,
) -> Result<Option<kt_metadata::ValueParameter>, String> {
    let Some(receiver) = &property.receiver else {
        return Ok(None);
    };
    Ok(Some(kt_metadata::ValueParameter {
        noinline: false,
        crossinline: false,
        name: "<this>".to_owned(),
        class_name: code::metadata_class(receiver)?,
        nullable: code::is_marked_nullable(receiver),
        type_parameter: code::type_parameter_reference(class_scope, scope, receiver),
        arguments: code::type_argument_refs(class_scope, scope, receiver)?,
        declares_default: false,
        alias: code::type_alias_ref(class_scope, scope, receiver)?,
        extension: receiver.is_extension_function(),
        vararg_element: None,
        flexible: None,
    }))
}

/// The type parameters of a member extension property, with their bounds (`T` of `val <T> List<T>.middle`).
pub(super) fn member_extension_type_parameters(
    property: &kt_front::symbols::PropertySymbol<'_>,
    class_scope: &TypeScope,
    scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<Vec<kt_metadata::TypeParameterSignature>, String> {
    own_type_parameter_names(property)
        .into_iter()
        .zip(&property.type_params)
        .map(|(name, id)| {
            Ok(kt_metadata::TypeParameterSignature {
                name,
                reified: false,
                upper_bounds: crate::facade::metadata_bounds(
                    &facades.type_param_bounds(*id),
                    class_scope,
                    scope,
                    facades.written_bounds(*id),
                )?,
            })
        })
        .collect()
}
