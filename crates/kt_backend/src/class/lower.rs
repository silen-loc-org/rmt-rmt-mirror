use super::*;

pub(super) fn index_id(index: usize) -> u32 {
    u32::try_from(index).expect("a constructor has fewer parameters than u32::MAX")
}

/// The class file of a source class, as a tree. `facades` names the facade of every source file.
/// The `this$0` fields that lead from an inner class to each class enclosing it, the outermost last
/// (`Outer$In$Deeper`: `Outer$In.this$0` of `Deeper`, then `Outer.this$0` of `In`). Empty for a class
/// that is not inner, or whose outer class is not inner (row 15u20d).
pub(super) fn outer_chain(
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
            || (symbol.visibility == Visibility::Local && facades.is_declared_local(&name))
            || !matches!(
                symbol.kind,
                ClassKind::Class | ClassKind::Object | ClassKind::Companion
            ))
    {
        return Err(format!(
            "class {name}: delegated properties are lowered only in classes and objects yet"
        ));
    }
    // A `Delegates` property of a companion is lowered as `observable`, `vetoable` or `notNull` of a reference or
    // primitive type (rows 15r44a1a2c2, 15r44a1a2c4, 15r44a1a2c9 for `private`, 15r44a1a2d2a1 for `notNull`).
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
    if symbol.kind == ClassKind::Annotation {
        return annotation_class(checked, source_file, facades, module);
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
        // constructor parameter or a supertype is not written yet, row 15u38u3).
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
        let custom_getter = property.declaration.is_some_and(|declaration| {
            declaration
                .getter
                .as_ref()
                .is_some_and(|getter| getter.body.is_some())
        });
        let getter_expression = checked.property_initializers.iter().any(|initialized| {
            initialized.symbol.name == property.name && initialized.getter.is_some()
        });
        // A member extension property is lowered as a computed property: its getter takes the receiver and it has no field
        // (row 15u37l2a). Its getter is always written, so one without a getter is still refused.
        let receiver_getter = property.receiver.is_some()
            && getter_expression
            && checked.property_initializers.iter().all(|initialized| {
                initialized.symbol.name != property.name || initialized.initializer.is_none()
            });
        if (property.receiver.is_some() && !receiver_getter)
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
        // A member extension property's receiver and own type parameters are in scope of its types (`member_extension.rs`).
        check_member_extension(property)?;
        let property_scope = member_extension_scope(property, &class_scope);
        let receiver_descriptor = property
            .receiver
            .as_ref()
            .map(code::descriptor)
            .transpose()?
            .unwrap_or_default();
        let invisible = nullability(&property.ty)
            .map(annotation)
            .into_iter()
            .collect();
        // A property with a getter expression and no initializer has no backing field. A delegated
        // property's field holds its delegate, `name$delegate`, which is a `Lazy`.
        let delegate = delegate_of(checked, &property.name);
        // A delegate that is another property of the class (`by data`) has no field of its own: the property's
        // getter and setter read that property's field (row 15r44a1a3a). An object's and a private one are not lowered yet.
        let holder = holder_of(checked, &property.name);
        // An `override` or `open` property has the open modality in its flags.
        let overriding = overrides(property) || property.modality == Modality::Open;
        // A user-delegated property of any visibility is lowered (fixtures `delegprop15r44a1a6`, `deleg15r44a1a6a`):
        // an `internal` one's accessors carry the module suffix, a `protected` one's are protected, an `override` one's are open.
        let delegate_field = delegate
            .map(|delegate| {
                delegate_field_descriptor(&checked.property_initializers, &property.name, delegate)
            })
            .transpose()?;
        let own_delegate_field = if holder.is_some() {
            None
        } else {
            delegate_field.clone()
        };
        let is_abstract = property.modality == Modality::Abstract;
        // A `lateinit` property always has its field, public for a non-private one (fixture `lateinit15r19m`).
        let has_field = !is_abstract
            && (property.is_lateinit
                || (delegate.is_some() && holder.is_none())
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
            // A `@JvmField` property's field is public, with its `kotlin/jvm/JvmField` annotation before the
            // nullability one (derived from kotlinc output, probes `a`, `b`, `c`: `public final int id` with
            // `RuntimeInvisibleAnnotations: kotlin.jvm.JvmField`, `public static final String x` with `JvmField` then `NotNull`).
            let jvm_field = code::is_jvm_field(property);
            // A `protected` `@JvmField` field stays protected (derived from kotlinc output, probe `p1`: `protected final int p`).
            let visibility_access = if jvm_field {
                if property.visibility == Visibility::Protected {
                    op::ACC_PROTECTED
                } else {
                    op::ACC_PUBLIC
                }
            } else if (is_const || property.is_lateinit)
                && property.visibility != Visibility::Private
            {
                op::ACC_PUBLIC
            } else {
                op::ACC_PRIVATE
            };
            let annotations = if jvm_field {
                std::iter::once(annotation("Lkotlin/jvm/JvmField;"))
                    .chain(annotations)
                    .collect()
            } else {
                annotations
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
        let setter_mangled = if code::setter_module_mangled(property) {
            format!(
                "{}${}",
                crate::code::setter_name(&property.name),
                facades.module_suffix()
            )
        } else {
            crate::code::setter_name(&property.name)
        };
        property_signatures.push(PropertySignature {
            // A member extension property's own type parameters follow the class's (probe `pn`, kotlinc output).
            type_parameter_offset: class_scope.len() as u32,
            type_parameters: member_extension_type_parameters(
                property,
                &class_scope,
                &property_scope,
                facades,
            )?,
            enum_constructor: false,
            declared: property
                .declaration
                .map_or(0, |declaration| declaration.line),
            order: property
                .declaration
                .map_or(0, |declaration| declaration.order),
            has_field,
            receiver: member_extension_receiver(property, &class_scope, &property_scope)?,
            // The outer type's arguments of an extension receiver that is an inner class of a generic class (derived
            // from kotlinc output, probe `proprecv` of row 15u20j1e1: `outer_type` `Outer<String>`).
            receiver_outer_arguments: match &property.receiver {
                Some(receiver) => {
                    code::outer_type_argument_refs(&class_scope, &property_scope, receiver)?
                }
                None => Vec::new(),
            },
            field_name: own_delegate_field
                .as_ref()
                .map(|_| format!("{}$delegate", property.name)),
            // A holder's delegate has no field: its synthetic `getX$delegate(C)` is written instead (row 15r44a1a3a).
            delegate_method: holder.as_ref().map(|_| {
                (
                    format!("{getter}$delegate"),
                    format!("(L{name};)Ljava/lang/Object;"),
                )
            }),
            // A `private set` of a wider property is not the default setter: its flags are the not-default
            // bit and the setter's visibility, and its `value` parameter is written (kotlinc
            // `DescriptorSerializer.propertyProto`: `accessorFlags != defaultAccessorFlags`, `!setter.isDefault`).
            // A delegate's setter is not the default: its flags are the not-default bit and its visibility, and
            // its `<set-?>` parameter is written (kotlinc, fixture `delegprop15r44a1a`).
            // A `@PublishedApi` property writes its accessors' flags as `0` (derived from kotlinc output, fixture `publishedapi15u37i9`).
            // A `@JvmField` property writes its accessors' flags even when they are `0` (derived from kotlinc output, probes `p9`, `p10`).
            explicit_accessor_flags: code::property_published_api(property)
                || code::is_jvm_field(property),
            // A `private set` of a delegated `var` writes its setter's visibility, not the property's (derived from
            // kotlinc output, probes `v4`, `v11`, `v20`: setter flags `0x42` for `private set`; row 15r44a1a2d2a1a).
            setter_flags: if user_delegate(checked, &property.name).is_some() && property.is_var {
                0x40 | (visibility_bits(
                    code::setter_visibility(property).unwrap_or(property.visibility),
                ) << 1)
                    | if overriding { OPEN_BITS } else { 0 }
            } else if code::is_jvm_field(property) && property.is_var {
                // A `@JvmField` property has no setter: its default accessor flags are its visibility (`6`, public).
                visibility_bits(property.visibility) << 1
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
            getter_flags: if code::has_custom_getter(property) || delegate.is_some() {
                0x40 | (visibility_bits(property.visibility) << 1)
                    | if overriding { OPEN_BITS } else { 0 }
            } else if code::is_jvm_field(property) {
                // A `@JvmField` property has no getter: its default accessor flags are its visibility (`6`, public),
                // written as kotlinc does (derived from kotlinc output, probes `a`-`c`: `8\u0006` in the property).
                visibility_bits(property.visibility) << 1
            } else {
                0
            },
            type_parameter: code::type_parameter_reference(
                &class_scope,
                &property_scope,
                &property.ty,
            ),
            arguments: code::type_argument_refs(&class_scope, &property_scope, &property.ty)?,
            outer_arguments: code::outer_type_argument_refs(
                &class_scope,
                &property_scope,
                &property.ty,
            )?,
            // The field's descriptor is written when the class id does not map to it (a type parameter,
            // a nullable primitive, an `Array`) or for an anonymous class (`field_descriptor_written`).
            field_descriptor: own_delegate_field.clone().or_else(|| {
                (has_field
                    && (field_descriptor_written(&property.ty, &descriptor)
                        || (anonymous_class_type(&property.ty)
                            || local_class_type(&property.ty, facades))))
                .then(|| descriptor.clone())
            }),
            // A `var` sets the `IS_VAR` flag. A `val` with a literal initializer sets `HAS_CONSTANT`,
            // which the default flags (`518`) carry too. A `const val` sets `IS_CONST | HAS_CONSTANT`.
            // An abstract property keeps its visibility (`protected abstract val`: `548`, probe `p2`).
            // An abstract `var` sets `IS_VAR` and `HAS_SETTER` too (derived from kotlinc output, fixture `absval15h246a`:
            // `1830` = `512 | 6 | 32 | 256 | 1024` for a public `abstract var`; `550` without `IS_VAR` and `HAS_SETTER`).
            flags: if is_abstract {
                512 | (visibility_bits(property.visibility) << 1)
                    | ABSTRACT_BITS
                    | if property.is_var {
                        IS_VAR_BIT | HAS_SETTER_BIT
                    } else {
                        0
                    }
            } else if is_const {
                (visibility_bits(property.visibility) << 1) | 512 | (1 << 11) | HAS_CONSTANT_BIT
            } else {
                (if delegate.is_some() {
                    // A user-delegated property keeps its visibility with `isDelegated`: `518` public, `516` protected,
                    // `514` private, `512` internal (derived from kotlinc output, fixtures `delegprop15r44a1a6`, `deleg15r44a1a6a`).
                    let base = 512 | (visibility_bits(property.visibility) << 1) | (1 << 15);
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
            alias: code::type_alias_ref(&class_scope, &property_scope, &property.ty)?,
            extension: property.ty.is_extension_function(),
            flexible: code::flexible_type_ref(&class_scope, &property_scope, &property.ty)?,
            // A `@JvmField` property's field carries the annotation in its metadata (derived from kotlinc output,
            // probes `a`-`c`: field 34 `kotlin/jvm/JvmField`).
            backing_field_annotations: if code::is_jvm_field(property) {
                vec![kt_metadata::MetaAnnotation::new("kotlin/jvm/JvmField")]
            } else {
                Vec::new()
            },
            jvm_flags: 0,
            // A private property's getter is in the metadata only when it has a body (kotlinc, fixture `privget15r19k`).
            // A `@JvmField` property has no accessors, so its metadata names none (derived from kotlinc output, probes `a`-`c`).
            getter_name: if (private
                && !code::has_custom_getter(property)
                && !user_delegate(checked, &property.name).is_some()
                && delegate.is_none())
                || is_const
                || code::is_jvm_field(property)
            {
                String::new()
            } else {
                getter.clone()
            },
            getter_descriptor: format!("({receiver_descriptor}){getter_type}"),
            // A `var` has a setter, unless it is private (then its field is written directly).
            setter_name: if property.is_var
                && !code::is_jvm_field(property)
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
                && !code::is_jvm_field(property)
                && (!private
                    || code::has_custom_setter(property)
                    || user_delegate(checked, &property.name).is_some())
                && (!code::private_setter(property)
                    || code::has_custom_setter(property)
                    || user_delegate(checked, &property.name).is_some())
            {
                // The setter takes the field's type; a getter without a field keeps its own type. A member extension
                // property's setter takes its receiver first, as its getter does (`getter_descriptor`).
                format!(
                    "({receiver_descriptor}{})V",
                    if has_field { &descriptor } else { &getter_type }
                )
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
        // A `@JvmField` property's flags carry `hasAnnotations` (bit 0) over the default `518`, which a default flags
        // value of `0` stands for (kotlinc, derived from probes `a`-`c`: `519`, and `1799` for a `var`).
        if code::is_jvm_field(property)
            && let Some(signature) = property_signatures.last_mut()
        {
            signature.flags = (if signature.flags == 0 {
                518
            } else {
                signature.flags
            }) | 1;
        }
        // A private property has no getter method, unless it has a custom getter: then the getter is written,
        // private (fixture `privget15r19k`).
        // A user-delegated private property has its getter (it calls `getValue`), as kotlinc writes it.
        if (property.visibility != Visibility::Private
            || code::has_custom_getter(property)
            || delegate.is_some())
            && !is_const
            && !code::is_jvm_field(property)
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
    // A public primary constructor with a value class parameter is private, with a synthetic public constructor
    // that takes a `DefaultConstructorMarker` (see `mangle::constructor_marked`). A constructor declared private
    // keeps its plain descriptor, with no marker constructor (derived from kotlinc output, probe row 15u40j1:
    // `E(V, int)` private has `d2` `<init>(II)V` and its `$default` calls it).
    let mangled_constructor = symbol.kind == ClassKind::Class
        && symbol.constructors[0].visibility != Visibility::Private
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
            symbol.constructors[0].visibility == Visibility::Private,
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
    // The synthetic `getX$delegate` of a delegate that is another property's field, written after its setter.
    let mut holder_accessors: Vec<(String, MethodNode)> = Vec::new();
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
                Some(delegate) => delegate_field_descriptor(
                    &checked.property_initializers,
                    &property.name,
                    delegate,
                )?,
                None => return Err(format!("{}: a delegate is missing", property.name)),
            };
            delegated_map_getter(
                &name,
                line,
                property,
                getter,
                descriptor,
                &delegate_field,
                &delegate_read_field(checked, &property.name),
                user_delegate_index(checked, &property.name),
                object,
                None,
            )?
        } else if user_delegate(checked, &property.name).is_some_and(|a| a.interface) {
            let delegate_field = match delegate_of(checked, &property.name) {
                Some(delegate) => delegate_field_descriptor(
                    &checked.property_initializers,
                    &property.name,
                    delegate,
                )?,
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
                Some(delegate) => delegate_field_descriptor(
                    &checked.property_initializers,
                    &property.name,
                    delegate,
                )?,
                None => return Err(format!("{}: a delegate is missing", property.name)),
            };
            delegated_user_getter(
                &name,
                line,
                property,
                getter,
                descriptor,
                (&delegate_field, &get),
                &delegate_read_field(checked, &property.name),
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
                code::default_getter_line(property, line),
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
        method.signature = if property.receiver.is_some() {
            member_extension_getter_signature(property, &class_scope, descriptor, facades)?
        } else {
            generic_property_signature(&property.ty, &class_scope, facades)?
                .map(|signature| format!("(){signature}"))
        };
        property_groups.insert(property.name.clone(), groups.len());
        groups.push((
            member_key(line, property_order(checked, &property.name)),
            vec![method],
        ));
        if let Some(holder) = holder_of(checked, &property.name)
            && let Some(delegate) = delegate_of(checked, &property.name)
        {
            let holder_descriptor = delegate_field_descriptor(
                &checked.property_initializers,
                &property.name,
                delegate,
            )?;
            holder_accessors.push((
                property.name.clone(),
                delegated_holder_accessor(&name, line, getter, &holder, &holder_descriptor, object),
            ));
        }
    }
    // A private property has no setter method, unless it has a custom setter: then the setter is
    // written, private (kotlinc, fixture `privset15r19k`).
    for property in symbol.properties.iter().filter(|p| {
        let user = user_delegate(checked, &p.name).is_some();
        p.is_var
            && !code::is_jvm_field(p)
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
                        Some(delegate) => delegate_field_descriptor(
                            &checked.property_initializers,
                            &property.name,
                            delegate,
                        )?,
                        None => return Err(format!("{}: a delegate is missing", property.name)),
                    };
                    delegated_map_setter(
                        &name,
                        line,
                        property,
                        &descriptor,
                        &delegate_field,
                        &delegate_read_field(checked, &property.name),
                        user_delegate_index(checked, &property.name),
                        object,
                        None,
                    )?
                }
                Some(accessors) if accessors.interface => {
                    let delegate_field = match delegate_of(checked, &property.name) {
                        Some(delegate) => delegate_field_descriptor(
                            &checked.property_initializers,
                            &property.name,
                            delegate,
                        )?,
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
                        Some(delegate) => delegate_field_descriptor(
                            &checked.property_initializers,
                            &property.name,
                            delegate,
                        )?,
                        None => return Err(format!("{}: a delegate is missing", property.name)),
                    };
                    delegated_user_setter(
                        &name,
                        line,
                        property,
                        &descriptor,
                        &delegate_field,
                        &set,
                        &delegate_read_field(checked, &property.name),
                        user_delegate_index(checked, &property.name),
                        object,
                        None,
                    )
                }
                None => setter_method(
                    &name,
                    code::default_setter_line(property, line),
                    property,
                    &descriptor,
                    facades,
                ),
            },
        };
        // An abstract `var` has no field and no setter body: its setter is abstract, with the getter's visibility
        // (derived from kotlinc output, fixture `absval15h246a`: `public abstract void setStep(int)`, no code, no parameter name).
        if property.modality == Modality::Abstract {
            method = MethodNode {
                access: abstract_accessor_visibility(property) | op::ACC_ABSTRACT,
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
                visible_parameter_annotations: Vec::new(),
                annotable_parameters: None,
                // The `<set-?>` parameter of a non-null reference is `@NotNull` as in the concrete setter (derived from
                // kotlinc output, fixture `absval15h246a`: `RuntimeInvisibleParameterAnnotations` of `setLabel(String)`).
                invisible_parameter_annotations: method.invisible_parameter_annotations.clone(),
                code: None,
            };
        }
        method.signature = if property.receiver.is_some() {
            member_extension_setter_signature(property, &class_scope, &descriptor, facades)?
        } else {
            generic_property_signature(&property.ty, &class_scope, facades)?
                .map(|signature| format!("({signature})V"))
        };
        match property_groups.get(&property.name) {
            Some(&index) => groups[index].1.push(method),
            None => groups.push((
                member_key(line, property_order(checked, &property.name)),
                vec![method],
            )),
        }
    }
    for (property, accessor) in holder_accessors {
        if let Some(&index) = property_groups.get(&property) {
            groups[index].1.push(accessor);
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
        let outer_generic = outer_name
            .as_deref()
            .is_some_and(|outer| !facades.class_type_scope(outer).is_empty());
        // A parameter whose type is written with type arguments (`Outer<String>.In`, `List<String>`, `T`) gives the
        // constructor a `Signature` too (derived from kotlinc output, probe `pr1`: `(LOuter<Ljava/lang/String;>.In;)V`).
        let generic_parameters = secondary
            .symbol
            .params
            .iter()
            .any(|parameter| generic_needed(&parameter.ty, &class_scope));
        if outer_generic || generic_parameters {
            if outer_generic
                && secondary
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
                // A constructor without a body: the stub returns on the delegation's closing line too. With a body, on
                // the body's closing brace (derived from kotlinc output, probe `s1`: `line 11: 22` of the `$default`).
                match &secondary.body {
                    None => secondary.delegation_end_line,
                    Some(kt_front::fir::Expr::Block { end_line, .. }) => *end_line,
                    Some(body) => body.line(),
                },
                &sec_params,
                &secondary.defaults,
                facades,
                outer_name.as_deref(),
                secondary.symbol.visibility == Visibility::Private,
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
            &class_delegated_refs(checked)?,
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
            let delegates = class_delegated_refs(checked)?;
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
    // A local class whose superclass is another local class of its function: the superclass is a plain local
    // name in the metadata (`P2Kt$g$O`, derived from kotlinc output, probe `p2`; row 15h258b).
    let superclass_local = facades.local_superclass(&name).is_some();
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
        Some(ty) => match code::metadata_outer(facades, ty)? {
            Some(outer) => Some((
                outer,
                code::outer_argument_refs(&outer_scope, &class_scope, ty)?,
            )),
            None => None,
        },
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
    // An object's member local of `Delegates.observable`/`vetoable` is lowered with its array (row 15u35a1baaa); a user
    // class or `Map` delegate there is still refused, and so is any member local with a companion (not lowered yet).
    let local_user = checked.local_delegates.iter().any(|local| local.user);
    // A member's `Delegates.observable`/`vetoable` local is lowered with a companion too (row 15u35a1baaaa, probe `pc2`).
    let refused_local = checked
        .local_delegates
        .iter()
        .any(|local| local.user && !local.interface);
    if refused_local && (!companion_field_init.is_empty() || object) {
        return Err(format!(
            "class {name}: a member's local user delegate in an object or with a companion is not lowered yet (row 15u35a2bb)"
        ));
    }
    // With a companion, the array is built first in the outer class's `<clinit>`, before the companion
    // instance (derived from kotlinc output, probe `classcompdeleg15u41e`): one static initializer.
    let companion_delegates = if companion_field_init.is_empty() {
        Vec::new()
    } else {
        class_delegated_refs(checked)?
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
                &companion_delegates,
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
                .runtime_annotations
                .iter()
                .map(|class| kt_metadata::MetaAnnotation::new(class)),
        )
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
        superclass_outer
            .as_ref()
            .map(|(outer, arguments)| (outer.as_str(), arguments.as_slice())),
        superclass_local,
        &interface_metadata,
        interfaces_before_superclass,
        Some(&ConstructorSignature {
            jvm_name: None,
            parameters: value_parameters,
            // A parameter of an inner class of a generic class is written with its outer type's arguments (row 15u20j1d).
            parameter_outer_arguments: parameters
                .iter()
                .map(|parameter| match &parameter.vararg_element {
                    Some(_) => Ok(Vec::new()),
                    None => {
                        code::outer_type_argument_refs(&class_scope, &class_scope, &parameter.ty)
                    }
                })
                .collect::<Result<_, String>>()?,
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
        // A member function's local class names its class (`C` for `C.fn`, probe `member`, row 15u37d4).
        let outer = match &enclosing.owner {
            kt_front::symbols::Owner::Class(id) => id.internal_name(),
            _ => facades.facade_of(file).to_owned(),
        };
        Some((
            outer,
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
            access: crate::local_class_access(symbol.modality),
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
    // A source annotation class with the default `RUNTIME` retention is a visible annotation without values
    // (derived from kotlinc output, fixture `annot15h254c`: `RuntimeVisibleAnnotations` `Mark()`).
    visible_annotations.extend(
        checked
            .runtime_annotations
            .iter()
            .map(|class| annotation(&format!("L{class};"))),
    );
    visible_annotations.push(metadata_annotation(CLASS_KIND, d1, d2));
    // The synthetic marker constructor of a sealed class (or of a class with a value class parameter)
    // is the class's last method, after the inherited default forwarders and the bridges: kotlinc adds
    // it when it lowers the class's private constructor access, after the other methods (derived from
    // kotlinc output, fixture `r15u37m_sealed_ctor`: `describe()` bridge, then `Shape(DefaultConstructorMarker)`).
    // A value class parameter's marker constructor is written before the class's static initializer, which
    // the accessors of other classes go before (`add_members`): kotlinc writes `<init>(II, marker)`, then
    // `access$...`, then `<clinit>` (derived from kotlinc output, probe 15u40j5: `F`, `E`; fixtures
    // `access15r15b`, `privctor15g6fd`, `jvm15g9f`, `abbrev15g8x` have the marker before `access$` and `<clinit>`).
    match sealed_marker {
        Some(marker) if mangled_constructor => {
            match methods.iter().position(|method| method.name == "<clinit>") {
                Some(at) => methods.insert(at, marker),
                None => methods.push(marker),
            }
        }
        sealed_marker => methods.extend(sealed_marker),
    }
    // kotlinc writes no nullability annotations in a local class (derived from kotlinc output, probes
    // `lc1`, `k2`, `props`: no `@NotNull` on a getter, a method or a field of it).
    if facades.is_declared_local(&name) {
        for method in &mut methods {
            method.invisible_annotations.clear();
            method.invisible_parameter_annotations.clear();
        }
        // A `@JvmField` field keeps its annotation (derived from kotlinc output, probe `p6`: `RuntimeInvisibleAnnotations`
        // `kotlin.jvm.JvmField` on both fields of a local class).
        for field in &mut fields {
            field
                .invisible_annotations
                .retain(|annotation| annotation.descriptor == "Lkotlin/jvm/JvmField;");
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
