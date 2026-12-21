use super::*;

/// The metadata of a member that a class delegation forwards: its parameters and result as the
/// interface declares them, flagged as a delegation member.
pub(super) fn delegated_member_signature(
    member: &kt_front::symbols::FunctionSymbol<'_>,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<FunctionSignature, String> {
    // The member's own type parameters are in scope (`T` of `<T> submit(Callable<T>)`).
    let scope = &member_type_scope(member, class_scope, facades);
    let own = &scope[class_scope.len()..];
    let parameters: Vec<ValueParameter> = member
        .params
        .iter()
        .map(|parameter| {
            let ty = &parameter.ty;
            Ok::<_, String>(ValueParameter {
                noinline: false,
                crossinline: false,
                name: parameter.name.clone(),
                class_name: code::metadata_class(ty)?,
                nullable: code::is_marked_nullable(ty),
                type_parameter: code::type_parameter_reference(class_scope, scope, ty),
                arguments: code::type_argument_refs(class_scope, scope, ty)?,
                declares_default: false,
                alias: code::type_alias_ref(class_scope, scope, ty)?,
                extension: ty.is_extension_function(),
                vararg_element: None,
                flexible: code::flexible_type_ref(class_scope, scope, ty)?,
            })
        })
        .collect::<Result<_, _>>()?;
    let ret = &member.return_type;
    Ok(FunctionSignature {
        name: member.name.clone(),
        order: 0,
        declared: u32::MAX,
        type_parameters: own
            .iter()
            .map(|(id, name)| {
                Ok(kt_metadata::TypeParameterSignature {
                    name: name.clone(),
                    reified: false,
                    upper_bounds: crate::facade::metadata_bounds(
                        &facades.type_param_bounds(*id),
                        class_scope,
                        scope,
                        false,
                    )?,
                })
            })
            .collect::<Result<_, String>>()?,
        type_parameter_offset: class_scope.len() as u32,
        receiver: None,
        receiver_outer_arguments: Vec::new(),
        parameters,
        return_type: code::metadata_class(ret)?,
        return_nullable: code::is_marked_nullable(ret),
        return_type_parameter: code::type_parameter_reference(class_scope, scope, ret),
        return_arguments: code::type_argument_refs(class_scope, scope, ret)?,
        parameter_outer_arguments: member
            .params
            .iter()
            .map(|parameter| code::outer_type_argument_refs(class_scope, scope, &parameter.ty))
            .collect::<Result<_, String>>()?,
        return_outer_arguments: code::outer_type_argument_refs(class_scope, scope, ret)?,
        return_alias: code::type_alias_ref(class_scope, scope, ret)?,
        return_extension: ret.is_extension_function(),
        return_flexible: code::flexible_type_ref(class_scope, scope, ret)?,
        // A parameter or result that is one of the member's type parameters erases to its bound,
        // so the metadata states the JVM descriptor, as for a declared generic function.
        jvm_descriptor: member
            .params
            .iter()
            .map(|p| &p.ty)
            .chain(std::iter::once(ret))
            .any(|ty| {
                let ty = match ty {
                    Type::Flexible(lower, _) => lower.as_ref(),
                    other => other,
                };
                code::scoped_type_parameter(ty, own).is_some()
            })
            .then(|| code::function_descriptor(member))
            .transpose()?,
        jvm_name: None,
        version_requirement: false,
        definitely_not_null: false,
        flags: DEFAULT_FLAGS
            | OPEN_MODALITY
            | DELEGATION_MEMBER
            // A member of the standard library keeps its must-use result and its `operator`
            // (kotlinc 2.4.21, measured on `Map.get` of `WwwAuthenticate`).
            | if stdlib_member(member.origin, &member.owner) {
                RETURN_VALUE_STATUS
                    | if member.flags.operator {
                        OPERATOR_FUNCTION
                    } else {
                        0
                    }
            } else {
                0
            },
        annotations: Vec::new(),
    })
}

/// Whether a member is declared in a class of the standard library (`kotlin.*`), whose metadata
/// marks its result as must-use.
pub(super) fn stdlib_member(origin: Origin, owner: &Owner) -> bool {
    !matches!(origin, Origin::Source { .. } | Origin::Java)
        && matches!(owner, Owner::Class(class)
            if class.package == "kotlin" || class.package.starts_with("kotlin."))
}

/// Whether kotlinc writes a backing field's descriptor into the property's signature: it does when the
/// descriptor is not the one the property's class id maps to. `Array<Any?>` (`kotlin/Array` maps to
/// nothing), `IntArray` of a nested array, and a nullable `Int` (`kotlin/Int` maps to `I`) have it; `String`,
/// `List<T>` and a non-null `Int` do not. A type parameter has no class id, so its field has it.
// Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:requiresPropertySignature
pub(crate) fn field_descriptor_written(ty: &Type, descriptor: &str) -> bool {
    match ty {
        Type::Flexible(lower, _) => field_descriptor_written(lower, descriptor),
        Type::Class { id, .. } => class_mapper_lite(id) != descriptor,
        Type::Param { .. } | Type::Error => true,
    }
}

/// The JVM descriptor `ClassMapperLite.mapClass` gives a class id: the mapped built-in classes, and
/// `L<internal name>;` for the others.
// Kotlin: core/metadata.jvm/src/org/jetbrains/kotlin/metadata/jvm/deserialization/ClassMapperLite.kt:mapClass
pub(super) fn class_mapper_lite(id: &kt_front::names::ClassId) -> String {
    let name = id.internal_name();
    class_mapper_lite_table(&name).unwrap_or_else(|| format!("L{name};"))
}

pub(super) fn class_mapper_lite_table(name: &str) -> Option<String> {
    const PRIMITIVES: [(&str, &str); 8] = [
        ("Boolean", "Z"),
        ("Char", "C"),
        ("Byte", "B"),
        ("Short", "S"),
        ("Int", "I"),
        ("Float", "F"),
        ("Long", "J"),
        ("Double", "D"),
    ];
    const JAVA_LANG: [&str; 7] = [
        "String",
        "CharSequence",
        "Throwable",
        "Cloneable",
        "Number",
        "Comparable",
        "Enum",
    ];
    const COLLECTIONS: [&str; 6] = [
        "Iterator",
        "Collection",
        "List",
        "Set",
        "Map",
        "ListIterator",
    ];
    const COMPANIONS: [&str; 9] = [
        "Char", "Byte", "Short", "Int", "Float", "Long", "Double", "String", "Enum",
    ];
    if let Some(simple) = name.strip_prefix("kotlin/") {
        if let Some((_, code)) = PRIMITIVES.iter().find(|(kotlin, _)| *kotlin == simple) {
            return Some((*code).to_owned());
        }
        if let Some((_, code)) = simple
            .strip_suffix("Array")
            .and_then(|element| PRIMITIVES.iter().find(|(kotlin, _)| *kotlin == element))
        {
            return Some(format!("[{code}"));
        }
        if let Some(companion) = simple.strip_suffix("$Companion") {
            return COMPANIONS
                .contains(&companion)
                .then(|| format!("Lkotlin/jvm/internal/{companion}CompanionObject;"));
        }
        if simple == "Unit" {
            return Some("V".to_owned());
        }
        if simple == "Any" {
            return Some("Ljava/lang/Object;".to_owned());
        }
        if simple == "Nothing" {
            return Some("Ljava/lang/Void;".to_owned());
        }
        if simple == "Annotation" {
            return Some("Ljava/lang/annotation/Annotation;".to_owned());
        }
        if JAVA_LANG.contains(&simple) {
            return Some(format!("Ljava/lang/{simple};"));
        }
        if let Some(arity) = simple.strip_prefix("Function") {
            return arity
                .parse::<u32>()
                .ok()
                .filter(|arity| *arity <= 22)
                .map(|_| format!("Lkotlin/jvm/functions/{simple};"));
        }
    }
    if let Some(reflect) = name.strip_prefix("kotlin/reflect/KFunction") {
        return reflect
            .parse::<u32>()
            .ok()
            .filter(|arity| *arity <= 22)
            .map(|_| "Lkotlin/reflect/KFunction;".to_owned());
    }
    if let Some(collection) = name.strip_prefix("kotlin/collections/") {
        let base = collection.strip_prefix("Mutable").unwrap_or(collection);
        if COLLECTIONS.contains(&base) {
            return Some(format!("Ljava/util/{base};"));
        }
        return match collection {
            "Iterable" | "MutableIterable" => Some("Ljava/lang/Iterable;".to_owned()),
            "Map$Entry" | "MutableMap$MutableEntry" => Some("Ljava/util/Map$Entry;".to_owned()),
            _ => None,
        };
    }
    None
}

/// Whether a type is an anonymous object's class (`Spec$hidden$1`), which the field's descriptor names.
pub(super) fn anonymous_class_type(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if id.relative.rsplit('$').next().is_some_and(|last| last.chars().all(|c| c.is_ascii_digit())) && id.relative.contains('$'))
}

/// A local class of a function does not map back to its JVM name either: a property of that type
/// writes its field descriptor (derived from kotlinc output, probe `rec`: `val next: Node?` has the
/// field descriptor `LRecKt$f$Node;`).
pub(super) fn local_class_type(ty: &Type, facades: &Module<'_>) -> bool {
    matches!(ty, Type::Class { id, .. } if facades.is_declared_local(&id.internal_name()))
}

/// The `kotlin.jvm.internal.markers` interface a class directly implementing a mutable Kotlin collection interface
/// carries instead of `KMappedMarker` (derived from kotlinc output, probe `15u42a6b3baab`: `Cursor : MutableIterator`).
pub(super) fn mutable_marker(supertypes: &[Type]) -> Option<&'static str> {
    supertypes.iter().find_map(|ty| match ty {
        Type::Class { id, .. } => match &*id.internal_name() {
            "kotlin/collections/MutableIterable" => {
                Some("kotlin/jvm/internal/markers/KMutableIterable")
            }
            "kotlin/collections/MutableIterator" => {
                Some("kotlin/jvm/internal/markers/KMutableIterator")
            }
            "kotlin/collections/MutableCollection" => {
                Some("kotlin/jvm/internal/markers/KMutableCollection")
            }
            "kotlin/collections/MutableList" => Some("kotlin/jvm/internal/markers/KMutableList"),
            "kotlin/collections/MutableListIterator" => {
                Some("kotlin/jvm/internal/markers/KMutableListIterator")
            }
            "kotlin/collections/MutableSet" => Some("kotlin/jvm/internal/markers/KMutableSet"),
            "kotlin/collections/MutableMap" => Some("kotlin/jvm/internal/markers/KMutableMap"),
            "kotlin/collections/MutableMap$MutableEntry" => {
                Some("kotlin/jvm/internal/markers/KMutableMap$Entry")
            }
            _ => None,
        },
        _ => None,
    })
}
