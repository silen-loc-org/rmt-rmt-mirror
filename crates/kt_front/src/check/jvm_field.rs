//! `@JvmField` applicability: upstream `FirJvmFieldApplicabilityChecker` on every `@JvmField` property with a
//! backing field (members of classes, objects and companions, primary constructor properties, top-level
//! properties and members of anonymous objects).

use std::rc::Rc;

use kt_parse::ast::Modifiers;

use super::Checker;
use crate::names::ClassId;
use crate::symbols::{ClassKind, ClassSymbol, Modality, PropertySymbol, Visibility};
use crate::types::Type;

// The messages: `JvmFieldApplicabilityProblem` (`core/compiler.common.jvm/src/org/jetbrains/kotlin/JvmFieldApplicabilityProblem.kt`
// at the pinned commit). kotlinc 2.4.21 renders the first letter lowercased and a final period; rmt keeps the text without it.
const DELEGATE: &str = "jvmField cannot be applied to delegated property";
const NOT_FINAL: &str = "jvmField can only be applied to final property";
const PRIVATE: &str = "jvmField has no effect on a private property";
const CUSTOM_ACCESSOR: &str = "jvmField cannot be applied to a property with a custom accessor";
const OVERRIDES: &str =
    "jvmField cannot be applied to a property that overrides some other property";
const LATEINIT: &str = "jvmField cannot be applied to lateinit property";
const CONST: &str = "jvmField cannot be applied to const property";
const NOT_PUBLIC: &str = "jvmField could be applied only if all interface companion properties are 'public final val' with '@JvmField' annotation";
const TOP_LEVEL_MULTIFILE: &str =
    "jvmField cannot be applied to top level property of a file annotated with JvmMultifileClass";
const RETURN_VALUE_CLASS: &str = "jvmField cannot be applied to a property of a value class type";

/// The declaration a `@JvmField` property is checked in: upstream reads its `containingClassSymbol`.
///
/// `PROPERTY_WITH_EXPLICIT_FIELD` and `ANNOTATION` are not reached: rmt does not parse `field = ...` backing
/// fields, and an annotation class's property has no backing field (kotlinc reports an annotation-target error
/// instead, probes `p`, `s`, `s2`).
#[derive(Clone, Copy)]
pub(super) struct JvmFieldOwner<'p, 'a> {
    /// The containing class is final (upstream's `containingClassSymbol?.isFinal`). False for a top-level property
    /// and for an anonymous object, whose `override` property is refused as `NOT_FINAL` (probe `w2`).
    pub container_final: bool,
    /// The owner is an interface or an annotation class: its properties have no backing field.
    pub interface_like: bool,
    /// The owner is a companion of an interface or an annotation class (`isInsideCompanionObjectOfInterface`).
    pub companion_of_interface: bool,
    /// A top-level property.
    pub top_level: bool,
    /// A top-level property of a file annotated `@JvmMultifileClass`.
    pub multifile: bool,
    /// The properties of a companion, for `isInterfaceCompanionWithPublicJvmFieldProperties`; `None` otherwise.
    pub companion_properties: Option<&'p [Rc<PropertySymbol<'a>>]>,
}

/// The modifiers of a property: a declaration's, or a primary constructor parameter's.
fn modifiers_of<'a>(property: &PropertySymbol<'a>) -> Option<&'a Modifiers> {
    property
        .declaration
        .map(|declaration| &declaration.modifiers)
        .or(property
            .constructor_parameter
            .map(|parameter| &parameter.modifiers))
}

/// The line of the `@JvmField` annotation (upstream reports on it), or `fallback`.
fn jvm_field_line(property: &PropertySymbol<'_>) -> u32 {
    let fallback = property
        .declaration
        .map(|declaration| declaration.line)
        .or(property
            .constructor_parameter
            .map(|parameter| parameter.line))
        .unwrap_or(0);
    modifiers_of(property)
        .and_then(|modifiers| {
            modifiers
                .annotations
                .iter()
                .find(|annotation| annotation.simple_name() == Some("JvmField"))
        })
        .map_or(fallback, |annotation| annotation.line)
}

/// Upstream's `backingField` exists: a delegate has one, and a property has one when it has an initializer, or
/// has no getter and is not abstract, in a class (interfaces and annotation classes have none).
fn has_backing_field(property: &PropertySymbol<'_>, interface_like: bool) -> bool {
    match property.declaration {
        None => !interface_like,
        Some(declaration) => {
            declaration.delegate.is_some()
                || (!interface_like
                    && (declaration.initializer.is_some()
                        || (declaration.getter.is_none()
                            && !declaration.modifiers.has("abstract"))))
        }
    }
}

/// `isInterfaceCompanionWithPublicJvmFieldProperties`: every property is a public final `val` with `@JvmField`.
fn companion_properties_are_public_jvm_fields(properties: &[Rc<PropertySymbol<'_>>]) -> bool {
    properties.iter().all(|property| {
        property.is_jvm_field
            && has_backing_field(property, false)
            && property.visibility == Visibility::Public
            && !property.is_var
            && property.modality == Modality::Final
    })
}

impl<'a> Checker<'_, 'a> {
    /// Reports every `@JvmField` property of a class (members, primary constructor properties, companion)
    /// that upstream's checker refuses. Called from `check_class`.
    pub(super) fn check_class_jvm_fields(
        &mut self,
        id: &ClassId,
        class: &ClassSymbol<'a>,
    ) -> Result<(), String> {
        let outer_kind = match id.relative.rsplit_once('.') {
            Some((outer, _)) if class.kind == ClassKind::Companion => self
                .session
                .class(&ClassId::new(id.package.clone(), outer))?
                .map(|outer| outer.kind),
            _ => None,
        };
        let owner = JvmFieldOwner {
            container_final: class.modality == Modality::Final,
            interface_like: matches!(class.kind, ClassKind::Interface | ClassKind::Annotation),
            companion_of_interface: matches!(
                outer_kind,
                Some(ClassKind::Interface | ClassKind::Annotation)
            ),
            top_level: false,
            multifile: false,
            companion_properties: Some(&class.properties),
        };
        self.check_jvm_fields(owner, &class.properties)
    }

    /// Reports the `@JvmField` properties among `properties` that upstream's checker refuses, each on its
    /// `@JvmField` annotation.
    pub(super) fn check_jvm_fields(
        &mut self,
        owner: JvmFieldOwner<'_, 'a>,
        properties: &[Rc<PropertySymbol<'a>>],
    ) -> Result<(), String> {
        for property in properties {
            if !property.is_jvm_field {
                continue;
            }
            if let Some(problem) = self.jvm_field_problem(property, &owner)? {
                self.error(jvm_field_line(property), problem);
            }
        }
        Ok(())
    }

    /// Upstream's `when` in `FirJvmFieldApplicabilityChecker.check`, in its order.
    fn jvm_field_problem(
        &mut self,
        property: &PropertySymbol<'a>,
        owner: &JvmFieldOwner<'_, 'a>,
    ) -> Result<Option<&'static str>, String> {
        let declaration = property.declaration;
        if declaration.is_some_and(|declaration| declaration.delegate.is_some()) {
            return Ok(Some(DELEGATE));
        }
        if !has_backing_field(property, owner.interface_like) {
            return Ok(None);
        }
        let overridable = property.visibility != Visibility::Private
            && property.modality != Modality::Final
            && !owner.container_final;
        if overridable {
            return Ok(Some(NOT_FINAL));
        }
        if matches!(
            property.visibility,
            Visibility::Private | Visibility::PrivateToThis
        ) {
            return Ok(Some(PRIVATE));
        }
        // A `private set` or a `get()` in the source is a custom accessor too (probes `v1`, `w4`).
        if declaration
            .is_some_and(|declaration| declaration.getter.is_some() || declaration.setter.is_some())
        {
            return Ok(Some(CUSTOM_ACCESSOR));
        }
        if modifiers_of(property).is_some_and(|modifiers| modifiers.has("override")) {
            return Ok(Some(OVERRIDES));
        }
        if property.is_lateinit {
            return Ok(Some(LATEINIT));
        }
        if property.is_const {
            return Ok(Some(CONST));
        }
        if owner.companion_of_interface {
            return Ok((!companion_properties_are_public_jvm_fields(
                owner.companion_properties.unwrap_or(&[]),
            ))
            .then_some(NOT_PUBLIC));
        }
        if owner.top_level && owner.multifile {
            return Ok(Some(TOP_LEVEL_MULTIFILE));
        }
        if let Type::Class { id, .. } = &property.ty
            && self.session.class(id)?.is_some_and(|class| class.is_value)
        {
            return Ok(Some(RETURN_VALUE_CLASS));
        }
        Ok(None)
    }

    /// The owner of a top-level property of the current file.
    pub(super) fn top_level_jvm_field_owner<'p>(&self) -> JvmFieldOwner<'p, 'a> {
        let multifile = self.session.module.files[self.file]
            .file
            .annotations
            .iter()
            .any(|annotation| annotation.simple_name() == Some("JvmMultifileClass"));
        JvmFieldOwner {
            container_final: false,
            interface_like: false,
            companion_of_interface: false,
            top_level: true,
            multifile,
            companion_properties: None,
        }
    }

    /// The owner of a member of an anonymous object: its class is not final (probe `w2`).
    pub(super) fn anonymous_jvm_field_owner<'p>() -> JvmFieldOwner<'p, 'a> {
        JvmFieldOwner {
            container_final: false,
            interface_like: false,
            companion_of_interface: false,
            top_level: false,
            multifile: false,
            companion_properties: None,
        }
    }
}
