//! `@JvmField` applicability for the properties of an interface's companion.

use kt_parse::ast::PropertyDeclaration;

use super::Checker;
use crate::names::ClassId;
use crate::symbols::{ClassKind, ClassSymbol, Modality, PropertySymbol, Visibility};

/// Kotlin: compiler/fir/checkers/checkers.jvm/src/org/jetbrains/kotlin/fir/analysis/jvm/checkers/declaration/FirJvmFieldApplicabilityChecker.kt:FirJvmFieldApplicabilityChecker.check
/// (the `NOT_PUBLIC_VAL_WITH_JVMFIELD` branch, reported when `isInsideCompanionObjectOfInterface`, and
/// `isInterfaceCompanionWithPublicJvmFieldProperties`: every property of the companion must be
/// `public final val` with `@JvmField`, `processAllDeclaredCallables`). Upstream reports the message on the
/// `@JvmField` annotation of each such property; the `PRIVATE` branch (`jvmField has no effect on a private
/// property`) comes before the companion branch in upstream's `when`, so a private one gets that message.
/// Derived from kotlinc 2.4.21 output too: probes `b`, `c`, `f`, `i`, `j`, `k` (rejected), `a`, `e`, `g`,
/// `h`, `l` (accepted), probe `d` (`private`).
const NOT_PUBLIC: &str = "jvmField could be applied only if all interface companion properties are 'public final val' with '@JvmField' annotation";
const PRIVATE: &str = "jvmField has no effect on a private property";

/// Whether the property has a backing field: upstream's `hasBackingField`, which is false for a delegate and for
/// a property with a getter and no initializer.
fn has_backing_field(declaration: &PropertyDeclaration) -> bool {
    declaration.delegate.is_none()
        && (declaration.initializer.is_some() || declaration.getter.is_none())
}

/// Whether the property is a `@JvmField` one with a backing field (upstream's `hasJvmFieldAnnotation` on the
/// backing field).
fn has_jvm_field(property: &PropertySymbol<'_>) -> bool {
    property.is_jvm_field && property.declaration.is_some_and(has_backing_field)
}

impl<'a> Checker<'_, 'a> {
    /// Reports the `@JvmField` properties of a companion object whose outer declaration is an interface (or an
    /// annotation class, which upstream treats the same way) when not every property of that companion is a
    /// public final `val` with `@JvmField`.
    pub(super) fn check_interface_companion_jvm_fields(
        &mut self,
        id: &ClassId,
        class: &ClassSymbol<'a>,
    ) -> Result<(), String> {
        if class.kind != ClassKind::Companion {
            return Ok(());
        }
        let Some((outer, _)) = id.relative.rsplit_once('.') else {
            return Ok(());
        };
        let outer = ClassId::new(id.package.clone(), outer);
        let Some(outer) = self.session.class(&outer)? else {
            return Ok(());
        };
        if !matches!(outer.kind, ClassKind::Interface | ClassKind::Annotation) {
            return Ok(());
        }
        let all_public_jvm_fields = class.properties.iter().all(|property| {
            has_jvm_field(property)
                && property.visibility == Visibility::Public
                && !property.is_var
                && property.modality == Modality::Final
        });
        for property in &class.properties {
            if !has_jvm_field(property) {
                continue;
            }
            let Some(declaration) = property.declaration else {
                continue;
            };
            let line = declaration
                .modifiers
                .annotations
                .iter()
                .find(|annotation| annotation.simple_name() == Some("JvmField"))
                .map_or(declaration.line, |annotation| annotation.line);
            if matches!(
                property.visibility,
                Visibility::Private | Visibility::PrivateToThis
            ) {
                self.error(line, PRIVATE);
            } else if !all_public_jvm_fields {
                self.error(line, NOT_PUBLIC);
            }
        }
        Ok(())
    }
}
