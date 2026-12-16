//! The class file of one source class: its fields and constructor, its getters, its member functions,
//! and `kotlin.Metadata`. Only the shape the fixtures use is lowered: a public final class whose only
//! supertype is `Any`, a primary constructor whose parameters are all either `val` properties or
//! plain parameters, no other property, and final member functions.

use crate::module::Module;
use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{ClassNode, FieldNode, InnerClassNode, Insn, MethodNode};
use kt_front::check::{CheckedClass, CheckedFunction};
use kt_front::fir::{Capture, Expr};
use kt_front::symbols::FunctionSymbol;
use kt_front::symbols::{ClassKind, Modality, Origin, Owner, Visibility};
use kt_front::types::{Type, TypeArg, Variance};
use kt_metadata::{
    ABSTRACT_MODALITY, COMPANION_KIND, ConstructorSignature, DEFAULT_FLAGS, DELEGATION_MEMBER,
    ENUM_HAS_ENTRIES, ENUM_KIND, FUN_INTERFACE, FunctionSignature, INTERFACE_JVM_FLAGS,
    INTERFACE_KIND, OBJECT_KIND, OPEN_MODALITY, OPERATOR_FUNCTION, PRIVATE_VISIBILITY,
    PROTECTED_VISIBILITY, PropertySignature, RETURN_VALUE_STATUS, RETURN_VALUE_STATUS_IGNORABLE,
    SEALED_MODALITY, SYNTHESIZED_MEMBER, TypeArgRef, ValueParameter, encode_class,
};

use crate::code::{self, Code, Fields, TypeScope};
use crate::data;
use crate::data::method;
const OBJECT_DESCRIPTOR: &str = "Ljava/lang/Object;";
/// `Flags.IS_INNER`: the metadata flag of an inner class (bit 9).
const INNER_CLASS_FLAG: i32 = 1 << 9;
use crate::facade::{
    self, CLASS_KIND, JAVA_8_MAJOR_VERSION, annotation, lower_function, metadata_annotation,
    nullability,
};

const NOT_NULL: &str = "Lorg/jetbrains/annotations/NotNull;";
const LAZY: &str = "Lkotlin/Lazy;";

/// The id of the primary constructor's parameter at `index`: the checker declares them first.
const MARKER_DESCRIPTOR: &str = "Lkotlin/jvm/internal/DefaultConstructorMarker;";

fn index_id(index: usize) -> u32 {
    u32::try_from(index).expect("a constructor has fewer parameters than u32::MAX")
}

/// The class file of a source class, as a tree. `facades` names the facade of every source file.
/// The `this$0` fields that lead from an inner class to each class enclosing it, the outermost last
/// (`Outer$In$Deeper`: `Outer$In.this$0` of `Deeper`, then `Outer.this$0` of `In`). Empty for a class
/// that is not inner, or whose outer class is not inner (row 15u20d).
fn outer_chain(
    id: &kt_front::names::ClassId,
    facades: &Module<'_>,
) -> Result<Vec<(String, String, String)>, String> {
    let mut chain = Vec::new();
    let mut current = id.clone();
    while facades.is_inner(&current.internal_name()) {
        let outer = code::outer_class_name(&current)?;
        chain.push((
            current.internal_name(),
            "this$0".to_owned(),
            format!("L{outer};"),
        ));
        let Some((relative, _)) = current.relative.rsplit_once('.') else {
            break;
        };
        current = kt_front::names::ClassId::new(current.package.clone(), relative);
    }
    Ok(chain)
}

/// The `LOCAL` visibility of a local class, in the class flags of its metadata (`5 << 1`).
const LOCAL_VISIBILITY: i32 = 5 << 1;

pub fn class<'a>(
    checked: &CheckedClass<'a>,
    companion: Option<&CheckedClass<'a>>,
    source_file: &str,
    facades: &Module<'a>,
    module: Option<&str>,
    sealed_subclasses: &[String],
) -> Result<ClassNode, String> {
    let symbol = &checked.symbol;
    let name = symbol.id.internal_name();
    // The class's own type parameters are its header's `<...>`. An inner class of a generic class also reads its
    // outer class's type parameters in its members and supertypes, with the outer's names (derived from kotlinc
    // output, probe `u2`: `Iterator<TT;>`, `()TT;`, and no `<T>` on the class; row 15u38u2).
    let own_scope = class_type_scope(symbol)?;
    // An inner class's supertypes name the outer type parameters by ID (`TP#0` in kotlinc's metadata, probe `b13`),
    // and its own by name, as a named class does; so the outer scope is also the ID scope of its supertypes.
    let outer_scope = if symbol.is_inner {
        facades.class_type_scope(&code::outer_class_name(&symbol.id)?)
    } else {
        Vec::new()
    };
    // The metadata numbers the type parameters of the enclosing classes first, also for a nested class that is not
    // inner (`Check.Ok`'s `T` is `TP#1`, probe `p2`: `Outer<A, B>.N<U>` has `U` as `TP#2`). An inner class's scope
    // already holds them, and so does a local class's (`BiSpec$multi$1` names `IN` as `TP#0`, row 15u41l), so their
    // own references need no base.
    // An anonymous object (`BiSpec$multi$1`) is named by its number, and its scope holds them as well.
    let anonymous = name
        .rsplit('$')
        .next()
        .is_some_and(|last| !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()));
    let nested_base = !symbol.is_inner && !anonymous && !facades.is_declared_local(&name);
    let type_parameter_base = if symbol.is_inner {
        outer_scope.len() as i32
    } else if nested_base {
        code::enclosing_type_parameter_count(&name) as i32
    } else {
        0
    };
    let _type_parameter_base_guard =
        code::enter_metadata_type_param_base(if nested_base { type_parameter_base } else { 0 });
    // The outer's parameters come first: kotlinc's metadata numbers an inner class's own `V` after the outer `U`
    // (`TP#1`, probe `u5b`).
    let class_scope: Vec<_> = outer_scope
        .iter()
        .cloned()
        .chain(own_scope.iter().cloned())
        .collect();
    // The locals of the function that a local class's members read (row 15u37d3).
    let local_captures = if facades.is_declared_local(&name) {
        local_captures(checked, &class_scope, facades)?
    } else {
        Vec::new()
    };
    // The methods of an inner class read the outer instance from `this$0`.
    let class_fields = Fields {
        type_params: class_scope.clone(),
        outer: if symbol.is_inner {
            let outer = code::outer_class_name(&symbol.id)?;
            Some((outer.clone(), "this$0".to_owned(), format!("L{outer};")))
        } else {
            None
        },
        outer_chain: outer_chain(&symbol.id, facades)?,
        captured: local_captures
            .iter()
            .filter(|capture| capture.field)
            .map(|capture| {
                (
                    capture.id,
                    (capture.name.clone(), capture.descriptor.clone()),
                )
            })
            .collect(),
        captured_types: local_captures
            .iter()
            .filter(|capture| capture.field)
            .map(|capture| (capture.id, capture.ty.clone()))
            .collect(),
        ..Fields::default()
    };
    let class_names = metadata_type_parameters(symbol, facades, &class_scope)?;
    let delegated = symbol.properties.iter().any(|property| {
        property
            .declaration
            .is_some_and(|declaration| declaration.delegate.is_some())
    });
    if delegated
        && (symbol.is_value
            || symbol.visibility == Visibility::Local
            || !matches!(
                symbol.kind,
                ClassKind::Class | ClassKind::Object | ClassKind::Companion
            ))
    {
        return Err(format!(
            "class {name}: delegated properties are lowered only in classes and objects yet"
        ));
    }
    // A `Delegates` property of a companion is lowered as `observable` or `vetoable` of a reference or primitive
    // type (rows 15r44a1a2c2, 15r44a1a2c4, 15r44a1a2c9 for `private`).
    if symbol.kind == ClassKind::Companion
        && checked.property_initializers.iter().any(|initialized| {
            initialized
                .delegate_accessors
                .as_ref()
                .is_some_and(|accessors| accessors.interface)
        })
        && !companion_delegates_lowered(checked)
        && !companion_mixed_delegates_lowered(checked)
    {
        return Err(format!(
            "class {name}: a `Delegates` property of a companion is not lowered yet (row 15r44a1a2c9)"
        ));
    }
    if checked
        .property_initializers
        .iter()
        .any(|initialized| initialized.delegate_accessors.is_some())
        && !matches!(symbol.kind, ClassKind::Class | ClassKind::Object)
        && !(symbol.kind == ClassKind::Companion
            && (companion_delegates_lowered(checked)
                || companion_user_delegates_lowered(checked)
                || companion_mixed_delegates_lowered(checked)))
    {
        return Err(format!(
            "class {name}: a property delegate of a user class is lowered only in a class or object, or a companion with public user-class delegates alone (a `private`, `Map`, custom accessor or mixed delegate is not lowered yet, rows 15r44a1a5a1 to 15r44a1a5a4)"
        ));
    }
    if symbol.is_value {
        return crate::value::value_class(checked, companion, source_file, facades, module);
    }
    if symbol.kind == ClassKind::Interface {
        return interface_class(
            checked,
            companion,
            source_file,
            facades,
            module,
            sealed_subclasses,
        );
    }
    if symbol.visibility == Visibility::Local && !facades.is_declared_local(&name) {
        return anonymous_class(checked, source_file, facades, module);
    }
    if symbol.kind == ClassKind::Enum {
        return enum_class(checked, companion, source_file, module, facades);
    }
    if symbol.kind == ClassKind::Companion {
        return companion_class(checked, source_file, facades, module);
    }
    // The superclass is the supertype other than `Any`; its constructor call is the checked one.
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
    let open = symbol.modality == Modality::Open;
    let sealed = symbol.modality == Modality::Sealed;
    let abstract_class = symbol.modality == Modality::Abstract || sealed;
    let object = symbol.kind == ClassKind::Object;
    let private_constructor = object
        || sealed
        || symbol
            .constructors
            .first()
            .is_some_and(|constructor| constructor.visibility == Visibility::Private);
    // A private class is package-private in the class file (no `public`), with the private
    // visibility in its metadata.
    let private = symbol.visibility == Visibility::Private;
    // A local class of a function is public in its class file (kotlinc writes `public final`).
    let declared_local = symbol.visibility == Visibility::Local && facades.is_declared_local(&name);
    // An inner class keeps its outer instance in `this$0`.
    let outer_name = if symbol.is_inner {
        let outer = code::outer_class_name(&symbol.id)?;
        let outer_scope = facades.class_type_scope(&outer);
        // An inner class of a generic class keeps the outer type's arguments in its `this$0` and constructor
        // `Signature` (derived from kotlinc output, probe `g2`: `LOuter<TU;>;`, `(I)V`). Written for an inner class
        // of a class that is not inner itself, with no type parameters of its own, which reads none of the outer
        // class's type parameters and whose outer type no signature of the module names (`Outer<U>.In` as a
        // result is not written yet, row 15u38u3).
        // The outer types of an enclosing inner chain are named too: `Outer<U>.Mid` is the outer of `Outer$Mid$Leaf`'s
        // `this$0` (probe `u4`), so a chain with a generic class is refused where the outer class is inner.
        let generic_enclosing =
            outer_chain(&symbol.id, facades)?
                .iter()
                .any(|(_, _, descriptor)| {
                    !facades
                        .class_type_scope(&descriptor[1..descriptor.len() - 1])
                        .is_empty()
                });
        if generic_enclosing && facades.is_inner(&outer) {
            return Err(format!(
                "class {name}: an inner class of an inner class of a generic class is not lowered yet (row 15u38u4)"
            ));
        }
        if !outer_scope.is_empty() && facades.in_generic_inner_signature(&symbol.id.internal_name())
        {
            return Err(format!(
                "class {name}: an inner class of a generic class named by a signature (`Outer<U>.In`) is not lowered yet (row 15u38u3)"
            ));
        }
        Some(outer)
    } else {
        None
    };
    if !matches!(symbol.kind, ClassKind::Class | ClassKind::Object)
        || !(symbol.modality == Modality::Final || open || abstract_class)
        || !(symbol.visibility == Visibility::Public
            || symbol.visibility == Visibility::Internal
            || private
            || declared_local)
        || !symbol.enum_entries.is_empty()
        || (superclass.is_some() && !matches!(checked.super_call, Some(Expr::New { .. })))
    {
        return Err(format!(
            "class {name}: only public classes whose superclass is a source class with a checked constructor call are lowered yet"
        ));
    }
    // The JVM superclass of a built-in (`kotlin.Number` is `java/lang/Number`, derived from kotlinc output, probe `15u42a6b3a` p).
    let super_name = superclass
        .as_deref()
        .map_or_else(|| "java/lang/Object".to_owned(), code::jvm_name);
    // An internal class is public in the class file, and internal in its metadata (visibility 0).
    // A local class of a function has the visibility `LOCAL` in its metadata (derived from kotlinc
    // output, probe `lc1`: class flags `10`; upstream core/metadata/src/metadata.proto:Visibility, LOCAL = 5).
    let visibility = if private {
        PRIVATE_VISIBILITY
    } else if declared_local {
        LOCAL_VISIBILITY
    } else if symbol.visibility == Visibility::Internal {
        0
    } else {
        DEFAULT_FLAGS
    };
    let class_flags = if object && symbol.is_data {
        visibility + OBJECT_KIND + data::CLASS_FLAG
    } else if object {
        visibility + OBJECT_KIND
    } else if symbol.is_data {
        visibility + data::CLASS_FLAG
    } else if sealed {
        visibility + SEALED_MODALITY
    } else if abstract_class {
        visibility + ABSTRACT_MODALITY
    } else if open {
        visibility + OPEN_MODALITY
    } else {
        visibility
    };
    // An inner class has the inner flag in its metadata (`Flags.IS_INNER`, bit 9).
    let class_flags = if symbol.is_inner {
        class_flags + INNER_CLASS_FLAG
    } else {
        class_flags
    };
    // The constructors are the primary one, then the secondary ones in source order.
    if symbol.constructors.len() != checked.secondary.len() + 1 {
        return Err(format!("class {name}: one primary constructor is expected"));
    }
    let constructor = &symbol.constructors[0];
    // Each property must come from a constructor parameter, and be a read-only one.
    let parameters: Vec<&kt_front::symbols::ValueParam> = constructor.params.iter().collect();
    for property in &symbol.properties {
        let initialized = checked
            .property_initializers
            .iter()
            .any(|initialized| initialized.symbol.name == property.name);
        let custom_getter = property
            .declaration
            .is_some_and(|declaration| declaration.getter.is_some());
        let getter_expression = checked.property_initializers.iter().any(|initialized| {
            initialized.symbol.name == property.name && initialized.getter.is_some()
        });
        if property.receiver.is_some()
            || (property.constructor_parameter.is_none() && !initialized && !getter_expression)
            || (custom_getter && !getter_expression && property.constructor_parameter.is_none())
        {
            return Err(format!(
                "class {name}: only properties with an initializer or a constructor parameter are lowered yet"
            ));
        }
    }

    let mut fields = Vec::new();
    let mut methods = Vec::new();
    let mut companion_field_init: Vec<(String, String)> = Vec::new();
    // A private companion's field and `InnerClasses` entry are private (kotlinc, fixture `comppriv15r44a5d`).
    let companion_private =
        companion.is_some_and(|checked| checked.symbol.visibility == Visibility::Private);
    if let Some(companion) = &symbol.companion {
        let field = companion
            .relative
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_owned();
        fields.push(FieldNode {
            access: if companion_private {
                op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
            } else {
                op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
            },
            name: field.clone(),
            descriptor: format!("L{};", companion.internal_name()),
            signature: None,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: vec![annotation("Lorg/jetbrains/annotations/NotNull;")],
        });
        companion_field_init.push((companion.internal_name(), field));
    }
    if object {
        fields.push(FieldNode {
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
            name: "INSTANCE".to_owned(),
            descriptor: format!("L{name};"),
            signature: None,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: vec![annotation("Lorg/jetbrains/annotations/NotNull;")],
        });
    }
    let mut property_signatures = Vec::new();
    let mut getters = Vec::new();
    for property in &symbol.properties {
        let descriptor = code::descriptor(&property.ty)?;
        let invisible = nullability(&property.ty)
            .map(annotation)
            .into_iter()
            .collect();
        // A property with a getter expression and no initializer has no backing field. A delegated
        // property's field holds its delegate, `name$delegate`, which is a `Lazy`.
        let delegate = delegate_of(checked, &property.name);
        // An `override` or `open` property has the open modality in its flags.
        let overriding = overrides(property) || property.modality == Modality::Open;
        // A user-delegated private, public or open property is lowered (fixture `delegprop15r44a1a6`), and a
        // `lazy` private one (fixture `privdeleg15r44a1a6b`); an `override`, `internal` or `protected` delegated one is not yet.
        let user = user_delegate(checked, &property.name).is_some();
        if user
            && (!matches!(
                property.visibility,
                Visibility::Public | Visibility::Private
            ) || overrides(property))
        {
            return Err(format!(
                "class {name}: a delegate of an internal, protected or overriding property is not lowered yet (row 15r44a1a6a)"
            ));
        }
        let delegate_field = delegate
            .map(|delegate| delegate_descriptor(&property.name, delegate))
            .transpose()?;
        let is_abstract = property.modality == Modality::Abstract;
        // A `lateinit` property always has its field, public for a non-private one (fixture `lateinit15r19m`).
        let has_field = !is_abstract
            && (property.is_lateinit
                || delegate.is_some()
                || property.constructor_parameter.is_some()
                || checked.property_initializers.iter().any(|initialized| {
                    initialized.symbol.name == property.name && initialized.initializer.is_some()
                })
                // A property with default accessors and no initializer is assigned in an `init`
                // block: it has its field.
                || property.declaration.is_some_and(|declaration| {
                    declaration.getter.is_none()
                        && declaration.setter.is_none()
                        && declaration.initializer.is_none()
                        && declaration.delegate.is_none()
                        && !property.is_lateinit
                }));
        // A getter with no backing field that overrides a reference-typed getter keeps that type.
        let getter_type = if has_field {
            generic_getter_descriptor(checked, property, descriptor.clone())
        } else {
            overridden_getter_descriptor(
                checked,
                property,
                generic_getter_descriptor(checked, property, descriptor.clone()),
            )?
        };
        let is_const = code::is_const_property(property);
        let const_value = is_const
            .then(|| facades.const_value(&name, &property.name))
            .flatten();
        if has_field {
            let (field_name, field_descriptor, signature, annotations) = match &delegate_field {
                Some(lazy) => (
                    format!("{}$delegate", property.name),
                    lazy.clone(),
                    None,
                    vec![annotation("Lorg/jetbrains/annotations/NotNull;")],
                ),
                None => (
                    property.name.clone(),
                    descriptor.clone(),
                    generic_property_signature(&property.ty, &class_scope, facades)?,
                    invisible,
                ),
            };
            // An object's backing fields are static, set by its `<clinit>`, as kotlinc has them.
            let statics = if object || is_const {
                op::ACC_STATIC
            } else {
                0
            };
            let visibility_access = if (is_const || property.is_lateinit)
                && property.visibility != Visibility::Private
            {
                op::ACC_PUBLIC
            } else {
                op::ACC_PRIVATE
            };
            fields.push(FieldNode {
                // A `var`'s field is not final, but a delegate's field is always final (kotlinc).
                access: if property.is_var && delegate.is_none() {
                    visibility_access | statics
                } else {
                    visibility_access | op::ACC_FINAL | statics
                },
                name: field_name,
                descriptor: field_descriptor,
                signature,
                constant: const_value,
                visible_annotations: Vec::new(),
                // A `lateinit` field has no nullability annotation (fixture `lateinit15r19m`).
                invisible_annotations: if (is_const && property.visibility == Visibility::Private)
                    || property.is_lateinit
                {
                    Vec::new()
                } else {
                    annotations
                },
            });
        }
        let private = property.visibility == Visibility::Private;
        let internal = property.visibility == Visibility::Internal;
        let mangled = code::module_mangled(property);
        let protected = property.visibility == Visibility::Protected;
        let getter = if mangled {
            format!(
                "{}${}",
                crate::mangle::getter_name(&property.name, &property.ty),
                facades.module_suffix()
            )
        } else {
            crate::mangle::getter_name(&property.name, &property.ty)
        };
        let setter_mangled = if mangled {
            format!(
                "{}${}",
                crate::code::setter_name(&property.name),
                facades.module_suffix()
            )
        } else {
            crate::code::setter_name(&property.name)
        };
        property_signatures.push(PropertySignature {
            enum_constructor: false,
            declared: property
                .declaration
                .map_or(0, |declaration| declaration.line),
            order: property
                .declaration
                .map_or(0, |declaration| declaration.order),
            has_field,
            field_name: delegate_field
                .as_ref()
                .map(|_| format!("{}$delegate", property.name)),
            // A `private set` of a wider property is not the default setter: its flags are the not-default
            // bit and the setter's visibility, and its `value` parameter is written (kotlinc
            // `DescriptorSerializer.propertyProto`: `accessorFlags != defaultAccessorFlags`, `!setter.isDefault`).
            // A delegate's setter is not the default: its flags are the not-default bit and its visibility, and
            // its `<set-?>` parameter is written (kotlinc, fixture `delegprop15r44a1a`).
            // A `@PublishedApi` property writes its accessors' flags as `0` (derived from kotlinc output, fixture `publishedapi15u37i9`).
            explicit_accessor_flags: code::property_published_api(property),
            setter_flags: if user_delegate(checked, &property.name).is_some() && property.is_var {
                0x40 | (visibility_bits(property.visibility) << 1)
                    | if overriding { OPEN_BITS } else { 0 }
            } else {
                code::setter_flags(property)
            },
            setter_parameter: if user_delegate(checked, &property.name).is_some() && property.is_var
            {
                Some("<set-?>".to_owned())
            } else {
                code::setter_parameter_name(property)
            },
            // A written getter is not the default: its flags are that and its visibility.
            getter_flags: if property.declaration.is_some_and(|d| d.getter.is_some())
                || delegate.is_some()
            {
                0x40 | (visibility_bits(property.visibility) << 1)
                    | if overriding { OPEN_BITS } else { 0 }
            } else {
                0
            },
            type_parameter: code::type_parameter_reference(
                &class_scope,
                &class_scope,
                &property.ty,
            ),
            arguments: code::type_argument_refs(&class_scope, &class_scope, &property.ty)?,
            // The field's descriptor is written when the class id does not map to it (a type parameter,
            // a nullable primitive, an `Array`) or for an anonymous class (`field_descriptor_written`).
            field_descriptor: delegate_field.clone().or_else(|| {
                (has_field
                    && (field_descriptor_written(&property.ty, &descriptor)
                        || (anonymous_class_type(&property.ty)
                            || local_class_type(&property.ty, facades))))
                .then(|| descriptor.clone())
            }),
            // A `var` sets the `IS_VAR` flag. A `val` with a literal initializer sets `HAS_CONSTANT`,
            // which the default flags (`518`) carry too. A `const val` sets `IS_CONST | HAS_CONSTANT`.
            // An abstract property keeps its visibility (`protected abstract val`: `548`, probe `p2`).
            flags: if is_abstract {
                512 | (visibility_bits(property.visibility) << 1) | ABSTRACT_BITS
            } else if is_const {
                (visibility_bits(property.visibility) << 1) | 512 | (1 << 11) | HAS_CONSTANT_BIT
            } else {
                (if delegate.is_some() {
                    // A private user-delegated property keeps the private visibility (`514`) with `isDelegated`.
                    let base = if private {
                        514 | (1 << 15)
                    } else {
                        DELEGATED_PROPERTY_FLAGS
                    };
                    base | if overriding { OPEN_BITS } else { 0 }
                } else if private {
                    514
                } else if protected {
                    516 | if overriding { OPEN_BITS } else { 0 }
                } else if internal {
                    512 | if overriding { OPEN_BITS } else { 0 }
                } else if overriding {
                    518 | OPEN_BITS
                } else {
                    0
                })
                .max(if property.is_var && !private {
                    if protected {
                        516
                    } else if internal {
                        512
                    } else {
                        518
                    }
                } else {
                    0
                }) | if property.is_var {
                    IS_VAR_BIT | HAS_SETTER_BIT
                } else {
                    0
                } | if property.is_lateinit {
                    LATEINIT_BIT
                } else {
                    0
                } | if has_constant_initializer(checked, &property.name) && !property.is_var {
                    HAS_CONSTANT_BIT
                        | if private {
                            514
                        } else if protected {
                            516
                        } else if internal {
                            512
                        } else {
                            518
                        }
                } else {
                    0
                }
            },
            enhanced: property.ty.is_enhanced(),
            name: property.name.clone(),
            class_name: code::metadata_class(&property.ty)?,
            nullable: code::is_marked_nullable(&property.ty),
            alias: code::type_alias_ref(&class_scope, &class_scope, &property.ty)?,
            extension: property.ty.is_extension_function(),
            flexible: code::flexible_type_ref(&class_scope, &class_scope, &property.ty)?,
            backing_field_annotations: Vec::new(),
            jvm_flags: 0,
            // A private property's getter is in the metadata only when it has a body (kotlinc, fixture `privget15r19k`).
            getter_name: if (private
                && !code::has_custom_getter(property)
                && !user_delegate(checked, &property.name).is_some()
                && delegate.is_none())
                || is_const
            {
                String::new()
            } else {
                getter.clone()
            },
            getter_descriptor: format!("(){getter_type}"),
            // A `var` has a setter, unless it is private (then its field is written directly).
            setter_name: if property.is_var
                && (!private
                    || code::has_custom_setter(property)
                    || user_delegate(checked, &property.name).is_some())
                && (!code::private_setter(property)
                    || code::has_custom_setter(property)
                    || user_delegate(checked, &property.name).is_some())
            {
                setter_mangled
            } else {
                String::new()
            },
            setter_descriptor: if property.is_var
                && (!private
                    || code::has_custom_setter(property)
                    || user_delegate(checked, &property.name).is_some())
                && (!code::private_setter(property)
                    || code::has_custom_setter(property)
                    || user_delegate(checked, &property.name).is_some())
            {
                // The setter takes the field's type; a getter without a field keeps its own type.
                format!("({})V", if has_field { &descriptor } else { &getter_type })
            } else {
                String::new()
            },
            // A `@PublishedApi` property's annotation is on its `getX$annotations` method, named here
            // (derived from kotlinc output, fixture `publishedapi15u37i9`).
            annotations: if code::property_published_api(property) {
                vec![kt_metadata::MetaAnnotation::new("kotlin/PublishedApi")]
            } else {
                Vec::new()
            },
            synthetic_method: code::property_published_api(property)
                .then(|| format!("{getter}$annotations")),
        });
        // A `@PublishedApi` property has annotations: `HAS_ANNOTATIONS` (bit 0) is set, `513` for an internal one
        // (derived from kotlinc output, fixture `publishedapi15u37i9`).
        if code::property_published_api(property)
            && let Some(signature) = property_signatures.last_mut()
        {
            signature.flags |= 1;
        }
        // An override of a property of the standard library inherits its must-use return value
        // (`ReturnValueStatus.MUST_USE`, bits 17-18 of the property flags): `override val cause` of a
        // `Throwable` (kotlinc 2.4.21, measured on `LensFailure`).
        if overrides_stdlib_property(checked, &property.name)
            && let Some(signature) = property_signatures.last_mut()
        {
            let flags = if signature.flags == 0 {
                518
            } else {
                signature.flags
            };
            signature.flags = flags | MUST_USE_PROPERTY;
        }
        // A private property has no getter method, unless it has a custom getter: then the getter is written,
        // private (fixture `privget15r19k`).
        // A user-delegated private property has its getter (it calls `getValue`), as kotlinc writes it.
        if (property.visibility != Visibility::Private
            || code::has_custom_getter(property)
            || delegate.is_some())
            && !is_const
        {
            getters.push((property.clone(), getter, getter_type.clone()));
        }
    }

    // An inner class's constructor takes its outer instance first (`Outer$In.<init>(LOuter;)V`).
    let outer_descriptor = outer_name
        .as_deref()
        .map(|outer| format!("L{outer};"))
        .unwrap_or_default();
    // A local class's captured locals come before its parameters (`MainKt$f$A.<init>(I, I)V` takes `$k`, then `n`).
    let captured_descriptors: String = local_captures
        .iter()
        .map(|capture| capture.descriptor.as_str())
        .collect();
    let constructor_descriptor = format!(
        "({outer_descriptor}{captured_descriptors}{})V",
        parameters
            .iter()
            .map(|parameter| code::descriptor(&parameter.ty))
            .collect::<Result<String, _>>()?
    );
    let constructor_properties: Vec<_> = symbol
        .properties
        .iter()
        .filter(|property| property.constructor_parameter.is_some())
        .cloned()
        .collect();
    // Interface delegations (`: I by expr`): a delegate that directly names a primary constructor
    // `val` property reuses that property's field; any other expression gets a synthetic
    // `private final $$delegate_N` field initialized in `<init>`.
    let mut delegate_bindings: Vec<(String, String, &kt_front::check::CheckedDelegate<'_>)> =
        Vec::new();
    let mut delegate_inits: Vec<(String, String, &kt_front::check::CheckedDelegate<'_>)> =
        Vec::new();
    // The `$$delegate_N` fields come before the class's other instance fields (derived from kotlinc output: `Square`
    // of `: Shape by Rect(..)` with `val label`, `sweep y02`), so they are collected apart and put below.
    let mut delegate_fields: Vec<FieldNode> = Vec::new();
    for (idx, delegate) in checked.delegates.iter().enumerate() {
        let reused = if let Expr::GetLocal { id, .. } = &delegate.expr {
            checked.super_locals.get(*id as usize).and_then(|local| {
                constructor_properties
                    .iter()
                    .find(|p| p.name == local.name && !p.is_var)
            })
        } else {
            None
        };
        if let Some(prop) = reused {
            let prop_desc = code::descriptor(&prop.ty)?;
            delegate_bindings.push((prop.name.clone(), prop_desc, delegate));
        } else {
            let field_name = format!("$$delegate_{idx}");
            let (field_desc, field_sig) = match &delegate.expr {
                Expr::CallableReference { ty, .. } => {
                    let ret_ty = match ty {
                        Type::Class { args, .. } => args.last().and_then(|arg| match arg {
                            kt_front::types::TypeArg::Type(_, t) => Some(t.clone()),
                            _ => None,
                        }),
                        _ => None,
                    };
                    let ret_sig = match ret_ty {
                        Some(ret) => {
                            let d = code::generic_descriptor(&ret, &class_scope)?;
                            if d == "V" {
                                "Lkotlin/Unit;".to_owned()
                            } else {
                                crate::lambda::boxed(&d)
                            }
                        }
                        None => "Ljava/lang/Object;".to_owned(),
                    };
                    (
                        "Lkotlin/reflect/KFunction;".to_owned(),
                        Some(format!("Lkotlin/reflect/KFunction<{ret_sig}>;")),
                    )
                }
                other => {
                    let d = code::descriptor(&other.ty())?;
                    let sig = generic_property_signature(&other.ty(), &class_scope, facades)?;
                    (d, sig)
                }
            };
            delegate_fields.push(FieldNode {
                access: op::ACC_PRIVATE | op::ACC_FINAL | op::ACC_SYNTHETIC,
                name: field_name.clone(),
                descriptor: field_desc.clone(),
                signature: field_sig,
                constant: None::<Constant>,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            });
            delegate_inits.push((field_name.clone(), field_desc.clone(), delegate));
            delegate_bindings.push((field_name, field_desc, delegate));
        }
    }
    // After the leading static fields (an object's `INSTANCE`, derived from kotlinc output: `StdErrEvents`
    // of `events.kt` has `INSTANCE` then `$$delegate_0`).
    let delegate_at = fields
        .iter()
        .take_while(|field| field.access & op::ACC_STATIC != 0)
        .count();
    fields.splice(delegate_at..delegate_at, delegate_fields);
    // A captured local that a member reads is a `final synthetic` field after the class's other fields, in
    // capture order (derived from kotlinc output, probe `cap2`: `n`, then `$s`, `$z`, `$k`).
    for capture in local_captures.iter().filter(|capture| capture.field) {
        fields.push(FieldNode {
            access: op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: capture.name.clone(),
            descriptor: capture.descriptor.clone(),
            signature: capture.field_signature.clone(),
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
    }
    let constructor_initializers: &[kt_front::check::CheckedProperty<'_>] = if object {
        &[]
    } else {
        &checked.property_initializers
    };
    // An object's `init` blocks are in its static initializer, with its properties (see `object_initializer`).
    let constructor_init_blocks: &[(u32, u32, kt_front::fir::Body<'_>)] =
        if object { &[] } else { &checked.init_blocks };
    let class_file = match symbol.origin {
        Origin::Source { file } => file,
        _ => 0,
    };
    // A primary constructor with a value class parameter is private, with a synthetic public constructor
    // that takes a `DefaultConstructorMarker` (see `mangle::constructor_marked`).
    let mangled_constructor = symbol.kind == ClassKind::Class
        && crate::mangle::constructor_marked(parameters.iter().map(|parameter| &parameter.ty));
    let metadata_constructor_descriptor = if mangled_constructor {
        let close = constructor_descriptor.rfind(')').unwrap_or(0);
        format!(
            "{}Lkotlin/jvm/internal/DefaultConstructorMarker;)V",
            &constructor_descriptor[..close]
        )
    } else {
        constructor_descriptor.clone()
    };
    // The outer instance is a final synthetic field, after the class's other fields (derived from
    // kotlinc output: `final Outer this$0;` is last in `Outer$In`).
    // The outer type of an inner class of a generic class has the outer's type parameters as arguments
    // (derived from kotlinc output, probe `g2`: `this$0` is `LOuter<TU;>;`).
    let outer_signature = outer_name.as_deref().and_then(|outer| {
        let scope = facades.class_type_scope(outer);
        (!scope.is_empty()).then(|| {
            format!(
                "L{outer}<{}>;",
                scope
                    .iter()
                    .map(|(_, name)| format!("T{name};"))
                    .collect::<String>()
            )
        })
    });
    let outer_signature_needed = outer_signature.is_some();
    if let Some(outer) = &outer_name {
        fields.push(FieldNode {
            access: op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: "this$0".to_owned(),
            descriptor: format!("L{outer};"),
            signature: outer_signature,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
    }
    // The inline markers of the primary constructor and the secondary ones share one count, numbered in
    // source order (derived from kotlinc output, probes `p2` to `p4` and `15u48baaaab`). The primary's steps
    // (`init` blocks and property initializers) run in the order of the class body; each secondary constructor
    // is generated as the steps pass its `order`, on the shared count, so the markers of all of them are
    // numbered in that order, whether the secondaries come before, between or after the steps.
    let mut shared_markers = std::collections::HashMap::new();
    let mut secondary_methods = Vec::new();
    let mut next_secondary = 0;
    let mut secondary_hook = |before: Option<u32>,
                              markers: &mut std::collections::HashMap<String, u32>|
     -> Result<(), String> {
        while let Some(secondary) = checked.secondary.get(next_secondary)
            && before.is_none_or(|order| secondary.order < order)
        {
            secondary_methods.push(secondary_constructor(
                &name,
                secondary,
                facades,
                outer_name.as_deref(),
                markers,
            )?);
            next_secondary += 1;
        }
        Ok(())
    };
    let (mut constructor, constructor_lambdas) = constructor_method(
        &name,
        class_file,
        checked.start_line,
        checked.constructor_line,
        &parameters,
        &constructor_descriptor,
        constructor_properties.as_slice(),
        checked.super_call.as_ref(),
        &checked.super_locals,
        &delegate_inits,
        constructor_initializers,
        constructor_init_blocks,
        facades,
        private_constructor,
        mangled_constructor,
        outer_name.as_deref(),
        &local_captures,
        &mut shared_markers,
        &mut secondary_hook,
    )?;
    secondary_hook(None, &mut shared_markers)?;
    if mangled_constructor {
        constructor.access = (constructor.access & !op::ACC_PUBLIC) | op::ACC_PRIVATE;
    }
    // A constructor of an inner class of a generic class has a `Signature` without the outer instance
    // (derived from kotlinc output, probe `g2`: `(I)V`).
    if parameters
        .iter()
        .any(|parameter| generic_needed(&parameter.ty, &class_scope))
        || local_captures
            .iter()
            .any(|capture| capture.generic.is_some())
        || outer_signature_needed
    {
        let mut text = String::from("(");
        for capture in &local_captures {
            text.push_str(capture.generic.as_deref().unwrap_or(&capture.descriptor));
        }
        for parameter in &parameters {
            text.push_str(&code::parameter_generic_descriptor(
                &parameter.ty,
                &class_scope,
                facades,
            )?);
        }
        text.push_str(")V");
        constructor.signature = Some(text);
    }
    // A primary constructor with `@JvmOverloads` has the annotation, as its overloads do.
    if symbol.constructors[0].flags.jvm_overloads {
        constructor
            .invisible_annotations
            .push(annotation("Lkotlin/jvm/JvmOverloads;"));
    }
    methods.push(constructor);
    // The lambdas of the constructors' default values (`_init_$lambda$0`) follow the class's
    // functions, after the lambdas of the primary constructor's body.
    let mut default_lambdas = Vec::new();
    if checked.constructor_defaults.iter().any(Option::is_some) {
        let (method, produced) = constructor_default_method(
            &name,
            class_file,
            &checked.super_locals,
            checked.constructor_line,
            checked.constructor_end_line,
            &parameters,
            &checked.constructor_defaults,
            facades,
            outer_name.as_deref(),
        )?;
        methods.push(method);
        default_lambdas.extend(produced);
    }
    // The members of the class are in the order of their declarations, as kotlinc writes them: a
    // property's getter and setter, a secondary constructor (with its `$default`), a function (with
    // its `$default`), each at its line.
    // The outer instance of an inner class's getter is its `this$0` field, as its methods read it.
    let getter_fields = Fields {
        outer: if symbol.is_inner {
            let outer = code::outer_class_name(&symbol.id)?;
            Some((outer.clone(), "this$0".to_owned(), format!("L{outer};")))
        } else {
            None
        },
        outer_chain: outer_chain(&symbol.id, facades)?,
        ..Fields::default()
    };
    let mut groups: Vec<((u32, u32), Vec<MethodNode>)> = Vec::new();
    let mut property_groups: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for (property, getter, descriptor) in &getters {
        // A getter is on the line of its property, or of its constructor parameter.
        let line = property_line(property, checked);
        let body = checked
            .property_initializers
            .iter()
            .find(|initialized| initialized.symbol.name == property.name)
            .and_then(|initialized| initialized.getter.as_ref());
        let getter_locals = checked
            .property_initializers
            .iter()
            .find(|initialized| initialized.symbol.name == property.name)
            .map(|initialized| initialized.locals.as_slice())
            .unwrap_or(&[]);
        let getter_field = checked
            .property_initializers
            .iter()
            .find(|initialized| initialized.symbol.name == property.name)
            .and_then(|initialized| initialized.getter_field);
        let mut method = if property.modality == Modality::Abstract {
            MethodNode {
                // An abstract `protected` property's getter is `protected abstract` (probe `p2`, row 15u43q1a).
                access: abstract_accessor_visibility(property) | op::ACC_ABSTRACT,
                name: getter.clone(),
                descriptor: format!("(){descriptor}"),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: nullability(&property.ty)
                    .map(annotation)
                    .into_iter()
                    .collect(),
                visible_parameter_annotations: Vec::new(),
                annotable_parameters: None,
                invisible_parameter_annotations: Vec::new(),
                code: None,
            }
        } else if user_delegate(checked, &property.name).is_some_and(|a| a.map) {
            let delegate_field = match delegate_of(checked, &property.name) {
                Some(delegate) => delegate_descriptor(&property.name, delegate)?,
                None => return Err(format!("{}: a delegate is missing", property.name)),
            };
            delegated_map_getter(
                &name,
                line,
                property,
                getter,
                descriptor,
                &delegate_field,
                user_delegate_index(checked, &property.name),
                object,
                None,
            )?
        } else if user_delegate(checked, &property.name).is_some_and(|a| a.interface) {
            let delegate_field = match delegate_of(checked, &property.name) {
                Some(delegate) => delegate_descriptor(&property.name, delegate)?,
                None => return Err(format!("{}: a delegate is missing", property.name)),
            };
            delegated_interface_getter(
                &name,
                line,
                property,
                getter,
                descriptor,
                &delegate_field,
                user_delegate_index(checked, &property.name),
                object,
            )?
        } else if let Some(accessors) = user_delegate(checked, &property.name) {
            let (get, _) = accessor_descriptors(accessors, &property.name, descriptor)?;
            let delegate_field = match delegate_of(checked, &property.name) {
                Some(delegate) => delegate_descriptor(&property.name, delegate)?,
                None => return Err(format!("{}: a delegate is missing", property.name)),
            };
            delegated_user_getter(
                &name,
                line,
                property,
                getter,
                descriptor,
                (&delegate_field, &get),
                user_delegate_index(checked, &property.name),
                object,
                None,
            )
        } else if delegate_of(checked, &property.name).is_some() {
            // The platform check of a `lazy` whose initializer's value is a Java call's result.
            let platform = delegate_of(checked, &property.name)
                .and_then(lazy_platform_text)
                .filter(|_| !code::is_nullable(&property.ty));
            delegated_getter(
                &name,
                line,
                property,
                getter,
                descriptor,
                platform.as_deref(),
                object,
            )?
        } else {
            getter_method(
                &name,
                line,
                property,
                getter,
                descriptor,
                body,
                getter_field,
                getter_locals,
                None,
                Some(&getter_fields),
                facades,
            )?
        };
        method.signature = generic_property_signature(&property.ty, &class_scope, facades)?
            .map(|signature| format!("(){signature}"));
        property_groups.insert(property.name.clone(), groups.len());
        groups.push((
            member_key(line, property_order(checked, &property.name)),
            vec![method],
        ));
    }
    // A private property has no setter method, unless it has a custom setter: then the setter is
    // written, private (kotlinc, fixture `privset15r19k`).
    for property in symbol.properties.iter().filter(|p| {
        let user = user_delegate(checked, &p.name).is_some();
        p.is_var
            && (p.visibility != Visibility::Private || code::has_custom_setter(p) || user)
            && (!code::private_setter(p) || code::has_custom_setter(p) || user)
    }) {
        let descriptor = code::descriptor(&property.ty)?;
        let line = property_line(property, checked);
        // A setter written with a body is lowered from it (row 15r19j); an object's would be a static method.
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
        let mut method = match custom {
            // An object's setter is an instance method that stores the static backing field (fixture `objset15r19k`).
            Some((setter, locals)) => {
                custom_setter_method(&name, property, &descriptor, setter, locals, None, facades)?
            }
            None => match user_delegate(checked, &property.name) {
                Some(accessors) if accessors.map => {
                    let delegate_field = match delegate_of(checked, &property.name) {
                        Some(delegate) => delegate_descriptor(&property.name, delegate)?,
                        None => return Err(format!("{}: a delegate is missing", property.name)),
                    };
                    delegated_map_setter(
                        &name,
                        line,
                        property,
                        &descriptor,
                        &delegate_field,
                        user_delegate_index(checked, &property.name),
                        object,
                        None,
                    )?
                }
                Some(accessors) if accessors.interface => {
                    let delegate_field = match delegate_of(checked, &property.name) {
                        Some(delegate) => delegate_descriptor(&property.name, delegate)?,
                        None => return Err(format!("{}: a delegate is missing", property.name)),
                    };
                    delegated_interface_setter(
                        &name,
                        line,
                        property,
                        &descriptor,
                        &delegate_field,
                        user_delegate_index(checked, &property.name),
                        object,
                    )?
                }
                Some(accessors) => {
                    let (_, set) = accessor_descriptors(accessors, &property.name, &descriptor)?;
                    let Some(set) = set else {
                        return Err(format!("{}: a `var` has no setValue", property.name));
                    };
                    let delegate_field = match delegate_of(checked, &property.name) {
                        Some(delegate) => delegate_descriptor(&property.name, delegate)?,
                        None => return Err(format!("{}: a delegate is missing", property.name)),
                    };
                    delegated_user_setter(
                        &name,
                        line,
                        property,
                        &descriptor,
                        &delegate_field,
                        &set,
                        user_delegate_index(checked, &property.name),
                        object,
                        None,
                    )
                }
                None => setter_method(&name, line, property, &descriptor, facades),
            },
        };
        method.signature = generic_property_signature(&property.ty, &class_scope, facades)?
            .map(|signature| format!("({signature})V"));
        match property_groups.get(&property.name) {
            Some(&index) => groups[index].1.push(method),
            None => groups.push((
                member_key(line, property_order(checked, &property.name)),
                vec![method],
            )),
        }
    }
    // A `@PublishedApi` property's `getX$annotations` follows its accessors (kotlinc: `getListeners`, `setCount`,
    // `getCount$annotations`; derived from kotlinc output, fixture `publishedapi15u37i9`).
    for property in symbol.properties.iter() {
        if code::property_published_api(property)
            && !jvm_static_property(property)
            && let Some(&index) = property_groups.get(&property.name)
        {
            let getter = crate::mangle::getter_name(&property.name, &property.ty);
            groups[index].1.push(published_annotations_method(
                &getter,
                property.visibility == Visibility::Private,
            ));
        }
    }
    for (secondary, mut constructor) in checked.secondary.iter().zip(secondary_methods) {
        // A secondary constructor of an inner class of a generic class has a `Signature` without the outer instance
        // (derived from kotlinc output, probe `u6`: `Outer$In(LOuter;Ljava/lang/String;)V` with `(Ljava/lang/String;)V`).
        if outer_name
            .as_deref()
            .is_some_and(|outer| !facades.class_type_scope(outer).is_empty())
        {
            if secondary
                .symbol
                .params
                .iter()
                .any(|parameter| parameter.vararg_element.is_some())
            {
                return Err(format!(
                    "class {name}: a secondary constructor with a vararg of an inner class of a generic class is not lowered yet (row 15u38u6v)"
                ));
            }
            let mut text = String::from("(");
            for parameter in &secondary.symbol.params {
                text.push_str(&code::parameter_generic_descriptor(
                    &parameter.ty,
                    &class_scope,
                    facades,
                )?);
            }
            text.push_str(")V");
            constructor.signature = Some(text);
        }
        let mut group = vec![constructor];
        if secondary.defaults.iter().any(Option::is_some) {
            let sec_params: Vec<&kt_front::symbols::ValueParam> =
                secondary.symbol.params.iter().collect();
            let (method, produced) = constructor_default_method(
                &name,
                class_file,
                &secondary.locals,
                secondary.line,
                // A constructor without a body: the stub returns on the delegation's closing line too.
                if secondary.body.is_none() {
                    secondary.delegation_end_line
                } else {
                    secondary.line
                },
                &sec_params,
                &secondary.defaults,
                facades,
                outer_name.as_deref(),
            )?;
            group.push(method);
            default_lambdas.extend(produced);
        }
        groups.push((member_key(secondary.line, Some(secondary.order)), group));
    }

    let mut signatures = Vec::new();
    let mut lambdas = constructor_lambdas;
    lambdas.extend(default_lambdas);
    // The line of each function's lambdas, after the constructor's (line 0).
    let mut lambda_lines = vec![0; lambdas.len()];
    // A class that implements a function type: its `invoke` overrides the generic `invoke`, so it
    // returns the boxed result, and the generic `invoke` is a bridge to it.
    let function_arity = symbol.supertypes.iter().find_map(|ty| match ty {
        Type::Class { args, .. } if crate::lambda::is_function_type(ty) => Some(args.len() - 1),
        Type::Class { id, .. } => facades.function_arity(&id.internal_name()),
        _ => None,
    });
    let mut invoke_descriptor = None;
    let mut overloads = Vec::new();
    let mut local_methods: Vec<MethodNode> = Vec::new();
    // The `@JvmOverloads` constructors of the primary constructor come first among the overloads.
    let primary = &symbol.constructors[0];
    if primary.flags.jvm_overloads && checked.constructor_defaults.iter().any(Option::is_some) {
        overloads.extend(constructor_overload_methods(
            &name,
            &primary.params.iter().collect::<Vec<_>>(),
            &checked.constructor_defaults,
            if primary.visibility == Visibility::Private {
                op::ACC_PRIVATE
            } else {
                op::ACC_PUBLIC
            },
        )?);
    }
    for function in &checked.functions {
        let overrides_invoke = function_arity.is_some_and(|arity| {
            function.symbol.name == "invoke"
                && function.symbol.params.len() == arity
                && invoke_overrides_function_type(symbol, function, facades)
        });
        let fields = Fields {
            boxed_return: overrides_invoke || overrides_generic_primitive(checked, function),
            inherited_operator: inherits_operator(checked, function),
            library_return_status: library_return_status(checked, function),
            protected_override: inherits_protected_visibility(checked, function),
            ..class_fields.clone()
        };
        let (method, produced, signature) =
            lower_function(function, facades, Some(&name), &fields)?;
        if overrides_invoke {
            invoke_descriptor = Some(method.descriptor.clone());
        }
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
        for lambda in produced {
            if facades.is_local_function_method(&name, &lambda.name) {
                local_methods.push(lambda);
            } else {
                lambdas.push(lambda);
            }
        }
        let mut default_methods = crate::facade::default_method(function, facades, Some(&name))?;
        if !default_methods.is_empty() {
            group.push(default_methods.remove(0));
            lambdas.extend(default_methods);
        }
        lambda_lines.resize(lambdas.len(), line);
        groups.push((member_key(line, Some(function.order)), group));
        signatures.push(signature);
    }
    groups.sort_by_key(|(key, _)| *key);
    methods.extend(groups.into_iter().flat_map(|(_, group)| group));
    // The local functions of the members follow them (kotlinc writes `dfs$visit` after the members and
    // before `Graph()`, probe `lf4`).
    methods.extend(local_methods);
    // The `@JvmOverloads` wrappers are added to the end of the class's functions.
    methods.extend(overloads);
    let invoke_bridge =
        function_type_invoke_bridge(checked, &name, function_arity, invoke_descriptor)?;
    if symbol.is_data && object {
        let simple = symbol
            .id
            .relative
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_owned();
        let package = symbol.id.package.replace('/', ".");
        let dotted = if package.is_empty() {
            symbol.id.relative.clone()
        } else {
            format!("{package}.{}", symbol.id.relative)
        };
        methods.extend(data::object_members(&name, &simple, &dotted));
        signatures.extend(data::object_metadata());
    } else if symbol.is_data {
        methods.extend(data::members(
            &name,
            &constructor_properties,
            &checked.functions,
            &class_scope,
            facades,
        )?);
        signatures.extend(data::metadata(
            &name,
            &constructor_properties,
            &checked.functions,
            &class_scope,
            facades,
        )?);
    }
    // Interface delegation methods (`: (Req) -> R by handler`, `: Events by System.err::println`):
    // emitted after data-class members and before synthetic bridges.
    let mut delegated_bridges = Vec::new();
    // The delegated methods, which no inherited default method forwards to `DefaultImpls`.
    let mut delegated_methods: Vec<(String, String)> = Vec::new();
    // The members of an interface delegation that the class does not declare forward to the delegate
    // (`override fun greet()` is declared, `count()` is forwarded), as kotlinc writes them.
    for (field_name, field_desc, delegate) in &delegate_bindings {
        if crate::lambda::is_function_type(&delegate.interface) {
            continue;
        }
        let Type::Class { id: interface, .. } = &delegate.interface else {
            continue;
        };
        let (owner, interface_call) = delegation_call_owner(
            delegate,
            field_desc,
            &code::jvm_name(&interface.internal_name()),
            facades,
        );
        let delegation = delegation_members(
            &name,
            field_name,
            field_desc,
            &owner,
            interface_call,
            delegate,
            checked,
            checked.start_line,
            &class_scope,
            facades,
        )?;
        delegated_methods.extend(
            delegation
                .methods
                .iter()
                .map(|m| (m.name.clone(), m.descriptor.clone())),
        );
        methods.extend(delegation.methods);
        delegated_bridges.extend(delegation.bridges);
        for sig in delegation.functions {
            insert_non_declared_function(&mut signatures, sig);
        }
        for sig in delegation.properties {
            let pos = property_signatures
                .iter()
                .position(|s: &PropertySignature| {
                    s.declared == u32::MAX && s.name.as_str() > sig.name.as_str()
                })
                .unwrap_or(property_signatures.len());
            property_signatures.insert(pos, sig);
        }
    }
    for (field_name, field_desc, delegate) in &delegate_bindings {
        if crate::lambda::is_function_type(&delegate.interface) {
            let (fn_params, fn_ret) = crate::lambda::function_types(&delegate.interface)?;
            let already_declared = checked
                .functions
                .iter()
                .any(|f| f.symbol.name == "invoke" && f.symbol.params.len() == fn_params.len());
            if !already_declared {
                let (delegated_method, bridge, sig) = delegated_function_invoke(
                    &name,
                    checked.line,
                    field_name,
                    field_desc,
                    &fn_params,
                    &fn_ret,
                    &class_scope,
                    facades,
                )?;
                methods.push(delegated_method);
                if let Some(b) = bridge {
                    delegated_bridges.push(b);
                }
                // Insert delegated metadata signature in alphabetical order among synthesized
                // (`declared == u32::MAX`) functions (e.g. `equals`, `hashCode`, `invoke`, `toString`).
                let pos = signatures
                    .iter()
                    .position(|s| s.declared == u32::MAX && s.name.as_str() > sig.name.as_str())
                    .unwrap_or(signatures.len());
                signatures.insert(pos, sig);
            }
        }
    }
    let (stubs, stub_bridges) = collection_stub_members(
        &name,
        checked.start_line,
        checked,
        &delegated_methods,
        &class_scope,
        facades,
    )?;
    methods.extend(stubs);
    methods.extend(abstract_list_bridges(
        &name,
        checked.start_line,
        checked,
        &class_scope,
        facades,
    )?);
    let inherits_char_sequence = superclass
        .as_deref()
        .is_some_and(|s| crate::code::implements_char_sequence(facades, s));
    // A source superclass that is itself a `Number` passes its bridges on (`kotlin/Number` is the direct case).
    let direct_number = superclass.as_deref() == Some("kotlin/Number");
    let inherits_number = superclass
        .as_deref()
        .is_some_and(|s| s != "kotlin/Number" && crate::code::implements_number(facades, s));
    methods.extend(char_sequence_abstract_members(
        checked,
        &name,
        inherits_char_sequence,
        facades,
    )?);
    delegated_bridges.extend(java_collection_bridges(
        &name,
        superclass.as_deref().unwrap_or("java/lang/Object"),
        checked.start_line,
        checked,
        &class_scope,
        facades,
    )?);
    let mut zero_arg_at: Option<usize> = None;
    // When every primary constructor parameter has a default value, kotlinc emits a zero-arg
    // constructor after the class's member functions and data-class members (before lambda helpers).
    // An inner class takes its outer instance, so it has no `()` constructor (derived from kotlinc output, probe
    // `pd`: `inner class In(val k: Int = 4, val s: String = "z")` has the `$default` constructor only).
    if !private_constructor
        && outer_name.is_none()
        && !parameters.is_empty()
        && checked.constructor_defaults.len() == parameters.len()
        && checked.constructor_defaults.iter().all(Option::is_some)
    {
        zero_arg_at = Some(methods.len());
        methods.push(zero_arg_default_constructor(&name, &parameters)?);
    }
    // An object's static initializer is lowered with its lambdas, which kotlinc writes in declaration
    // order: each property's initializer lambdas before the lambdas of the functions declared after
    // that property (derived from kotlinc output: `ServerFilters`, and `Header`, where
    // `injectAcceptContentHeaders$lambda$0` sits between `CONTENT_TYPE$lambda$0` and `LINK$lambda$0$0`).
    let object_init = if object {
        let (initializer, init_lambdas) = object_initializer(
            &name,
            class_file,
            facades,
            &checked.property_initializers,
            &checked.init_blocks,
        )?;
        let first_property = checked
            .property_initializers
            .iter()
            .filter(|property| property.initializer.is_some() || property.delegate.is_some())
            .map(|property| property.line)
            .min()
            .unwrap_or(u32::MAX);
        lambda_lines.resize(lambdas.len(), 0);
        let mut ordered: Vec<(u32, MethodNode)> = lambda_lines
            .iter()
            .copied()
            .zip(lambdas.drain(..))
            .collect();
        for lambda in init_lambdas {
            // An `init` block's lambda is placed by its own first line (`_init_$lambda$N` is no property's).
            let line = property_lambda_line(&lambda.name, &checked.property_initializers)
                .or_else(|| lambda_source_line(&lambda))
                .unwrap_or(first_property);
            let at = ordered
                .iter()
                .position(|(other, _)| *other > line)
                .unwrap_or(ordered.len());
            ordered.insert(at, (line, lambda));
        }
        lambdas = ordered.into_iter().map(|(_, method)| method).collect();
        Some(initializer)
    } else {
        None
    };
    // The getters of local delegated properties come before the lambdas of the class (row 15u35a2).
    let (getters, lambdas): (Vec<_>, Vec<_>) = lambdas
        .into_iter()
        .partition(|method| facades.is_delegate_getter(&name, &method.name));
    methods.extend(getters);
    methods.extend(lambdas);
    let sealed_marker = if sealed || mangled_constructor {
        Some(sealed_marker_constructor(
            &name,
            &parameters,
            &constructor_descriptor,
        )?)
    } else {
        None
    };
    // The companion's statics (its `<clinit>` and the lambdas of its delegates) are built before the forwarders:
    // kotlinc writes the outer class's delegate lambda before the `@JvmStatic` forwarders of a delegated property
    // (derived from kotlinc output, fixture `jvmstaticdel15r44a5b1`).
    let mut companion_parts = match companion {
        Some(companion_checked) if !companion_field_init.is_empty() => {
            let delegates = user_delegate_entries(&checked.property_initializers)?;
            Some(companion_statics(
                checked,
                companion_checked,
                facades,
                &delegates,
            )?)
        }
        _ => None,
    };
    if let Some((_, lambdas, _)) = companion_parts.as_mut() {
        methods.extend(std::mem::take(lambdas));
    }
    // The static bridges of a companion's `@JvmStatic` members come before the bridges of overrides,
    // which kotlinc makes later (`Uri.of` before `compareTo(Object)`).
    if let Some(companion_checked) = companion {
        methods.extend(jvm_static_bridges(checked, companion_checked, facades)?);
    }
    // The generic `invoke` bridge of declared overrides precedes `override_bridges` (so `override_bridges`
    // does not duplicate it); delegated `invoke` bridges follow `override_bridges` (`compareTo`, then `invoke`).
    let bridges_start = methods.len();
    methods.extend(invoke_bridge);
    // Function and property overrides share one pass in declaration order (`override val key` before `fun setValue`).
    let merged_start = methods.len();
    let mut member_groups = Vec::new();
    override_bridges_grouped(checked, &name, &mut methods, false, &mut member_groups)?;
    property_override_bridges(checked, &name, &mut methods, &mut member_groups)?;
    order_bridges_by_declaration(&mut methods, merged_start, &member_groups);
    methods.extend(delegated_bridges);
    let bridges_end = methods.len();
    methods.extend(abstract_mutable_list_int_bridges(
        &name,
        checked.start_line,
        checked,
    )?);

    let value_parameters = parameters
        .iter()
        .map(|parameter| {
            let (class_name, arguments, vararg_element) = match &parameter.vararg_element {
                Some(element) => (
                    code::vararg_class_name(element),
                    if code::is_primitive_vararg(element) {
                        Vec::new()
                    } else {
                        code::type_args_refs(
                            &class_scope,
                            &class_scope,
                            &[kt_front::types::TypeArg::Type(
                                kt_front::types::Variance::Invariant,
                                element.clone(),
                            )],
                        )?
                    },
                    Some(Box::new(code::type_signature_ref(
                        &class_scope,
                        &class_scope,
                        element,
                    )?)),
                ),
                None => (
                    code::metadata_class(&parameter.ty)?,
                    code::type_argument_refs(&class_scope, &class_scope, &parameter.ty)?,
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
                    &class_scope,
                    &class_scope,
                    &parameter.ty,
                ),
                arguments,
                declares_default: parameter.has_default,
                alias: code::type_alias_ref(&class_scope, &class_scope, &parameter.ty)?,
                extension: parameter.ty.is_extension_function(),
                vararg_element,
                flexible: None,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let super_name_metadata = superclass.unwrap_or_else(|| "kotlin/Any".to_owned());
    let superclass_arguments = match superclass_type {
        Some(ty) => code::type_argument_refs(&outer_scope, &class_scope, ty)?,
        None => Vec::new(),
    };
    let superclass_alias = match superclass_type {
        Some(ty) => code::type_alias_ref(&outer_scope, &class_scope, ty)?,
        None => None,
    };
    // The outer class of an inner superclass, written as the supertype's outer type.
    let superclass_outer = match superclass_type {
        Some(ty) => code::metadata_outer(facades, ty)?,
        None => None,
    };
    let (mut interfaces, interface_metadata) =
        interface_supertypes_in(&symbol.supertypes, facades, &outer_scope, &class_scope)?;
    let mut signature = class_signature(
        &super_name,
        &symbol.supertypes,
        facades,
        &own_scope,
        &class_scope,
    )?;
    // A class implementing a read-only Kotlin collection interface carries `KMappedMarker` in its
    // JVM interfaces list and generic `Signature` (not in `kotlin.Metadata`).
    let has_readonly_collection = interfaces.iter().any(|i| {
        matches!(
            i.as_str(),
            "java/lang/Iterable"
                | "java/util/Collection"
                | "java/util/List"
                | "java/util/Set"
                | "java/util/Map"
                | "java/util/Iterator"
                | "java/util/ListIterator"
                | "java/util/Map$Entry"
        )
    });
    // A `MutableMap.MutableEntry` carries `KMutableMap$Entry` instead, and no `KMappedMarker` (derived from kotlinc
    // output, probe `15u42a6b3ba`, `class E : MutableMap.MutableEntry<String, Int>`: interfaces and `Signature` end in
    // `KMutableMap$Entry`).
    // A class implementing a mutable collection interface carries the `KMutable*` marker of that interface instead
    // (derived from kotlinc output, probe `15u42a6b3baab`: `Cursor : MutableIterator<String>` has `KMutableIterator`
    // in its interfaces and `Signature`).
    if let Some(marker) = has_readonly_collection
        .then(|| mutable_marker(&symbol.supertypes))
        .flatten()
    {
        if !interfaces.iter().any(|i| i == marker) {
            interfaces.push(marker.to_owned());
            if let Some(sig) = signature.as_mut() {
                sig.push_str(&format!("L{marker};"));
            }
        }
    } else if has_readonly_collection
        && !interfaces
            .iter()
            .any(|i| i == "kotlin/jvm/internal/markers/KMappedMarker")
    {
        interfaces.push("kotlin/jvm/internal/markers/KMappedMarker".to_owned());
        if let Some(sig) = signature.as_mut() {
            sig.push_str("Lkotlin/jvm/internal/markers/KMappedMarker;");
        }
    }
    let mut bridged: Vec<(String, String)> = delegated_methods;
    let mut forwarder_bridges: Vec<MethodNode> = Vec::new();
    let forwarders_start = methods.len();
    inherited_default_forwarders(
        &name,
        &interfaces,
        checked,
        &super_name,
        &class_scope,
        facades,
        checked.start_line,
        &mut bridged,
        &mut methods,
        &mut forwarder_bridges,
    )?;
    // The bridges come after the forwarders of the interfaces' default methods, the bridges of
    // the class's own members first (kotlinc's `BridgeLowering` runs after the forwarders are made).
    // The zero-argument constructor comes after the forwarders too (derived from kotlinc output:
    // `RequestContexts()` after `restrictFrom`).
    let forwarders = methods.len() > forwarders_start;
    if !forwarder_bridges.is_empty() || forwarders {
        let own: Vec<MethodNode> = methods.drain(bridges_start..bridges_end).collect();
        if forwarders && let Some(at) = zero_arg_at {
            let constructor = methods.remove(at);
            methods.push(constructor);
        }
        methods.extend(own);
        methods.extend(forwarder_bridges);
    }
    char_sequence_bridges(checked, &name, inherits_char_sequence, &mut methods)?;
    number_bridges(checked, &name, inherits_number, &mut methods)?;
    number_abstract_members(checked, &name, direct_number, &mut methods)?;
    // The erased bridges of the stubs come after the property getters' bridges (`getKey()Object`
    // of `Map.Entry`, then `setValue(Object)`), as BridgeLowering visits the declarations in order.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:lower
    methods.extend(stub_bridges);
    // The initializers come after the stub bridges (`<clinit>` of a companion class after the
    // `Map` stubs of `WwwAuthenticate`), derived from kotlinc output.
    if let Some(initializer) = object_init {
        methods.push(initializer);
    }
    // A class with a property delegated to a user class has `$$delegatedProperties`, the `KProperty` of
    // those properties, built in `<clinit>` after its other methods. It is the class's first field.
    let user_delegates = user_delegate_entries(&checked.property_initializers)?;
    // A member function's user or `Map` delegate (`val n by D()`) has its `$$delegatedProperties` here too, built in
    // `<clinit>`, with a `PropertyReference0Impl` named `<v#N>` and flags `0` (derived from kotlinc output, probe
    // `memberdeleg15u35a2b`: `K.$$delegatedProperties` is the class's first field).
    // A member's local user delegate shares the array with the class's delegated properties, in source order
    // (`class_delegated_refs`); an object or a class with a companion is not lowered yet (row 15u35a2bb).
    let local_user = checked.local_delegates.iter().any(|local| local.user);
    if local_user && (!companion_field_init.is_empty() || object) {
        return Err(format!(
            "class {name}: a member's local user delegate in an object or with a companion is not lowered yet (row 15u35a2bb)"
        ));
    }
    // With a companion, the array is built first in the outer class's `<clinit>`, before the companion
    // instance (derived from kotlinc output, probe `classcompdeleg15u41e`): one static initializer.
    let companion_delegates: &[(String, String, bool)] = if companion_field_init.is_empty() {
        &[]
    } else {
        &user_delegates
    };
    if let Some((companion_name, field)) = companion_field_init.first() {
        match companion {
            Some(_) => {
                let (statics, _, initializer) = companion_parts
                    .take()
                    .ok_or_else(|| format!("{name}: a companion's statics are expected"))?;
                fields.extend(statics);
                methods.push(initializer);
            }
            None => methods.push(companion_initializer(
                &name,
                companion_name,
                field,
                facades,
                companion_delegates,
            )),
        }
    }
    if !user_delegates.is_empty() || local_user {
        // An object's `$$delegatedProperties` follows its `INSTANCE` field (fixture `delegprop15r44a1a5`);
        // a class's follows its `Companion` field, which kotlinc writes first (probe `classcompdeleg15u41e`).
        let at = if object {
            1
        } else {
            fields
                .iter()
                .position(|field| {
                    companion_field_init
                        .iter()
                        .any(|(_, name)| *name == field.name)
                })
                .map_or(0, |at| at + 1)
        };
        fields.insert(
            at,
            FieldNode {
                access: op::ACC_STATIC | op::ACC_FINAL | 0x1000,
                name: DELEGATED_PROPERTIES.to_owned(),
                descriptor: DELEGATED_PROPERTIES_DESC.to_owned(),
                signature: Some("[Lkotlin/reflect/KProperty<Ljava/lang/Object;>;".to_owned()),
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            },
        );
        // An object's `<clinit>` builds the array first, in `object_initializer`; a class with a
        // companion builds it in the companion's initializer.
        if !object && companion_field_init.is_empty() {
            methods.push(delegated_refs_initializer(
                &name,
                &class_delegated_refs(checked)?,
            ));
        }
    }
    let secondary_signatures = checked
        .secondary
        .iter()
        .map(|secondary| secondary_signature(secondary, &class_scope, outer_name.as_deref()))
        .collect::<Result<Vec<_>, String>>()?;
    let class_deprecation = checked
        .deprecated
        .clone()?
        .map(crate::facade::deprecation_of);
    let class_meta_annotations: Vec<kt_metadata::MetaAnnotation> = class_deprecation
        .iter()
        .map(|d| d.meta.clone())
        .chain(
            checked
                .binary_annotations
                .iter()
                .map(|class| kt_metadata::MetaAnnotation {
                    class: class.clone(),
                    arguments: Vec::new(),
                }),
        )
        .collect();
    // The interfaces declared before the superclass are written first (the supertypes keep their
    // declaration order in the metadata).
    let interfaces_before_superclass = superclass_type.map_or(0, |superclass| {
        symbol
            .supertypes
            .iter()
            .take_while(|supertype| !std::ptr::eq(*supertype, superclass))
            .count()
    });
    let (d1, d2) = encode_class(
        &name,
        class_flags,
        &super_name_metadata,
        &superclass_arguments,
        superclass_alias.as_ref(),
        superclass_outer.as_deref(),
        &interface_metadata,
        interfaces_before_superclass,
        Some(&ConstructorSignature {
            jvm_name: None,
            parameters: value_parameters,
            descriptor: metadata_constructor_descriptor,
            // The metadata records a sealed class's private constructor as protected, and an
            // object's and other classes' as private.
            flags: match (private_constructor, object, sealed) {
                (true, true, _) | (true, false, false) => PRIVATE_VISIBILITY,
                (true, false, true) => PROTECTED_VISIBILITY,
                // An internal constructor has visibility 0 (`Flags.VISIBILITY`), which is written.
                (false, _, _) => match symbol.constructors.first().map(|c| c.visibility) {
                    Some(Visibility::Internal) => INTERNAL_VISIBILITY,
                    Some(Visibility::Protected) => PROTECTED_VISIBILITY,
                    _ => DEFAULT_FLAGS,
                },
            },
            // A primary constructor with `@JvmOverloads` records the annotation in the metadata.
            annotations: if symbol
                .constructors
                .first()
                .is_some_and(|c| c.flags.jvm_overloads)
            {
                vec![kt_metadata::MetaAnnotation::new("kotlin/jvm/JvmOverloads")]
            } else {
                Vec::new()
            },
        }),
        &secondary_signatures,
        &property_signatures,
        &signatures,
        sealed_subclasses,
        &[],
        companion_simple_name(symbol).as_deref(),
        &symbol.nested,
        module,
        0,
        // A local class keeps its plain name in the metadata (`MainKt$countDown$Tick`).
        facades.is_declared_local(&name),
        &class_names,
        None,
        &class_meta_annotations,
        facades.inner_outers(),
        type_parameter_base,
        // The local delegated properties of the member functions (`class_local_variable`, row 15u35a2a).
        &checked
            .local_delegates
            .iter()
            .map(facade::local_delegate_signature)
            .collect::<Result<Vec<_>, String>>()?,
    );
    // A local class of a function names the file facade and the function (`EnclosingMethod`); kotlinc
    // writes the function's JVM descriptor (derived from kotlinc output, probe `lc1`: `MainKt.countDown`).
    let local_outer = if facades.is_declared_local(&name) {
        let enclosing = checked
            .enclosing
            .as_ref()
            .ok_or_else(|| format!("class {name}: a local class without its enclosing function"))?;
        let kt_front::symbols::Origin::Source { file } = enclosing.origin else {
            return Err(format!("class {name}: a local class of a library function"));
        };
        Some((
            facades.facade_of(file).to_owned(),
            Some((
                code::method_name(enclosing),
                code::function_descriptor(enclosing)?,
            )),
        ))
    } else {
        None
    };
    // The class itself when it is nested, then the nested classes of the class in declaration order.
    let mut inner_classes: Vec<InnerClassNode> = Vec::new();
    if symbol.is_inner {
        inner_classes.push(nested_entry(symbol));
    } else if facades.is_declared_local(&name) {
        // A local class lists itself, with its simple name and no outer class (derived from kotlinc
        // output, probe `lc1`; `noparen` probe: a class that no code of its own refers to).
        inner_classes.push(InnerClassNode {
            name: name.clone(),
            outer: None,
            inner: Some(symbol.id.short_name().to_owned()),
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
        });
    } else if symbol.id.relative.contains('.') {
        inner_classes.push(inner_class_entry(&symbol.id));
    }
    inner_classes.extend(symbol.nested.iter().map(|nested| {
        inner_class_entry(&kt_front::names::ClassId::new(
            symbol.id.package.clone(),
            format!("{}.{nested}", symbol.id.relative),
        ))
    }));
    if companion_private && let Some(companion) = companion {
        let name = companion.symbol.id.internal_name();
        for entry in inner_classes.iter_mut().filter(|entry| entry.name == name) {
            entry.access = op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL;
        }
    }
    let mut visible_annotations = Vec::new();
    if let Some(deprecation) = &class_deprecation {
        visible_annotations.push(deprecation.class_file.clone());
    }
    visible_annotations.push(metadata_annotation(CLASS_KIND, d1, d2));
    // The synthetic marker constructor of a sealed class (or of a class with a value class parameter)
    // is the class's last method, after the inherited default forwarders and the bridges: kotlinc adds
    // it when it lowers the class's private constructor access, after the other methods (derived from
    // kotlinc output, fixture `r15u37m_sealed_ctor`: `describe()` bridge, then `Shape(DefaultConstructorMarker)`).
    methods.extend(sealed_marker);
    // kotlinc writes no nullability annotations in a local class (derived from kotlinc output, probes
    // `lc1`, `k2`, `props`: no `@NotNull` on a getter, a method or a field of it).
    if facades.is_declared_local(&name) {
        for method in &mut methods {
            method.invisible_annotations.clear();
            method.invisible_parameter_annotations.clear();
        }
        for field in &mut fields {
            field.invisible_annotations.clear();
        }
    }
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: {
            let public = if private { 0 } else { op::ACC_PUBLIC };
            let deprecated = if class_deprecation.is_some() {
                op::ACC_DEPRECATED
            } else {
                0
            };
            let base = if abstract_class {
                public | op::ACC_SUPER | op::ACC_ABSTRACT
            } else if open {
                public | op::ACC_SUPER
            } else {
                public | op::ACC_FINAL | op::ACC_SUPER
            };
            base | deprecated
        },
        name,
        signature,
        super_name: Some(super_name),
        interfaces: interfaces.clone(),
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: local_outer,
        copy_order: false,
        header_outer: None,
        inner_classes,
        visible_annotations,
        invisible_annotations: checked
            .binary_annotations
            .iter()
            .map(|class| annotation(&format!("L{class};")))
            .collect(),
        fields,
        methods,
    })
}

/// `static { INSTANCE = new C(); }`: the static initializer of an `object`, with no line numbers.
/// The declaration line of the property whose initializer lambda is `name` (`LINK$lambda$0$0` is
/// `LINK`'s, and a `by lazy` lambda `standardTypes_delegate$lambda$0` is `standardTypes`'s).
fn property_lambda_line(
    name: &str,
    initializers: &[kt_front::check::CheckedProperty<'_>],
) -> Option<u32> {
    let prefix = name.split("$lambda$").next()?;
    initializers
        .iter()
        .find(|property| {
            let property_name = &property.symbol.name;
            prefix == property_name || prefix == format!("{property_name}_delegate")
        })
        .map(|property| property.line)
}

/// The smallest line of a lambda method, which is the line of its lambda expression.
fn lambda_source_line(method: &MethodNode) -> Option<u32> {
    method
        .code
        .as_ref()?
        .lines
        .iter()
        .map(|(_, line)| *line)
        .min()
}

fn object_initializer<'a>(
    class: &str,
    file: usize,
    facades: &Module<'a>,
    initializers: &[kt_front::check::CheckedProperty<'a>],
    init_blocks: &[(u32, u32, kt_front::fir::Body<'a>)],
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    code.owner = class.to_owned();
    // The initializers' inlined lines are mapped in the source map of the class's file.
    code.file = file;
    let start = code.new_label();
    code.mark(start);
    // `$$delegatedProperties` is built first, before the instance (derived from kotlinc output: `Obj`).
    let user_delegates = user_delegate_entries(initializers)?;
    if !user_delegates.is_empty() {
        emit_delegated_properties(&mut code, class, &user_delegates);
    }
    code.insn(Insn::Type(op::NEW, class.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        class.to_owned(),
        "INSTANCE".to_owned(),
        format!("L{class};"),
    ));
    // The properties are initialized after the instance is set, and their references are enclosed by the object.
    code.reference_scope = Some(class.to_owned());
    // kotlinc generates an object's `<clinit>` after its other methods, lambda methods included, so its
    // inlined lines come after theirs in the source map (derived from kotlinc output:
    // `ServerFilters$ValidateRequestTracingHeaders`).
    let lines = facades.begin_lambda_lines(file);
    let initialized = initialize_properties_and_inits(
        &mut code,
        class,
        facades,
        initializers,
        init_blocks,
        true,
        None,
        &mut no_secondaries,
    );
    facades.end_lambda_lines(file, lines, "<clinit>", "()V");
    initialized?;
    if !user_delegates.is_empty() {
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

/// `public Foo(String name) { checkNotNullParameter; super(); this.name = name; }`: the parameters
/// are null-checked as kotlinc checks them, the super constructor is called, and each `val` is
/// stored in its field. The line of the class declaration is set at the super call.
/// A secondary constructor: its parameters are checked as the primary's are, the `this(...)` (or
/// `super(...)`) call is made on `this`, and then the body runs. A `vararg` parameter makes the
/// method `ACC_VARARGS`. The line is the delegation's, as kotlinc sets it.
fn secondary_constructor<'a>(
    class: &str,
    checked: &kt_front::check::CheckedConstructor<'a>,
    facades: &Module<'a>,
    outer: Option<&str>,
    markers: &mut std::collections::HashMap<String, u32>,
) -> Result<MethodNode, String> {
    let symbol = &checked.symbol;
    let mut code = Code::default();
    // The local classes and markers of a constructor are named in the class's scope.
    code.owner = class.to_owned();
    code.function_name = "_init_".to_owned();
    // The inline markers of the class's constructors share one count, in source order (derived from kotlinc
    // output, probe `p3`: `$i$a$-also-A$1` for the secondary, `$2` for the `init` between two of them).
    code.marker_counts = std::mem::take(markers);
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.set_names(&checked.locals);
    // An inner class's secondary constructor takes the outer instance first, which its delegation passes on
    // (the primary constructor stores it, so the secondary one does not).
    let outer_slot =
        outer.map(|outer| code.anonymous_parameter("this$0", &format!("L{outer};"), start));
    let mut descriptors = Vec::new();
    if let Some(outer) = outer {
        descriptors.push(format!("L{outer};"));
    }
    for (parameter, id) in symbol.params.iter().zip(&checked.parameters) {
        let descriptor = code::parameter_descriptor(parameter)?;
        code.parameter(*id, &descriptor, start);
        descriptors.push(descriptor);
    }
    let mut parameter_annotations = Vec::new();
    for (parameter, id) in symbol.params.iter().zip(&checked.parameters) {
        parameter_annotations.push(
            nullability(&parameter.ty)
                .map(annotation)
                .into_iter()
                .collect(),
        );
        if nullability(&parameter.ty) == Some(NOT_NULL) {
            let (slot, _) = code.slot_of(*id)?;
            code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            code.insn(Insn::Ldc(Constant::String(parameter.name.clone())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    let delegation = checked.delegation.as_ref().ok_or_else(|| {
        format!("{class}: a secondary constructor without a delegation is not lowered yet")
    })?;
    let Expr::New {
        constructor,
        args,
        line,
        ..
    } = delegation
    else {
        return Err(format!(
            "{class}: a delegation of a constructor is expected"
        ));
    };
    let Owner::Class(target) = &constructor.owner else {
        return Err(format!("{class}: a constructor of a class is expected"));
    };
    code.line(*line);
    code.insn(Insn::Var(op::ALOAD, 0));
    if let Some(slot) = outer_slot {
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
    }
    // Each argument on its own line gets that line's entry, and the call's line is restored after them
    // (kotlinc's delegating call, derived from kotlinc output).
    let mask =
        code::arguments_with_lines(&mut code, facades, constructor, args, *line, true, true)?;
    if mask != 0 {
        return Err(format!(
            "{class}: default arguments of a delegation are not lowered yet"
        ));
    }
    // A delegating call whose last argument is an inline call (`this(HashMap<Int, Long>().also { .. })`) writes the call's
    // line again at the `invokespecial`, after the argument's expansion (derived from kotlinc output, row 15u48baaaaa).
    if matches!(args.last(), Some(kt_front::fir::Argument::Value(Expr::Call { function, .. })) if function.flags.inline)
    {
        code.line_again(*line);
    }
    let target_descriptor = {
        let descriptor = code::function_descriptor(constructor)?;
        let rest = format!("{}V", &descriptor[..=descriptor.rfind(')').unwrap_or(0)]);
        match outer {
            Some(outer) => format!("(L{outer};{}", &rest[1..]),
            None => rest,
        }
    };
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        target.internal_name(),
        "<init>".to_owned(),
        target_descriptor,
        false,
    ));
    if let Some(body) = &checked.body {
        match body {
            Expr::Block {
                statements,
                end_line,
                ..
            } => {
                for statement in statements {
                    code::statement(&mut code, facades, statement)?;
                }
                // The return is on the closing brace's line, as a function's is; on the delegation's
                // line too, where kotlinc writes it again (`Second(int)`, `line 21: 49`).
                code.line_mark_again(*end_line);
            }
            _ => {
                return Err(format!(
                    "{class}: a constructor body that is not a block is not lowered yet"
                ));
            }
        }
    }
    // A constructor without a body returns on the line of its delegation's closing parenthesis.
    if checked.body.is_none() {
        code.line(checked.delegation_end_line);
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    *markers = std::mem::take(&mut code.marker_counts);
    let vararg = symbol
        .params
        .last()
        .is_some_and(|parameter| parameter.vararg_element.is_some());
    let access = match symbol.visibility {
        Visibility::Private => op::ACC_PRIVATE,
        Visibility::Protected => op::ACC_PROTECTED,
        _ => op::ACC_PUBLIC,
    } | if vararg { op::ACC_VARARGS } else { 0 };
    let mut node = method(
        access,
        "<init>",
        format!("({})V", descriptors.concat()),
        code,
        end,
        Vec::new(),
        parameter_annotations,
    );
    // The parameter annotations of an inner class's constructor list the Kotlin parameters only.
    node.annotable_parameters = outer.map(|_| symbol.params.len());
    Ok(node)
}

/// The secondary constructors of a class, generated as the primary constructor's steps pass them: called with the
/// `order` of the next step (or `None` for the end), on the markers' count the steps share.
type MarkerHook<'h> =
    dyn FnMut(Option<u32>, &mut std::collections::HashMap<String, u32>) -> Result<(), String> + 'h;

/// The hook of a method with no secondary constructors to generate.
fn no_secondaries(
    _: Option<u32>,
    _: &mut std::collections::HashMap<String, u32>,
) -> Result<(), String> {
    Ok(())
}

#[allow(clippy::too_many_arguments)]
/// Runs the initializers of the body properties and the `init { ... }` blocks in the order they are
/// declared in the class body (`order`): a constructor's, or an object's static initializer's.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InitializersLowering.kt:InitializersLoweringBase.extractInitializers
// (the class's declarations in order: fields and anonymous initializers, each in its place).
fn initialize_properties_and_inits<'a>(
    code: &mut Code<'a>,
    class: &str,
    facades: &Module<'a>,
    initializers: &[kt_front::check::CheckedProperty<'a>],
    init_blocks: &[(u32, u32, kt_front::fir::Body<'a>)],
    statics: bool,
    after: Option<u32>,
    hook: &mut MarkerHook<'_>,
) -> Result<(), String> {
    enum Step<'b, 'a> {
        Prop(&'b kt_front::check::CheckedProperty<'a>),
        Init(&'b kt_front::fir::Body<'a>),
    }
    // Each step with its line: a property's declaration line, a block's start line.
    let mut steps: Vec<(u32, u32, Step<'_, 'a>)> = initializers
        .iter()
        .map(|prop| (prop.order, prop.line, Step::Prop(prop)))
        .chain(
            init_blocks
                .iter()
                .map(|(order, line, body)| (*order, *line, Step::Init(body))),
        )
        .collect();
    steps.sort_by_key(|(order, _, _)| *order);
    for index in 0..steps.len() {
        // The constructors declared before this step are generated first, on the shared markers' count.
        let mut markers = std::mem::take(&mut code.marker_counts);
        let before = hook(Some(steps[index].0), &mut markers);
        code.marker_counts = markers;
        before?;
        // The line of the code after this step: the next step's, or `after` for the last one.
        let next_line = steps.get(index + 1).map(|(_, line, _)| *line).or(after);
        match &steps[index].2 {
            Step::Prop(prop) => {
                initialize_properties(code, class, facades, std::slice::from_ref(prop), statics)?;
            }
            Step::Init(body) => initialize_block(code, facades, body, next_line)?,
        }
    }
    Ok(())
}

/// Runs one `init { ... }` block: its statements, as a block of kotlinc's `SYNTHESIZED_INIT_BLOCK` origin.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InitializersLowering.kt:InitializersLoweringBase.handleAnonymousInitializer
// The block's own line gets a `nop` only when its first statement is on another line; on one line
// the statement's entry covers it (derived from kotlinc output: `InitOrder`, `init { println(..) }`
// on line 3, has no `nop` at its start; `S3`, with `init {` on line 6 and `println` on line 7, has one).
// Its end line is written again after the last statement, even on the same line (`InitOrder` line 3 at 39).
fn initialize_block<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &kt_front::fir::Body<'a>,
    next_line: Option<u32>,
) -> Result<(), String> {
    // The lambdas of an `init` block are methods named after `_init_`, in a class's constructor and in an
    // object's or companion's static initializer alike (derived from kotlinc output, probes `h` and `O`:
    // `K` has `_init_$lambda$0` and `_init_$lambda$1` around the property `a$lambda$0`, and `O`'s `init`
    // has `_init_$lambda$0`). The counter is shared with the constructor's other `_init_` lambdas.
    let function = std::mem::replace(&mut code.function_name, "_init_".to_owned());
    let result = initialize_block_statements(code, facades, body, next_line);
    code.function_name = function;
    result
}

fn initialize_block_statements<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &kt_front::fir::Body<'a>,
    next_line: Option<u32>,
) -> Result<(), String> {
    let saved = code.save_slots();
    code.set_names(&body.locals);
    if let Some(expr) = &body.body {
        match expr {
            Expr::Block {
                statements,
                line,
                end_line,
                ..
            } => {
                code.line(*line);
                let first_on_line = statements
                    .first()
                    .and_then(statement_line)
                    .is_some_and(|first| first == *line);
                if !first_on_line {
                    code.op(op::NOP);
                }
                // The block's locals end with it, before its end marker (derived from kotlinc output, probe
                // `Holder`: `val k` in the first `init` block has its range end at the block's `nop`).
                let scope = code.open_scope();
                for statement in statements {
                    code::statement(code, facades, statement)?;
                }
                let end_of_locals = code.here();
                code.close_scope(scope, end_of_locals);
                // The block's end is marked as kotlinc's `markLineNumber(startOffset = false)` does it: not
                // when the line is the last one's (`v03`, `init { }` on the class line, derived from kotlinc output).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitBlock
                let mapped = code.map_line(*end_line);
                code.line_mark(mapped);
                // The end gets a `nop` only when the code after it is on another line (derived from
                // kotlinc output: `OneLine`, `init { .. }` and `val b` both on line 7, has none;
                // `InitOrder`, with `val b` on line 4, has one; `WithCompanion`, last, has none). A block on one
                // line has it only when its last statement is an inline call (`init { println(..) }`, `Gap`); `init
                // { total += 1 }` has none (probes `c1` `A` and `C`; sweep `s15u37d`, `Acc`).
                let ends_inline = matches!(
                    statements.last(),
                    Some(kt_front::fir::Statement::Expr(Expr::Call { function, .. })) if function.flags.inline
                );
                if next_line.is_some_and(|next| next != *end_line)
                    && (*line != *end_line || ends_inline)
                {
                    code.op(op::NOP);
                }
            }
            other => {
                code::statement(
                    code,
                    facades,
                    &kt_front::fir::Statement::Expr(other.clone()),
                )?;
            }
        }
    }
    code.free_temporaries(saved);
    Ok(())
}

/// The line of a statement that has one of its own, for ordering a block's own line against it.
fn statement_line(statement: &kt_front::fir::Statement<'_>) -> Option<u32> {
    match statement {
        kt_front::fir::Statement::Expr(expr) => Some(expr.line()),
        kt_front::fir::Statement::Local { line, .. } => Some(*line),
        _ => None,
    }
}

/// A constant that is the JVM default of its field's type: zero of a number, `false`, `null`, or the
/// zero char (a field starts with it, so kotlinc stores none).
fn is_default_constant(value: &kt_front::fir::Constant) -> bool {
    use kt_front::fir::Constant;
    match value {
        Constant::Int(v) => *v == 0,
        Constant::Long(v) => *v == 0,
        Constant::Short(v) => *v == 0,
        Constant::Byte(v) => *v == 0,
        Constant::Double(v) => v.to_bits() == 0,
        Constant::Float(v) => v.to_bits() == 0,
        Constant::Char(v) => *v == 0,
        Constant::Boolean(v) => !*v,
        Constant::Null => true,
        Constant::String(_) => false,
    }
}

fn initialize_properties<'a>(
    code: &mut Code<'a>,
    class: &str,
    facades: &Module<'a>,
    initializers: &[kt_front::check::CheckedProperty<'a>],
    statics: bool,
) -> Result<(), String> {
    for initialized in initializers {
        if code::is_const_property(&initialized.symbol) {
            continue;
        }
        code.set_names(&initialized.locals);
        code.lambda_count = 0;
        if let Some(delegate) = &initialized.delegate {
            let field = format!("{}$delegate", initialized.symbol.name);
            let lazy = delegate_descriptor(&initialized.symbol.name, delegate)?;
            code.line(initialized.line);
            // An instance property's field is stored on `this`; an object's static field needs no receiver.
            if !statics {
                code.insn(Insn::Var(op::ALOAD, 0));
            }
            let saved = code.save_slots();
            // A `Delegates.observable` copy is named `special`, enclosed by the constructor (or the static
            // initializer of an object), as an inline call in a field initializer is (derived from kotlinc
            // output: `Thermostat$special$$inlined$observable$1`, fixture `observable15r44a1a2`).
            let interface = initialized
                .delegate_accessors
                .as_ref()
                .is_some_and(|accessors| accessors.interface);
            // An array literal (`intArrayOf(1, 2)`) as the initial value of a `Delegates` property takes its
            // temporary in the initial value's slot, in `library.rs` (`late_call`, `is_array_literal`), as kotlinc
            // does (derived from kotlinc output, row 15r44a1a2f, probe `obsarray15r44a1a2f`).
            // An object's `Delegates` property (its copy in `<clinit>`) has no SMAP in kotlinc's output (probe
            // `s2`); refused until measured (row 15r44a1a2c1).

            // A `Delegates.observable` delegate has no lambda class, so its markers are named after the
            // property (`$i$a$-observable-Thermostat$target$2`), not `target_delegate`.
            let function = std::mem::replace(
                &mut code.function_name,
                if interface {
                    initialized.symbol.name.clone()
                } else {
                    format!("{}_delegate", initialized.symbol.name)
                },
            );
            // A `Delegates.observable` copy is named `special`, enclosed by the constructor (or the static
            // initializer of an object), as an inline call in a field initializer is (derived from kotlinc
            // output: `Thermostat$special$$inlined$observable$1`, fixture `observable15r44a1a2`). Its marker
            // is the second of its property (`$2`: the first number is taken by the delegate itself).
            let copy = interface.then(|| {
                code.initializer_copy.replace((
                    "special".to_owned(),
                    if statics { "<clinit>" } else { "<init>" }.to_owned(),
                ))
            });
            // The markers of the delegate are numbered from the property's own count, not the constructor's.
            let saved_markers = code.method_markers;
            if interface {
                let base = code.marker_base();
                code.marker_counts.insert(base, 1);
            }
            // Its classes are named after the property (`Owner$x$2`) and enclosed by the constructor.
            let class_scope = code.class_scope.replace(initialized.symbol.name.clone());
            // The inline markers of a class's delegate are named after the property (`$i$a$-mapValues-Settings$theme$2`),
            // while its lambdas keep `theme_delegate` (derived from kotlinc output, probe `e12`).
            let saved_accessor = code
                .accessor_marker
                .replace(initialized.symbol.name.clone());
            let saved_enclosing = if !statics {
                code.enclosing_method.replace("<init>".to_owned())
            } else {
                code.enclosing_method.clone()
            };
            let pushed = code::expression(code, facades, delegate);
            if let Some(copy) = copy {
                code.initializer_copy = copy;
                code.method_markers = saved_markers;
            }
            code.function_name = function;
            code.accessor_marker = saved_accessor;
            code.class_scope = class_scope;
            code.enclosing_method = saved_enclosing;
            let pushed = pushed?;
            if pushed != lazy {
                return Err(format!(
                    "{}: the delegate does not have the type of the delegate field",
                    initialized.symbol.name
                ));
            }
            code.insn(Insn::Field(
                if statics { op::PUTSTATIC } else { op::PUTFIELD },
                class.to_owned(),
                field,
                lazy,
            ));
            code.free_temporaries(saved);
            continue;
        }
        let Some(initializer) = &initialized.initializer else {
            continue;
        };
        // A property whose initializer is the JVM default of its type (`0`, `0L`, `0.0`, `false`, `null`,
        // a `'\u0000'` char) is not stored, for a `var` or a `val` alike, as kotlinc does not store it
        // (derived from kotlinc output: `private var count = 0L` and `val f = 0` have no `putfield`).
        if matches!(
            initializer,
            Expr::Const { value, .. } if is_default_constant(value)
        ) {
            continue;
        }
        let descriptor = code::descriptor(&initialized.symbol.ty)?;
        code::mark_field_line(code, initializer);
        code.field_store_line = code::is_inline_call(initializer);
        if !statics {
            code.insn(Insn::Var(op::ALOAD, 0));
        }
        let saved = code.save_slots();
        let function = std::mem::replace(&mut code.function_name, initialized.symbol.name.clone());
        let saved_enclosing = if !statics {
            code.enclosing_method.replace("<init>".to_owned())
        } else {
            code.enclosing_method.clone()
        };
        // An inline call stored in a field is marked with its line again after the expansion's
        // return, as one stored in a local is (`code.stored_expansion`).
        code.stored_expansion =
            matches!(initializer, Expr::Call { function, .. } if function.flags.inline);
        // A copy made by an inline call in the initializer is named `special` and enclosed by the
        // constructor (`Holder$special$$inlined$composite$1`), or the static initializer of an object.
        let copy = code.initializer_copy.replace((
            "special".to_owned(),
            if statics { "<clinit>" } else { "<init>" }.to_owned(),
        ));
        let pushed = code::expression(code, facades, initializer);
        code.initializer_copy = copy;
        code.stored_expansion = false;
        code.function_name = function;
        code.enclosing_method = saved_enclosing;
        let mut pushed = pushed?;
        // A field takes a value of its declared class (a reference of another type is cast to it).
        if pushed.starts_with('L') && descriptor.starts_with('L') && pushed != descriptor {
            code::checkcast_parameter(code, initializer, &pushed, &initialized.symbol.ty)?;
            pushed = descriptor.clone();
        }
        // An array of another element class (`arrayOf(1)` pushed as `Integer[]` for `Array<out Number>`) is cast
        // to the field's array type, as kotlinc writes it: `checkcast [Ljava/lang/Number;`. Derived from kotlinc
        // output (probe `arrayof15u35m2c`); upstream path not fetched.
        if pushed.starts_with('[') && descriptor.starts_with('[') && pushed != descriptor {
            code.insn(Insn::Type(op::CHECKCAST, descriptor.clone()));
            pushed = descriptor.clone();
        }
        if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L')) {
            return Err(format!(
                "{}: the initializer does not have the type of the property",
                initialized.symbol.name
            ));
        }
        // A platform value stored in a property of a non-null type is checked, under the text of
        // its call (`toString(...)`), as kotlinc checks it.
        if (pushed.starts_with('L') || pushed.starts_with('['))
            && nullability(&initialized.symbol.ty) == Some(NOT_NULL)
            && let Some(text) = code::platform_text(initializer)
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
        code::mark_field_store_line(code, initializer);
        code.insn(Insn::Field(
            if statics { op::PUTSTATIC } else { op::PUTFIELD },
            class.to_owned(),
            initialized.symbol.name.clone(),
            descriptor,
        ));
        code.free_temporaries(saved);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
/// A local the members of a local class read (row 15u37d3): its constructor parameter `$name`, which is
/// the first parameters, and its `final synthetic` field when a member reads it.
pub(crate) struct LocalCapture {
    pub id: kt_front::fir::LocalId,
    pub name: String,
    pub ty: Type,
    pub descriptor: String,
    /// The generic signature of the parameter, if its type has type arguments.
    pub generic: Option<String>,
    pub field: bool,
    pub field_signature: Option<String>,
}

/// The captured locals of a local class, in capture order (`checked.captures`).
fn local_captures(
    checked: &CheckedClass<'_>,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<Vec<LocalCapture>, String> {
    let name = checked.symbol.id.internal_name();
    checked
        .captures
        .iter()
        .map(|(capture, field)| match capture {
            Capture::Local {
                id,
                name: local,
                ty,
                shared: false,
            } => Ok(LocalCapture {
                id: *id,
                name: format!("${local}"),
                ty: ty.clone(),
                descriptor: code::descriptor(ty)?,
                generic: parameter_generic_signature(ty, facades)?,
                field: *field,
                field_signature: generic_property_signature(ty, class_scope, facades)?,
            }),
            _ => Err(format!(
                "{name}: a local class that captures a `this`, a receiver or a shared local is not lowered yet (row 15u37d3b)"
            )),
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn constructor_method<'a>(
    class: &str,
    file: usize,
    start_line: u32,
    line: u32,
    parameters: &[&kt_front::symbols::ValueParam],
    descriptor: &str,
    properties: &[std::rc::Rc<kt_front::symbols::PropertySymbol<'a>>],
    super_call: Option<&Expr<'a>>,
    super_locals: &[kt_front::fir::Local],
    delegate_inits: &[(String, String, &kt_front::check::CheckedDelegate<'a>)],
    initializers: &[kt_front::check::CheckedProperty<'a>],
    init_blocks: &[(u32, u32, kt_front::fir::Body<'a>)],
    facades: &Module<'a>,
    private: bool,
    // The primary constructor of a class with a value class parameter (`mangled`): private, yet its non-null
    // parameters are checked and annotated, and its nullable ones are not annotated (derived from kotlinc output,
    // probes `c01`'s `Receive` and fixture `elvis15r35g`'s `Directives`).
    mangled: bool,
    outer: Option<&str>,
    captured: &[LocalCapture],
    markers: &mut std::collections::HashMap<String, u32>,
    hook: &mut MarkerHook<'_>,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    code.owner = class.to_owned();
    code.file = file;
    // The class's constructors share the inline markers' count, in source order (see `secondary_constructor`).
    code.marker_counts = std::mem::take(markers);
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    // The captured locals of a local class come first, each in its own slot, and read as the local there
    // (derived from kotlinc output, probe `cap2`: `<init>(String, int, int, int)` takes `$s`, `$z`, `$k`, `n`).
    let captured_slots: Vec<u16> = captured
        .iter()
        .map(|capture| code.anonymous_parameter(&capture.name, &capture.descriptor, start))
        .collect();
    for (capture, slot) in captured.iter().zip(&captured_slots) {
        code.alias(capture.id, *slot, &capture.descriptor);
    }
    // The outer instance comes first, in its own slot, after `this` (`Outer$In.<init>(LOuter;)V`).
    let outer_slot =
        outer.map(|outer| code.anonymous_parameter("this$0", &format!("L{outer};"), start));
    let mut slots = Vec::new();
    let mut parameter_annotations = Vec::new();
    for parameter in parameters {
        let parameter_descriptor = code::descriptor(&parameter.ty)?;
        let slot = code.anonymous_parameter(&parameter.name, &parameter_descriptor, start);
        code.alias(index_id(slots.len()), slot, &parameter_descriptor);
        slots.push(slot);
        // A private constructor's parameters are neither checked nor annotated, as kotlinc writes them.
        // The primary constructor of a value class parameter has no parameter annotations (kotlinc writes none on
        // the private one or on the synthetic marker one; derived from kotlinc output, probe `c01`, fixture `elvis15r35g`).
        parameter_annotations.push(if private || mangled {
            Vec::new()
        } else {
            nullability(&parameter.ty)
                .map(annotation)
                .into_iter()
                .collect()
        });
    }
    for (parameter, slot) in parameters.iter().zip(&slots) {
        if (!private || mangled) && nullability(&parameter.ty) == Some(NOT_NULL) {
            code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
            code.insn(Insn::Ldc(Constant::String(parameter.name.clone())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    // A captured local that a member reads is stored in its field before the superclass call (kotlinc's
    // `aload_0; iload_2; putfield $z; aload_0; invokespecial Object.<init>`), and the constructor's line is
    // marked after the stores, at the call (derived from kotlinc output, probe `cap2`: `line 6: 15`).
    for (capture, slot) in captured.iter().zip(&captured_slots) {
        if capture.field {
            code.insn(Insn::Var(op::ALOAD, 0));
            code.load(&capture.descriptor, *slot);
            code.insn(Insn::Field(
                op::PUTFIELD,
                class.to_owned(),
                capture.name.clone(),
                capture.descriptor.clone(),
            ));
        }
    }
    code.line(start_line);
    code.function_descriptor = descriptor.to_owned();
    // The outer instance is stored before the superclass constructor call (kotlinc's
    // `aload_0; aload_1; putfield this$0; aload_0; invokespecial Object.<init>`).
    if let (Some(outer), Some(slot)) = (outer, outer_slot) {
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Field(
            op::PUTFIELD,
            class.to_owned(),
            "this$0".to_owned(),
            format!("L{outer};"),
        ));
    }
    // The initializers read the outer instance from the field just stored, as kotlinc does (`aload_0; getfield
    // this$0; invokevirtual Tree.getLabel`; derived from kotlinc output, probe `i7`: `val owner = label` of an inner class).
    if let (Some(outer), Some(_)) = (outer, outer_slot) {
        code.outer_field = Some((outer.to_owned(), "this$0".to_owned(), format!("L{outer};")));
    }
    // An inner superclass takes this class's outer instance, from its own slot (kotlinc's `aload_0; aload_1;
    // iconst_5; invokespecial Outer$A.<init>(LOuter;I)V`).
    let super_outer = outer_slot.zip(outer);
    super_constructor_call(
        &mut code,
        start_line,
        super_call,
        super_locals,
        super_outer,
        facades,
    )?;
    for property in properties {
        let slot = parameters
            .iter()
            .position(|parameter| parameter.name == property.name)
            .map(|index| slots[index])
            .ok_or_else(|| format!("property {} has no constructor parameter", property.name))?;
        let descriptor = code::descriptor(&property.ty)?;
        // The store is on the line of the property's parameter, as kotlinc numbers it.
        if let Some(parameter) = property.constructor_parameter {
            code.line(parameter.line);
        }
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Var(code_load_opcode(&descriptor), i32::from(slot)));
        code.insn(Insn::Field(
            op::PUTFIELD,
            class.to_owned(),
            property.name.clone(),
            descriptor,
        ));
    }
    // In an initializer, a constructor property is read from its field, which is set by now.
    for (index, property) in parameters_of_properties(parameters, properties) {
        code.slots.remove(&index_id(index));
        code.captured_fields.insert(
            index_id(index),
            (property.name.clone(), code::descriptor(&property.ty)?),
        );
    }
    for (field_name, field_desc, delegate) in delegate_inits {
        code.insn(Insn::Var(op::ALOAD, 0));
        let saved_unnamed = code.reference_unnamed;
        let saved_enclosing = code.enclosing_method.clone();
        let saved_desc = code.function_descriptor.clone();
        let saved_reflect = code.reference_reflect;
        code.reference_unnamed = true;
        code.enclosing_method = Some("<init>".to_owned());
        code.function_descriptor = descriptor.to_owned();
        code.reference_reflect = matches!(delegate.expr, Expr::CallableReference { .. });
        let pushed = code::expression(&mut code, facades, &delegate.expr);
        code.reference_unnamed = saved_unnamed;
        code.enclosing_method = saved_enclosing;
        code.function_descriptor = saved_desc;
        code.reference_reflect = saved_reflect;
        let pushed = pushed?;
        if field_desc == "Lkotlin/reflect/KFunction;" && pushed != "Lkotlin/reflect/KFunction;" {
            code.insn(Insn::Type(
                op::CHECKCAST,
                "kotlin/reflect/KFunction".to_owned(),
            ));
        }
        code.insn(Insn::Field(
            op::PUTFIELD,
            class.to_owned(),
            field_name.clone(),
            field_desc.clone(),
        ));
    }
    initialize_properties_and_inits(
        &mut code,
        class,
        facades,
        initializers,
        init_blocks,
        false,
        Some(line),
        hook,
    )?;
    if !properties.is_empty()
        || !initializers.is_empty()
        || !init_blocks.is_empty()
        || super_call.is_some()
    {
        code.line(line);
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let lambdas = std::mem::take(&mut code.lambdas);
    *markers = std::mem::take(&mut code.marker_counts);
    Ok((
        MethodNode {
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/FunctionCodegen.kt:calculateMethodFlags
            // (`ACC_VARARGS` only when the last parameter is the `vararg`)
            access: (if private {
                op::ACC_PRIVATE
            } else {
                op::ACC_PUBLIC
            }) | if parameters
                .last()
                .is_some_and(|parameter| parameter.vararg_element.is_some())
            {
                op::ACC_VARARGS
            } else {
                0
            },
            name: "<init>".to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            invisible_parameter_annotations: if parameter_annotations
                .iter()
                .any(|a: &Vec<_>| !a.is_empty())
            {
                parameter_annotations
            } else {
                Vec::new()
            },
            // kotlinc's table of an inner class's constructor lists the Kotlin parameters, not the outer
            // instance (derived from kotlinc output: `Outer$In.<init>(LOuter;String;I)V` has 2 entries).
            annotable_parameters: outer.map(|_| parameters.len()),
            code: Some(code.finish(end)),
        },
        lambdas,
    ))
}

/// `public final T getName() { return this.name; }`: the field, read in the class, with the line of
/// the class declaration.
/// `public void setX(T value)`: a `value` that is not null is checked as `<set-?>`, then stored in the
/// field.
/// The setter method of a property written with a block (`set(v) { field = v * 2 }`): the block is its body,
/// `field` is the backing field and the parameter is slot 1. Derived from kotlinc output (fixture
/// `setbody15r19j`: `setY` is `aload_0; iload_1; iconst_1; iadd; putfield`, its lines are the body's, then
/// the closing brace). A `private set` is `private final`.
fn custom_setter_method<'a>(
    class: &str,
    property: &kt_front::symbols::PropertySymbol<'a>,
    descriptor: &str,
    setter: &kt_front::check::CheckedSetter<'a>,
    locals: &[kt_front::fir::Local],
    companion_outer: Option<&str>,
    facades: &Module<'a>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    // A setter's inline calls name their markers after the property, as a getter's do (`$i$a$-run-C$x$1`;
    // derived from kotlinc output, probe `b29a`, not from upstream source).
    code.owner = class.to_owned();
    code.function_name = format!("_set_{}_", property.name);
    code.accessor_marker = Some(property.name.clone());
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.set_names(locals);
    code.parameter(setter.value, descriptor, start);
    let slot = code
        .slots
        .get(&setter.value)
        .map(|(slot, _)| *slot)
        .ok_or_else(|| format!("{}: the setter's value has no slot", property.name))?;
    let value_name = code
        .names
        .get(&setter.value)
        .cloned()
        .unwrap_or_else(|| "value".to_owned());
    if nullability(&property.ty) == Some(NOT_NULL)
        && (descriptor.starts_with('L') || descriptor.starts_with('['))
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
        owner: class.to_owned(),
        name: property.name.clone(),
        descriptor: descriptor.to_owned(),
        is_static: code::is_object_class(class),
        companion_outer: companion_outer.map(str::to_owned),
    });
    let pushed = code::setter_body(&mut code, facades, &setter.body)?;
    let pushed = code::setter_body_value(&mut code, pushed);
    if pushed != "V" {
        return Err(format!(
            "{}: the custom setter's block does not return Unit",
            property.name
        ));
    }
    code::setter_end_line(&mut code, &setter.body, setter.expression);
    code.return_value("V");
    code.backing_field = None;
    let end = code.new_label();
    code.mark(end);
    let mut name = crate::code::setter_name(&property.name);
    if code::module_mangled(property) {
        name = format!("{name}${}", facades.module_suffix());
    }
    let access = if code::private_setter(property) || property.visibility == Visibility::Private {
        op::ACC_PRIVATE | op::ACC_FINAL
    } else if setter_access_visibility(property) == Visibility::Protected {
        op::ACC_PROTECTED
            | if overrides(property) || property.modality == Modality::Open {
                0
            } else {
                op::ACC_FINAL
            }
    } else {
        op::ACC_PUBLIC
            | if overrides(property) || property.modality == Modality::Open {
                0
            } else {
                op::ACC_FINAL
            }
    };
    Ok(MethodNode {
        access,
        name,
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

fn setter_method(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    descriptor: &str,
    facades: &Module<'_>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
    // The check of a non-null value has no line; the store is on the property's line (kotlinc,
    // measured on `jvm15g9f`).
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
    // An object's backing field is static: its setter stores the value with no receiver.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/MoveCompanionObjectFieldsLowering.kt:RemapObjectFieldAccesses
    let object = code::is_object_class(class);
    if !object {
        code.insn(Insn::Var(op::ALOAD, 0));
    }
    code.load(descriptor, slot);
    code.insn(Insn::Field(
        if object { op::PUTSTATIC } else { op::PUTFIELD },
        class.to_owned(),
        property.name.clone(),
        descriptor.to_owned(),
    ));
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let mut setter = crate::code::setter_name(&property.name);
    if code::module_mangled(property) {
        setter = format!("{setter}${}", facades.module_suffix());
    }
    MethodNode {
        // An `override` or `open` property's setter is not `final`, as its getter.
        // A `protected set` is a protected setter (kotlinc: `protected final setProt`).
        access: (if setter_access_visibility(property) == Visibility::Protected {
            op::ACC_PROTECTED
        } else {
            op::ACC_PUBLIC
        }) | if overrides(property) || property.modality == Modality::Open {
            0
        } else {
            op::ACC_FINAL
        },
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

/// The getter's descriptor for a property that overrides a property of a type parameter (`override val value:
/// Int` of `Map.Entry<String, Int>`, whose `V` is erased to `Object`): the getter returns the boxed type, and a
/// bridge returns `Object` (derived from kotlinc output, probe `15u42a6b3b`, `E.getValue()Integer` with
/// `getValue()Object` bridge; the same rule as `overrides_generic_primitive` for functions). The field keeps `own`.
fn generic_getter_descriptor(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
    own: String,
) -> String {
    let overrides_generic = checked
        .property_overrides
        .iter()
        .any(|(own_property, overridden)| {
            own_property.name == property.name && matches!(overridden.ty, Type::Param { .. })
        });
    if overrides_generic && own.len() == 1 {
        crate::lambda::boxed(&own)
    } else {
        own
    }
}

/// The descriptor of a getter with no backing field that overrides a getter whose erasure is a reference
/// (`override val length get() = ...` of a `Long?` property): kotlinc keeps the overridden reference type,
/// so the getter returns the boxed value and no bridge is needed. Other getters keep `own`.
fn overridden_getter_descriptor(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
    own: String,
) -> Result<String, String> {
    let Some((_, overridden)) = checked
        .property_overrides
        .iter()
        .find(|(own_property, _)| own_property.name == property.name)
    else {
        return Ok(own);
    };
    let erased = code::descriptor(&overridden.ty)?;
    if own.len() == 1 && erased.starts_with('L') {
        Ok(erased)
    } else {
        Ok(own)
    }
}

#[allow(clippy::too_many_arguments)]
fn getter_method<'a>(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'a>,
    getter: &str,
    descriptor: &str,
    body: Option<&Expr<'a>>,
    getter_field: Option<kt_front::fir::LocalId>,
    locals: &[kt_front::fir::Local],
    companion_outer: Option<&str>,
    captured: Option<&Fields>,
    facades: &Module<'a>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    // The field keeps the property's own type; the getter's may be the wrapper of a generic override.
    let field_descriptor = code::descriptor(&property.ty)?;
    // A getter of an anonymous object reads the values it captures through its fields, as a method does.
    if let Some(fields) = captured {
        code.captured_fields = fields.captured.clone();
        code.captured_types = fields.captured_types.clone();
        code.anonymous_class = fields.anonymous_class;
        code.receiver_fields = fields.receivers.clone();
        code.outer_field = fields.outer.clone();
        code.outer_chain = fields.outer_chain.clone();
    }
    // A getter's inline lambdas are methods named `_get_<name>_$lambda$n` of the class, and its markers
    // are named after the property (derived from kotlinc output, fixture `getlambda15r19o`).
    code.owner = class.to_owned();
    code.function_name = format!("_get_{}_", property.name);
    code.accessor_marker = Some(property.name.clone());
    match body {
        // A getter whose block has its own statements is a function body: its `return` returns from the
        // getter, and it has no value of its own on the stack (fixture `getmulti15r19l`). Its `field` is
        // the member's backing field, as for an expression getter.
        Some(Expr::Block { statements, .. }) => {
            code.set_names(locals);
            code.function_descriptor = format!("(){descriptor}");
            code.backing_field = getter_field.map(|local| code::BackingField {
                local,
                owner: class.to_owned(),
                name: property.name.clone(),
                descriptor: field_descriptor.clone(),
                is_static: code::is_object_class(class),
                companion_outer: companion_outer.map(str::to_owned),
            });
            let lowered = code::block_statements(&mut code, facades, statements);
            code.backing_field = None;
            lowered?;
        }
        // A getter written as `get() = expr` returns the expression. Its `field` is the member's backing
        // field, static in an object (fixture `getblock15r19k`).
        Some(expr) => {
            // A getter's body is on the line of its expression or `return` (kotlinc, fixture `getblock15r19k`).
            // Its locals are named as a block getter's are: an inlined lambda's `it` is in the table
            // (kotlinc `47 8 6 it LItem;` in `Bundle.getCents`, `sumOf { it.cents }`; derived from kotlinc output, row 15u41k3).
            code.set_names(locals);
            code.line(expr.line());
            code.backing_field = getter_field.map(|local| code::BackingField {
                local,
                owner: class.to_owned(),
                name: property.name.clone(),
                descriptor: field_descriptor.clone(),
                is_static: code::is_object_class(class),
                companion_outer: companion_outer.map(str::to_owned),
            });
            let mut pushed = code::expression(&mut code, facades, expr)?;
            code.backing_field = None;
            // A primitive value returned from a getter whose descriptor is the boxed type (an override of
            // a `Long?` getter) is boxed, as kotlinc does.
            if pushed.len() == 1
                && descriptor.starts_with('L')
                && crate::lambda::boxed(&pushed) == descriptor
            {
                pushed = crate::lambda::box_value(&mut code, &pushed);
            }
            if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L')) {
                return Err(format!(
                    "{}: the getter does not have the type of the property",
                    property.name
                ));
            }
            code::closing_line_of(&mut code, expr);
            code.return_value(descriptor);
        }
        None => {
            code.line(line);
            if code::is_object_class(class) {
                code.insn(Insn::Field(
                    op::GETSTATIC,
                    class.to_owned(),
                    property.name.clone(),
                    field_descriptor.clone(),
                ));
            } else {
                code.insn(Insn::Var(op::ALOAD, 0));
                code.insn(Insn::Field(
                    op::GETFIELD,
                    class.to_owned(),
                    property.name.clone(),
                    field_descriptor.clone(),
                ));
            }
            // A getter of a generic override returns the wrapper of its field's primitive (`generic_getter_descriptor`).
            if field_descriptor != descriptor {
                crate::lambda::box_value(&mut code, &field_descriptor);
            }
            // A `lateinit` getter checks its field for null (fixture `lateinit15r19m`).
            if property.is_lateinit {
                code::lateinit_getter_return(&mut code, &property.name, descriptor);
            } else {
                code.return_value(descriptor);
            }
        }
    }
    let end = code.new_label();
    code.mark(end);
    // A non-null value boxed for a reference getter (an override of a `Long?` getter) is `NotNull`.
    let return_annotation = nullability(&property.ty).or_else(|| {
        (descriptor.starts_with('L') && !code::is_nullable(&property.ty))
            .then_some("Lorg/jetbrains/annotations/NotNull;")
    });
    let return_annotations = return_annotation.map(annotation).into_iter().collect();
    Ok(MethodNode {
        access: getter_access(property),
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: return_annotations,
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    })
}

/// `public final T getName() { return this.name$delegate.getValue(); }`: the delegate is kept in a
/// temporary while its `getValue` is called, and the result is cast to the property's type.
/// The value of a delegate on the stack, which a getter returns: the delegate is kept in a temporary
/// while its `getValue` is called, the result is cast to the property's type, and the return is on
/// the line of the property.
pub(crate) fn delegate_value(
    code: &mut Code<'_>,
    line: u32,
    descriptor: &str,
    platform: Option<&str>,
) {
    let slot = code.temporary(LAZY);
    code.store(LAZY, slot);
    code.load(LAZY, slot);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/Lazy".to_owned(),
        "getValue".to_owned(),
        format!("(){OBJECT_DESCRIPTOR}"),
        true,
    ));
    // A `lazy` whose initializer is a platform value (a Java call's result) is checked where its
    // getter returns it, under the text of `getValue(...)`, as kotlinc checks it.
    let checked = platform.filter(|_| descriptor.starts_with('L'));
    if let Some(text) = checked {
        // The line of the getter is on the check, which kotlinc's line table starts there.
        code.line_again(line);
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text.to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    if let Some(internal) = descriptor
        .strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .filter(|internal| *internal != "java/lang/Object")
    {
        code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
    } else if !descriptor.starts_with('L') {
        // A primitive value is unboxed from its wrapper, which the delegate returns.
        crate::lambda::unbox_result(code, descriptor).expect("a primitive descriptor is unboxed");
    }
    if checked.is_none() {
        code.line_again(line);
    }
    code.return_value(descriptor);
}

/// `T getName()` of a companion's delegated property: the delegate is read from the outer class's
/// `access$getName$delegate$cp` accessor, which the outer class holds. A public getter is `final` and
/// annotated with its result's nullability; a private one has no annotation.
#[allow(clippy::too_many_arguments)]
fn companion_delegated_getter(
    companion: &str,
    outer: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter: &str,
    descriptor: &str,
    public: bool,
    in_interface: bool,
    facades: &Module<'_>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(companion, start);
    code.line(line);
    if in_interface {
        // In an interface's companion the `Lazy` field is the companion's own `getstatic` (no accessor).
        code.insn(Insn::Field(
            op::GETSTATIC,
            companion.to_owned(),
            format!("{}$delegate", property.name),
            LAZY.to_owned(),
        ));
    } else {
        // The outer class's accessor of its delegate field is requested here, when the getter is lowered, so it
        // follows the members the companion asked for before (kotlinc's `SyntheticAccessorLowering`).
        facades.request_member_at(
            outer,
            crate::access::Synthetic::CompanionField {
                field: format!("{}$delegate", property.name),
                descriptor: LAZY.to_owned(),
            },
            line,
            false,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer.to_owned(),
            format!("access$get{}$delegate$cp", capitalize_name(&property.name)),
            format!("(){LAZY}"),
            false,
        ));
    }
    delegate_value(&mut code, line, descriptor, None);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: if public {
            op::ACC_PUBLIC | op::ACC_FINAL
        } else {
            op::ACC_PRIVATE | op::ACC_FINAL
        },
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        // A private getter has no `NotNull` annotation, as kotlinc leaves it out.
        invisible_annotations: if public {
            nullability(&property.ty)
                .map(annotation)
                .into_iter()
                .collect()
        } else {
            Vec::new()
        },
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}

/// Pushes a companion's `ReadWriteProperty` delegate field: in an interface's companion the field is the companion's
/// own `getstatic` (derived from kotlinc output, probe `ifacecompdeleg15r44a1a2c6`), otherwise the outer class's
/// `access$getY$delegate$cp()` accessor, which is requested here (kotlinc's `SyntheticAccessorLowering`).
fn push_delegate_field(
    code: &mut Code<'_>,
    companion: &str,
    outer: &str,
    property: &kt_front::symbols::PropertySymbol<'_>,
    in_interface: bool,
    facades: &Module<'_>,
    line: u32,
) {
    if in_interface {
        code.insn(Insn::Field(
            op::GETSTATIC,
            companion.to_owned(),
            format!("{}$delegate", property.name),
            READ_WRITE_PROPERTY.to_owned(),
        ));
        return;
    }
    facades.request_member_at(
        outer,
        crate::access::Synthetic::CompanionField {
            field: format!("{}$delegate", property.name),
            descriptor: READ_WRITE_PROPERTY.to_owned(),
        },
        line,
        false,
    );
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        outer.to_owned(),
        format!("access$get{}$delegate$cp", capitalize_name(&property.name)),
        format!("(){READ_WRITE_PROPERTY}"),
        false,
    ));
}

/// `int getY()` of a companion's `Delegates.observable` property: the outer class's `access$getY$delegate$cp()`
/// gives the `ReadWriteProperty`, then `getValue(this, $$delegatedProperties[index])` through the interface and
/// `checkcast Number; intValue`. Derived from kotlinc output (probe `compdeleg15r44a1a2c2`).
#[allow(clippy::too_many_arguments)]
fn companion_interface_getter(
    companion: &str,
    outer: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter: &str,
    descriptor: &str,
    index: usize,
    in_interface: bool,
    facades: &Module<'_>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(companion, start);
    code.line(line);
    push_delegate_field(
        &mut code,
        companion,
        outer,
        property,
        in_interface,
        facades,
        line,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETSTATIC,
        companion.to_owned(),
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
    crate::lambda::unbox_result(&mut code, descriptor).expect("an `Int` delegate value is unboxed");
    code.return_value(descriptor);
    let end = code.new_label();
    code.mark(end);
    // A `private` property's getter is `private final` with no `NotNull` annotation (derived from kotlinc output,
    // probe `comppriv15r44a1a2c9`, as `companion_delegated_getter`).
    let private = property.visibility == kt_front::symbols::Visibility::Private;
    MethodNode {
        access: if private {
            op::ACC_PRIVATE | op::ACC_FINAL
        } else {
            op::ACC_PUBLIC | op::ACC_FINAL
        },
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: if private {
            Vec::new()
        } else {
            nullability(&property.ty)
                .map(annotation)
                .into_iter()
                .collect()
        },
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}

/// `void setY(int)` of a companion's `Delegates.observable` property: `access$getY$delegate$cp().setValue(this,
/// $$delegatedProperties[index], Integer.valueOf(value))`. Derived from kotlinc output (probe `compdeleg15r44a1a2c2`).
#[allow(clippy::too_many_arguments)]
fn companion_interface_setter(
    companion: &str,
    outer: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    descriptor: &str,
    index: usize,
    in_interface: bool,
    facades: &Module<'_>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(companion, start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
    // The null check of a non-null reference value has no line (as in `delegated_interface_setter`).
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
    push_delegate_field(
        &mut code,
        companion,
        outer,
        property,
        in_interface,
        facades,
        line,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETSTATIC,
        companion.to_owned(),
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
    MethodNode {
        access: if property.visibility == kt_front::symbols::Visibility::Private {
            op::ACC_PRIVATE | op::ACC_FINAL
        } else {
            op::ACC_PUBLIC | op::ACC_FINAL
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
    }
}

/// The getter of a delegated property of a class: it reads the delegate field.
fn delegated_getter<'a>(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'a>,
    getter: &str,
    descriptor: &str,
    platform: Option<&str>,
    object: bool,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    // An object's delegate field is static, so its getter reads it without `this` (derived from kotlinc output).
    // A private `lazy` getter has no nullability annotation (fixture `privdeleg15r44a1a6b`: `private final getIndex()`).
    if object {
        code.insn(Insn::Field(
            op::GETSTATIC,
            class.to_owned(),
            format!("{}$delegate", property.name),
            LAZY.to_owned(),
        ));
    } else {
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            format!("{}$delegate", property.name),
            LAZY.to_owned(),
        ));
    }
    delegate_value(&mut code, line, descriptor, platform);
    let end = code.new_label();
    code.mark(end);
    Ok(MethodNode {
        access: getter_access(property),
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: if property.visibility == Visibility::Private {
            Vec::new()
        } else {
            nullability(&property.ty)
                .map(annotation)
                .into_iter()
                .collect()
        },
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    })
}

/// Whether a property is an `override`, which is open, and whose getter is not final.
pub(crate) fn overrides(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property
        .declaration
        .is_some_and(|declaration| declaration.modifiers.has("override"))
        || property
            .constructor_parameter
            .is_some_and(|parameter| parameter.modifiers.has("override"))
}

/// The visibility of a setter: its own `private` or `protected` modifier, else the property's visibility
/// (a `protected open var` has a `protected` setter; an `override` inherits it, as its getter does).
/// Derived from kotlinc output: `b08` (`Counter.setStep`, `DoubleCounter.setStep`).
fn setter_access_visibility(property: &kt_front::symbols::PropertySymbol<'_>) -> Visibility {
    code::setter_visibility(property).unwrap_or(property.visibility)
}

/// The visibility bit of an abstract property's accessors: `protected` for a `protected` property, else
/// `public` (derived from kotlinc output, probe `p2`: `protected abstract String getAb()`).
fn abstract_accessor_visibility(property: &kt_front::symbols::PropertySymbol<'_>) -> i32 {
    if property.visibility == Visibility::Protected {
        op::ACC_PROTECTED
    } else {
        op::ACC_PUBLIC
    }
}

/// The access of a getter: visibility matches the property (`protected` -> `ACC_PROTECTED`), and
/// an `override` or `open` getter is not `final`.
fn getter_access(property: &kt_front::symbols::PropertySymbol<'_>) -> i32 {
    let vis = match property.visibility {
        Visibility::Protected => op::ACC_PROTECTED,
        Visibility::Private => op::ACC_PRIVATE,
        _ => op::ACC_PUBLIC,
    };
    if overrides(property) || property.modality == Modality::Open {
        vis
    } else {
        vis | op::ACC_FINAL
    }
}

/// The delegate of a property written as `by expr`, from the checked initializers.
/// The line of a property's accessors: its declaration, or its constructor parameter, or else the
/// line of the class.
/// The index of a property among the class body's members (`CheckedProperty.order`), or `None` for a
/// property that is not in the body (a constructor's).
pub(crate) fn property_order(checked: &CheckedClass<'_>, name: &str) -> Option<u32> {
    checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == name)
        .map(|initialized| initialized.order)
}

/// The sort key of a member written by kotlinc: its line, then its index among the class body's members
/// (`0` for a member that is not in the body), so the members of one line keep their declaration order.
pub(crate) fn member_key(line: u32, order: Option<u32>) -> (u32, u32) {
    (line, order.map_or(0, |order| order + 1))
}

fn property_line(
    property: &kt_front::symbols::PropertySymbol<'_>,
    checked: &CheckedClass<'_>,
) -> u32 {
    property
        .constructor_parameter
        .map(|parameter| parameter.line)
        .or_else(|| property.declaration.map(|declaration| declaration.line))
        .unwrap_or(checked.line)
}

/// The text of the platform check of a `lazy` delegate whose initializer is a flexible (Java) value.
fn lazy_platform_text(delegate: &Expr<'_>) -> Option<String> {
    let Expr::Call { args, .. } = delegate else {
        return None;
    };
    args.iter().find_map(|argument| match argument {
        kt_front::fir::Argument::Value(Expr::Lambda(lambda))
            if matches!(lambda.body.ty(), Type::Flexible(..)) =>
        {
            Some("getValue(...)".to_owned())
        }
        _ => None,
    })
}

/// `ReturnValueStatus.MUST_USE` in the property flags (`Flags.RETURN_VALUE_STATUS_PROPERTY`).
const MUST_USE_PROPERTY: i32 = 1 << 17;

/// Whether a property overrides a property of a class of the standard library (`kotlin.*`), whose
/// metadata marks its return value as must-use.
fn overrides_stdlib_property(checked: &CheckedClass<'_>, name: &str) -> bool {
    checked
        .property_overrides
        .iter()
        .find(|(own, _)| own.name == name)
        .is_some_and(|(_, overridden)| {
            !matches!(
                overridden.origin,
                kt_front::symbols::Origin::Source { .. } | kt_front::symbols::Origin::Java
            ) && matches!(&overridden.owner, kt_front::symbols::Owner::Class(class)
                    if class.package == "kotlin" || class.package.starts_with("kotlin."))
        })
}

fn delegate_of<'c, 'a>(checked: &'c CheckedClass<'a>, name: &str) -> Option<&'c Expr<'a>> {
    checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == name)
        .and_then(|initialized| initialized.delegate.as_ref())
}

/// The descriptor of the field that holds a delegate: a `Lazy` for `lazy`, else the delegate's own
/// class (a user class whose member `getValue` and `setValue` the checker resolved).
fn delegate_descriptor(name: &str, delegate: &Expr<'_>) -> Result<String, String> {
    // A delegate that is a property of the class (`by data`, a member `val`) is kotlinc's
    // `getX$delegate` accessor over that property's field, not a field of its own (row 15r44a1a3a).
    if matches!(delegate, Expr::GetProperty { .. }) {
        return Err(format!(
            "{name}: a delegate that is a property of the class is not lowered yet (row 15r44a1a3a)"
        ));
    }
    match delegate.ty() {
        Type::Class { id, .. } if id.internal_name() == "kotlin/Lazy" => Ok(LAZY.to_owned()),
        // A `Map` or `MutableMap` delegate is held as `java.util.Map` (its erasure).
        Type::Class { id, .. }
            if matches!(
                id.internal_name().as_str(),
                "kotlin/collections/Map" | "kotlin/collections/MutableMap"
            ) =>
        {
            Ok("Ljava/util/Map;".to_owned())
        }
        Type::Class { id, .. } => Ok(format!("L{};", id.internal_name())),
        _ => Err(format!(
            "{name}: delegates other than `lazy` are not lowered yet (row 15r44a1a)"
        )),
    }
}

/// The `$$delegatedProperties` array field and its descriptor (kotlinc `PropertyReferenceLowering`).
const DELEGATED_PROPERTIES: &str = "$$delegatedProperties";
const DELEGATED_PROPERTIES_DESC: &str = "[Lkotlin/reflect/KProperty;";
const READ_WRITE_PROPERTY: &str = "Lkotlin/properties/ReadWriteProperty;";

/// Whether a companion's `Delegates` properties are all lowered: `Delegates.observable` or `vetoable` of a type
/// `interface_value_cast` accepts, not with a `private set` (rows 15r44a1a2c2, 15r44a1a2c4, 15r44a1a2c9 for a `private`
/// property). Derived from kotlinc output (probes `compdeleg15r44a1a2c2`, `compveto15r44a1a2c4`, `comppriv15r44a1a2c9`).
fn companion_delegates_lowered(checked: &CheckedClass<'_>) -> bool {
    checked
        .property_initializers
        .iter()
        .filter_map(|initialized| {
            initialized
                .delegate_accessors
                .as_ref()
                .map(|accessors| (initialized, accessors))
        })
        .all(|(initialized, accessors)| {
            accessors.interface
                && !code::private_setter(&initialized.symbol)
                && code::descriptor(&initialized.symbol.ty)
                    .is_ok_and(|d| interface_value_cast(&initialized.symbol.name, &d).is_ok())
                && matches!(
                    initialized.delegate.as_ref(),
                    Some(Expr::Call { function, .. }) if matches!(function.name.as_str(), "observable" | "vetoable")
                )
        })
}

/// Whether a companion of a class mixes user-class delegates with `Delegates.observable` or `vetoable` ones (and
/// `lazy`, which `companion_user_delegates_lowered` accepts). Each `observable` keeps its own `ReadWriteProperty`
/// field, as `companion_statics` makes it. Derived from kotlinc output (probe `s15r44a1a5a4`, sweep).
fn companion_mixed_delegates_lowered(checked: &CheckedClass<'_>) -> bool {
    let mut user = false;
    let mut observable = false;
    for initialized in &checked.property_initializers {
        let Some(delegate) = initialized.delegate.as_ref() else {
            continue;
        };
        if code::private_setter(&initialized.symbol)
            || initialized.getter.is_some()
            || initialized.setter.is_some()
        {
            return false;
        }
        match initialized.delegate_accessors.as_ref() {
            None if matches!(
                delegate,
                Expr::Call { function, .. } if function.name == "lazy"
            ) => {}
            Some(accessors) if accessors.interface => {
                if !matches!(
                    delegate,
                    Expr::Call { function, .. } if matches!(function.name.as_str(), "observable" | "vetoable")
                ) || initialized.symbol.visibility == Visibility::Private
                {
                    return false;
                }
                observable = true;
            }
            Some(accessors) if !accessors.map => user = true,
            _ => return false,
        }
    }
    user && observable
}

/// Whether the delegated properties of a companion all use a user class's `getValue` and `setValue`
/// (`val q: String by Named()`), and the companion has at least one: a public property with no custom accessor, no
/// `private set`, not a `Map` delegate, and no `lazy` or `Delegates` property beside it; a `private` one is lowered
/// too (row 15r44a1a5a1). Derived from kotlinc output
/// (probes `ifacecompuser15r44a1a2c6c` for an interface's companion, `m2` and `compuser15r44a1a5a` for a class's).
fn companion_user_delegates_lowered(checked: &CheckedClass<'_>) -> bool {
    let mut any = false;
    for initialized in &checked.property_initializers {
        if initialized.delegate.is_none() {
            continue;
        }
        let Some(accessors) = initialized.delegate_accessors.as_ref() else {
            // A `lazy` property beside the user delegates is a field of `Lazy` in the outer class (row 15r44a1a5a4).
            if matches!(
                initialized.delegate.as_ref(),
                Some(Expr::Call { function, .. }) if function.name == "lazy"
            ) {
                continue;
            }
            return false;
        };
        any = true;
        if accessors.interface
            || (accessors.map && initialized.symbol.visibility == Visibility::Private)
            || code::setter_visibility(&initialized.symbol)
                .is_some_and(|visibility| visibility != Visibility::Private)
            || initialized.getter.is_some()
            || initialized.setter.is_some()
        {
            return false;
        }
    }
    any
}

/// The boxed type of a descriptor as a generic type argument (`I` is `Ljava/lang/Integer;`, a reference
/// is itself). Derived from kotlinc output (probes `compdeleg15r44a1a2c4`, `c4` variants).
fn boxed_signature(descriptor: &str) -> String {
    match descriptor {
        "I" => "Ljava/lang/Integer;".to_owned(),
        "J" => "Ljava/lang/Long;".to_owned(),
        "D" => "Ljava/lang/Double;".to_owned(),
        "F" => "Ljava/lang/Float;".to_owned(),
        "Z" => "Ljava/lang/Boolean;".to_owned(),
        "C" => "Ljava/lang/Character;".to_owned(),
        "B" => "Ljava/lang/Byte;".to_owned(),
        "S" => "Ljava/lang/Short;".to_owned(),
        _ => descriptor.to_owned(),
    }
}

/// The member operators of a property whose delegate is a user class's (not `lazy`), as the checker
/// resolved them.
fn user_delegate<'c, 'a>(
    checked: &'c CheckedClass<'a>,
    name: &str,
) -> Option<&'c kt_front::check::DelegateAccessors<'a>> {
    checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == name)
        .and_then(|initialized| initialized.delegate_accessors.as_ref())
}

/// The index of a property in `$$delegatedProperties`: the user-delegated properties in declaration
/// order (a `lazy` delegate is not in the array; derived from kotlinc output, `Holder` in
/// `delegprop15r44a1a`: `n` is `[2]` with `lz` between).
fn user_delegate_index(checked: &CheckedClass<'_>, name: &str) -> usize {
    // The index is counted by the front end in source order, among the members' locals too (row 15u35a2bb).
    checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == name)
        .map_or(0, |initialized| initialized.delegate_index)
}

/// The JVM descriptors of a user delegate's `getValue` and `setValue`. Both take `(Any?, KProperty<*>)`, or
/// `(Any?, Any?)` (the second parameter is the `KProperty`, whatever its declared type). A `getValue` of a
/// generic `T` returns `Object`, and the getter casts it to the property's type (`checkcast`, or for an
/// `Int`, `checkcast Number; intValue`); a `setValue` of a generic `T` takes `Object`, and an `Int` value is
/// boxed (`Integer.valueOf`). Derived from kotlinc output (`Upper.getValue:(Ljava/lang/Object;Lkotlin/reflect/
/// KProperty;)Ljava/lang/String;`; probe `d1`: `MapDelegate.getValue:(Ljava/lang/Object;Ljava/lang/Object;)
/// Ljava/lang/Object;`, `checkcast Number; intValue` for `Int`, `Integer.valueOf` before `setValue`).
/// Anything else is refused.
fn accessor_descriptors(
    accessors: &kt_front::check::DelegateAccessors<'_>,
    name: &str,
    descriptor: &str,
) -> Result<(String, Option<String>), String> {
    let refuse = format!(
        "{name}: a delegate whose accessors do not take (Any?, KProperty<*>) and the property's type is not lowered yet (row 15r44a1a7)"
    );
    let head = ["Ljava/lang/Object;", "Lkotlin/reflect/KProperty;"];
    let parameters = |function: &FunctionSymbol<'_>| -> Result<Vec<String>, String> {
        function
            .params
            .iter()
            .map(|parameter| code::descriptor(&parameter.ty))
            .collect()
    };
    let Some(get_function) = &accessors.get else {
        return Err(refuse);
    };
    let get = parameters(get_function)?;
    if get.len() != 2 || get[0] != head[0] || (get[1] != head[0] && get[1] != head[1]) {
        return Err(refuse);
    }
    let returned = code::descriptor(&get_function.return_type)?;
    let generic_result = returned == OBJECT_DESCRIPTOR && descriptor != OBJECT_DESCRIPTOR;
    let castable =
        descriptor == "I" || (descriptor.starts_with('L') && descriptor != OBJECT_DESCRIPTOR);
    if returned != descriptor && !(generic_result && castable) {
        return Err(refuse);
    }
    let set = match &accessors.set {
        Some(set) => {
            let parameters = parameters(set)?;
            let value_ok = parameters[2] == descriptor || parameters[2] == OBJECT_DESCRIPTOR;
            if parameters.len() != 3
                || parameters[0] != head[0]
                || (parameters[1] != head[0] && parameters[1] != head[1])
                || !value_ok
            {
                return Err(refuse);
            }
            Some(format!(
                "({}{}{})V",
                parameters[0], parameters[1], parameters[2]
            ))
        }
        None => None,
    };
    Ok((format!("({}{}){returned}", get[0], get[1]), set))
}

/// The owner of a delegate's field descriptor (`LUpper;` is `Upper`).
fn delegate_owner(descriptor: &str) -> String {
    descriptor[1..descriptor.len() - 1].to_owned()
}

/// Loads a property's delegate: `this.x$delegate` for a class, the static `x$delegate` of an object
/// (kotlinc, fixture `delegprop15r44a1a5`: `getstatic`, then the `this` of the call).
fn load_delegate(code: &mut Code, class: &str, name: &str, delegate: &str, object: bool) {
    if object {
        code.insn(Insn::Field(
            op::GETSTATIC,
            class.to_owned(),
            format!("{name}$delegate"),
            delegate.to_owned(),
        ));
    } else {
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            format!("{name}$delegate"),
            delegate.to_owned(),
        ));
    }
}

/// Loads a companion's user-class delegate in the companion's `getValue` or `setValue`: the outer class's static
/// `access$getX$delegate$cp()` accessor (a companion of a class; kotlinc's `SyntheticAccessorLowering`), or the field
/// of `load_delegate` when there is no outer class (a companion of an interface). Derived from kotlinc output (probe
/// `m2`, `Comp$Companion.getY`: `invokestatic Comp.access$getY$delegate$cp:()LCounter;`).
fn load_user_delegate(
    code: &mut Code,
    class: &str,
    outer: Option<&str>,
    name: &str,
    delegate: &str,
    object: bool,
) {
    match outer {
        Some(outer) => code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer.to_owned(),
            format!("access$get{}$delegate$cp", capitalize_name(name)),
            format!("(){delegate}"),
            false,
        )),
        None => load_delegate(code, class, name, delegate, object),
    }
}

/// The getter of a property delegated to a user class: `this.x$delegate.getValue(this,
/// $$delegatedProperties[index])`, returned as the property's type (derived from kotlinc output).
#[allow(clippy::too_many_arguments)]
fn delegated_user_getter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter: &str,
    descriptor: &str,
    (delegate, get): (&str, &str),
    index: usize,
    object: bool,
    outer: Option<&str>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    load_user_delegate(&mut code, class, outer, &property.name, delegate, object);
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
    // A generic `getValue` returns `Object`: the property's type is cast to, as kotlinc does (`checkcast
    // java/lang/String`; an `Int` is `checkcast java/lang/Number; intValue`; probe `d1`, `Settings.getTheme`
    // and `getVolume`).
    let returned = &get[get
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..];
    if returned != descriptor {
        if descriptor == "I" {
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

/// The setter of a `var` delegated to a user class: `this.x$delegate.setValue(this,
/// $$delegatedProperties[index], value)`. The null check of a reference value has no line, as in
/// `setter_method`.
#[allow(clippy::too_many_arguments)]
fn delegated_user_setter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    descriptor: &str,
    delegate: &str,
    set: &str,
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
    load_user_delegate(&mut code, class, outer, &property.name, delegate, object);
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
    // A generic `setValue` takes `Object`: a primitive value is boxed first (`Integer.valueOf`, probe `d1`).
    if set
        .split(')')
        .next()
        .is_some_and(|parameters| parameters.ends_with(OBJECT_DESCRIPTOR))
    {
        crate::lambda::box_value(&mut code, descriptor);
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
fn delegated_interface_getter(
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
    load_delegate(&mut code, class, &property.name, delegate, object);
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
fn delegated_interface_setter(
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
    load_delegate(&mut code, class, &property.name, delegate, object);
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
        access: getter_access(property),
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

/// The unboxing of a `Map` value read as a property's type: `checkcast Number; intValue` for an `Int`,
/// `longValue` for a `Long`, `checkcast` of the class for a reference type. Other types are refused
/// The unboxing of a `Map` value: the owner, method and descriptor of its call, if any, and the cast's class.
pub(crate) type MapValueCast = (Option<(&'static str, &'static str, &'static str)>, String);

/// (row 15r44a1a3). Derived from kotlinc output (fixture `delegprop15r44a1a3`).
pub(crate) fn map_value_cast(name: &str, descriptor: &str) -> Result<MapValueCast, String> {
    let refuse =
        format!("{name}: a `Map` delegate of this type is not lowered yet (row 15r44a1a3b)");
    match descriptor {
        "I" => Ok((
            Some(("java/lang/Number", "intValue", "()I")),
            "java/lang/Number".to_owned(),
        )),
        "J" => Ok((
            Some(("java/lang/Number", "longValue", "()J")),
            "java/lang/Number".to_owned(),
        )),
        _ if descriptor.starts_with('L') && descriptor != "Ljava/lang/Object;" => {
            Ok((None, descriptor[1..descriptor.len() - 1].to_owned()))
        }
        _ => Err(refuse),
    }
}

/// The getter of a property delegated to a `Map`: `MapsKt.getOrImplicitDefaultNullable(this.x$delegate,
/// property.name)`, cast to the property's type (derived from kotlinc output, fixture `delegprop15r44a1a3`).
/// The `Map` is held in a temporary, and the line is set again at the return.
#[allow(clippy::too_many_arguments)]
fn delegated_map_getter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter: &str,
    descriptor: &str,
    delegate: &str,
    index: usize,
    object: bool,
    outer: Option<&str>,
) -> Result<MethodNode, String> {
    let (unbox, cast) = map_value_cast(&property.name, descriptor)?;
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    load_user_delegate(&mut code, class, outer, &property.name, delegate, object);
    let map = code.temporary("Ljava/util/Map;");
    code.store("Ljava/util/Map;", map);
    code.insn(Insn::Field(
        op::GETSTATIC,
        class.to_owned(),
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
    code.insn(Insn::Type(op::CHECKCAST, cast));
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

/// The setter of a `var` delegated to a `MutableMap`: `MapsKt`-free `Map.put(this.x$delegate,
/// property.name, value)`. A reference value is passed as it is; a primitive is boxed into a temporary
/// first (`Integer.valueOf`), and the map and the property are held in temporaries (derived from
/// kotlinc output, fixture `delegprop15r44a1a3`).
#[allow(clippy::too_many_arguments)]
fn delegated_map_setter(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    descriptor: &str,
    delegate: &str,
    index: usize,
    object: bool,
    outer: Option<&str>,
) -> Result<MethodNode, String> {
    let boxed = match descriptor {
        "I" => Some((
            "java/lang/Integer",
            "(I)Ljava/lang/Integer;",
            "Ljava/lang/Integer;",
        )),
        "J" => Some(("java/lang/Long", "(J)Ljava/lang/Long;", "Ljava/lang/Long;")),
        _ if descriptor.starts_with('L') && descriptor != "Ljava/lang/Object;" => None,
        _ => {
            return Err(format!(
                "{}: a `Map` delegate of this type is not lowered yet (row 15r44a1a3b)",
                property.name
            ));
        }
    };
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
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
    load_user_delegate(&mut code, class, outer, &property.name, delegate, object);
    let map = code.temporary("Ljava/util/Map;");
    code.store("Ljava/util/Map;", map);
    code.insn(Insn::Field(
        op::GETSTATIC,
        class.to_owned(),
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
    let end = code.new_label();
    code.mark(end);
    Ok(MethodNode {
        access: getter_access(property),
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

/// The `<clinit>` that builds `$$delegatedProperties`: one `PropertyReference1Impl` (`MutablePropertyReference1Impl`
/// for a `var`) per user-delegated property, with its class, name, getter signature and flags `0`.
/// Derived from kotlinc output (`Holder` in `delegprop15r44a1a`); no line numbers.
/// The `$$delegatedProperties` entries of a class's (or object's) user-delegated properties, in declaration
/// order: the name, the getter's signature and whether it is a `var`.
fn user_delegate_entries(
    initializers: &[kt_front::check::CheckedProperty<'_>],
) -> Result<Vec<(String, String, bool)>, String> {
    let mut entries = Vec::new();
    for initialized in initializers
        .iter()
        .filter(|initialized| initialized.delegate_accessors.is_some())
    {
        let descriptor = code::descriptor(&initialized.symbol.ty)?;
        let getter = crate::mangle::getter_name(&initialized.symbol.name, &initialized.symbol.ty);
        entries.push((
            initialized.symbol.name.clone(),
            format!("{getter}(){descriptor}"),
            initialized.symbol.is_var,
        ));
    }
    Ok(entries)
}

fn delegated_properties_initializer(
    class: &str,
    properties: &[(String, String, bool)],
) -> MethodNode {
    let mut code = Code::default();
    emit_delegated_properties(&mut code, class, properties);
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

/// The member functions' local user delegates of a class, as `(name, var, position)`: `position` is the local's index
/// among all the class's local delegated properties, which names its reference `<v#position>` (derived from kotlinc
/// output, probe `memberdeleg15u35a2b`). A `Map` delegate is a user delegate here too.
/// One entry of a plain class's `$$delegatedProperties`: a user-delegated property (its getter's signature, and
/// whether it is a `var`), or a member function's local user delegate (its name, whether it is a `var`, and its
/// position among the class's local delegates, which names its reference `<v#N>`).
enum DelegatedRef {
    Property(String, String, bool),
    Local(String, bool, usize),
}

/// The entries of a plain class's `$$delegatedProperties`, in one order: the class's user-delegated properties and
/// its member functions' local user delegates, as they are declared (`index`). Derived from kotlinc output (probe
/// `mixdeleg15u35a2bb`: `n` of `f`, `p`, `m` and `w` of `g`, `q` get `0`, `1`, `2`, `3`, `4` in source order; a `lazy`
/// is in neither the array nor the order).
fn class_delegated_refs(checked: &CheckedClass<'_>) -> Result<Vec<DelegatedRef>, String> {
    let mut refs: Vec<(usize, DelegatedRef)> = Vec::new();
    for initialized in checked
        .property_initializers
        .iter()
        .filter(|initialized| initialized.delegate_accessors.is_some())
    {
        let descriptor = code::descriptor(&initialized.symbol.ty)?;
        let getter = crate::mangle::getter_name(&initialized.symbol.name, &initialized.symbol.ty);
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
fn delegated_refs_initializer(class: &str, refs: &[DelegatedRef]) -> MethodNode {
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
fn emit_delegated_properties(code: &mut Code, class: &str, properties: &[(String, String, bool)]) {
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
fn emit_delegated_refs(code: &mut Code, class: &str, refs: &[DelegatedRef]) {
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

fn code_load_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "J" => op::LLOAD,
        "F" => op::FLOAD,
        "D" => op::DLOAD,
        "I" | "Z" | "C" | "B" | "S" => op::ILOAD,
        _ => op::ALOAD,
    }
}

/// The modality bits of an open and of an abstract property's flags.
const OPEN_BITS: i32 = 1 << 4;
const ABSTRACT_BITS: i32 = 2 << 4;
/// The flags of a public final property with a getter (`518`) that is delegated (`isDelegated`).
const DELEGATED_PROPERTY_FLAGS: i32 = 518 | (1 << 15);
/// The `hasConstant` flag: a property whose initializer is a literal.
pub(crate) const HAS_CONSTANT_BIT: i32 = 1 << 13;

fn has_constant_initializer(checked: &CheckedClass<'_>, name: &str) -> bool {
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
fn can_be_used_for_const_val(ty: &Type) -> bool {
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
fn is_constant_initializer(initializer: Option<&Expr<'_>>) -> bool {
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
fn interface_class<'a>(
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
            enum_constructor: false,
            declared: property
                .declaration
                .map_or(0, |declaration| declaration.line),
            order: property
                .declaration
                .map_or(0, |declaration| declaration.order),
            has_field: false,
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
fn mark_after_expansion(code: &mut Code<'_>, line: u32, after_expansion: &mut bool) {
    if std::mem::take(after_expansion) {
        code.line_forced(line);
    } else {
        code.line(line);
    }
}

/// `Shape(params..., DefaultConstructorMarker $constructor_marker) { this(params...); }`.
fn sealed_marker_constructor(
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
fn enum_class<'a>(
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
        || symbol.properties.iter().any(|property| {
            property.name != "entries"
                && match property.constructor_parameter {
                    Some(_) => property.is_var,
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
    let parameter_descriptors: String = constructor
        .params
        .iter()
        .map(|parameter| code::descriptor(&parameter.ty))
        .collect::<Result<_, _>>()?;
    let enum_constructor_descriptor = format!("(Ljava/lang/String;I{parameter_descriptors})V");
    // The enum's constructor parameters, by name and descriptor: the marker constructor takes them after the name and
    // the ordinal.
    let enum_parameters: Vec<(String, String)> = constructor
        .params
        .iter()
        .map(|parameter| Ok((parameter.name.clone(), code::descriptor(&parameter.ty)?)))
        .collect::<Result<_, String>>()?;
    let entries = &symbol.enum_entries;
    // An enum with an entry body, or with an abstract member, is abstract: its entries are subclasses.
    let abstract_enum = checked
        .functions
        .iter()
        .any(|function| function.symbol.modality == Modality::Abstract);
    let companion_info = match (&symbol.companion, companion) {
        (None, _) => None,
        (Some(_), Some(companion))
            if companion.property_initializers.is_empty()
                && companion.symbol.properties.is_empty() =>
        {
            Some((
                companion.symbol.id.internal_name(),
                companion_simple_name(symbol).unwrap_or_default(),
            ))
        }
        (Some(_), _) => {
            return Err(format!(
                "enum {name}: a companion with members is not lowered yet"
            ));
        }
    };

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
        fields.push(FieldNode {
            access: op::ACC_PRIVATE | op::ACC_FINAL,
            name: property.name.clone(),
            descriptor,
            signature: generic_property_signature(&property.ty, &[], facades)?,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: nullability(&property.ty)
                .map(annotation)
                .into_iter()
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
        fields.push(FieldNode {
            access: op::ACC_PRIVATE | if property.is_var { 0 } else { op::ACC_FINAL },
            name: property.name.clone(),
            descriptor: code::descriptor(&property.ty)?,
            signature: generic_property_signature(&property.ty, &[], facades)?,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: nullability(&property.ty)
                .map(annotation)
                .into_iter()
                .collect(),
        });
    }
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
        .map(|parameter| Ok((parameter.name.clone(), code::descriptor(&parameter.ty)?)))
        .collect::<Result<_, String>>()?;
    let enum_ctor_sig = {
        let mut text = String::from("(");
        for parameter in &constructor.params {
            match parameter_generic_signature(&parameter.ty, facades)? {
                Some(sig) => text.push_str(&sig),
                None => text.push_str(&code::descriptor(&parameter.ty)?),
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
            let mut setter = setter_method(&name, line, property, &descriptor, facades);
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
    let (initializer, lambdas) = enum_initializer(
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
        &EnumArguments {
            calls: &checked.entry_calls,
            locals: &checked.entry_locals,
            constructor: &enum_constructor_descriptor,
            facades,
        },
    )?;
    methods.extend(lambdas);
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
    };
    let enum_ctor_params: Vec<ValueParameter> = constructor
        .params
        .iter()
        .map(|parameter| {
            Ok::<_, String>(ValueParameter {
                noinline: parameter.noinline,
                crossinline: parameter.crossinline,
                name: parameter.name.clone(),
                class_name: code::metadata_class(&parameter.ty)?,
                nullable: code::is_marked_nullable(&parameter.ty),
                type_parameter: None,
                arguments: code::type_argument_refs(&[], &[], &parameter.ty)?,
                declares_default: parameter.has_default,
                alias: code::type_alias_ref(&[], &[], &parameter.ty)?,
                extension: parameter.ty.is_extension_function(),
                vararg_element: None,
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
        enum_property_signatures.push(PropertySignature {
            enum_constructor: true,
            declared: property
                .declaration
                .map_or(checked.line, |declaration| declaration.line),
            order: property
                .declaration
                .map_or(0, |declaration| declaration.order),
            has_field: true,
            field_name: None,
            explicit_accessor_flags: false,
            setter_flags: 0,
            setter_parameter: None,
            getter_flags: 0,
            arguments: code::type_argument_refs(&[], &[], &property.ty)?,
            type_parameter: None,
            field_descriptor: None,
            flags: if private_prop { 514 } else { 0 },
            enhanced: property.ty.is_enhanced(),
            name: property.name.clone(),
            class_name: code::metadata_class(&property.ty)?,
            nullable: code::is_marked_nullable(&property.ty),
            alias: code::type_alias_ref(&[], &[], &property.ty)?,
            extension: property.ty.is_extension_function(),
            flexible: None,
            backing_field_annotations: Vec::new(),
            jvm_flags: 0,
            getter_name: if private_prop {
                String::new()
            } else {
                crate::mangle::getter_name(&property.name, &property.ty)
            },
            getter_descriptor: if private_prop {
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
        &[],
        0,
        Some(&ConstructorSignature {
            jvm_name: None,
            parameters: enum_ctor_params,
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

const ENUM_CONSTRUCTOR_DESCRIPTOR: &str = "(Ljava/lang/String;I)V";

/// `private C(String $enum$name, int $enum$ordinal) { super($enum$name, $enum$ordinal); }`, with the
/// generic signature `()V` that leaves the two synthetic parameters out.
/// The arguments of the enum entries, and what they are lowered with.
struct EnumArguments<'r, 'a> {
    calls: &'r [Option<Expr<'a>>],
    locals: &'r [kt_front::fir::Local],
    constructor: &'r str,
    facades: &'r Module<'a>,
}

#[allow(clippy::too_many_arguments)]
fn enum_constructor<'a>(
    class: &str,
    file: usize,
    line: u32,
    parameters: &[(String, String)],
    stored: &[Option<(String, String)>],
    descriptor: &str,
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
        access: op::ACC_PRIVATE,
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
fn is_enum_body_property(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property.name != "entries" && property.constructor_parameter.is_none()
}

/// Whether an enum's body property is lowered: a public, final, non-const, non-lateinit, plain
/// property with no receiver, delegate, custom setter or `override`, whose field (when it has an
/// initializer) or getter is written. Other shapes are refused with row 15u14b15b.
fn enum_body_property_lowered(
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
    property.visibility == Visibility::Public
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
fn has_enum_body_field(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> bool {
    checked.property_initializers.iter().any(|initialized| {
        initialized.symbol.name == property.name && initialized.initializer.is_some()
    })
}

/// The metadata signature of an enum body property (`enum_body_property_lowered`): the flags of a
/// public property, as `class_node` writes them, with the getter and setter of a `var`.
fn enum_body_property_signature(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Result<PropertySignature, String> {
    let descriptor = code::descriptor(&property.ty)?;
    let has_field = has_enum_body_field(checked, property);
    let has_constant = has_constant_initializer(checked, &property.name);
    let custom_getter = property
        .declaration
        .is_some_and(|declaration| declaration.getter.is_some());
    Ok(PropertySignature {
        enum_constructor: false,
        declared: property
            .declaration
            .map_or(checked.line, |declaration| declaration.line),
        order: property
            .declaration
            .map_or(0, |declaration| declaration.order),
        has_field,
        field_name: None,
        explicit_accessor_flags: false,
        setter_flags: code::setter_flags(property),
        setter_parameter: code::setter_parameter_name(property),
        getter_flags: if custom_getter {
            0x40 | (visibility_bits(property.visibility) << 1)
        } else {
            0
        },
        arguments: code::type_argument_refs(&[], &[], &property.ty)?,
        type_parameter: None,
        field_descriptor: None,
        flags: if property.is_var {
            518 | IS_VAR_BIT | HAS_SETTER_BIT
        } else if has_constant {
            HAS_CONSTANT_BIT | 518
        } else {
            0
        },
        enhanced: property.ty.is_enhanced(),
        name: property.name.clone(),
        class_name: code::metadata_class(&property.ty)?,
        nullable: code::is_marked_nullable(&property.ty),
        alias: code::type_alias_ref(&[], &[], &property.ty)?,
        extension: property.ty.is_extension_function(),
        flexible: code::flexible_type_ref(&[], &[], &property.ty)?,
        backing_field_annotations: Vec::new(),
        jvm_flags: 0,
        getter_name: crate::mangle::getter_name(&property.name, &property.ty),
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
        annotations: Vec::new(),
        synthetic_method: None,
    })
}

/// `public static C[] values() { return $VALUES.clone(); }`, cloned as `Object.clone` and cast.
fn enum_values(class: &str, array: &str) -> MethodNode {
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
fn enum_value_of(class: &str) -> MethodNode {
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
fn enum_get_entries(class: &str, entries_descriptor: &str) -> MethodNode {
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
fn enum_build_values(class: &str, entries: &[String], array: &str) -> MethodNode {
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
fn enum_initializer(
    class: &str,
    file: usize,
    line: u32,
    entry_lines: &[u32],
    entries: &[String],
    bodies: &[String],
    array: &str,
    entries_descriptor: &str,
    companion: Option<(&str, &str)>,
    arguments: &EnumArguments<'_, '_>,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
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

/// The simple name of a class's companion object: `Companion` for an unnamed one.
/// The static method of the outer class for each `@JvmStatic` member of its companion: it reads the
/// companion from its field and calls the member on it, as kotlinc writes it.
fn jvm_static_bridges<'a>(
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
fn property_static_bridges<'a>(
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
        let setter = format!("{}{suffix}", crate::code::setter_name(&property.name));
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
fn property_annotations_method(getter: &str, private: bool) -> MethodNode {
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
fn published_annotations_method(getter: &str, private: bool) -> MethodNode {
    let mut node = property_annotations_method(getter, private);
    node.visible_annotations = Vec::new();
    node.invisible_annotations = vec![annotation("Lkotlin/PublishedApi;")];
    node
}

/// The static method of the outer class for a `@JvmStatic` member of its companion (or for one of
/// its `@JvmOverloads` wrappers, which keeps the parameters `kept`): it reads the companion from its
/// field and calls the member on it, on the line where the declaration ends.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStaticAnnotationLowering.kt
fn companion_bridge(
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

/// The statics that a companion's properties need in the outer class, for a companion that has
/// properties: a `private static final` field for each, typed as the property, an
/// `access$getX$cp` accessor for each (read by the companion's getters), and the `<clinit>` that
/// creates the companion, then each property from its initializer, at the initializer's line.
/// The field of a user-class delegate of a companion of an interface: `private static final Named q$delegate`,
/// `@NotNull`, no `Signature` (derived from kotlinc output, probe `ifacecompuser15r44a1a2c6c`).
fn user_interface_delegate_field(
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
fn interface_delegate_field(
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

fn companion_statics<'a>(
    outer: &CheckedClass<'a>,
    companion: &CheckedClass<'a>,
    facades: &Module<'a>,
    delegates: &[(String, String, bool)],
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
    // The initializers' inlined lines are mapped in the source map of the outer class's file.
    if let Origin::Source { file } = outer.symbol.origin {
        code.file = file;
    }
    let start = code.new_label();
    code.mark(start);
    if !delegates.is_empty() {
        emit_delegated_properties(&mut code, &name, delegates);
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
                let initialized = initialize_block(&mut code, facades, body, next_line);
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
                &mut code,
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
                &mut code,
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
            let pushed = code::expression(&mut code, facades, delegate);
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
        let Some(initializer) = &initialized.initializer else {
            return Err(format!(
                "companion {companion_name}: a property without an initializer is not lowered yet"
            ));
        };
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
        // A property whose initializer is the JVM default of its type (`0`, `false`, `null`) is not
        // stored: the field already holds it (as `initialize_properties` does for the outer class).
        if matches!(initializer, Expr::Const { value, .. } if is_default_constant(value)) {
            continue;
        }
        code::mark_field_line(&mut code, initializer);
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
        let pushed = code::expression(&mut code, facades, initializer);
        code.stored_expansion = false;
        code.function_descriptor = descriptor_before;
        code.initializer_copy = copy;
        code.function_name = function;
        code.reference_scope = None;
        let pushed = pushed?;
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
        code::checkcast_parameter(&mut code, initializer, &pushed, &property.ty)?;
        code::mark_field_store_line(&mut code, initializer);
        code.insn(Insn::Field(
            op::PUTSTATIC,
            name.clone(),
            property.name.clone(),
            descriptor,
        ));
    }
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
fn interface_companion_initializer<'a>(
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
fn companion_singleton_initializer<'a>(
    companion: &str,
    checked: &CheckedClass<'a>,
    facades: &Module<'a>,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    code.owner = companion.to_owned();
    code.function_descriptor = "()V".to_owned();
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

fn companion_initializer(
    outer: &str,
    companion: &str,
    field: &str,
    facades: &Module<'_>,
    delegates: &[(String, String, bool)],
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    if !delegates.is_empty() {
        emit_delegated_properties(&mut code, outer, delegates);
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
fn companion_class<'a>(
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
    let value_properties = symbol.properties.iter().all(|property| {
        property.receiver.is_none() && true && !matches!(&property.ty, Type::Param { .. })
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
    if symbol.properties.iter().any(|property| {
        code::has_custom_setter(property)
            && (property.visibility == Visibility::Private || code::private_setter(property))
    }) {
        return Err(format!(
            "companion {name}: a setter with a body of a private companion property, or of a `private set`, is not lowered yet (row 15r44a5a1)"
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
                        enum_constructor: false,
                        enhanced: false,
                        order: property
                            .declaration
                            .map_or(0, |declaration| declaration.order),
                        declared: line,
                        has_field: true,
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
                        enum_constructor: false,
                        enhanced: false,
                        order: property
                            .declaration
                            .map_or(0, |declaration| declaration.order),
                        declared: line,
                        has_field: false,
                        field_name: None,
                        explicit_accessor_flags: false,
                        setter_flags: 0,
                        setter_parameter: None,
                        // A written getter is not the default: its flags are that and its visibility.
                        getter_flags: 0x40 | (visibility_bits(property.visibility) << 1),
                        arguments: code::type_argument_refs(&[], &[], &property.ty)?,
                        type_parameter: None,
                        field_descriptor: None,
                        // A public property's flags are the default (518), which kotlinc leaves out (`0`).
                        // A `@JvmStatic` property has annotations (`HAS_ANNOTATIONS`, bit 0), so its public default is `519`.
                        flags: (match property.visibility {
                            Visibility::Private => 514,
                            Visibility::Protected => 516,
                            Visibility::Internal => 512,
                            _ => {
                                if jvm_static_property(property) {
                                    518
                                } else {
                                    0
                                }
                            }
                        }) | i32::from(jvm_static_property(property)),
                        name: property.name.clone(),
                        class_name: code::metadata_class(&property.ty)?,
                        nullable: code::is_marked_nullable(&property.ty),
                        alias: code::type_alias_ref(&[], &[], &property.ty)?,
                        extension: property.ty.is_extension_function(),
                        flexible: code::flexible_type_ref(&[], &[], &property.ty)?,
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
                if user_delegate(checked, &property.name).is_some() {
                    let getter = crate::mangle::getter_name(&property.name, &property.ty);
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
                        enum_constructor: false,
                        enhanced: false,
                        order: property
                            .declaration
                            .map_or(0, |declaration| declaration.order),
                        declared: line,
                        has_field: true,
                        field_name: Some(format!("{}$delegate", property.name)),
                        arguments: code::type_argument_refs(&[], &[], &property.ty)?,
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
                        enum_constructor: false,
                        enhanced: false,
                        order: property
                            .declaration
                            .map_or(0, |declaration| declaration.order),
                        declared: line,
                        has_field: true,
                        field_name: Some(format!("{}$delegate", property.name)),
                        arguments: code::type_argument_refs(&[], &[], &property.ty)?,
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
                if (!private || custom_getter.is_some()) && !jvm_field {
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
                    let mut group = vec![getter_method];
                    // A value class's companion accessors are written by the value class (`value.rs`).
                    let accessors_here = !interface_outer && !code::is_value_class_name(&outer);
                    if accessors_here {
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
                    if property.is_var && !private {
                        // A `private set` has no setter method, so its `access$setX$cp` is written only when the
                        // companion stores the field (requested from the store, `set_source_property`).
                        if accessors_here && !code::private_setter(property) {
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
                                    line,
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
                let var_bits = if property.is_var {
                    IS_VAR_BIT | HAS_SETTER_BIT
                } else {
                    0
                };
                // A `@JvmStatic` property's annotations are on its `getX$annotations` method (`property_annotations_method`).
                let jvm_static = jvm_static_property(property);
                let synthetic_method = (jvm_static || code::property_published_api(property))
                    .then(|| format!("{getter}$annotations"));
                property_signatures.push(PropertySignature {
                    enum_constructor: false,
                    enhanced: false,
                    declared: property
                        .declaration
                        .map_or(0, |declaration| declaration.line),
                    order: property
                        .declaration
                        .map_or(0, |declaration| declaration.order),
                    has_field: true,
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
                        && !private
                        && !jvm_field
                        && !code::private_setter(property)
                    {
                        // An internal `var`'s setter carries the module suffix (`setQ$main`).
                        if code::module_mangled(property) {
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
                        && !private
                        && !jvm_field
                        && !code::private_setter(property)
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
    let delegates = user_delegate_entries(&checked.property_initializers)?;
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
            methods.push(delegated_properties_initializer(&name, &delegates));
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
        &interface_metadata,
        interfaces_before_superclass,
        Some(&ConstructorSignature {
            jvm_name: None,
            parameters: Vec::new(),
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
        &[],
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

/// The class of the default methods of an interface: `Iface$DefaultImpls`.
fn default_impls_id(interface: &kt_front::names::ClassId) -> kt_front::names::ClassId {
    kt_front::names::ClassId::new(
        interface.package.clone(),
        format!("{}.DefaultImpls", interface.relative),
    )
}

/// `$DefaultImpls` of an interface with default methods: a final class whose static methods run the
/// default methods through the interface's bridges. Its metadata is synthetic.
pub fn default_impls<'a>(
    checked: &CheckedClass<'a>,
    source_file: &str,
    facades: &Module<'a>,
) -> Result<Option<ClassNode>, String> {
    let symbol = &checked.symbol;
    if symbol.kind != ClassKind::Interface {
        return Ok(None);
    }
    let getters = interface_getters(checked);
    let mut functions: Vec<&CheckedFunction<'_>> =
        getters.iter().chain(&checked.functions).collect();
    // Ordered by line, then by the member's index on that line (`I$DefaultImpls` of `val zz get() = 1; fun aa() = 2`
    // on one line: `getZz`, `aa`, then `getMm`, derived from kotlinc output).
    functions.sort_by_key(|f| {
        let property = symbol
            .properties
            .iter()
            .find(|p| crate::mangle::getter_name(&p.name, &p.ty) == f.symbol.name);
        let line = f
            .symbol
            .declaration
            .map(|d| d.line)
            .or_else(|| property.and_then(|p| p.declaration.map(|d| d.line)))
            .unwrap_or(0);
        let order = match (f.symbol.declaration, property) {
            (None, Some(p)) => property_order(checked, &p.name),
            _ => Some(f.order),
        };
        member_key(line, order)
    });
    let defaults: Vec<_> = functions
        .iter()
        .filter(|f| f.symbol.modality != Modality::Abstract)
        .collect();
    let with_defaults = functions
        .iter()
        .any(|f| f.body.defaults.iter().any(Option::is_some));
    let inherited = inherited_defaults(checked, facades);
    if defaults.is_empty() && !with_defaults && inherited.is_empty() {
        return Ok(None);
    }
    let class_scope = class_type_scope(symbol)?;
    let receiver_type = Type::class(
        symbol.id.clone(),
        class_scope
            .iter()
            .map(|(id, _)| kt_front::types::TypeArg::Type(Variance::Invariant, Type::param(*id)))
            .collect(),
    );
    let interface = symbol.id.internal_name();
    let mut methods = Vec::new();
    for function in functions {
        if function.symbol.modality == Modality::Abstract {
            if let Some(method) = crate::facade::default_impls_forwarder(&interface, function)? {
                methods.push(method);
            }
            continue;
        }
        let descriptor = code::function_descriptor(&function.symbol)?;
        let parameters = code::parameter_list(&function.symbol)?;
        let signature =
            default_impls_signature(&function.symbol, &receiver_type, &class_scope, facades)?;
        let return_nullability = crate::facade::nullability(&function.symbol.return_type);
        // A getter has no declaration of its own: the line of its `get` is the method's line, and its
        // expression's line is the line of the `areturn` when that differs (derived from kotlinc output:
        // the forwarder of `get() = ..` split over lines, probes `v6`, `v7`, `target/scratch/p15u39o`).
        let getter = symbol.properties.iter().find(|property| {
            crate::mangle::getter_name(&property.name, &property.ty) == function.symbol.name
        });
        let getter_line = getter.and_then(|property| {
            property
                .declaration
                .and_then(|d| d.getter.as_ref().map(|accessor| accessor.line))
                .or_else(|| property.declaration.map(|d| d.line))
        });
        let line = function
            .symbol
            .declaration
            .map(|declaration| declaration.line)
            .or(getter_line)
            .unwrap_or(checked.line);
        let end_line = match function.symbol.declaration {
            Some(d) => (d.end_line > d.line).then_some(d.end_line),
            // An expression body's `areturn` is on the line where the expression ends (a block body's
            // `return` is written on its statement, not here).
            None if getter.is_some() && !matches!(function.body.body, Some(Expr::Block { .. })) => {
                getter
                    .and_then(|property| property.declaration)
                    .and_then(|d| d.getter.as_ref())
                    .map(|accessor| accessor.end_line)
                    .filter(|end| *end != line)
            }
            None => None,
        };
        let mut method = default_impls_method(
            &interface,
            &code::method_name(&function.symbol),
            &descriptor,
            &parameters,
            Some(line),
            end_line,
            last_is_vararg(&function.symbol.params),
        );
        method.signature = signature;
        method.exceptions = function
            .symbol
            .flags
            .throws
            .iter()
            .map(|id| code::jvm_name(&id.internal_name()))
            .collect();
        method.invisible_annotations = return_nullability
            .map(crate::facade::annotation)
            .into_iter()
            .collect();
        methods.push(method);
        if let Some(method) = crate::facade::default_impls_forwarder(&interface, function)? {
            methods.push(method);
        }
    }
    // The inherited defaults have no line numbers in `$DefaultImpls`, and carry their own
    // nullability, substituted generic signature and `@Throws` exceptions.
    for (method_name, _descriptor, _parameters, default_symbol) in &inherited {
        let subst = match &default_symbol.owner {
            Owner::Class(declaring) => {
                facades.supertype_substitution(&interface, &declaring.internal_name())
            }
            _ => std::collections::HashMap::new(),
        };
        let (sub_params, sub_result, ret_not_null) =
            substituted_default_signature(default_symbol, &subst, facades)?;
        let sub_args: String = sub_params
            .iter()
            .map(|(_, parameter, _)| parameter.as_str())
            .collect();
        let sub_descriptor = format!("({sub_args}){sub_result}");
        let mut method = default_impls_method(
            &interface,
            method_name,
            &sub_descriptor,
            &sub_params,
            None,
            None,
            last_is_vararg(&default_symbol.params),
        );
        method.signature = default_impls_signature_substituted(
            default_symbol,
            &receiver_type,
            &class_scope,
            &subst,
            facades,
        )?;
        method.exceptions = default_symbol
            .flags
            .throws
            .iter()
            .map(|id| code::jvm_name(&id.internal_name()))
            .collect();
        let ret_ty = kt_front::session::substitute(&default_symbol.return_type, &subst);
        method.invisible_annotations = crate::facade::nullability(&ret_ty)
            .or(ret_not_null.then_some("Lorg/jetbrains/annotations/NotNull;"))
            .map(crate::facade::annotation)
            .into_iter()
            .collect();
        methods.push(method);
    }
    let impls = default_impls_id(&symbol.id);
    Ok(Some(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER,
        name: impls.internal_name(),
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: vec![inner_class_entry(&impls)],
        visible_annotations: vec![crate::facade::synthetic_metadata_annotation()],
        invisible_annotations: Vec::new(),
        fields: Vec::new(),
        methods,
    }))
}

/// The generic `Signature` of a static method in `Iface$DefaultImpls`: the interface's type
/// parameters and the method's own type parameters, the interface receiver, the method's
/// parameters, and its return type.
fn default_impls_signature<'a>(
    symbol: &FunctionSymbol<'a>,
    receiver_type: &Type,
    class_scope: &[(kt_front::types::TypeParamId, String)],
    module: &Module<'a>,
) -> Result<Option<String>, String> {
    default_impls_signature_substituted(
        symbol,
        receiver_type,
        class_scope,
        &std::collections::HashMap::new(),
        module,
    )
}

fn default_impls_signature_substituted<'a>(
    symbol: &FunctionSymbol<'a>,
    receiver_type: &Type,
    class_scope: &[(kt_front::types::TypeParamId, String)],
    subst: &std::collections::HashMap<kt_front::types::TypeParamId, kt_front::types::TypeArg>,
    module: &Module<'a>,
) -> Result<Option<String>, String> {
    let mut scope = class_scope.to_vec();
    if let Some(declaration) = symbol.declaration {
        for (id, param) in symbol.type_params.iter().zip(&declaration.type_parameters) {
            scope.push((*id, param.name.clone()));
        }
    }
    let sub = |ty: &Type| {
        if subst.is_empty() {
            ty.clone()
        } else {
            kt_front::session::substitute(ty, subst)
        }
    };
    let generic = |ty: &Type| {
        code::has_type_arguments(ty) || code::scoped_type_parameter(ty, &scope).is_some()
    };
    let return_ty = sub(&symbol.return_type);
    let receiver_ext = symbol.receiver.as_ref().map(sub);
    let param_tys: Vec<Type> = symbol.params.iter().map(|v| sub(&v.ty)).collect();
    let generic_parameter = |(value, ty): (&kt_front::symbols::ValueParam, &Type)| {
        value.vararg_element.is_none() && generic(ty)
    };
    if scope.is_empty()
        && !symbol.params.iter().zip(&param_tys).any(generic_parameter)
        && !receiver_ext.as_ref().is_some_and(generic)
        && !generic(&return_ty)
    {
        return Ok(None);
    }
    let mut text = String::new();
    if !scope.is_empty() {
        text.push('<');
        for (id, name) in &scope {
            let bounds: Vec<Type> = module.type_param_bounds(*id).iter().map(sub).collect();
            text.push_str(&crate::facade::type_parameter_signature(
                name, &bounds, &scope, module,
            )?);
        }
        text.push('>');
    }
    text.push('(');
    text.push_str(&code::parameter_generic_descriptor(
        receiver_type,
        &scope,
        module,
    )?);
    if let Some(receiver) = &receiver_ext {
        text.push_str(&code::parameter_generic_descriptor(
            receiver, &scope, module,
        )?);
    }
    for (value, ty) in symbol.params.iter().zip(&param_tys) {
        if value.vararg_element.is_some() {
            text.push_str(&code::parameter_descriptor(value)?);
        } else {
            text.push_str(&code::parameter_generic_descriptor(ty, &scope, module)?);
        }
    }
    text.push(')');
    text.push_str(&code::generic_descriptor(&return_ty, &scope)?);
    Ok(Some(text))
}

/// The default methods that an interface inherits from its module superinterfaces and does not
/// override, in kotlinc's order.
fn inherited_defaults<'a>(
    checked: &CheckedClass<'a>,
    facades: &Module<'a>,
) -> Vec<crate::module::DefaultMethod<'a>> {
    let interface = checked.symbol.id.internal_name();
    let mut own: Vec<(String, String)> = Vec::new();
    for function in interface_getters(checked).iter().chain(&checked.functions) {
        if let Ok(descriptor) = code::function_descriptor(&function.symbol) {
            own.push((code::method_name(&function.symbol), descriptor));
        }
    }
    facades
        .interface_defaults(&interface)
        .into_iter()
        .filter(|(method, descriptor, _, _)| {
            !own.iter().any(|(m, d)| m == method && d == descriptor)
        })
        .collect()
}

/// The line of an interface's inherited default bridges: the start line of the interface
/// declaration (including annotations such as `@Deprecated`).
fn inherited_line(checked: &CheckedClass<'_>) -> u32 {
    checked.start_line
}

/// Computes the substituted JVM parameter list and return descriptor for an inherited interface
/// default method under `subst` (e.g. `LensInjector<OUT, Request>.inject<R : IN>(value: OUT, target: R): R`
/// erases `R` through its substituted upper bound `Request` to `(Object, Request)Request`).
type SubstitutedDefault = (Vec<(String, String, bool)>, String, bool);

fn substituted_default_signature(
    symbol: &kt_front::symbols::FunctionSymbol<'_>,
    subst: &std::collections::HashMap<kt_front::types::TypeParamId, kt_front::types::TypeArg>,
    facades: &Module<'_>,
) -> Result<SubstitutedDefault, String> {
    fn erased_subst(
        ty: &Type,
        subst: &std::collections::HashMap<kt_front::types::TypeParamId, kt_front::types::TypeArg>,
        facades: &Module<'_>,
    ) -> Result<(String, bool), String> {
        let sub = kt_front::session::substitute(ty, subst);
        if let Type::Param { id, nullable, .. } = &sub
            && let Some(first_bound) = facades.type_param_bounds(*id).first()
        {
            let bound = kt_front::session::substitute(first_bound, subst);
            let desc = code::descriptor(&bound)?;
            // A non-null bound is checked even when it erases to `Object` (`<T : Any>`, or the `IN : Any` of
            // a generic interface: kotlinc checks `target` of `set` in `$DefaultImpls`).
            let checked = !nullable && desc.starts_with('L') && !code::is_nullable(&bound);
            return Ok((desc, checked));
        }
        let desc = code::descriptor(&sub)?;
        let checked =
            desc.starts_with('L') && !code::is_nullable(&sub) && !matches!(sub, Type::Param { .. });
        Ok((desc, checked))
    }
    let mut parameters = Vec::new();
    if let Some(receiver) = &symbol.receiver {
        let (desc, checked) = erased_subst(receiver, subst, facades)?;
        parameters.push(("$this$".to_owned(), desc, checked));
    }
    for param in &symbol.params {
        let (desc, checked) = erased_subst(&param.ty, subst, facades)?;
        parameters.push((param.name.clone(), desc, checked));
    }
    let (ret_desc, ret_checked) = erased_subst(&symbol.return_type, subst, facades)?;
    Ok((parameters, ret_desc, ret_checked))
}

/// The return descriptor of a method descriptor.
fn result_of(descriptor: &str) -> &str {
    &descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
}

/// Whether the last parameter is a `vararg`: such a method has `ACC_VARARGS`, including the
/// synthetic `$DefaultImpls`, `access$...$jd` and inherited bridge methods of an interface default.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/FunctionCodegen.kt:calculateMethodFlags
// (`ACC_VARARGS` only when the last parameter is the `vararg`; checked against kotlinc on `$DefaultImpls`, the bridges and `access$...$jd`).
fn last_is_vararg(params: &[kt_front::symbols::ValueParam]) -> bool {
    params
        .last()
        .is_some_and(|parameter| parameter.vararg_element.is_some())
}

/// `public static R access$name$jd(Iface $this, params...)` in the interface: calls the default
/// method of the interface with the parameters, which `$DefaultImpls` calls.
fn default_access_bridge(
    interface: &str,
    name: &str,
    descriptor: &str,
    parameters: &[(String, String, bool)],
    bridge_result: &str,
    line: u32,
    vararg: bool,
) -> MethodNode {
    let raw_result = result_of(descriptor);
    let receiver = format!("L{interface};");
    let arguments: String = parameters
        .iter()
        .map(|(_, parameter, _)| parameter.as_str())
        .collect();
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    let this = code.anonymous_parameter("$this", &receiver, start);
    let slots: Vec<u16> = parameters
        .iter()
        .map(|(name, parameter, _)| code.anonymous_parameter(name, parameter, start))
        .collect();
    code.insn(Insn::Var(op::ALOAD, i32::from(this)));
    for (slot, (_, parameter, _)) in slots.iter().zip(parameters) {
        code.load(parameter, *slot);
    }
    code.line(line);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        interface.to_owned(),
        name.to_owned(),
        descriptor.to_owned(),
        true,
    ));
    if bridge_result != raw_result
        && bridge_result.starts_with('L')
        && bridge_result != OBJECT_DESCRIPTOR
    {
        code.insn(Insn::Type(
            op::CHECKCAST,
            bridge_result[1..bridge_result.len() - 1].to_owned(),
        ));
    }
    code.return_value(bridge_result);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_PUBLIC
            | op::ACC_STATIC
            | op::ACC_SYNTHETIC
            | if vararg { op::ACC_VARARGS } else { 0 },
        name: format!("access${name}$jd"),
        descriptor: format!("({receiver}{arguments}){bridge_result}"),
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

/// `public static R name(Iface $this, params...)` in `$DefaultImpls`: calls the interface's access
/// bridge with the same parameters.
fn default_impls_method(
    interface: &str,
    name: &str,
    descriptor: &str,
    parameters: &[(String, String, bool)],
    line: Option<u32>,
    end_line: Option<u32>,
    vararg: bool,
) -> MethodNode {
    let result = result_of(descriptor);
    let receiver = format!("L{interface};");
    let arguments: String = parameters
        .iter()
        .map(|(_, parameter, _)| parameter.as_str())
        .collect();
    let not_null = crate::facade::annotation("Lorg/jetbrains/annotations/NotNull;");
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    let this = code.anonymous_parameter("$this", &receiver, start);
    let slots: Vec<u16> = parameters
        .iter()
        .map(|(name, parameter, _)| code.anonymous_parameter(name, parameter, start))
        .collect();
    for (slot, (name, parameter, checked)) in slots.iter().zip(parameters) {
        if *checked {
            code.insn(Insn::Var(code_load_opcode(parameter), i32::from(*slot)));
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
    if let Some(line) = line {
        code.line(line);
    }
    code.insn(Insn::Var(op::ALOAD, i32::from(this)));
    for (slot, (_, parameter, _)) in slots.iter().zip(parameters) {
        code.load(parameter, *slot);
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        interface.to_owned(),
        format!("access${name}$jd"),
        format!("({receiver}{arguments}){result}"),
        true,
    ));
    if let Some(end_line) = end_line {
        code.line(end_line);
    }
    code.return_value(result);
    let end = code.new_label();
    code.mark(end);
    // kotlinc hides these methods: `@Deprecated`, with the `Deprecated` attribute.
    let reference_result = result.starts_with('L');
    MethodNode {
        access: op::ACC_PUBLIC
            | op::ACC_STATIC
            | op::ACC_DEPRECATED
            | if vararg { op::ACC_VARARGS } else { 0 },
        name: name.to_owned(),
        descriptor: format!("({receiver}{arguments}){result}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: vec![crate::facade::annotation("Ljava/lang/Deprecated;")],
        invisible_annotations: if reference_result {
            vec![not_null.clone()]
        } else {
            Vec::new()
        },
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: std::iter::once(vec![not_null.clone()])
            .chain(parameters.iter().map(|(_, _, checked)| {
                if *checked {
                    vec![not_null.clone()]
                } else {
                    Vec::new()
                }
            }))
            .collect(),
        code: Some(code.finish(end)),
    }
}

/// The bridge of a default method of an interface that a class implements without overriding it:
/// `public bridge R name() { return Iface.super.name(); }`, at the class's line.
fn inherited_default_bridge(
    class: &str,
    interface: &str,
    name: &str,
    descriptor: &str,
    parameters: &[(String, String, bool)],
    line: u32,
    vararg: bool,
) -> MethodNode {
    let result = &descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..];
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let slots: Vec<u16> = parameters
        .iter()
        .map(|(name, parameter, _)| code.anonymous_parameter(name, parameter, start))
        .collect();
    code.line(line);
    code.insn(Insn::Var(op::ALOAD, 0));
    for (slot, (_, parameter, _)) in slots.iter().zip(parameters) {
        code.load(parameter, *slot);
    }
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        interface.to_owned(),
        name.to_owned(),
        descriptor.to_owned(),
        true,
    ));
    code.return_value(result);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_BRIDGE | if vararg { op::ACC_VARARGS } else { 0 },
        name: name.to_owned(),
        descriptor: descriptor.to_owned(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: if result.starts_with('L') {
            vec![crate::facade::annotation(
                "Lorg/jetbrains/annotations/NotNull;",
            )]
        } else {
            Vec::new()
        },
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: parameters
            .iter()
            .map(|(_, _, checked)| {
                if *checked {
                    vec![crate::facade::annotation(
                        "Lorg/jetbrains/annotations/NotNull;",
                    )]
                } else {
                    Vec::new()
                }
            })
            .collect(),
        code: Some(code.finish(end)),
    }
}

/// The JVM interface names of the interface supertypes of a class (a function type is its JVM
/// interface), and their Kotlin names with their type arguments, which the metadata records.
/// The metadata of the interfaces of a class: each interface's class name and its type arguments.
type SupertypeMetadata = Vec<(
    String,
    Vec<kt_metadata::TypeArgRef>,
    Option<kt_metadata::AliasRef>,
)>;

fn interface_supertypes(
    supertypes: &[Type],
    facades: &Module<'_>,
    scope: &[(kt_front::types::TypeParamId, String)],
) -> Result<(Vec<String>, SupertypeMetadata), String> {
    interface_supertypes_in(supertypes, facades, &[], scope)
}

pub(crate) fn interface_supertypes_in(
    supertypes: &[Type],
    facades: &Module<'_>,
    class_scope: &[(kt_front::types::TypeParamId, String)],
    scope: &[(kt_front::types::TypeParamId, String)],
) -> Result<(Vec<String>, SupertypeMetadata), String> {
    let interfaces: Vec<&Type> = supertypes
        .iter()
        .filter(
            |ty| matches!(ty, Type::Class { id, .. } if facades.is_interface(&id.internal_name())),
        )
        .collect();
    let jvm = interfaces
        .iter()
        .filter_map(|ty| match ty {
            Type::Class { id, .. } => Some(code::jvm_name(&id.internal_name())),
            _ => None,
        })
        .collect();
    let metadata = interfaces
        .iter()
        .filter_map(|ty| match ty {
            // A named class's supertype names its own type parameters by name (`class_scope = &[]`);
            // an anonymous class encodes enclosing type parameters by ID (`class_scope = scope`).
            Type::Class { id, .. } => Some(
                code::type_argument_refs(class_scope, scope, ty).and_then(|arguments| {
                    let alias = code::type_alias_ref(class_scope, scope, ty)?;
                    Ok((id.internal_name(), arguments, alias))
                }),
            ),
            _ => None,
        })
        .collect::<Result<_, String>>()?;
    Ok((jvm, metadata))
}

/// The `Signature` of a class whose interface supertypes have type arguments: the superclass, then
/// each interface in its generic form. None when no supertype is generic.
/// The bits of a visibility in a metadata flag field: internal 0, private 1, protected 2, public 3.
pub fn visibility_bits(visibility: Visibility) -> i32 {
    match visibility {
        Visibility::Internal => 0,
        Visibility::Private => 1,
        Visibility::Protected => 2,
        _ => 3,
    }
}

/// The `IS_VAR` flag of a property, which a `var` sets.
const IS_VAR_BIT: i32 = 1 << 8;
/// The `HAS_SETTER` flag of a property, which a `var` sets (the default flags are 518).
const HAS_SETTER_BIT: i32 = 1 << 10;
/// The `IS_LATEINIT` flag of a property.
const LATEINIT_BIT: i32 = 1 << 12;

/// The `Signature` of a field or a getter of a property type that is generic, or a type parameter.
fn generic_property_signature(
    ty: &Type,
    scope: &[(kt_front::types::TypeParamId, String)],
    facades: &Module<'_>,
) -> Result<Option<String>, String> {
    if generic_needed(ty, scope) {
        code::return_generic_descriptor(ty, scope, facades).map(Some)
    } else {
        Ok(None)
    }
}

/// The generic form of a parameter's type in a `Signature`, with the wildcards of its type arguments.
fn parameter_generic_signature(ty: &Type, facades: &Module<'_>) -> Result<Option<String>, String> {
    parameter_generic_signature_in(ty, &[], facades)
}

fn parameter_generic_signature_in(
    ty: &Type,
    scope: &[(kt_front::types::TypeParamId, String)],
    facades: &Module<'_>,
) -> Result<Option<String>, String> {
    if generic_needed(ty, scope) {
        code::parameter_generic_descriptor(ty, scope, facades).map(Some)
    } else {
        Ok(None)
    }
}

/// Whether a type is written in a `Signature`: a class with type arguments, or a type parameter.
fn generic_needed(ty: &Type, scope: &[(kt_front::types::TypeParamId, String)]) -> bool {
    code::has_type_arguments(ty) || code::scoped_type_parameter(ty, scope).is_some()
}

/// The type parameters of a class, with their names. A bound is not lowered yet.
pub(crate) fn class_type_scope(
    symbol: &kt_front::symbols::ClassSymbol<'_>,
) -> Result<Vec<(kt_front::types::TypeParamId, String)>, String> {
    Ok(symbol
        .type_params
        .iter()
        .copied()
        .zip(symbol.type_param_names.iter().map(|(name, _)| name.clone()))
        .collect())
}

/// The type parameters of a class as the metadata writes them: the name and the `Variance` (`in` is
/// 0, `out` is 1, invariant is 2).
fn metadata_type_parameters(
    symbol: &kt_front::symbols::ClassSymbol<'_>,
    facades: &Module<'_>,
    scope: &[(kt_front::types::TypeParamId, String)],
) -> Result<Vec<(String, i32, Vec<kt_metadata::TypeSignature>)>, String> {
    symbol
        .type_param_names
        .iter()
        .zip(&symbol.type_params)
        .map(|((name, variance), id)| {
            let variance = match variance {
                Variance::In => 0,
                Variance::Out => 1,
                Variance::Invariant => 2,
            };
            let bounds = crate::facade::metadata_bounds(
                &facades.type_param_bounds(*id),
                &[],
                scope,
                facades.written_bounds(*id),
            )?;
            Ok((name.clone(), variance, bounds))
        })
        .collect()
}

/// The `Signature` of a class with its type parameters declared (`<T:Ljava/lang/Object;>`), then its
/// supertypes. Without type parameters, it is the supertypes' signature alone.
/// The class header's `Signature`: `header` (the class's own type parameters) in `<...>`, and the supertypes
/// written in `scope`, which also holds the outer class's type parameters of an inner class.
pub(crate) fn class_signature(
    superclass: &str,
    supertypes: &[Type],
    facades: &Module<'_>,
    header: &[(kt_front::types::TypeParamId, String)],
    scope: &[(kt_front::types::TypeParamId, String)],
) -> Result<Option<String>, String> {
    let base = supertype_signature(superclass, supertypes, facades, scope)?;
    if header.is_empty() {
        return Ok(base);
    }
    let mut text = String::from("<");
    for (id, name) in header {
        text.push_str(&crate::facade::type_parameter_signature(
            name,
            &facades.type_param_bounds(*id),
            scope,
            facades,
        )?);
    }
    text.push('>');
    match base {
        Some(base) => text.push_str(&base),
        None => {
            text.push_str(&format!("L{superclass};"));
            for ty in supertypes {
                if let Type::Class { id, .. } = ty
                    && facades.is_interface(&id.internal_name())
                {
                    text.push_str(&format!("L{};", code::jvm_name(&id.internal_name())));
                }
            }
        }
    }
    Ok(Some(text))
}

/// Whether a supertype has `Nothing` as an argument in a position that is not `in` (`Box<Nothing>` of `Box<out T>`).
/// Derived from kotlinc output (probe `j2`: `Bad : Box<Nothing>` has no `Signature`).
fn has_nothing_out(ty: &Type, facades: &Module<'_>) -> bool {
    let Type::Class { id, args, .. } = ty else {
        return false;
    };
    let class = facades.class_variance(id);
    args.iter().enumerate().any(|(index, argument)| {
        let TypeArg::Type(projection, argument) = argument else {
            return false;
        };
        let declared = class
            .parameters
            .get(index)
            .copied()
            .unwrap_or(Variance::Invariant);
        let effective = if declared == Variance::Invariant || *projection == declared {
            if declared == Variance::Invariant {
                *projection
            } else {
                declared
            }
        } else if *projection == Variance::Invariant {
            declared
        } else {
            Variance::Out
        };
        effective != Variance::In && code::is_nothing(argument)
    })
}

fn supertype_signature(
    superclass: &str,
    supertypes: &[Type],
    facades: &Module<'_>,
    scope: &[(kt_front::types::TypeParamId, String)],
) -> Result<Option<String>, String> {
    let interfaces: Vec<&Type> = supertypes
        .iter()
        .filter(
            |ty| matches!(ty, Type::Class { id, .. } if facades.is_interface(&id.internal_name())),
        )
        .collect();
    // A generic superclass (`Factory<String>`) is written in the signature as well. A supertype with `Nothing`
    // in an `out` position (`Box<Nothing>` of `Box<out T>`) is written as its class, without arguments.
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/IrTypeMapper.kt:writeGenericType
    let generic_superclass = supertypes.iter().find(|ty| {
        matches!(ty, Type::Class { id, args, .. }
            if !facades.is_interface(&id.internal_name())
                && id.internal_name() != "kotlin/Any"
                && !args.is_empty())
            && !has_nothing_out(ty, facades)
    });
    if generic_superclass.is_none()
        && !interfaces.iter().any(|ty| {
            matches!(ty, Type::Class { args, .. } if !args.is_empty())
                && !has_nothing_out(ty, facades)
        })
    {
        return Ok(None);
    }
    let mut text = match generic_superclass {
        Some(ty) => code::supertype_generic(ty, scope, Some(facades))?,
        None => format!("L{superclass};"),
    };
    for ty in interfaces {
        if has_nothing_out(ty, facades) {
            let Type::Class { id, .. } = ty else {
                continue;
            };
            text.push_str(&format!("L{};", code::jvm_name(&id.internal_name())));
        } else {
            text.push_str(&code::supertype_generic(ty, scope, Some(facades))?);
        }
    }
    Ok(Some(text))
}

/// The forwarders of the interfaces' default methods that the class does not declare and its
/// superclass does not implement, each with its bridge when the class's type arguments change its
/// erasure (`forwarder_bridges`, written after the class's own bridges).
#[allow(clippy::too_many_arguments)]
fn inherited_default_forwarders<'a>(
    name: &str,
    interfaces: &[String],
    checked: &CheckedClass<'a>,
    super_name: &str,
    class_scope: &[(kt_front::types::TypeParamId, String)],
    facades: &Module<'a>,
    line: u32,
    bridged: &mut Vec<(String, String)>,
    methods: &mut Vec<MethodNode>,
    forwarder_bridges: &mut Vec<MethodNode>,
) -> Result<(), String> {
    for interface in interfaces {
        for (method, descriptor, parameters, default_symbol) in
            facades.interface_defaults(interface)
        {
            let own = checked.functions.iter().any(|function| {
                function.symbol.name == method
                    && code::function_descriptor(&function.symbol).ok().as_deref()
                        == Some(descriptor.as_str())
            }) || checked.symbol.properties.iter().any(|property| {
                crate::mangle::getter_name(&property.name, &property.ty) == method
                    && code::descriptor(&property.ty)
                        .ok()
                        .map(|d| format!("(){d}"))
                        .as_deref()
                        == Some(descriptor.as_str())
            });
            if !own
                && !facades.superclass_implements(super_name, &method, &descriptor)
                && !bridged
                    .iter()
                    .any(|(m, d)| *m == method && *d == descriptor)
            {
                bridged.push((method.clone(), descriptor.clone()));
                let subst = match &default_symbol.owner {
                    Owner::Class(declaring) => {
                        facades.supertype_substitution(name, &declaring.internal_name())
                    }
                    _ => std::collections::HashMap::new(),
                };
                // The forwarder takes the erasure of the substituted signature (`extract(Msg)` of
                // `Extractor<Msg, FINAL>`), and a synthetic bridge answers to the interface's
                // erasure; kotlinc makes the forwarder a fake override with the class's types.
                // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:lower
                let substituted = substituted_default_signature(&default_symbol, &subst, facades)
                    .ok()
                    .map(|(params, ret, _)| {
                        let joined: String = params.iter().map(|(_, d, _)| d.as_str()).collect();
                        (format!("({joined}){ret}"), params)
                    })
                    .filter(|(own, _)| *own != descriptor);
                let exceptions: Vec<String> = default_symbol
                    .flags
                    .throws
                    .iter()
                    .map(|id| code::jvm_name(&id.internal_name()))
                    .collect();
                let mut bridge = match &substituted {
                    Some((own, params)) => {
                        let mut forwarder = inherited_default_bridge(
                            name,
                            interface,
                            &method,
                            own,
                            &parameters
                                .iter()
                                .zip(params)
                                .map(|((n, _, c), (_, d, _))| (n.clone(), d.clone(), *c))
                                .collect::<Vec<_>>(),
                            line,
                            last_is_vararg(&default_symbol.params),
                        );
                        // The call is to the interface's method, with its own erasure, and its
                        // value is cast to the substituted result (`R : OUT` as `Msg`).
                        let own_result = result_of(own).to_owned();
                        let cast =
                            own_result != result_of(&descriptor) && own_result.starts_with('L');
                        if let Some(code) = forwarder.code.as_mut()
                            && let Some(at) = code.insns.iter().position(|insn| {
                                matches!(insn, Insn::Method(op::INVOKESPECIAL, ..))
                            })
                        {
                            if let Insn::Method(_, _, _, called, _) = &mut code.insns[at] {
                                *called = descriptor.clone();
                            }
                            if cast {
                                code.insns.insert(
                                    at + 1,
                                    Insn::Type(
                                        op::CHECKCAST,
                                        own_result[1..own_result.len() - 1].to_owned(),
                                    ),
                                );
                            }
                        }
                        let names: Vec<String> =
                            parameters.iter().map(|(n, _, _)| n.clone()).collect();
                        let mut synthetic =
                            override_bridge(name, line, &method, &descriptor, own, &names, false)?;
                        synthetic.exceptions = exceptions.clone();
                        forwarder_bridges.push(synthetic);
                        forwarder
                    }
                    None => inherited_default_bridge(
                        name,
                        interface,
                        &method,
                        &descriptor,
                        &parameters,
                        line,
                        last_is_vararg(&default_symbol.params),
                    ),
                };
                bridge.exceptions = exceptions;
                bridge.signature =
                    inherited_bridge_signature(&default_symbol, class_scope, &subst, facades)?;
                let ret_ty = kt_front::session::substitute(&default_symbol.return_type, &subst);
                // A type parameter returned (`fun <R : OUT> set(..): R` with `OUT` the class's `IN : Any`) is
                // `NotNull` when its bound, substituted, is not nullable (derived from kotlinc output).
                let ret_annotation = match &ret_ty {
                    kt_front::types::Type::Param {
                        id,
                        nullable: false,
                        ..
                    } => facades
                        .type_param_bounds(*id)
                        .first()
                        .map(|bound| kt_front::session::substitute(bound, &subst))
                        .and_then(|bound| nullability(&bound))
                        .filter(|text| *text == NOT_NULL),
                    _ => nullability(&ret_ty),
                };
                bridge.invisible_annotations = ret_annotation.map(annotation).into_iter().collect();
                let param_anns: Vec<Vec<kt_asm::tree::AnnotationNode>> = default_symbol
                    .params
                    .iter()
                    .map(|p| {
                        let ty = kt_front::session::substitute(&p.ty, &subst);
                        let ann = nullability(&ty).or_else(|| {
                            if let Type::Param {
                                id,
                                nullable: false,
                                ..
                            } = &ty
                                && facades.type_param_bounds(*id).first().is_some_and(|bound| {
                                    let sub_bound = kt_front::session::substitute(bound, &subst);
                                    !code::is_nullable(&sub_bound)
                                })
                            {
                                Some(NOT_NULL)
                            } else {
                                None
                            }
                        });
                        ann.map(annotation).into_iter().collect()
                    })
                    .collect();
                bridge.invisible_parameter_annotations = if param_anns.iter().any(|a| !a.is_empty())
                {
                    param_anns
                } else {
                    Vec::new()
                };
                // The members of an anonymous object have no nullability annotations, as its own
                // members (derived from kotlinc output).
                if checked.symbol.visibility == Visibility::Local {
                    bridge.invisible_annotations.clear();
                    bridge.invisible_parameter_annotations.clear();
                }
                methods.push(bridge);
            }
        }
    }
    Ok(())
}

/// The bridge of a class's `invoke` that overrides a function type's generic `invoke`: the
/// erased `invoke` casts its arguments and calls the override (the override of the function
/// type's arity, not another `invoke` overload).
fn function_type_invoke_bridge(
    checked: &CheckedClass<'_>,
    name: &str,
    function_arity: Option<usize>,
    invoke_descriptor: Option<String>,
) -> Result<Option<MethodNode>, String> {
    if let (Some(descriptor), Some(function)) = (
        invoke_descriptor,
        checked.functions.iter().find(|function| {
            function.symbol.name == "invoke" && Some(function.symbol.params.len()) == function_arity
        }),
    ) {
        let parameters = function
            .symbol
            .params
            .iter()
            .map(code::parameter_descriptor)
            .collect::<Result<Vec<_>, _>>()?;
        let erased = format!(
            "({}){OBJECT_DESCRIPTOR}",
            OBJECT_DESCRIPTOR.repeat(parameters.len())
        );
        // An `invoke` that overrides an interface's own `invoke` (`LensExtractor.invoke(target)`)
        // is bridged as that override, with its parameter names and `throws`
        // (`override_bridges`), not as the function type's (derived from kotlinc output).
        let interface_override = checked.overrides.iter().any(|(own, overridden)| {
            own.name == "invoke"
                && code::function_descriptor(overridden).ok().as_deref() == Some(erased.as_str())
                && !matches!(&overridden.owner, Owner::Class(owner)
                    if owner.package == "kotlin" && owner.relative.starts_with("Function"))
        });
        if erased != descriptor && !interface_override {
            return Ok(Some(function_bridge(
                name,
                checked.line,
                &erased,
                &descriptor,
                &parameters,
            )?));
        }
    }
    Ok(None)
}

/// The type parameters a type mentions, each once, in the order they appear.
fn collect_type_params(ty: &Type, out: &mut Vec<kt_front::types::TypeParamId>) {
    match ty {
        Type::Param { id, .. } => {
            if !out.contains(id) {
                out.push(*id);
            }
        }
        Type::Class { args, .. } => {
            for argument in args {
                if let TypeArg::Type(_, inner) = argument {
                    collect_type_params(inner, out);
                }
            }
        }
        Type::Flexible(lower, _) => collect_type_params(lower, out),
        _ => {}
    }
}

/// An anonymous object: a final class named by its enclosing function, with a package-private
/// constructor at the object's line, its members, and the `EnclosingMethod` of its function.
fn anonymous_class<'a>(
    checked: &CheckedClass<'a>,
    source_file: &str,
    facades: &Module<'a>,
    module: Option<&str>,
) -> Result<ClassNode, String> {
    let symbol = &checked.symbol;
    let name = symbol.id.internal_name();
    let mut enclosing_scope: Vec<(kt_front::types::TypeParamId, String)> = Vec::new();
    if let Some(enclosing) = &checked.enclosing {
        if let Owner::Class(owner_class) = &enclosing.owner {
            enclosing_scope.extend(facades.class_type_scope(&owner_class.internal_name()));
        }
        // The outer class's parameters keep their place; the function's parameters that the object
        // mentions are numbered in the order it first mentions them (supertypes, then members), and
        // the others follow. Derived from kotlinc output (probe `swap`/`skip` in row 15u43g: `Box<B, A>`
        // is `B` 0 and `A` 1, `Box<A, C>` is `A` 0 and `C` 1).
        let function_scope: Vec<(kt_front::types::TypeParamId, String)> = enclosing
            .type_params
            .iter()
            .filter_map(|id| facades.type_param_name(*id).map(|name| (*id, name)))
            .collect();
        let mut order: Vec<kt_front::types::TypeParamId> = Vec::new();
        let member_types = checked.functions.iter().flat_map(|function| {
            function
                .symbol
                .params
                .iter()
                .map(|param| &param.ty)
                .chain(std::iter::once(&function.symbol.return_type))
        });
        for ty in symbol.supertypes.iter().chain(member_types) {
            collect_type_params(ty, &mut order);
        }
        for (id, _) in &function_scope {
            if !order.contains(id) {
                order.push(*id);
            }
        }
        for id in &order {
            if let Some(entry) = function_scope.iter().find(|(param, _)| param == id) {
                enclosing_scope.push(entry.clone());
            }
        }
    } else if let Some(prop_owner) = &checked.property_owner {
        enclosing_scope.extend(facades.class_type_scope(&prop_owner.internal_name()));
    }
    let (mut interfaces, interface_metadata) = interface_supertypes_in(
        &symbol.supertypes,
        facades,
        &enclosing_scope,
        &enclosing_scope,
    )?;
    let superclass_type = symbol.supertypes.iter().find(|ty| {
        matches!(
            ty,
            Type::Class { id, .. }
                if id.internal_name() != "kotlin/Any" && !facades.is_interface(&id.internal_name())
        )
    });
    let superclass = superclass_type
        .and_then(|ty| match ty {
            Type::Class { id, .. } => Some(id.internal_name()),
            _ => None,
        })
        .unwrap_or_else(|| "java/lang/Object".to_owned());
    // The superclass's arguments may name the enclosing class's parameters (`object : LinkedHashMap<K, V>`
    // in `LruCache<K, V>`): they are the enclosing class's type parameters, not their bounds. Derived from
    // kotlinc output (probe c09, `LruCache$map$1`: `#77` has no `kotlin/Any` string, arguments are `TP#0`, `TP#1`).
    let superclass_arguments = match superclass_type {
        Some(ty) => code::type_argument_refs(&enclosing_scope, &enclosing_scope, ty)?,
        None => Vec::new(),
    };
    let superclass_alias = match superclass_type {
        Some(ty) => code::type_alias_ref(&enclosing_scope, &enclosing_scope, ty)?,
        None => None,
    };
    // The outer class of an inner superclass, written as the supertype's outer type.
    let superclass_outer = match superclass_type {
        Some(ty) => code::metadata_outer(facades, ty)?,
        None => None,
    };
    let mut signature =
        supertype_signature(&superclass, &symbol.supertypes, facades, &enclosing_scope)?;
    // An object implementing a read-only Kotlin collection interface carries `KMappedMarker` in its interfaces and
    // generic `Signature`, as a named class does (`has_readonly_collection`; derived from kotlinc output, probe
    // `anon15u35j`: `Span$iterator$1 implements Iterator<Integer>, KMappedMarker`).
    if interfaces.iter().any(|i| {
        matches!(
            i.as_str(),
            "java/lang/Iterable"
                | "java/util/Collection"
                | "java/util/List"
                | "java/util/Set"
                | "java/util/Map"
                | "java/util/Iterator"
                | "java/util/ListIterator"
                | "java/util/Map$Entry"
        )
    }) && !interfaces
        .iter()
        .any(|i| i == "kotlin/jvm/internal/markers/KMappedMarker")
    {
        // A mutable one (`MutableMap.MutableEntry`) carries its `KMutable*` marker instead, as a named class does
        // (`mutable_marker`; derived from kotlinc output, probe `ent15u45da`: `MainKt$mk$1` has `KMutableMap$Entry`).
        let marker = mutable_marker(&symbol.supertypes)
            .unwrap_or("kotlin/jvm/internal/markers/KMappedMarker");
        interfaces.push(marker.to_owned());
        if let Some(sig) = signature.as_mut() {
            sig.push_str(&format!("L{marker};"));
        }
    }
    let mut fields = Fields {
        type_params: enclosing_scope.clone(),
        anonymous_class: true,
        ..Fields::default()
    };
    let mut captured_values = Vec::new();
    let mut field_nodes = Vec::new();
    for (capture, needs_field) in &checked.captures {
        if !needs_field {
            // A receiver that only the constructor reads (the delegate of `object : I by this`) is a
            // parameter of the constructor, which the delegate field is set from.
            if let Capture::Receiver { key, ty } = capture {
                captured_values.push(AnonymousParameter {
                    field: None,
                    parameter: "$receiver".to_owned(),
                    descriptor: code::descriptor(ty)?,
                    local: None,
                    generic: None,
                    receiver: Some(*key),
                });
                continue;
            }
            let Capture::Local {
                id,
                name,
                ty,
                shared,
            } = capture
            else {
                return Err(format!(
                    "{name}: an anonymous object whose constructor takes a `this` is not lowered yet"
                ));
            };
            let generic = parameter_generic_signature(ty, facades)?;
            captured_values.push(AnonymousParameter {
                field: None,
                parameter: format!("${name}"),
                descriptor: code::captured_descriptor(ty, *shared)?,
                local: Some(*id),
                generic: if *shared {
                    code::shared_signature(ty, generic)?
                } else {
                    generic
                },
                receiver: None,
            });
            continue;
        }
        let local = match capture {
            Capture::Local { id, .. } => Some(*id),
            _ => None,
        };
        let (field, parameter, descriptor) = match capture {
            Capture::Local {
                id,
                name,
                ty,
                shared,
            } => {
                // A shared local is read and written through its `Ref` cell field (row 15r44g3).
                let descriptor = code::captured_descriptor(ty, *shared)?;
                fields
                    .captured
                    .insert(*id, (format!("${name}"), descriptor.clone()));
                fields.captured_types.insert(*id, ty.clone());
                (format!("${name}"), format!("${name}"), descriptor)
            }
            Capture::Receiver { key, ty } => {
                let name = match checked.enclosing.as_ref() {
                    Some(enclosing) => format!("$this_{}", enclosing.name),
                    None => {
                        return Err(format!(
                            "{name}: an anonymous object that captures a receiver outside a function is not lowered yet"
                        ));
                    }
                };
                let descriptor = code::descriptor(ty)?;
                fields
                    .receivers
                    .insert(*key, (name.clone(), descriptor.clone()));
                (name, "$receiver".to_owned(), descriptor)
            }
            Capture::This => {
                let outer = match checked.enclosing.as_ref().map(|e| &e.owner) {
                    Some(Owner::Class(class)) => class.internal_name(),
                    None if checked.property_owner.is_some() => checked
                        .property_owner
                        .as_ref()
                        .map(|class| class.internal_name())
                        .unwrap_or_default(),
                    _ => {
                        return Err(format!(
                            "{name}: an anonymous object that uses the `this` of a function is not lowered yet"
                        ));
                    }
                };
                let descriptor = format!("L{outer};");
                fields.outer = Some((outer, "this$0".to_owned(), descriptor.clone()));
                ("this$0".to_owned(), "$receiver".to_owned(), descriptor)
            }
        };
        // The `this` of a generic class is the class with its own type parameters
        // (`BiDiLensSpec<TIN;TOUT;>`).
        let this_generic = match capture {
            Capture::This => {
                let outer = &descriptor[1..descriptor.len() - 1];
                let scope = facades.class_type_scope(outer);
                (!scope.is_empty()).then(|| {
                    let arguments: String =
                        scope.iter().map(|(_, name)| format!("T{name};")).collect();
                    format!("L{outer}<{arguments}>;")
                })
            }
            _ => None,
        };
        let field_signature = match capture {
            Capture::Local { ty, shared, .. } => {
                let generic = generic_property_signature(ty, &enclosing_scope, facades)?;
                if *shared {
                    code::shared_signature(ty, generic)?
                } else {
                    generic
                }
            }
            Capture::Receiver { ty, .. } => {
                generic_property_signature(ty, &enclosing_scope, facades)?
            }
            _ => this_generic.clone(),
        };
        field_nodes.push(FieldNode {
            access: op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: field.clone(),
            descriptor: descriptor.clone(),
            signature: field_signature,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
        let generic = match capture {
            Capture::Local { ty, shared, .. } => {
                let generic = parameter_generic_signature_in(ty, &enclosing_scope, facades)?;
                if *shared {
                    code::shared_signature(ty, generic)?
                } else {
                    generic
                }
            }
            Capture::Receiver { ty, .. } => {
                parameter_generic_signature_in(ty, &enclosing_scope, facades)?
            }
            _ => this_generic,
        };
        captured_values.push(AnonymousParameter {
            field: Some(field),
            parameter,
            descriptor,
            local,
            generic,
            receiver: match capture {
                Capture::Receiver { key, .. } => Some(*key),
                _ => None,
            },
        });
    }
    // The superclass call's lifted arguments come after the captured values, each read through its
    // temporary's id (kotlinc's `$super_call_param$N` parameters).
    for (index, (id, ty)) in checked.super_params.iter().enumerate() {
        captured_values.push(AnonymousParameter {
            field: None,
            parameter: format!("$super_call_param${}", index + 1),
            descriptor: code::descriptor(ty)?,
            local: Some(*id),
            generic: parameter_generic_signature(ty, facades)?,
            receiver: None,
        });
    }
    // The body properties with an initializer are fields, set by the constructor after the superclass
    // call, as a named class's are. kotlinc lists declared property fields before synthetic captures.
    let mut property_fields = Vec::new();
    let mut property_signatures = Vec::new();
    for initialized in &checked.property_initializers {
        if initialized.delegate.is_some() {
            return Err(format!(
                "{}: a delegated property of an anonymous object is not lowered yet",
                initialized.symbol.name
            ));
        }
        // A property without an initializer is a computed one: it has no field, and its getter is written.
        // Without a getter it is not written (not lowered).
        let computed = initialized.initializer.is_none();
        if computed && initialized.getter.is_none() {
            continue;
        }
        let property = &initialized.symbol;
        let descriptor = code::descriptor(&property.ty)?;
        if computed && property.is_var {
            return Err(format!(
                "{}: a `var` with a computed getter in an anonymous object is not lowered yet (row 15u39h2)",
                property.name
            ));
        }
        if !computed {
            property_fields.push(FieldNode {
                access: if property.is_var {
                    op::ACC_PRIVATE
                } else {
                    op::ACC_PRIVATE | op::ACC_FINAL
                },
                name: property.name.clone(),
                descriptor: descriptor.clone(),
                signature: generic_property_signature(&property.ty, &enclosing_scope, facades)?,
                constant: None::<Constant>,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            });
        }
        let private = property.visibility == Visibility::Private;
        let overriding = overrides(property);
        // The metadata names the getter with the descriptor the method has: the boxed type for an override of a
        // type parameter (`getValue()Integer`, as the method is written below), derived from kotlinc output, probe
        // `ent15u45da` (`MainKt$mk$1`, `d2` `getValue`, `()Ljava/lang/Integer;`).
        let metadata_getter_type = if computed {
            overridden_getter_descriptor(
                checked,
                property,
                generic_getter_descriptor(checked, property, descriptor.clone()),
            )?
        } else {
            generic_getter_descriptor(checked, property, descriptor.clone())
        };
        property_signatures.push(PropertySignature {
            enum_constructor: false,
            declared: property
                .declaration
                .map_or(initialized.line, |declaration| declaration.line),
            order: property
                .declaration
                .map_or(0, |declaration| declaration.order),
            has_field: !computed,
            field_name: None,
            explicit_accessor_flags: false,
            setter_flags: 0,
            setter_parameter: None,
            // A written getter is not the default: its flags are that and its visibility (as a named class's).
            getter_flags: if computed {
                0x40 | (visibility_bits(property.visibility) << 1)
                    | if overriding { OPEN_BITS } else { 0 }
            } else {
                0
            },
            arguments: code::type_argument_refs(&enclosing_scope, &[], &property.ty)?,
            type_parameter: code::type_parameter_reference(&enclosing_scope, &[], &property.ty),
            // An anonymous class's type does not map back to its descriptor, which is written, and so is
            // a descriptor the class id does not map to (`field_descriptor_written`).
            // Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:requiresPropertySignature
            field_descriptor: (!computed
                && (anonymous_class_type(&property.ty)
                    || field_descriptor_written(&property.ty, &descriptor)))
            .then(|| descriptor.clone()),
            // A `val` with a literal initializer sets `HAS_CONSTANT` (as a named class's does, `has_constant_initializer`).
            flags: (if private {
                // A private `var` sets `IS_VAR` and `HAS_SETTER` too (no setter method is written).
                514 | if property.is_var {
                    IS_VAR_BIT | HAS_SETTER_BIT
                } else {
                    0
                }
            } else if overriding {
                (518 | OPEN_BITS)
                    | if property.is_var {
                        IS_VAR_BIT | HAS_SETTER_BIT
                    } else {
                        0
                    }
            } else if property.is_var {
                518 | IS_VAR_BIT | HAS_SETTER_BIT
            } else if !property.is_var
                && can_be_used_for_const_val(&property.ty)
                && is_constant_initializer(initialized.initializer.as_ref())
            {
                // A `val` with a constant initializer carries its visibility bits with `HAS_CONSTANT`
                // (as `const`-like named properties do, `class.rs` named class properties).
                match property.visibility {
                    Visibility::Protected => 516,
                    Visibility::Internal => 512,
                    _ => 518,
                }
            } else {
                0
            }) | if !property.is_var
                && can_be_used_for_const_val(&property.ty)
                && is_constant_initializer(initialized.initializer.as_ref())
            {
                HAS_CONSTANT_BIT
            } else {
                0
            },
            enhanced: property.ty.is_enhanced(),
            name: property.name.clone(),
            class_name: code::metadata_class(&property.ty)?,
            nullable: code::is_marked_nullable(&property.ty),
            alias: code::type_alias_ref(&[], &[], &property.ty)?,
            extension: property.ty.is_extension_function(),
            // A platform type (a private `val server = HttpServer.create(..)`) keeps both bounds.
            flexible: code::flexible_type_ref(&enclosing_scope, &[], &property.ty)?,
            backing_field_annotations: Vec::new(),
            jvm_flags: 0,
            getter_name: if private {
                String::new()
            } else {
                crate::mangle::getter_name(&property.name, &property.ty)
            },
            getter_descriptor: if private {
                String::new()
            } else {
                format!("(){metadata_getter_type}")
            },
            // A non-private `var` has a `setX` (kotlinc writes it; `setter_method`), named in the signature.
            setter_name: if property.is_var && !private {
                crate::code::setter_name(&property.name)
            } else {
                String::new()
            },
            setter_descriptor: if property.is_var && !private {
                format!("({descriptor})V")
            } else {
                String::new()
            },
            annotations: Vec::new(),
            synthetic_method: None,
        });
        // An override of a stdlib property (`Map.Entry.key`/`value`) is must-use, as in a named class
        // (`overrides_stdlib_property`). Derived from kotlinc output, probe `ent15u45da` (`d1` flags 131606 = 0x20216).
        if overrides_stdlib_property(checked, &property.name)
            && let Some(signature) = property_signatures.last_mut()
        {
            signature.flags |= MUST_USE_PROPERTY;
        }
    }
    // The delegates of `I by expr` are private fields, set by the constructor (`$$delegate_N`).
    let mut delegate_inits: Vec<(String, String, &kt_front::check::CheckedDelegate<'a>)> =
        Vec::new();
    for (index, delegate) in checked.delegates.iter().enumerate() {
        if crate::lambda::is_function_type(&delegate.interface) {
            return Err(format!(
                "{name}: a function type delegated by an anonymous object is not lowered yet"
            ));
        }
        let field_name = format!("$$delegate_{index}");
        let field_desc = code::descriptor(&delegate.expr.ty())?;
        property_fields.push(FieldNode {
            access: op::ACC_PRIVATE | op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: field_name.clone(),
            descriptor: field_desc.clone(),
            signature: None,
            constant: None::<Constant>,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
        delegate_inits.push((field_name, field_desc, delegate));
    }
    property_fields.extend(field_nodes);
    let field_nodes = property_fields;
    // A constructor of an object in a public inline function is public (kotlinc writes `public`, as `make$1` of an
    // inline `make`); elsewhere it is package-private.
    let public_inline = checked.enclosing.as_ref().is_some_and(|function| {
        function.flags.inline && function.visibility == kt_front::symbols::Visibility::Public
    });
    // An enum entry's body with initializers or `init` blocks: its constructor takes the name and the ordinal (see
    // `anonymous_constructor`). Entries with captured values or delegates are not lowered this way.
    let entry_body = !checked.init_blocks.is_empty()
        || checked
            .property_initializers
            .iter()
            .any(|initialized| initialized.initializer.is_some());
    let enum_entry = if entry_body && captured_values.is_empty() && delegate_inits.is_empty() {
        enum_entry_super(checked, facades)
    } else {
        None
    };
    let (constructor, constructor_lambdas) = anonymous_constructor(
        &name,
        match symbol.origin {
            Origin::Source { file } => file,
            _ => 0,
        },
        public_inline,
        checked.line,
        &captured_values,
        &delegate_inits,
        // `Any()` is the superclass call of `Object`, which the constructor calls with no arguments.
        checked.super_call.as_ref().filter(|call| {
            !matches!(call, Expr::New { constructor, .. }
                if matches!(&constructor.owner, Owner::Class(class) if class.internal_name() == "kotlin/Any"))
        }),
        &checked.property_initializers,
        &checked.init_blocks,
        enum_entry.as_deref(),
        facades,
    )?;
    let mut methods = vec![constructor];
    for initialized in &checked.property_initializers {
        if initialized.symbol.visibility == Visibility::Private
            || (initialized.initializer.is_none() && initialized.getter.is_none())
        {
            continue;
        }
        let property = &initialized.symbol;
        let descriptor = code::descriptor(&property.ty)?;
        let getter = crate::mangle::getter_name(&property.name, &property.ty);
        let line = property.declaration.map_or(initialized.line, |d| d.line);
        // A computed getter is written from its expression, reading the captured values through the object's fields.
        let computed = initialized.initializer.is_none();
        // An override of a generic property returns the wrapper (`override val value: Int` of `MutableEntry<String, Int>`
        // is `getValue()Integer`, with a `getValue()Object` bridge), as a named class's getter does (`getter_type`
        // in `class_fields`). Derived from kotlinc output, probe `ent15u45da`: `MainKt$mk$1.getValue()Integer`.
        let getter_type = if computed {
            overridden_getter_descriptor(
                checked,
                property,
                generic_getter_descriptor(checked, property, descriptor.clone()),
            )?
        } else {
            generic_getter_descriptor(checked, property, descriptor.clone())
        };
        let mut method = getter_method(
            &name,
            line,
            property,
            &getter,
            &getter_type,
            if computed {
                initialized.getter.as_ref()
            } else {
                None
            },
            None,
            &initialized.locals,
            None,
            Some(&fields),
            facades,
        )?;
        method.invisible_annotations.clear();
        method.signature = generic_property_signature(&property.ty, &enclosing_scope, facades)?
            .map(|signature| format!("(){signature}"));
        methods.push(method);
        // A non-private `var` has its `setX` after its getter, as a named class's (`class.rs:setter_method`).
        if property.is_var {
            let mut setter = setter_method(&name, line, property, &descriptor, facades);
            setter.signature = generic_property_signature(&property.ty, &enclosing_scope, facades)?
                .map(|signature| format!("({signature})V"));
            methods.push(setter);
        }
    }
    let mut signatures = Vec::new();
    let mut lambdas = constructor_lambdas;
    // An anonymous object that implements a function type (directly or through a superinterface):
    // its `invoke` overrides the generic `invoke`, so it returns the boxed result and gets a bridge.
    let function_arity = symbol.supertypes.iter().find_map(|ty| match ty {
        Type::Class { args, .. } if crate::lambda::is_function_type(ty) => Some(args.len() - 1),
        Type::Class { id, .. } => facades.function_arity(&id.internal_name()),
        _ => None,
    });
    let mut invoke_descriptor = None;
    for function in &checked.functions {
        let overrides_invoke = function_arity.is_some_and(|arity| {
            function.symbol.name == "invoke"
                && function.symbol.params.len() == arity
                && invoke_overrides_function_type(symbol, function, facades)
        });
        let function_fields = Fields {
            boxed_return: overrides_invoke || overrides_generic_primitive(checked, function),
            inherited_operator: inherits_operator(checked, function),
            library_return_status: library_return_status(checked, function),
            protected_override: inherits_protected_visibility(checked, function),
            ..fields.clone()
        };
        let (method, produced, signature) =
            lower_function(function, facades, Some(&name), &function_fields)?;
        if overrides_invoke {
            invoke_descriptor = Some(method.descriptor.clone());
        }
        methods.push(method);
        lambdas.extend(produced);
        signatures.push(signature);
    }
    let invoke_bridge =
        function_type_invoke_bridge(checked, &name, function_arity, invoke_descriptor)?;
    // The members of the delegations that the object does not declare forward to their delegate.
    let mut delegated_bridges = Vec::new();
    // The delegated methods, which no inherited default method forwards to `DefaultImpls`.
    let mut delegated_methods: Vec<(String, String)> = Vec::new();
    for (field_name, field_desc, delegate) in &delegate_inits {
        let Type::Class { id: interface, .. } = &delegate.interface else {
            continue;
        };
        let (owner, interface_call) = delegation_call_owner(
            delegate,
            field_desc,
            &code::jvm_name(&interface.internal_name()),
            facades,
        );
        let delegation = delegation_members(
            &name,
            field_name,
            field_desc,
            &owner,
            interface_call,
            delegate,
            checked,
            checked.line,
            &enclosing_scope,
            facades,
        )?;
        delegated_methods.extend(
            delegation
                .methods
                .iter()
                .map(|m| (m.name.clone(), m.descriptor.clone())),
        );
        methods.extend(delegation.methods);
        delegated_bridges.extend(delegation.bridges);
        // The metadata lists the delegated functions after the declared ones, as a class's.
        for sig in delegation.functions {
            insert_non_declared_function(&mut signatures, sig);
        }
    }
    methods.extend(lambdas);
    // The stubs of the mutable collection members of a read-only collection (`collection_stub_members`), as a named class's.
    let (stubs, stub_bridges) = collection_stub_members(
        &name,
        checked.start_line,
        checked,
        &delegated_methods,
        &enclosing_scope,
        facades,
    )?;
    let mut bridged: Vec<(String, String)> = delegated_methods;
    let mut forwarder_bridges: Vec<MethodNode> = Vec::new();
    inherited_default_forwarders(
        &name,
        &interfaces,
        checked,
        &superclass,
        &enclosing_scope,
        facades,
        checked.line,
        &mut bridged,
        &mut methods,
        &mut forwarder_bridges,
    )?;
    delegated_bridges.extend(java_collection_bridges(
        &name,
        &superclass,
        checked.line,
        checked,
        &enclosing_scope,
        facades,
    )?);
    methods.extend(invoke_bridge);
    methods.extend(stubs);
    // Function and property overrides share one pass in declaration order, as a named class's bridges do.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:lower
    // (`getValue()Object` of an object's `override val value: Int` is a bridge too; derived from kotlinc output, probe `ent15u45da`).
    let merged_start = methods.len();
    let mut member_groups = Vec::new();
    override_bridges_grouped(checked, &name, &mut methods, false, &mut member_groups)?;
    property_override_bridges(checked, &name, &mut methods, &mut member_groups)?;
    order_bridges_by_declaration(&mut methods, merged_start, &member_groups);
    methods.extend(forwarder_bridges);
    methods.extend(delegated_bridges);
    methods.extend(stub_bridges);
    let super_name_metadata = if superclass == "java/lang/Object" {
        "kotlin/Any".to_owned()
    } else {
        superclass.clone()
    };
    // An enum entry's subclass is named as a nested class of the enum (`Op.PLUS`), as kotlinc writes it.
    // Its class kind is `ENUM_ENTRY` (3, bits 6-8 of the flags), its visibility local as for any
    // anonymous object.
    // Kotlin: compiler/fir/fir-serialization/src/org/jetbrains/kotlin/fir/serialization/FirElementSerializer.kt:classProto
    // (`Visibilities.Local` when the class is not a regular class, `ProtoEnumFlags.classKind(klass.classKind, ..)`).
    let (metadata_name, class_flags) = match enum_entry_of_symbol(&checked.symbol) {
        Some((owner, entry)) => (
            format!("{owner}.{entry}"),
            LOCAL_CLASS_FLAGS | ENUM_ENTRY_CLASS_KIND,
        ),
        None => (name.clone(), LOCAL_CLASS_FLAGS),
    };
    let (d1, d2) = encode_class(
        &metadata_name,
        class_flags,
        &super_name_metadata,
        &superclass_arguments,
        superclass_alias.as_ref(),
        superclass_outer.as_deref(),
        &interface_metadata,
        0,
        None,
        &[],
        &property_signatures,
        &signatures,
        &[],
        &[],
        None,
        &[],
        module,
        0,
        true,
        &[],
        None,
        &[],
        facades.inner_outers(),
        0,
        &[],
    );
    // An object made by a property initializer of an anonymous object is enclosed by that object's
    // constructor, whose descriptor is known once the object is lowered (an empty descriptor here,
    // which the module fills in).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ClassCodegen.kt:generateInnerAndOuterClasses
    let anonymous_owner = checked
        .property_owner
        .as_ref()
        .map(kt_front::names::ClassId::internal_name)
        .filter(|owner| {
            owner.contains('$')
                && owner
                    .rsplit('$')
                    .next()
                    .is_some_and(|last| last.chars().all(|c| c.is_ascii_digit()))
        });
    let outer = match &checked.enclosing {
        _ if let Some(owner) = anonymous_owner => {
            Some((owner, Some(("<init>".to_owned(), String::new()))))
        }
        Some(enclosing) => {
            let owner = match &enclosing.origin {
                Origin::Source { file } if matches!(enclosing.owner, Owner::Package { .. }) => {
                    facades[*file].clone()
                }
                _ => match &enclosing.owner {
                    Owner::Class(class) => class.internal_name(),
                    _ => {
                        return Err(format!(
                            "{name}: an anonymous object in a local function is not lowered yet"
                        ));
                    }
                },
            };
            Some((
                owner,
                Some((
                    code::method_name(enclosing),
                    code::function_descriptor(enclosing)?,
                )),
            ))
        }
        None => checked.property_owner.as_ref().map(|owner| {
            let owner_name = owner.internal_name();
            let is_companion = facades.companion_of(&owner_name).is_some();
            // A companion property of a non-interface class is initialized in the outer class's
            // `<clinit>`; a companion property of an interface stays in the companion's `<clinit>`.
            let enclosing = match facades.companion_of(&owner_name) {
                Some((outer, _)) if !facades.is_interface(&outer) => outer,
                _ => owner_name,
            };
            // An object that captures a constructor parameter is made in the constructor, which
            // encloses it (derived from kotlinc output: `BiDiLensSpec$multi$1`).
            let captures_parameter = checked
                .captures
                .iter()
                .any(|(capture, _)| matches!(capture, kt_front::fir::Capture::Local { .. }));
            // An instance property's initializer runs in the constructor, which encloses an object that
            // it makes, with or without a captured parameter (`Spec.<init>` for `open val multi = object`,
            // `Spec$hidden$1` for `private val hidden`, `anonapprox15r35ay`).
            // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/codegen/ClassCodegen.kt:generateInnerAndOuterClasses
            let instance_property =
                !captures_parameter && !is_companion && !code::is_object_class(&enclosing);
            let method = (captures_parameter || instance_property)
                .then(|| facades.primary_constructor(&enclosing))
                .flatten()
                .map(|descriptor| ("<init>".to_owned(), descriptor.to_owned()));
            (enclosing, method)
        }),
    };
    // No nullability annotations on the members of an anonymous object (see `class`), the setter of a
    // `var` included (fixture `anonann15u41k8`: `MainKt$make$1.setV` and `MoneyRange$iterator$1.setCurrent`).
    let field_nodes = if facades.is_enum_entry_body(&name) {
        field_nodes
    } else {
        for method in &mut methods {
            method.invisible_annotations.clear();
            method.invisible_parameter_annotations.clear();
        }
        field_nodes
            .into_iter()
            .map(|mut field| {
                field.invisible_annotations.clear();
                field
            })
            .collect()
    };
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER,
        name: name.clone(),
        signature,
        super_name: Some(superclass),
        interfaces,
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer,
        copy_order: false,
        header_outer: None,
        inner_classes: vec![InnerClassNode {
            name: name.clone(),
            outer: None,
            inner: None,
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
        }],
        visible_annotations: vec![metadata_annotation(CLASS_KIND, d1, d2)],
        invisible_annotations: Vec::new(),
        fields: field_nodes,
        methods,
    })
}

/// The class flags of a local class: its visibility is local.
const LOCAL_CLASS_FLAGS: i32 = 10;

/// The class kind `ENUM_ENTRY` (3) in the class flags (bits 6 to 8).
const ENUM_ENTRY_CLASS_KIND: i32 = 3 << 6;

/// The synthetic constructor that takes the parameters with a mask of the defaulted ones and a
/// `DefaultConstructorMarker`: each defaulted parameter whose bit is set gets its default, then the
/// constructor with all parameters is called.
/// `public C() { this(0/null..., (1<<n)-1, null); }` when all primary constructor params have defaults.
fn zero_arg_default_constructor(
    class: &str,
    parameters: &[&kt_front::symbols::ValueParam],
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.insn(Insn::Var(op::ALOAD, 0));
    let mut param_descs = String::new();
    for parameter in parameters {
        let desc = code::descriptor(&parameter.ty)?;
        match desc.as_str() {
            "I" | "Z" | "B" | "S" | "C" => code.op(op::ICONST_0),
            "J" => code.op(op::LCONST_0),
            "F" => code.op(op::FCONST_0),
            "D" => code.op(op::DCONST_0),
            _ => code.op(op::ACONST_NULL),
        }
        param_descs.push_str(&desc);
    }
    let mask = (1i32 << parameters.len()) - 1;
    code.push_int(mask);
    code.op(op::ACONST_NULL);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.to_owned(),
        "<init>".to_owned(),
        format!("({param_descs}ILkotlin/jvm/internal/DefaultConstructorMarker;)V"),
        false,
    ));
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    Ok(MethodNode {
        access: op::ACC_PUBLIC,
        name: "<init>".to_owned(),
        descriptor: "()V".to_owned(),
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

fn inherited_bridge_signature<'a>(
    symbol: &FunctionSymbol<'a>,
    class_scope: &[(kt_front::types::TypeParamId, String)],
    subst: &std::collections::HashMap<kt_front::types::TypeParamId, kt_front::types::TypeArg>,
    module: &Module<'a>,
) -> Result<Option<String>, String> {
    let mut scope = class_scope.to_vec();
    let mut own_params = Vec::new();
    if let Some(declaration) = symbol.declaration {
        for (id, param) in symbol.type_params.iter().zip(&declaration.type_parameters) {
            scope.push((*id, param.name.clone()));
            own_params.push((*id, param.name.clone()));
        }
    }
    let sub = |ty: &Type| {
        if subst.is_empty() {
            ty.clone()
        } else {
            kt_front::session::substitute(ty, subst)
        }
    };
    let generic = |ty: &Type| {
        code::has_type_arguments(ty) || code::scoped_type_parameter(ty, &scope).is_some()
    };
    let return_ty = sub(&symbol.return_type);
    let param_tys: Vec<Type> = symbol.params.iter().map(|v| sub(&v.ty)).collect();
    if own_params.is_empty() && !param_tys.iter().any(generic) && !generic(&return_ty) {
        return Ok(None);
    }
    let mut text = String::new();
    if !own_params.is_empty() {
        text.push('<');
        for (id, name) in &own_params {
            let bounds: Vec<Type> = module.type_param_bounds(*id).iter().map(sub).collect();
            text.push_str(&crate::facade::type_parameter_signature(
                name, &bounds, &scope, module,
            )?);
        }
        text.push('>');
    }
    text.push('(');
    for ty in &param_tys {
        text.push_str(&code::parameter_generic_descriptor(ty, &scope, module)?);
    }
    text.push(')');
    text.push_str(&code::generic_descriptor(&return_ty, &scope)?);
    Ok(Some(text))
}

#[allow(clippy::too_many_arguments)]
fn constructor_default_method<'a>(
    class: &str,
    file: usize,
    locals: &[kt_front::fir::Local],
    line: u32,
    end_line: u32,
    parameters: &[&kt_front::symbols::ValueParam],
    defaults: &[Option<kt_front::fir::Expr<'a>>],
    facades: &Module<'a>,
    outer: Option<&str>,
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
    let marked =
        crate::mangle::constructor_marked(parameters.iter().map(|parameter| &parameter.ty));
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
    Ok((
        MethodNode {
            access: op::ACC_PUBLIC | op::ACC_SYNTHETIC,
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
fn parameters_of_properties<'p, 'a>(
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
fn super_constructor_call<'a>(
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
            constructor, args, ..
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
                let (slot, _) = super_outer
                    .filter(|(_, own)| *own == outer)
                    .ok_or_else(|| {
                        format!(
                            "a superclass {} that is an inner class of another class is not lowered yet (row 15u20e1)",
                            owner_class.internal_name()
                        )
                    })?;
                code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
                Some(outer)
            } else {
                None
            };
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
                None => super_descriptor[..close].to_owned(),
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

/// A constructor parameter of an anonymous object: a captured value (with its field, if the members
/// use it) or a value that only the superclass call takes (without one).
struct AnonymousParameter {
    field: Option<String>,
    parameter: String,
    descriptor: String,
    local: Option<kt_front::fir::LocalId>,
    /// The generic form of the parameter's type, when a `Signature` writes it.
    generic: Option<String>,
    /// The key of the receiver that a constructor-only parameter holds (`this` of an extension).
    receiver: Option<u32>,
}

#[allow(clippy::too_many_arguments)]
fn anonymous_constructor<'a>(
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
        if parameter.field.as_deref() == Some("this$0") {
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

/// The constructor flag of a secondary constructor (`IS_SECONDARY`).
const SECONDARY_CONSTRUCTOR_FLAG: i32 = 1 << 4;

/// The metadata of a secondary constructor: its value parameters (a `vararg` has its element class),
/// its JVM descriptor, and its visibility.
fn secondary_signature<'a>(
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
        descriptor: {
            let descriptor = code::function_descriptor(symbol)?;
            let rest = format!("{}V", &descriptor[..=descriptor.rfind(')').unwrap_or(0)]);
            // An inner class's secondary constructor takes the outer instance first (derived from kotlinc
            // output: `Outer$In.<init>(LOuter;)V` is `(LOuter;)V` in the metadata).
            match outer {
                Some(outer) => format!("(L{outer};{}", &rest[1..]),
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

/// The visibility of an internal declaration in the metadata flags: 0.
const INTERNAL_VISIBILITY: i32 = 0;

/// A companion's property with a custom getter and no initializer (`val n: Int get() = count`): it has no
/// backing field, and its getter is a method of the companion.
/// Whether a property is annotated `@JvmStatic` (kotlinc writes static accessors on its outer class, not lowered yet).
fn jvm_static_property(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property.declaration.is_some_and(|declaration| {
        declaration.modifiers.annotations.iter().any(|annotation| {
            annotation.target.is_none() && annotation.simple_name() == Some("JvmStatic")
        })
    })
}

/// Whether a `@JvmStatic` property of a companion is lowered: a plain property (a backing field, no receiver,
/// not `const`, `@JvmField` or delegated) of a class, not of an interface's companion. A type with type
/// arguments gets the generic `Signature` of its forwarders (`property_static_bridges`, row 15r44a5b2).
fn jvm_static_supported(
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

fn computed_property(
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
fn companion_setter<'a>(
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
    // The companion of an interface owns its field: it stores it with `putstatic` (kotlinc, probe `e`).
    if facades.is_interface(outer) {
        code.insn(Insn::Field(
            op::PUTSTATIC,
            companion.to_owned(),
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
    if code::module_mangled(property) {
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
fn value_getter_code<'a>(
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

fn capitalize_name(name: &str) -> String {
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
fn inherits_protected_visibility(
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
fn library_return_status(checked: &CheckedClass<'_>, function: &CheckedFunction<'_>) -> i32 {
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
fn inherits_operator(checked: &CheckedClass<'_>, function: &CheckedFunction<'_>) -> bool {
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
fn override_bridges_grouped(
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
fn number_bridges(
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
fn number_abstract_members(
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
fn char_sequence_bridges(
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
fn char_sequence_abstract_members(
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
fn abstract_method(name: &str, descriptor: &str) -> MethodNode {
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
fn property_override_bridges(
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
fn declaration_key(declaration: Option<(u32, u32)>) -> (u32, u32) {
    declaration.unwrap_or((u32::MAX, u32::MAX))
}

/// `declaration_key` of a property. A primary constructor's `val` parameter comes before the class body's members on
/// its line (`order` 0), as kotlinc declares it first (derived from kotlinc output, sweep `s15u42a6b3b`: `class F(override
/// val key: String) : Map.Entry<..>` has `getKey()Object` before `getValue()Object`).
fn property_declaration_key(property: &kt_front::symbols::PropertySymbol<'_>) -> (u32, u32) {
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
fn order_bridges_by_declaration(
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
fn override_bridge(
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

/// What a special bridge returns when one of its first `checked` arguments is not of the
/// member's parameter type.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SpecialBridgeMethods.kt
// (`SpecialMethodWithDefaultInfo`: `defaultValueGenerator`, `argumentsToCheck`)
#[derive(Clone, Copy)]
struct SpecialDefault {
    value: SpecialValue,
    checked: usize,
    /// The checked argument is a mutable collection: its check is the `TypeIntrinsics` method
    /// (`isMutableList`, `isMutableSet`, ...), not `instanceof` (`contains(Object)` of
    /// `Holder : List<MutableList<out Any>>`).
    mutable_check: Option<&'static str>,
    /// The check accepts `null` first (`x == null || x is Int`): `MutableCollection.remove` of a boxed
    /// primitive element; `contains` and `indexOf` check with `instanceof` alone.
    null_accepted: bool,
}

#[derive(Clone, Copy)]
enum SpecialValue {
    /// `iconst_0` (`false`), `aconst_null` or `iconst_m1`.
    Constant(i32),
    /// The second argument (`getOrDefault`'s default value).
    SecondArgument,
}

/// The value a special bridge returns when its first argument is not of the member's parameter
/// type (`containsKey(Object)` of a `Map<String, V>` answers `false` to an `Int`), for the members
/// of the built-in collections whose JVM signature takes `Object` where Kotlin takes the type
/// parameter. Only the members of `Map` are listed yet.
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinMethodsWithSpecialGenericSignature.kt
// (`SpecialSignatureInfo`, `TypeSafeBarrierDescription`: `FALSE` for `containsKey`/`containsValue`,
// `NULL` for `get`)
fn special_generic_default(function: &FunctionSymbol<'_>) -> Option<i32> {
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
fn special_property_method(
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

fn map_property_method(name: &str) -> Option<&'static str> {
    match name {
        "size" => Some("size"),
        "keys" => Some("keySet"),
        "values" => Some("values"),
        "entries" => Some("entrySet"),
        _ => None,
    }
}

/// The special bridges of a member that implements a built-in member of another JVM name or
/// signature (`containsKey(String)` for `Map.containsKey(Object)`, `getSize()` for `size()`): the
/// one of the built-in's erased signature first, synthetic, when it differs from the member's
/// signature with the checked parameter taken as `Object`, then that one; both are final. With a
/// default, the first argument is checked to be of the member's parameter type, and the default is
/// returned if it is not. They are on the class's line.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (`addSpecialBridge`, the unsubstituted special bridge before the substituted one;
// `parameterTypeCheck`), flags derived from kotlinc output.
/// The boxed classes of the primitive types: their special-bridge checks accept `null`.
const BOXED_PRIMITIVES: [&str; 8] = [
    "java/lang/Integer",
    "java/lang/Long",
    "java/lang/Short",
    "java/lang/Byte",
    "java/lang/Character",
    "java/lang/Boolean",
    "java/lang/Float",
    "java/lang/Double",
];

fn special_bridges(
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
fn remove_at_special_bridge(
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
fn erase_type_parameters(ty: &Type) -> Type {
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
fn boxed_substitution(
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
fn java_collection_bridges(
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

/// The bridges of a class that extends `AbstractMutableList<Int>` and does not declare the members
/// `contains`, `indexOf`, `lastIndexOf` or `remove` of one parameter: per member, the non-final bridge of
/// the substituted signature (`contains(I)Z`, `remove(Ljava/lang/Integer;)Z`) that calls the superclass's
/// erased member with `invokespecial` (boxing an `int` argument with `Integer.valueOf`), then the final
/// special bridge of the erased signature (`contains(Object)Z`), which checks its argument with
/// `instanceof Integer` (`null` is accepted by `remove`) and returns the default (`false`, `-1`) if it
/// fails. Order and flags derived from kotlinc output (probe `absbag15u42a6b3baab`, `Bag`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (`addBridge` for the fake overrides of the substituted members; `addSpecialBridge` for the erased ones)
// and compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SpecialBridgeMethods.kt
// (`specialMethodsWithDefaults`).
fn abstract_mutable_list_int_bridges(
    class: &str,
    line: u32,
    checked: &CheckedClass<'_>,
) -> Result<Vec<MethodNode>, String> {
    let extends_int_list = checked.symbol.supertypes.iter().any(|ty| {
        matches!(ty, Type::Class { id, args, .. }
            if id.internal_name() == "kotlin/collections/AbstractMutableList"
                && matches!(args.as_slice(), [TypeArg::Type(_, Type::Class { id, nullable: false, .. })]
                    if id.internal_name() == "kotlin/Int"))
    });
    if !extends_int_list {
        return Ok(Vec::new());
    }
    let declared = |name: &str| {
        checked
            .functions
            .iter()
            .any(|f| f.symbol.name == name && f.symbol.params.len() == 1)
    };
    let mut out = Vec::new();
    // (name, the substituted parameter, the substituted result, the erased result, default)
    let members: [(&str, &str, &str, i32); 4] = [
        ("remove", "Ljava/lang/Integer;", "Z", op::ICONST_0),
        ("contains", "I", "Z", op::ICONST_0),
        ("indexOf", "I", "I", op::ICONST_M1),
        ("lastIndexOf", "I", "I", op::ICONST_M1),
    ];
    for (name, wanted, result, default) in members {
        if declared(name) {
            continue;
        }
        let erased = format!("(Ljava/lang/Object;){result}");
        let target = format!("({wanted}){result}");
        // The non-final bridge: boxes an `int` argument, calls the superclass's erased member.
        let mut code = Code::default();
        let start = code.new_label();
        code.mark(start);
        code.this_local(class, start);
        code.line(line);
        let slot = code.anonymous_parameter("element", wanted, start);
        code.insn(Insn::Var(op::ALOAD, 0));
        code.load(wanted, slot);
        if wanted == "I" {
            crate::lambda::box_value(&mut code, "I");
        }
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            "kotlin/collections/AbstractMutableList".to_owned(),
            name.to_owned(),
            erased.clone(),
            false,
        ));
        code.return_value(result);
        let end = code.new_label();
        code.mark(end);
        out.push(method(
            op::ACC_PUBLIC | op::ACC_BRIDGE,
            name,
            target.clone(),
            code,
            end,
            Vec::new(),
            Vec::new(),
        ));
        // The final special bridge of the erased signature.
        let names = vec!["element".to_owned()];
        out.extend(special_bridges(
            class,
            line,
            (name, name),
            &erased,
            &target,
            &names,
            Some(SpecialDefault {
                value: SpecialValue::Constant(default),
                checked: 1,
                mutable_check: None,
                null_accepted: name == "remove",
            }),
        )?);
    }
    Ok(out)
}

/// The members of a read-only `List` that an abstract class implementing it declares abstract
/// (`lookup::abstract_list_members`): for each, the abstract method of its signature (`contains(String)`,
/// `getSize()`), then its special bridges (`special_bridges`): the final `contains(Object)`, which
/// checks its argument with `instanceof` (`TypeIntrinsics.isMutableList` for a `MutableList`,
/// `isMutableSet`, `isMutableMap`, `isMutableCollection`) and
/// returns `false` (`-1` for `indexOf`) if it fails, and `size()`, which calls `getSize()`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (`parameterTypeCheck`: `irIs` of the parameter's type, which codegen writes as
// `TypeIntrinsics.isMutableList` for `MutableList`); the abstract members and the special bridges'
// flags derived from kotlinc output (`abstractlist15r42a`, `meta15r42`).
fn abstract_list_bridges(
    class: &str,
    line: u32,
    checked: &CheckedClass<'_>,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<Vec<MethodNode>, String> {
    let mut out = Vec::new();
    for member in &checked.abstract_list_members {
        let (name, descriptor, signature, bridges) = match (&member.function, &member.property) {
            (Some(function), _) => {
                let Some(opcode) = special_generic_default(function) else {
                    continue;
                };
                let symbol =
                    substituted_function(function, &boxed_substitution(&member.substitution));
                let descriptor = code::function_descriptor(&symbol)?;
                let signature =
                    member_generic_signature(&symbol, &descriptor, class_scope, facades)?;
                let names: Vec<String> = symbol.params.iter().map(|p| p.name.clone()).collect();
                let mutable_check = match &symbol.params[0].ty {
                    Type::Class { id, .. } => {
                        kt_front::check::lookup::mutable_type_check(&id.internal_name())
                    }
                    _ => None,
                };
                let default = SpecialDefault {
                    value: SpecialValue::Constant(opcode),
                    checked: 1,
                    mutable_check,
                    null_accepted: false,
                };
                let mut parameters = descriptor_parameters(&descriptor);
                OBJECT_DESCRIPTOR.clone_into(&mut parameters[0]);
                let special = format!("({}){}", parameters.concat(), result_of(&descriptor));
                let bridges = special_bridges(
                    class,
                    line,
                    (&function.name, &function.name),
                    &special,
                    &descriptor,
                    &names,
                    Some(default),
                )?;
                (function.name.clone(), descriptor, signature, bridges)
            }
            (None, Some(property)) => {
                let descriptor = format!("(){}", code::descriptor(&property.ty)?);
                let name = crate::mangle::getter_name(&property.name, &property.ty);
                let bridges = special_bridges(
                    class,
                    line,
                    (&property.name, &name),
                    &descriptor,
                    &descriptor,
                    &[],
                    None,
                )?;
                (name, descriptor, None, bridges)
            }
            (None, None) => continue,
        };
        out.push(MethodNode {
            access: op::ACC_PUBLIC | op::ACC_ABSTRACT,
            name,
            descriptor,
            signature,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            invisible_parameter_annotations: Vec::new(),
            code: None,
        });
        out.extend(bridges);
    }
    Ok(out)
}

/// The stubs of the mutable collection members that a class implementing a read-only collection
/// gets (`lookup::collection_stubs`), each throwing `UnsupportedOperationException`, and their
/// bridges for the erased signatures of the members they stub. A stub of `remove` takes `Any?`
/// parameters; its bridge calls it, as the special bridge of `MutableMap.remove(K)` (the other
/// bridges throw too). A member the class declares gets no stub.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/CollectionStubMethodLowering.kt:lower
// (`createStubMethod`, `remove` with `anyNType` parameters) and BridgeLowering.kt:addBridge (a
// throwing stub's bridge throws: `isThrowingStub`).
fn collection_stub_members(
    class: &str,
    line: u32,
    checked: &CheckedClass<'_>,
    delegated: &[(String, String)],
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<(Vec<MethodNode>, Vec<MethodNode>), String> {
    let mut stubs = Vec::new();
    let mut bridges = Vec::new();
    for stub in &checked.collection_stubs {
        let mut symbol = substituted_function(&stub.symbol, &stub.substitution);
        if symbol.name == "remove" {
            let mut params = symbol.params.clone();
            for param in &mut params {
                param.ty = Type::simple(kt_front::types::kotlin("Any")).with_nullable(true);
            }
            symbol = std::rc::Rc::new(FunctionSymbol {
                name: symbol.name.clone(),
                owner: symbol.owner.clone(),
                type_params: symbol.type_params.clone(),
                receiver: symbol.receiver.clone(),
                params,
                return_type: symbol.return_type.clone(),
                visibility: symbol.visibility,
                modality: symbol.modality,
                flags: symbol.flags.clone(),
                jvm_name: symbol.jvm_name.clone(),
                jvm_descriptor: None,
                origin: symbol.origin,
                declaration: symbol.declaration,
                contract: std::rc::Rc::clone(&symbol.contract),
            });
        }
        let name = code::method_name(&symbol);
        let descriptor = code::function_descriptor(&symbol)?;
        let declared = checked.functions.iter().any(|f| {
            code::method_name(&f.symbol) == name
                && code::function_descriptor(&f.symbol).ok().as_deref() == Some(descriptor.as_str())
        });
        // A member that an interface delegation forwards counts as declared (`class L(d) : List by d`
        // gets no `listIterator()` stub).
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/CollectionStubMethodLowering.kt:lower
        // (`nonAbstractMethods` includes the delegated members, which are not abstract fake overrides)
        let delegated_here = delegated
            .iter()
            .any(|(m, d)| *m == name && *d == descriptor);
        if declared || delegated_here {
            continue;
        }
        if symbol.name == "toArray" {
            let mut method = to_array_stub(class, &name, &descriptor, &stub_names(&symbol));
            method.signature =
                collection_stub_generic_signature(&symbol, &descriptor, class_scope, facades)?;
            bridges.push(method);
            continue;
        }
        let erased = match &stub.symbol.jvm_descriptor {
            Some(descriptor) => descriptor.clone(),
            None => code::function_descriptor(&stub.symbol)?,
        };
        let param_names: Vec<String> = symbol.params.iter().map(|p| p.name.clone()).collect();
        let mut stub_method = throwing_stub(class, &name, &descriptor, &param_names, 0);
        stub_method.signature =
            collection_stub_generic_signature(&symbol, &descriptor, class_scope, facades)?;
        stubs.push(stub_method);
        if erased != descriptor {
            // `removeAt`'s erased bridge comes right after its stub (kotlinc's order), the others
            // after the bridges of the delegated members.
            let at_stub = symbol.name == "removeAt";
            let bridge = if symbol.name == "remove" {
                override_bridge(
                    class,
                    line,
                    &name,
                    &erased,
                    &descriptor,
                    &param_names,
                    false,
                )?
            } else {
                throwing_stub(
                    class,
                    &name,
                    &erased,
                    &param_names,
                    op::ACC_BRIDGE | op::ACC_SYNTHETIC,
                )
            };
            if at_stub {
                stubs.push(bridge);
            } else {
                bridges.push(bridge);
            }
        }
    }
    Ok((stubs, bridges))
}

/// The parameter names of a stub, `array` for the one of `toArray(array)`.
fn stub_names(symbol: &FunctionSymbol<'_>) -> Vec<String> {
    symbol
        .params
        .iter()
        .map(|p| {
            if symbol.params.len() == 1 {
                "array".to_owned()
            } else {
                p.name.clone()
            }
        })
        .collect()
}

/// `toArray(array)` or `toArray()` of a read-only collection stub: `Intrinsics.checkNotNullParameter`
/// of `array`, then `CollectionToArray.toArray` of `this` as a `Collection`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/CollectionStubMethodLowering.kt:createStubMethod
// (`toArray` is not thrown: the body is `kotlin/jvm/internal/CollectionToArray`, derived from kotlinc output)
fn to_array_stub(class: &str, name: &str, descriptor: &str, param_names: &[String]) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let parameters = descriptor_parameters(descriptor);
    let mut slots = Vec::new();
    for (index, parameter) in parameters.iter().enumerate() {
        let fallback = format!("p{index}");
        let local_name = param_names.get(index).unwrap_or(&fallback);
        slots.push(code.anonymous_parameter(local_name, parameter, start));
    }
    for (slot, local_name) in slots.iter().zip(param_names) {
        code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
        code.insn(Insn::Ldc(Constant::String(local_name.clone())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Type(op::CHECKCAST, "java/util/Collection".to_owned()));
    let mut called = "(Ljava/util/Collection;".to_owned();
    for (slot, parameter) in slots.iter().zip(&parameters) {
        code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
        called.push_str(parameter);
    }
    called.push_str(")[Ljava/lang/Object;");
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/CollectionToArray".to_owned(),
        "toArray".to_owned(),
        called,
        false,
    ));
    code.return_value("[Ljava/lang/Object;");
    let end = code.new_label();
    code.mark(end);
    method(
        op::ACC_PUBLIC,
        name,
        descriptor.to_owned(),
        code,
        end,
        Vec::new(),
        Vec::new(),
    )
}

/// A public method that throws `UnsupportedOperationException("Operation is not supported for
/// read-only collection")`, without line numbers.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/CollectionStubMethodLowering.kt:createThrowingStubBody
fn throwing_stub(
    class: &str,
    name: &str,
    descriptor: &str,
    param_names: &[String],
    flags: i32,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    for (index, parameter) in descriptor_parameters(descriptor).iter().enumerate() {
        let fallback = format!("p{index}");
        let local_name = param_names.get(index).unwrap_or(&fallback);
        code.anonymous_parameter(local_name, parameter, start);
    }
    let exception = "java/lang/UnsupportedOperationException";
    code.insn(Insn::Type(op::NEW, exception.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Ldc(Constant::String(
        "Operation is not supported for read-only collection".to_owned(),
    )));
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        exception.to_owned(),
        "<init>".to_owned(),
        "(Ljava/lang/String;)V".to_owned(),
        false,
    ));
    code.op(op::ATHROW);
    let end = code.new_label();
    code.mark(end);
    method(
        op::ACC_PUBLIC | flags,
        name,
        descriptor.to_owned(),
        code,
        end,
        Vec::new(),
        Vec::new(),
    )
}

/// The descriptors of the parameters of a method descriptor, in order.
pub(crate) fn descriptor_parameters(descriptor: &str) -> Vec<String> {
    let inner = &descriptor[1..descriptor.rfind(')').unwrap_or(1)];
    let bytes = inner.as_bytes();
    let mut parameters = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let start = index;
        while bytes[index] == b'[' {
            index += 1;
        }
        if bytes[index] == b'L' {
            while bytes[index] != b';' {
                index += 1;
            }
        }
        index += 1;
        parameters.push(inner[start..index].to_owned());
    }
    parameters
}

/// Whether a class's `invoke` overrides the `invoke` of the function type it implements. A direct function
/// type supertype gives its argument types, which the member's parameters must be; through a class, the
/// argument types are not known here, so it is taken to override.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/FunctionCodegen.kt:generateBridges
fn invoke_overrides_function_type(
    symbol: &kt_front::symbols::ClassSymbol<'_>,
    function: &kt_front::check::CheckedFunction<'_>,
    facades: &Module<'_>,
) -> bool {
    let direct = symbol.supertypes.iter().find_map(|ty| match ty {
        Type::Class { args, .. } if crate::lambda::is_function_type(ty) => Some(args.clone()),
        _ => None,
    });
    let params = &function.symbol.params;
    match direct {
        Some(args) => params.iter().zip(args.iter()).all(|(param, arg)| {
            let arg_ty = match arg {
                kt_front::types::TypeArg::Type(_, ty) => ty.clone(),
                _ => return true,
            };
            code::parameter_descriptor(param).ok() == code::descriptor(&arg_ty).ok()
        }),
        // Through a superclass with type arguments (`PathLens<FINAL> : Lens<Request, FINAL>`), the function type's
        // parameter is the superclass's first type argument: an overload with another type is no override.
        None => {
            let inherited = symbol.supertypes.iter().find_map(|ty| match ty {
                Type::Class { args, id, .. }
                    if !facades.is_interface(&id.internal_name()) && !args.is_empty() =>
                {
                    Some(args.clone())
                }
                _ => None,
            });
            match (inherited, params.first()) {
                (Some(args), Some(param)) => match args.first() {
                    Some(kt_front::types::TypeArg::Type(_, ty)) => {
                        code::parameter_descriptor(param).ok() == code::descriptor(ty).ok()
                    }
                    _ => true,
                },
                _ => true,
            }
        }
    }
}

/// The bridge of a generic member that a class overrides with a specific one: it takes the erased
/// parameters, casts each to the override's parameter type, and returns the override's result.
pub(crate) fn function_bridge(
    class: &str,
    line: u32,
    erased: &str,
    target: &str,
    parameters: &[String],
) -> Result<MethodNode, String> {
    function_bridge_named(
        class,
        line,
        erased,
        ("invoke", target),
        parameters,
        &[],
        None,
    )
}

/// Emits the forwarding `invoke(...)` method, optional generic bridge `invoke(Object...)`, and
/// `kotlin.Metadata` `FunctionSignature` for a class/object delegating to a `FunctionN` interface
/// (`: (Request) -> R by handler`, `: Events by System.err::println`).
#[allow(clippy::too_many_arguments)]
fn delegated_function_invoke(
    class: &str,
    line: u32,
    field_name: &str,
    field_desc: &str,
    params: &[Type],
    ret: &Type,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<(MethodNode, Option<MethodNode>, FunctionSignature), String> {
    let arity = params.len();
    let fn_iface = format!("kotlin/jvm/functions/Function{arity}");
    let param_descs: Vec<String> = params
        .iter()
        .map(code::descriptor)
        .collect::<Result<_, _>>()?;
    let ret_desc = if matches!(ret, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Unit")
    {
        "V".to_owned()
    } else {
        code::descriptor(ret)?
    };
    let descriptor = format!("({}){ret_desc}", param_descs.concat());
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let mut slots = Vec::new();
    let mut param_annotations = Vec::new();
    for (i, (ty, pdesc)) in params.iter().zip(&param_descs).enumerate() {
        let pname = format!("p{}", i + 1);
        let slot = code.anonymous_parameter(&pname, pdesc, start);
        slots.push((slot, pname, pdesc.clone(), ty));
        param_annotations.push(nullability(ty).map(annotation).into_iter().collect());
    }
    for (slot, pname, pdesc, ty) in &slots {
        if pdesc.starts_with('L') && nullability(ty) == Some(NOT_NULL) {
            code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
            code.insn(Insn::Ldc(Constant::String(pname.clone())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETFIELD,
        class.to_owned(),
        field_name.to_owned(),
        field_desc.to_owned(),
    ));
    if field_desc != format!("L{fn_iface};") {
        code.insn(Insn::Type(op::CHECKCAST, fn_iface.clone()));
    }
    for (slot, _, pdesc, _) in &slots {
        code.load(pdesc, *slot);
        if !pdesc.starts_with('L') && !pdesc.starts_with('[') {
            crate::lambda::box_value(&mut code, pdesc);
        }
    }
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        fn_iface,
        "invoke".to_owned(),
        format!("({}){OBJECT_DESCRIPTOR}", OBJECT_DESCRIPTOR.repeat(arity)),
        true,
    ));
    if ret_desc == "V" {
        code.op(op::POP);
        code.op(op::RETURN);
    } else if !ret_desc.starts_with('L') && !ret_desc.starts_with('[') {
        crate::lambda::unbox_result(&mut code, &ret_desc)?;
        code.return_value(&ret_desc);
    } else {
        if ret_desc != OBJECT_DESCRIPTOR {
            code.insn(Insn::Type(
                op::CHECKCAST,
                ret_desc[1..ret_desc.len() - 1].to_owned(),
            ));
        }
        code.return_value(&ret_desc);
    }
    let end = code.new_label();
    code.mark(end);
    let needs_sig =
        params.iter().any(|t| generic_needed(t, class_scope)) || generic_needed(ret, class_scope);
    let signature = if needs_sig {
        let mut s = String::from("(");
        for ty in params {
            s.push_str(&code::parameter_generic_descriptor(
                ty,
                class_scope,
                facades,
            )?);
        }
        s.push(')');
        if ret_desc == "V" {
            s.push('V');
        } else {
            s.push_str(&code::generic_descriptor(ret, class_scope)?);
        }
        Some(s)
    } else {
        None
    };
    let ret_ann = if ret_desc == "V" {
        Vec::new()
    } else {
        nullability(ret).map(annotation).into_iter().collect()
    };
    let mut delegated_method = method(
        op::ACC_PUBLIC,
        "invoke",
        descriptor.clone(),
        code,
        end,
        ret_ann,
        if param_annotations.iter().any(|a: &Vec<_>| !a.is_empty()) {
            param_annotations
        } else {
            Vec::new()
        },
    );
    delegated_method.signature = signature;
    let erased = format!("({}){OBJECT_DESCRIPTOR}", OBJECT_DESCRIPTOR.repeat(arity));
    let bridge = if erased != descriptor {
        Some(function_bridge(
            class,
            line,
            &erased,
            &descriptor,
            &param_descs,
        )?)
    } else {
        None
    };
    let meta_params: Vec<ValueParameter> = params
        .iter()
        .enumerate()
        .map(|(i, ty)| {
            Ok::<_, String>(ValueParameter {
                noinline: false,
                crossinline: false,
                name: format!("p{}", i + 1),
                class_name: code::metadata_class(ty)?,
                nullable: code::is_marked_nullable(ty),
                type_parameter: code::type_parameter_reference(class_scope, class_scope, ty),
                arguments: code::type_argument_refs(class_scope, class_scope, ty)?,
                declares_default: false,
                alias: code::type_alias_ref(class_scope, class_scope, ty)?,
                extension: ty.is_extension_function(),
                vararg_element: None,
                flexible: None,
            })
        })
        .collect::<Result<_, _>>()?;
    let erases_param = params
        .iter()
        .any(|t| code::scoped_type_parameter(t, class_scope).is_some())
        || code::scoped_type_parameter(ret, class_scope).is_some();
    let meta_sig = FunctionSignature {
        name: "invoke".to_owned(),
        order: 0,
        declared: u32::MAX,
        type_parameters: Vec::new(),
        type_parameter_offset: class_scope.len() as u32,
        receiver: None,
        parameters: meta_params,
        return_type: code::metadata_class(ret)?,
        return_nullable: code::is_marked_nullable(ret),
        return_type_parameter: code::type_parameter_reference(class_scope, class_scope, ret),
        return_arguments: code::type_argument_refs(class_scope, class_scope, ret)?,
        return_alias: code::type_alias_ref(class_scope, class_scope, ret)?,
        return_extension: ret.is_extension_function(),
        return_flexible: None,
        jvm_descriptor: erases_param.then_some(descriptor),
        jvm_name: None,
        version_requirement: false,
        definitely_not_null: false,
        flags: DEFAULT_FLAGS
            | OPEN_MODALITY
            | OPERATOR_FUNCTION
            | RETURN_VALUE_STATUS
            | DELEGATION_MEMBER,
        annotations: Vec::new(),
    };
    Ok((delegated_method, bridge, meta_sig))
}

/// A bridge of a function type's `invoke` to the `target` method of that name. A primitive result of
/// the target is boxed as the value class `result` (by its `box-impl`), or as its wrapper.
pub(crate) fn function_bridge_named(
    class: &str,
    line: u32,
    erased: &str,
    (target_name, target): (&str, &str),
    parameters: &[String],
    unboxed: &[Option<String>],
    result: Option<&Type>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    let mut slots = Vec::new();
    for index in 0..parameters.len() {
        slots.push(code.anonymous_parameter(&format!("p{}", index + 1), OBJECT_DESCRIPTOR, start));
    }
    code.insn(Insn::Var(op::ALOAD, 0));
    for (index, (slot, parameter)) in slots.iter().zip(parameters).enumerate() {
        code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
        if let Some(Some(value)) = unboxed.get(index)
            && let Some(nullable) = value.strip_prefix('?')
        {
            nullable_unbox(&mut code, nullable, parameter);
            continue;
        }
        if let Some(Some(value)) = unboxed.get(index) {
            code.insn(Insn::Type(op::CHECKCAST, value.clone()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                value.clone(),
                "unbox-impl".to_owned(),
                format!("(){parameter}"),
                false,
            ));
            continue;
        }
        match parameter
            .strip_prefix('L')
            .and_then(|rest| rest.strip_suffix(';'))
        {
            Some(internal) if internal != "java/lang/Object" => {
                code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
            }
            Some(_) => {}
            None => {
                crate::lambda::unbox_result(&mut code, parameter)?;
            }
        }
    }
    let target_parameters = &target[..target.rfind(')').unwrap_or(0) + 1];
    let return_descriptor = &target[target.rfind(')').unwrap_or(0) + 1..];
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        class.to_owned(),
        target_name.to_owned(),
        format!("{target_parameters}{return_descriptor}"),
        false,
    ));
    if return_descriptor == "V" {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "kotlin/Unit".to_owned(),
            "INSTANCE".to_owned(),
            "Lkotlin/Unit;".to_owned(),
        ));
    } else if let Some(ty) = result
        && return_descriptor.starts_with('L')
        && matches!(ty, Type::Class { id, nullable: true, .. } if crate::code::value_class_underlying(id).as_deref() == Some(return_descriptor))
    {
        // A nullable value class over a reference is boxed null-safely (`dup; ifnull; box-impl; goto; pop; aconst_null`),
        // as kotlinc's bridge of `(Order?) -> Email?` writes it (row 15u35g2bd; probe `target/probe-15u35g2bd/p2`).
        crate::code::box_checked(&mut code, return_descriptor, ty);
    } else if let Some(ty) = result
        && return_descriptor.starts_with('L')
        && matches!(ty, Type::Class { id, .. } if crate::code::value_class_underlying(id).as_deref() == Some(return_descriptor))
    {
        // A value class over a reference is boxed as well (`box-impl`).
        crate::code::box_for(&mut code, return_descriptor, ty);
    } else if !return_descriptor.starts_with('L') && !return_descriptor.starts_with('[') {
        match result {
            Some(ty) => {
                crate::code::box_for(&mut code, return_descriptor, ty);
            }
            None => {
                crate::lambda::box_value(&mut code, return_descriptor);
            }
        }
    }
    code.return_value(OBJECT_DESCRIPTOR);
    let end = code.new_label();
    code.mark(end);
    Ok(method(
        op::ACC_PUBLIC | op::ACC_BRIDGE | op::ACC_SYNTHETIC,
        "invoke",
        erased.to_owned(),
        code,
        end,
        Vec::new(),
        Vec::new(),
    ))
}

/// The bridge of a SAM conversion's class: the erased abstract method (`run(Object, String)Object`) calls the
/// method with the declared parameter types. Each parameter whose erased type differs from the target's gets a
/// `checkcast` (`String` for `Object`), and the parameters keep the declared names (`a`, `b`), as kotlinc writes them.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform (derived from kotlinc output, fixture inlclass15g6fb2)
pub(crate) fn sam_bridge(
    class: &str,
    line: u32,
    erased: &str,
    (target_name, target): (&str, &str),
    names: &[String],
) -> Result<MethodNode, String> {
    let erased_params =
        crate::lambda::split_descriptor_params(&erased[1..erased.rfind(')').unwrap_or(0)]);
    let target_params =
        crate::lambda::split_descriptor_params(&target[1..target.rfind(')').unwrap_or(0)]);
    let target_return = &target[target.rfind(')').unwrap_or(0) + 1..];
    let erased_return = &erased[erased.rfind(')').unwrap_or(0) + 1..];
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    let mut slots = Vec::new();
    for (index, descriptor) in erased_params.iter().enumerate() {
        let name = names
            .get(index)
            .cloned()
            .unwrap_or_else(|| format!("p{}", index + 1));
        slots.push(code.anonymous_parameter(&name, descriptor, start));
    }
    code.insn(Insn::Var(op::ALOAD, 0));
    for (index, slot) in slots.iter().enumerate() {
        code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
        let (erased_param, target_param) = (&erased_params[index], &target_params[index]);
        if erased_param == target_param {
            continue;
        }
        if let Some(internal) = target_param
            .strip_prefix('L')
            .and_then(|rest| rest.strip_suffix(';'))
            && internal != "java/lang/Object"
        {
            code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
        } else if erased_param.starts_with('L') {
            // A primitive parameter of the target (`Int` for a SAM's `T` instantiated to `Int`) is read from the erased
            // `Object` with its wrapper's accessor, as `override_bridge_with` does (derived from kotlinc output, probe `p3`
            // generic `RG<Int>`: `checkcast Number; intValue`).
            let (wrapper, accessor) = match target_param.as_str() {
                "Z" => ("java/lang/Boolean", "booleanValue"),
                "C" => ("java/lang/Character", "charValue"),
                "I" => ("java/lang/Number", "intValue"),
                "J" => ("java/lang/Number", "longValue"),
                "D" => ("java/lang/Number", "doubleValue"),
                "F" => ("java/lang/Number", "floatValue"),
                "S" => ("java/lang/Number", "shortValue"),
                "B" => ("java/lang/Number", "byteValue"),
                _ => continue,
            };
            code.insn(Insn::Type(op::CHECKCAST, wrapper.to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                wrapper.to_owned(),
                accessor.to_owned(),
                format!("(){target_param}"),
                false,
            ));
        }
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        class.to_owned(),
        target_name.to_owned(),
        target.to_owned(),
        false,
    ));
    // A reference result is returned as it is (no cast in the bridge); a primitive one is boxed.
    if !target_return.starts_with('L')
        && !target_return.starts_with('[')
        && erased_return != target_return
    {
        crate::lambda::box_value(&mut code, target_return);
    }
    code.return_value(erased_return);
    let end = code.new_label();
    code.mark(end);
    Ok(method(
        op::ACC_PUBLIC | op::ACC_BRIDGE | op::ACC_SYNTHETIC,
        target_name,
        erased.to_owned(),
        code,
        end,
        Vec::new(),
        Vec::new(),
    ))
}

/// The `@JvmOverloads` constructors of a primary constructor with defaults, as kotlinc's
/// `JvmOverloadsAnnotationLowering` writes them: for `keep` from the count of defaulted parameters down to 0,
/// a constructor with the parameters without a default and the first `keep` defaulted ones. It checks the
/// non-null parameters it keeps, calls the `$default` constructor (the `<init>` with the `DefaultConstructorMarker`)
/// with placeholders and the mask of the omitted parameters, and has no line numbers.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmOverloadsAnnotationLowering.kt:generateWrappers
fn constructor_overload_methods(
    class: &str,
    parameters: &[&kt_front::symbols::ValueParam],
    defaults: &[Option<kt_front::fir::Expr<'_>>],
    access: i32,
) -> Result<Vec<MethodNode>, String> {
    let defaulted: Vec<usize> = defaults
        .iter()
        .enumerate()
        .filter_map(|(index, default)| default.as_ref().map(|_| index))
        .collect();
    let mut all_descriptor = String::new();
    for value in parameters {
        all_descriptor.push_str(&code::parameter_descriptor(value)?);
    }
    let mut methods = Vec::new();
    for keep in (0..defaulted.len()).rev() {
        let omitted = &defaulted[keep..];
        let mut code = Code::default();
        let start = code.new_label();
        code.mark(start);
        code.this_local(class, start);
        let mut slots = Vec::new();
        let mut kept_descriptor = String::new();
        let mut checks = Vec::new();
        let mut kept_nullability = Vec::new();
        for (index, value) in parameters.iter().enumerate() {
            if omitted.contains(&index) {
                continue;
            }
            kept_nullability
                .push(nullability(&value.ty) != Some("Lorg/jetbrains/annotations/NotNull;"));
            let descriptor = code::parameter_descriptor(value)?;
            let slot = code.anonymous_parameter(&value.name, &descriptor, start);
            kept_descriptor.push_str(&descriptor);
            if nullability(&value.ty) == Some("Lorg/jetbrains/annotations/NotNull;") {
                checks.push((slot, value.name.clone()));
            }
            slots.push((index, slot, descriptor));
        }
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
        code.insn(Insn::Var(op::ALOAD, 0));
        for (index, value) in parameters.iter().enumerate() {
            match slots.iter().find(|(kept_index, _, _)| *kept_index == index) {
                Some((_, slot, descriptor)) => code.load(descriptor, *slot),
                None => code::placeholder(&mut code, &code::parameter_descriptor(value)?)?,
            }
        }
        let mask: u32 = omitted.iter().map(|index| 1 << index).sum();
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            class.to_owned(),
            "<init>".to_owned(),
            format!("({all_descriptor}I{MARKER_DESCRIPTOR})V"),
            false,
        ));
        code.return_value("V");
        let end = code.new_label();
        code.mark(end);
        methods.push(MethodNode {
            access,
            name: "<init>".to_owned(),
            descriptor: format!("({kept_descriptor})V"),
            signature: None,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: vec![annotation("Lkotlin/jvm/JvmOverloads;")],
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            // A kept non-null parameter is `NotNull`, as the constructor's own parameter is.
            invisible_parameter_annotations: kept_nullability
                .iter()
                .map(|nullable| {
                    (!nullable)
                        .then(|| annotation("Lorg/jetbrains/annotations/NotNull;"))
                        .into_iter()
                        .collect()
                })
                .collect(),
            code: Some(code.finish(end)),
        });
    }
    Ok(methods)
}

/// The synthetic public constructor of an enum with entry bodies, which the entries' subclasses call through the
/// `DefaultConstructorMarker`: `Op(String, int, <parameters>, DefaultConstructorMarker)` calls the enum's constructor
/// with the same parameters, loaded in order (derived from kotlinc output, probe `enum15u35d`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/EnumClassLowering.kt
fn enum_marker_constructor(
    class: &str,
    enum_descriptor: &str,
    parameters: &[(String, String)],
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let name_slot = code.anonymous_parameter("$enum$name", "Ljava/lang/String;", start);
    let ordinal_slot = code.anonymous_parameter("$enum$ordinal", "I", start);
    let mut slots = Vec::with_capacity(parameters.len());
    for (name, descriptor) in parameters {
        slots.push((
            code.anonymous_parameter(name, descriptor, start),
            descriptor.as_str(),
        ));
    }
    code.anonymous_parameter(
        "$constructor_marker",
        "Lkotlin/jvm/internal/DefaultConstructorMarker;",
        start,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    code.load("Ljava/lang/String;", name_slot);
    code.load("I", ordinal_slot);
    for (slot, descriptor) in &slots {
        code.load(descriptor, *slot);
    }
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.to_owned(),
        "<init>".to_owned(),
        enum_descriptor.to_owned(),
        false,
    ));
    code.return_value("V");
    let end = code.new_label();
    code.mark(end);
    let marker: String = parameters
        .iter()
        .map(|(_, descriptor)| descriptor.as_str())
        .collect();
    Ok(MethodNode {
        access: op::ACC_PUBLIC | op::ACC_SYNTHETIC,
        name: "<init>".to_owned(),
        descriptor: format!(
            "(Ljava/lang/String;I{marker}Lkotlin/jvm/internal/DefaultConstructorMarker;)V"
        ),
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

/// The enum of an entry with a body: the entry's class is a subclass of the enum, named `Enum$Entry`.
pub fn enum_entry_super(checked: &CheckedClass<'_>, facades: &Module<'_>) -> Option<String> {
    let [Type::Class { id, .. }] = checked.symbol.supertypes.as_slice() else {
        return None;
    };
    let name = checked.symbol.id.internal_name();
    let enum_name = id.internal_name();
    let entry = name.strip_prefix(&format!("{enum_name}$"))?;
    let identifier = entry
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_');
    (identifier && !entry.contains('$') && facades.is_enum(&enum_name)).then_some(enum_name)
}

/// The constructor of an enum entry's subclass: package-private `(String, int)`, which calls the enum's
/// `(String, int, <parameters>, DefaultConstructorMarker)` constructor with the entry's arguments and `null`, as kotlinc
/// writes it. The arguments are lowered here, from the enum's entry calls (derived from kotlinc output, probes
/// `enum15r10b` and `enum15u35d`: `Op$PLUS(String, int)` loads `"+"` and `1` before `aconst_null`).
pub fn enum_entry_constructor<'a>(
    class: &mut ClassNode,
    enum_checked: &CheckedClass<'a>,
    entry: &str,
    line: u32,
    facades: &Module<'a>,
) -> Result<(), String> {
    let enum_name = enum_checked.symbol.id.internal_name();
    let [constructor] = enum_checked.symbol.constructors.as_slice() else {
        return Err(format!(
            "enum {enum_name}: one primary constructor is expected"
        ));
    };
    let parameter_descriptors: String = constructor
        .params
        .iter()
        .map(|parameter| code::descriptor(&parameter.ty))
        .collect::<Result<_, _>>()?;
    let marker = format!(
        "(Ljava/lang/String;I{parameter_descriptors}Lkotlin/jvm/internal/DefaultConstructorMarker;)V"
    );
    class.methods.retain(|method| method.name != "<init>");
    // The subclass is a final class of its own, not public.
    class.access = op::ACC_FINAL | op::ACC_SUPER;
    let mut code = Code::default();
    code.owner = class.name.clone();
    let start = code.new_label();
    code.mark(start);
    code.this_local(&class.name, start);
    let name_slot = code.anonymous_parameter("$enum$name", "Ljava/lang/String;", start);
    let ordinal_slot = code.anonymous_parameter("$enum$ordinal", "I", start);
    code.line(line);
    code.insn(Insn::Var(op::ALOAD, 0));
    code.load("Ljava/lang/String;", name_slot);
    code.load("I", ordinal_slot);
    let index = enum_checked
        .symbol
        .enum_entries
        .iter()
        .position(|name| name == entry)
        .ok_or_else(|| format!("enum {enum_name}: entry {entry} is not found"))?;
    let mut entry_lambdas = Vec::new();
    match enum_checked.entry_calls.get(index).and_then(Option::as_ref) {
        Some(Expr::New {
            constructor, args, ..
        }) => {
            if !enum_constructor_arguments_are_lowered(args) {
                return Err(format!(
                    "enum {enum_name}: entry {entry} has an argument of this shape, which is not lowered yet (row 15u35d)"
                ));
            }
            code.set_names(&enum_checked.entry_locals);
            let function = std::mem::replace(&mut code.function_name, "_init_".to_owned());
            let mask = code::arguments(&mut code, facades, constructor, args);
            code.function_name = function;
            if mask? != 0 {
                return Err(format!(
                    "enum {enum_name}: default arguments of an entry are not lowered yet (row 15u35d)"
                ));
            }
            // A lambda argument is a `private static` method of the entry's subclass, `_init_$lambda$N`, called by
            // `invokedynamic` from the constructor (derived from kotlinc output, probe `d1`: `Op$MUL` holds `_init_$lambda$0`).
            entry_lambdas = std::mem::take(&mut code.lambdas);
        }
        _ if parameter_descriptors.is_empty() => {}
        _ => {
            return Err(format!(
                "enum {enum_name}: entry {entry} without arguments (row 15u35d)"
            ));
        }
    }
    code.op(op::ACONST_NULL);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        enum_name.clone(),
        "<init>".to_owned(),
        marker,
        false,
    ));
    code.return_value("V");
    let end = code.new_label();
    code.mark(end);
    class.methods.insert(
        0,
        MethodNode {
            access: 0,
            name: "<init>".to_owned(),
            descriptor: "(Ljava/lang/String;I)V".to_owned(),
            signature: Some("()V".to_owned()),
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            invisible_parameter_annotations: Vec::new(),
            code: Some(code.finish(end)),
        },
    );
    class.methods.extend(entry_lambdas);
    Ok(())
}

/// The arguments of an entry's constructor call that are lowered in the entry's subclass: a callable reference is
/// not lowered yet (row 15u35d); a lambda is a method of the subclass.
fn enum_constructor_arguments_are_lowered(args: &[kt_front::fir::Argument<'_>]) -> bool {
    args.iter().all(|argument| match argument {
        kt_front::fir::Argument::Value(value) => !matches!(value, Expr::CallableReference { .. }),
        _ => true,
    })
}

/// The constructor of an enum entry's body with initializers (`anonymous_constructor` in `enum_entry` mode) is
/// package-private, with the `()V` signature, and the class is final (derived from kotlinc output, `en1`).
pub fn enum_entry_body_constructor(class: &mut ClassNode) {
    class.access = op::ACC_FINAL | op::ACC_SUPER;
    for method in class
        .methods
        .iter_mut()
        .filter(|method| method.name == "<init>")
    {
        method.signature = Some("()V".to_owned());
    }
}

/// The enum and the entry name of an enum entry's subclass, read from its supertype and its name (`Op$PLUS`).
pub fn enum_entry_of_symbol(
    symbol: &kt_front::symbols::ClassSymbol<'_>,
) -> Option<(String, String)> {
    let [Type::Class { id, .. }] = symbol.supertypes.as_slice() else {
        return None;
    };
    let owner = id.internal_name();
    let name = symbol.id.internal_name();
    let entry = name.strip_prefix(&format!("{owner}$"))?;
    let identifier = entry
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_');
    (identifier && !entry.contains('$')).then(|| (owner, entry.to_owned()))
}

/// The members of an interface delegation that a class does not declare: their methods (in the
/// order kotlinc's fake-override builder lists them, `lookup::delegable_members`), the bridges of
/// the delegated functions that override a function of another erasure, and their metadata.
struct DelegationMembers {
    methods: Vec<MethodNode>,
    bridges: Vec<MethodNode>,
    functions: Vec<FunctionSignature>,
    properties: Vec<PropertySignature>,
}

#[allow(clippy::too_many_arguments)]
/// The owner of a delegated member's call on the delegate field, and whether it is an interface call.
/// A delegate expression of a class type (`: Catalog by BookList(..)`) gets `invokevirtual` on that
/// class, as kotlinc writes it; an interface-typed delegate keeps `invokeinterface` on the interface.
// Kotlin: derived from kotlinc output (sweep e12, `Shelf.class`: `BookList.getSize` with `invokevirtual`)
fn delegation_call_owner(
    delegate: &kt_front::check::CheckedDelegate<'_>,
    field_desc: &str,
    interface: &str,
    facades: &Module<'_>,
) -> (String, bool) {
    if let Type::Class { id, .. } = delegate.expr.ty() {
        let internal = id.internal_name();
        if field_desc == format!("L{internal};") && !code::owner_is_interface(facades, &id) {
            return (code::jvm_name(&internal), false);
        }
    }
    (interface.to_owned(), true)
}

#[allow(clippy::too_many_arguments)]
fn delegation_members(
    class: &str,
    field_name: &str,
    field_desc: &str,
    interface: &str,
    interface_call: bool,
    delegate: &kt_front::check::CheckedDelegate<'_>,
    checked: &CheckedClass<'_>,
    line: u32,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<DelegationMembers, String> {
    use kt_front::check::lookup::DelegatedMember;
    let mut out = DelegationMembers {
        methods: Vec::new(),
        bridges: Vec::new(),
        functions: Vec::new(),
        properties: Vec::new(),
    };
    for member in &delegate.members {
        match member {
            DelegatedMember::Function {
                symbol: original,
                overridden,
                substitution,
            } => {
                // The member takes the delegated type's arguments (`put(String)` of
                // `Box<String>`); the call is to the interface's erasure (`put(Object)`).
                let symbol = &substituted_function(original, substitution);
                let member_name = code::method_name(symbol);
                let descriptor = code::function_descriptor(symbol)?;
                let called = code::function_descriptor(original)?;
                let declared = checked.functions.iter().any(|f| {
                    code::method_name(&f.symbol) == member_name
                        && code::function_descriptor(&f.symbol).ok().as_deref()
                            == Some(descriptor.as_str())
                });
                if declared {
                    continue;
                }
                let mut method = delegated_member(
                    &member_name,
                    &descriptor,
                    &called,
                    class,
                    field_name,
                    field_desc,
                    interface,
                    interface_call,
                    symbol,
                    class_scope,
                    facades,
                )?;
                // `containsAll(Collection<*>)`: kotlinc's generic signature of the delegated member
                // is the star projection, not the substituted `Collection<String>`.
                // Kotlin: derived from kotlinc output (the Java `containsAll(Collection<?>)`).
                if member_name == "containsAll" {
                    method.signature = member_generic_signature(
                        &star_collection_parameter(symbol),
                        &descriptor,
                        class_scope,
                        facades,
                    )?;
                }
                out.methods.push(method);
                out.functions
                    .push(delegated_member_signature(symbol, class_scope, facades)?);
                // A delegated function that overrides one of another erasure gets its bridge, as a
                // declared override does (`Message header(String, String)` of `Req header(..)`).
                // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:lower
                let param_names: Vec<String> =
                    symbol.params.iter().map(|p| p.name.clone()).collect();
                if let Some(default) = special_generic_default(original) {
                    out.bridges.extend(special_bridges(
                        class,
                        line,
                        (&member_name, &member_name),
                        &called,
                        &descriptor,
                        &param_names,
                        Some(SpecialDefault {
                            value: SpecialValue::Constant(default),
                            checked: 1,
                            mutable_check: None,
                            null_accepted: false,
                        }),
                    )?);
                    continue;
                }
                let mut erasures = vec![(called.clone(), &original.flags.throws)];
                for overridden in overridden {
                    erasures.push((
                        code::function_descriptor(overridden)?,
                        &overridden.flags.throws,
                    ));
                }
                for (erased, throws) in erasures {
                    if erased == descriptor
                        || out
                            .bridges
                            .iter()
                            .any(|known| known.name == member_name && known.descriptor == erased)
                    {
                        continue;
                    }
                    let mut bridge = override_bridge(
                        class,
                        line,
                        &member_name,
                        &erased,
                        &descriptor,
                        &param_names,
                        false,
                    )?;
                    bridge.exceptions = throws
                        .iter()
                        .map(|id| code::jvm_name(&id.internal_name()))
                        .collect();
                    out.bridges.push(bridge);
                }
            }
            DelegatedMember::Property {
                symbol: property,
                substitution,
            } => {
                let declared = checked
                    .symbol
                    .properties
                    .iter()
                    .any(|own| own.name == property.name && own.receiver.is_none());
                if declared || property.receiver.is_some() {
                    continue;
                }
                let ty = &kt_front::session::substitute(&property.ty, substitution);
                let descriptor = code::descriptor(ty)?;
                let called = code::descriptor(&property.ty)?;
                let getter = crate::mangle::getter_name(&property.name, &property.ty);
                let setter = code::setter_name(&property.name);
                let mut accessor = delegated_accessor(
                    class,
                    field_name,
                    field_desc,
                    interface,
                    interface_call,
                    &getter,
                    &descriptor,
                    &called,
                    None,
                    ty,
                    class_scope,
                    facades,
                )?;
                // A built-in property that is a Java method (`Map.size` is `size()`, `keys` is
                // `keySet()`) is read with that method, and the class gets it as a final bridge
                // to the getter.
                // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinSpecialProperties.kt
                if let Some(special) = special_property_method(property) {
                    if let Some(code) = accessor.code.as_mut() {
                        for insn in &mut code.insns {
                            if let Insn::Method(op::INVOKEINTERFACE, _, called_name, _, _) = insn
                                && *called_name == getter
                            {
                                *called_name = special.to_owned();
                            }
                        }
                    }
                    let mut bridges = special_bridges(
                        class,
                        line,
                        (special, &getter),
                        &format!("(){descriptor}"),
                        &format!("(){descriptor}"),
                        &[],
                        None,
                    )?;
                    for bridge in &mut bridges {
                        bridge.signature.clone_from(&accessor.signature);
                    }
                    out.bridges.extend(bridges);
                }
                out.methods.push(accessor);
                if property.is_var {
                    out.methods.push(delegated_accessor(
                        class,
                        field_name,
                        field_desc,
                        interface,
                        interface_call,
                        &setter,
                        &descriptor,
                        &called,
                        Some("<set-?>"),
                        ty,
                        class_scope,
                        facades,
                    )?);
                }
                // An accessor of another erasure than the interface's gets its bridge.
                if called != descriptor {
                    out.bridges.push(override_bridge(
                        class,
                        line,
                        &getter,
                        &format!("(){called}"),
                        &format!("(){descriptor}"),
                        &[],
                        false,
                    )?);
                    if property.is_var {
                        out.bridges.push(override_bridge(
                            class,
                            line,
                            &setter,
                            &format!("({called})V"),
                            &format!("({descriptor})V"),
                            &["<set-?>".to_owned()],
                            false,
                        )?);
                    }
                }
                out.properties.push(PropertySignature {
                    enum_constructor: false,
                    enhanced: false,
                    order: 0,
                    declared: u32::MAX,
                    has_field: false,
                    field_name: None,
                    explicit_accessor_flags: false,
                    setter_flags: 0,
                    setter_parameter: None,
                    // A delegated getter of an interface property with a body is not the default: its flags
                    // are the not-default bit, its visibility and `open` (`86` for a public one). An abstract
                    // interface property's getter is the default, `0`. Derived from kotlinc output (probe
                    // `display` in `interface M { val display get() = .. }` with `S : M by base`, row 15u43g).
                    getter_flags: if property.declaration.is_some_and(|d| d.getter.is_some()) {
                        0x40 | (visibility_bits(property.visibility) << 1) | OPEN_BITS
                    } else {
                        0
                    },
                    arguments: code::type_argument_refs(class_scope, class_scope, ty)?,
                    type_parameter: code::type_parameter_reference(class_scope, class_scope, ty),
                    field_descriptor: None,
                    // Public, open, a delegation member, with a getter (and a `var`'s setter).
                    flags: 518
                        | OPEN_BITS
                        | DELEGATION_MEMBER
                        | if property.is_var {
                            IS_VAR_BIT | HAS_SETTER_BIT
                        } else {
                            0
                        }
                        | if stdlib_member(property.origin, &property.owner) {
                            MUST_USE_PROPERTY
                        } else {
                            0
                        },
                    name: property.name.clone(),
                    class_name: code::metadata_class(ty)?,
                    nullable: code::is_marked_nullable(ty),
                    alias: code::type_alias_ref(class_scope, class_scope, ty)?,
                    extension: property.ty.is_extension_function(),
                    flexible: code::flexible_type_ref(class_scope, class_scope, ty)?,
                    backing_field_annotations: Vec::new(),
                    jvm_flags: 0,
                    getter_name: getter,
                    getter_descriptor: format!("(){descriptor}"),
                    setter_name: if property.is_var {
                        setter
                    } else {
                        String::new()
                    },
                    setter_descriptor: if property.is_var {
                        format!("({descriptor})V")
                    } else {
                        String::new()
                    },
                    annotations: Vec::new(),
                    synthetic_method: None,
                });
            }
        }
    }
    Ok(out)
}

/// Puts the metadata of a function that the class does not declare among the other ones (the
/// members of `Any` of a data class, the delegated members), which kotlinc sorts after the declared
/// ones: by name, then by result type, then by parameters. A data class's `componentN` and `copy`
/// count as declared.
// Kotlin: compiler/fir/fir-serialization/src/org/jetbrains/kotlin/fir/serialization/FirElementSerializer.kt:collectDeclarations
// (`declared + nonDeclared.sortedWith(FirCallableDeclarationComparator)`), and
// compiler/fir/tree/src/org/jetbrains/kotlin/fir/declarations/comparators/FirCallableDeclarationComparator.kt:compare
fn insert_non_declared_function(signatures: &mut Vec<FunctionSignature>, sig: FunctionSignature) {
    fn data_declared(s: &FunctionSignature) -> bool {
        s.flags & SYNTHESIZED_MEMBER == SYNTHESIZED_MEMBER
            && (s.name == "copy"
                || s.name
                    .strip_prefix("component")
                    .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())))
    }
    // `ConeKotlinTypeComparator`: a flexible type (by its bounds) before a class-like one; a
    // class-like one by its short name, then a nullable type first, then its arguments (their
    // count, then each by its projection kind, `*` < `in` < `out` < invariant, and its type).
    use kt_metadata::TypeParamRef;
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    enum TypeKey {
        Flexible(Box<TypeKey>, Box<TypeKey>),
        Tag(String, bool, usize, Vec<(u8, Option<TypeKey>)>),
    }
    fn short(class_name: &str) -> String {
        class_name
            .rsplit(['/', '.'])
            .next()
            .unwrap_or(class_name)
            .to_owned()
    }
    fn param_name(reference: &TypeParamRef) -> String {
        match reference {
            TypeParamRef::Name(name) => name.clone(),
            TypeParamRef::Class(index) => index.to_string(),
        }
    }
    fn tag(
        class_name: &str,
        nullable: bool,
        parameter: Option<&TypeParamRef>,
        arguments: &[TypeArgRef],
    ) -> TypeKey {
        let name = parameter.map_or_else(|| short(class_name), param_name);
        TypeKey::Tag(
            name,
            !nullable,
            arguments.len(),
            arguments.iter().map(argument_key).collect(),
        )
    }
    fn argument_key(argument: &TypeArgRef) -> (u8, Option<TypeKey>) {
        match argument {
            TypeArgRef::Star => (0, None),
            TypeArgRef::Projected {
                projection,
                argument,
            } => (
                if *projection == 0 { 1 } else { 2 },
                Some(arg_type_key(argument)),
            ),
            other => (3, Some(arg_type_key(other))),
        }
    }
    fn arg_type_key(argument: &TypeArgRef) -> TypeKey {
        match argument {
            TypeArgRef::Class { name, nullable, .. } => tag(name, *nullable, None, &[]),
            TypeArgRef::Generic {
                class,
                nullable,
                arguments,
                ..
            } => tag(class, *nullable, None, arguments),
            TypeArgRef::Param {
                reference,
                nullable,
                ..
            } => tag("", *nullable, Some(reference), &[]),
            TypeArgRef::Projected { argument, .. } | TypeArgRef::Enhanced { argument } => {
                arg_type_key(argument)
            }
            TypeArgRef::Star => TypeKey::Tag(String::new(), false, 0, Vec::new()),
            TypeArgRef::Flexible { lower, upper } => {
                TypeKey::Flexible(Box::new(arg_type_key(lower)), Box::new(arg_type_key(upper)))
            }
        }
    }
    fn parameter_key(p: &ValueParameter) -> TypeKey {
        match &p.flexible {
            Some(flexible) => arg_type_key(flexible),
            None => tag(
                &p.class_name,
                p.nullable,
                p.type_parameter.as_ref(),
                &p.arguments,
            ),
        }
    }
    let key = |s: &FunctionSignature| {
        (
            s.name.clone(),
            match &s.return_flexible {
                Some(flexible) => arg_type_key(flexible),
                None => tag(
                    &s.return_type,
                    s.return_nullable,
                    s.return_type_parameter.as_ref(),
                    &s.return_arguments,
                ),
            },
            s.parameters.len(),
            s.parameters
                .iter()
                .map(|p| (p.name.clone(), parameter_key(p)))
                .collect::<Vec<_>>(),
            s.type_parameters.len(),
        )
    };
    let wanted = key(&sig);
    let pos = signatures
        .iter()
        .position(|s| s.declared == u32::MAX && !data_declared(s) && key(s) > wanted)
        .unwrap_or(signatures.len());
    signatures.insert(pos, sig);
}

/// A member function of an interface with the delegated type's arguments substituted into its
/// parameters and result.
fn substituted_function<'a>(
    function: &std::rc::Rc<FunctionSymbol<'a>>,
    substitution: &kt_front::check::lookup::Substitution,
) -> std::rc::Rc<FunctionSymbol<'a>> {
    use kt_front::session::substitute;
    let changes = |ty: &Type| substitute(ty, substitution) != *ty;
    if substitution.is_empty()
        || !(changes(&function.return_type) || function.params.iter().any(|p| changes(&p.ty)))
    {
        return std::rc::Rc::clone(function);
    }
    let mut params = function.params.clone();
    for param in &mut params {
        param.ty = substitute(&param.ty, substitution);
    }
    std::rc::Rc::new(FunctionSymbol {
        name: function.name.clone(),
        owner: function.owner.clone(),
        type_params: function.type_params.clone(),
        receiver: function.receiver.clone(),
        params,
        return_type: substitute(&function.return_type, substitution),
        visibility: function.visibility,
        modality: function.modality,
        flags: function.flags.clone(),
        jvm_name: function.jvm_name.clone(),
        jvm_descriptor: None,
        origin: function.origin,
        declaration: function.declaration,
        contract: std::rc::Rc::clone(&function.contract),
    })
}

/// A forwarder of a member of an interface delegation: the member is called on the delegate field
/// with the member's parameters, and its result is returned (`count()` of `Greeter by inner`). Its
/// parameters are checked for `null` and annotated, and its types are in its `Signature`, as a
/// declared member's.
// Kotlin: compiler/fir/entrypoint/src/org/jetbrains/kotlin/fir/backend/Fir2IrFakeOverrideStrategy.kt:generateDelegatedFunctionBody
#[allow(clippy::too_many_arguments)]
fn delegated_member(
    name: &str,
    descriptor: &str,
    called: &str,
    class: &str,
    field_name: &str,
    field_desc: &str,
    interface: &str,
    interface_call: bool,
    member: &kt_front::symbols::FunctionSymbol<'_>,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<MethodNode, String> {
    let parameters: Vec<(String, Type)> = member
        .params
        .iter()
        .map(|p| (p.name.clone(), p.ty.clone()))
        .collect();
    let mut method = delegated_forwarder(
        class,
        field_name,
        field_desc,
        interface,
        interface_call,
        name,
        descriptor,
        called,
        &parameters,
        &member.return_type,
    )?;
    method.signature = member_generic_signature(member, descriptor, class_scope, facades)?;
    Ok(method)
}

/// The generic `Signature` of a member that the class writes for a supertype's function (a
/// delegated member, a collection stub), when its types need one.
/// `symbol` with its parameters typed as `Collection<*>` where they are `Collection<T>`.
fn star_collection_parameter<'a>(
    symbol: &std::rc::Rc<FunctionSymbol<'a>>,
) -> std::rc::Rc<FunctionSymbol<'a>> {
    let mut params = symbol.params.clone();
    for param in &mut params {
        if let Type::Class { id, .. } = &param.ty {
            let id = id.clone();
            param.ty = Type::class(id, vec![kt_front::types::TypeArg::Star]);
        }
    }
    std::rc::Rc::new(FunctionSymbol {
        name: symbol.name.clone(),
        owner: symbol.owner.clone(),
        type_params: symbol.type_params.clone(),
        receiver: symbol.receiver.clone(),
        params,
        return_type: symbol.return_type.clone(),
        visibility: symbol.visibility,
        modality: symbol.modality,
        flags: symbol.flags.clone(),
        jvm_name: symbol.jvm_name.clone(),
        jvm_descriptor: symbol.jvm_descriptor.clone(),
        origin: symbol.origin,
        declaration: symbol.declaration,
        contract: std::rc::Rc::clone(&symbol.contract),
    })
}

fn member_generic_signature(
    member: &kt_front::symbols::FunctionSymbol<'_>,
    descriptor: &str,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<Option<String>, String> {
    member_generic_signature_in(member, descriptor, class_scope, facades, false)
}

/// The generic signature of a collection stub. `addAll(Collection<E>)` writes every declaration-site
/// wildcard of its parameter, nested ones too (`Collection<? extends Set<? extends String>>`), so its
/// parameters are mapped in `GENERIC_ARGUMENT` mode (`toGenericArgumentMode` with no skipping). The
/// mode is derived from kotlinc's output (`tests/fixtures/abstractlist15r42d`), not from the stub's
/// lowering code, which is in `CollectionStubMethodLowering.kt:lower`.
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingMode.kt:toGenericArgumentMode
fn collection_stub_generic_signature(
    member: &kt_front::symbols::FunctionSymbol<'_>,
    descriptor: &str,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<Option<String>, String> {
    let generic_params = member.name == "addAll";
    member_generic_signature_in(member, descriptor, class_scope, facades, generic_params)
}

fn member_generic_signature_in(
    member: &kt_front::symbols::FunctionSymbol<'_>,
    descriptor: &str,
    class_scope: &TypeScope,
    facades: &Module<'_>,
    generic_params: bool,
) -> Result<Option<String>, String> {
    let ret = result_of(descriptor);
    // The member's own type parameters (`<T> submit(Callable<T>)`) come first, with their bounds.
    let class_scope = &member_type_scope(member, class_scope, facades);
    let needs_signature = !member.type_params.is_empty()
        || member
            .params
            .iter()
            .any(|p| generic_needed(&p.ty, class_scope))
        || (ret != "V" && generic_needed(&member.return_type, class_scope));
    if !needs_signature {
        return Ok(None);
    }
    let mut signature = String::new();
    if !member.type_params.is_empty() {
        signature.push('<');
        for (id, name) in &class_scope[class_scope.len() - member.type_params.len()..] {
            signature.push_str(&crate::facade::type_parameter_signature(
                name,
                &facades.type_param_bounds(*id),
                class_scope,
                facades,
            )?);
        }
        signature.push('>');
    }
    signature.push('(');
    for parameter in &member.params {
        signature.push_str(&if generic_params {
            code::generic_argument_descriptor(&parameter.ty, class_scope, facades)?
        } else {
            code::parameter_generic_descriptor(&parameter.ty, class_scope, facades)?
        });
    }
    signature.push(')');
    if ret == "V" {
        signature.push('V');
    } else {
        signature.push_str(&code::return_generic_descriptor(
            &member.return_type,
            class_scope,
            facades,
        )?);
    }
    Ok(Some(signature))
}

/// The type scope of a member that the class writes for a supertype's function: the class's, then
/// the member's own type parameters.
fn member_type_scope(
    member: &kt_front::symbols::FunctionSymbol<'_>,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> TypeScope {
    let mut scope = class_scope.clone();
    scope.extend(member.type_params.iter().map(|id| {
        (
            *id,
            facades
                .type_param_name(*id)
                .unwrap_or_else(|| "T".to_owned()),
        )
    }));
    scope
}

/// The getter (or, with the setter's parameter name, the setter) of a property of an interface
/// delegation, which forwards to the delegate's.
#[allow(clippy::too_many_arguments)]
fn delegated_accessor(
    class: &str,
    field_name: &str,
    field_desc: &str,
    interface: &str,
    interface_call: bool,
    name: &str,
    descriptor: &str,
    called: &str,
    setter: Option<&str>,
    ty: &Type,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<MethodNode, String> {
    let unit = Type::simple(kt_front::types::kotlin("Unit"));
    let (method_descriptor, called_descriptor, parameters, ret) = match setter {
        Some(parameter) => (
            format!("({descriptor})V"),
            format!("({called})V"),
            vec![(parameter.to_owned(), ty.clone())],
            &unit,
        ),
        None => (
            format!("(){descriptor}"),
            format!("(){called}"),
            Vec::new(),
            ty,
        ),
    };
    let mut method = delegated_forwarder(
        class,
        field_name,
        field_desc,
        interface,
        interface_call,
        name,
        &method_descriptor,
        &called_descriptor,
        &parameters,
        ret,
    )?;
    if let Some(signature) = generic_property_signature(ty, class_scope, facades)? {
        method.signature = Some(match setter {
            Some(_) => format!("({signature})V"),
            None => format!("(){signature}"),
        });
    }
    Ok(method)
}

/// The code of a delegated member: its reference parameters checked for `null`, then the call of
/// the member on the delegate field with the parameters, and the result returned; the result and
/// the parameters are annotated with their nullability. It has no line numbers.
#[allow(clippy::too_many_arguments)]
fn delegated_forwarder(
    class: &str,
    field_name: &str,
    field_desc: &str,
    interface: &str,
    interface_call: bool,
    name: &str,
    descriptor: &str,
    called: &str,
    parameters: &[(String, Type)],
    ret: &Type,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let parameter_descriptors = descriptor_parameters(descriptor);
    let mut slots = Vec::new();
    let mut parameter_annotations = Vec::new();
    for ((parameter, ty), pdesc) in parameters.iter().zip(&parameter_descriptors) {
        let slot = code.anonymous_parameter(parameter, pdesc, start);
        slots.push((slot, pdesc.clone()));
        let reference = pdesc.starts_with('L') || pdesc.starts_with('[');
        let nullness = if reference { nullability(ty) } else { None };
        if nullness == Some(NOT_NULL) {
            code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            code.insn(Insn::Ldc(Constant::String(parameter.clone())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
        parameter_annotations.push(nullness.map(annotation).into_iter().collect::<Vec<_>>());
    }
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETFIELD,
        class.to_owned(),
        field_name.to_owned(),
        field_desc.to_owned(),
    ));
    for (slot, pdesc) in &slots {
        code.load(pdesc, *slot);
    }
    code.insn(Insn::Method(
        if interface_call {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        },
        interface.to_owned(),
        name.to_owned(),
        called.to_owned(),
        interface_call,
    ));
    let result = result_of(descriptor).to_owned();
    // The interface's erased result is cast to the member's (`T` as `String`).
    if result != result_of(called) {
        if let Some(internal) = result.strip_prefix('L').and_then(|r| r.strip_suffix(';')) {
            code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
        } else if result.starts_with('[') {
            code.insn(Insn::Type(op::CHECKCAST, result.clone()));
        }
    }
    code.return_value(&result);
    let end = code.new_label();
    code.mark(end);
    let result_annotations = if result.starts_with('L') || result.starts_with('[') {
        nullability(ret).map(annotation).into_iter().collect()
    } else {
        Vec::new()
    };
    Ok(method(
        op::ACC_PUBLIC,
        name,
        descriptor.to_owned(),
        code,
        end,
        result_annotations,
        if parameter_annotations.iter().any(|a| !a.is_empty()) {
            parameter_annotations
        } else {
            Vec::new()
        },
    ))
}

/// The metadata of a member that a class delegation forwards: its parameters and result as the
/// interface declares them, flagged as a delegation member.
fn delegated_member_signature(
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
        parameters,
        return_type: code::metadata_class(ret)?,
        return_nullable: code::is_marked_nullable(ret),
        return_type_parameter: code::type_parameter_reference(class_scope, scope, ret),
        return_arguments: code::type_argument_refs(class_scope, scope, ret)?,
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
fn stdlib_member(origin: Origin, owner: &Owner) -> bool {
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
fn class_mapper_lite(id: &kt_front::names::ClassId) -> String {
    let name = id.internal_name();
    class_mapper_lite_table(&name).unwrap_or_else(|| format!("L{name};"))
}

fn class_mapper_lite_table(name: &str) -> Option<String> {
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
fn anonymous_class_type(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if id.relative.rsplit('$').next().is_some_and(|last| last.chars().all(|c| c.is_ascii_digit())) && id.relative.contains('$'))
}

/// A local class of a function does not map back to its JVM name either: a property of that type
/// writes its field descriptor (derived from kotlinc output, probe `rec`: `val next: Node?` has the
/// field descriptor `LRecKt$f$Node;`).
fn local_class_type(ty: &Type, facades: &Module<'_>) -> bool {
    matches!(ty, Type::Class { id, .. } if facades.is_declared_local(&id.internal_name()))
}

/// The `kotlin.jvm.internal.markers` interface a class directly implementing a mutable Kotlin collection interface
/// carries instead of `KMappedMarker` (derived from kotlinc output, probe `15u42a6b3baab`: `Cursor : MutableIterator`).
fn mutable_marker(supertypes: &[Type]) -> Option<&'static str> {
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
