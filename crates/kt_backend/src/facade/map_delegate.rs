//! Top-level `Map` delegates (row 15r44a1a7a3): `by map` (`val m: Int by mapOf("m" to 4)`, a `var` by a
//! `MutableMap`) and `by` a top-level property that holds a map (`val port: Int by config`). The holder of a
//! `by` a property also serves a user delegate (`by st`, row 15r44a1a7a2, `class.rs`).
//!
//! Derived from kotlinc output (probes `pm1` to `pm4`, `target/probe-15r44a1a7a3`; no upstream rule read): a `by map`
//! delegate is a `private static final Map m$delegate` field, stored in `<clinit>` after `$$delegatedProperties`.
//! A `by` a property has no field: `private static Object getPort$delegate()` returns the property's own field
//! (`getstatic config; areturn`), the accessors read that field directly, and `<clinit>` evaluates the property
//! read in declaration order and pops it. The accessors are the class's `getOrImplicitDefaultNullable` and
//! `Map.put` (`class::map_getter_body`, `class::map_setter_body`), with the map loaded by `getstatic`.

use super::*;

use kt_front::fir::PropertyTarget;

/// The descriptor of the map a `Map` delegate holds, and of the field it is read from.
pub(super) const MAP: &str = "Ljava/util/Map;";

/// Where a top-level delegate's value is read from: its own `name$delegate` field, or the field of the top-level
/// property it is `by`.
pub(super) enum DelegateHolder {
    /// `by map`, `by Plain()`: the property's own `name$delegate` field holds the delegate.
    Field,
    /// `by config`, `by st`: the delegate is the referenced top-level property's field, `config`, `st`.
    Property(String),
}

impl DelegateHolder {
    /// The static field the accessors and `<clinit>` read the delegate from.
    pub(super) fn field(&self, name: &str) -> String {
        match self {
            DelegateHolder::Field => format!("{name}$delegate"),
            DelegateHolder::Property(property) => property.clone(),
        }
    }
}

/// The top-level property a `by` expression names (`by config`): its name and whether it is a plain property of this
/// file (no receiver, no custom getter, no delegate, not `const`). `None` for any other delegate expression.
fn named_property(
    property: &CheckedProperty<'_>,
    properties: &[CheckedProperty<'_>],
) -> Option<(String, bool)> {
    let Some(kt_front::fir::Expr::GetProperty {
        property: PropertyTarget::Property(target),
        dispatch: None,
        extension: None,
        ..
    }) = property.delegate.as_ref()
    else {
        return None;
    };
    let plain = properties.iter().any(|candidate| {
        Rc::ptr_eq(&candidate.symbol, target)
            && candidate.symbol.receiver.is_none()
            && candidate.getter.is_none()
            && candidate.delegate.is_none()
            && !code::is_const_property(&candidate.symbol)
    });
    Some((target.name.clone(), plain))
}

/// The holder of a top-level `Map` delegate. A `by` a top-level property of this file that is a plain property
/// reads that property's field; any other expression is the `Field` holder: `<clinit>` stores its value in
/// `name$delegate`. A `by` a property that is not plain is refused.
pub(super) fn map_holder(
    property: &CheckedProperty<'_>,
    properties: &[CheckedProperty<'_>],
) -> Result<DelegateHolder, String> {
    match named_property(property, properties) {
        None => Ok(DelegateHolder::Field),
        Some((name, true)) => Ok(DelegateHolder::Property(name)),
        Some((_, false)) => Err(format!(
            "{}: a top-level `Map` delegate of a property that is not a plain property of this file is not lowered yet (row 15r44a1a7a3b)",
            property.symbol.name
        )),
    }
}

/// The holder of a top-level user delegate (`by st`, probe `pvar`): a plain top-level property of this file is read
/// through its own field, as a `Map` one is. Any other expression, or a property that is not plain, is stored in
/// `name$delegate` (as before row 15r44a1a7a2).
pub(crate) fn user_holder(
    property: &CheckedProperty<'_>,
    properties: &[CheckedProperty<'_>],
) -> DelegateHolder {
    match named_property(property, properties) {
        Some((name, true)) => DelegateHolder::Property(name),
        _ => DelegateHolder::Field,
    }
}

/// The holder of a top-level `Map` or user delegate (`map_holder`, `user_holder`); `None` for any other delegate.
pub(super) fn delegate_holder(
    property: &CheckedProperty<'_>,
    properties: &[CheckedProperty<'_>],
) -> Result<Option<DelegateHolder>, String> {
    if map_delegate(property) {
        map_holder(property, properties).map(Some)
    } else if user_delegate(property) {
        Ok(Some(user_holder(property, properties)))
    } else {
        Ok(None)
    }
}

/// The `name$delegate` field of a `by map` delegate: `private static final Map`, not null (probe `pm1`).
pub(super) fn map_field(property: &CheckedProperty<'_>) -> FieldNode {
    FieldNode {
        access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
        name: format!("{}$delegate", property.symbol.name),
        descriptor: MAP.to_owned(),
        signature: None,
        constant: None,
        visible_annotations: Vec::new(),
        invisible_annotations: vec![annotation(NOT_NULL)],
    }
}

/// `GETSTATIC facade.field : Map`, the map as the accessors load it.
fn load_map(code: &mut Code<'_>, facade: &str, field: &str) {
    code.insn(Insn::Field(
        op::GETSTATIC,
        facade.to_owned(),
        field.to_owned(),
        MAP.to_owned(),
    ));
}

/// The getter of a top-level `Map` delegate (probes `pm1`, `pm2`): the map is read through `MapsKt` with the
/// property's name, cast to the property's type.
pub(super) fn map_getter(
    facade: &str,
    property: &CheckedProperty<'_>,
    descriptor: &str,
    index: usize,
    holder: &DelegateHolder,
) -> Result<MethodNode, String> {
    let field = holder.field(&property.symbol.name);
    let mut code = Code::default();
    code.owner = facade.to_owned();
    let start = code.new_label();
    code.mark(start);
    crate::class::map_getter_body(
        &mut code,
        property.line,
        &property.symbol.name,
        descriptor,
        facade,
        index,
        |code| load_map(code, facade, &field),
    )?;
    let end = code.new_label();
    code.mark(end);
    let private = property.symbol.visibility == Visibility::Private;
    Ok(MethodNode {
        access: if private {
            op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
        } else {
            op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
        },
        name: crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: nullability(&property.symbol.ty)
            .filter(|_| !private)
            .map(annotation)
            .into_iter()
            .collect(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    })
}

/// The setter of a top-level `var` `Map` delegate (probe `pm3`, `setN` and `setS`): a non-null reference value is
/// checked as in `delegated_accessor`, then `Map.put` as in `class::map_setter_body`.
pub(super) fn map_setter(
    facade: &str,
    property: &CheckedProperty<'_>,
    descriptor: &str,
    index: usize,
    holder: &DelegateHolder,
) -> Result<MethodNode, String> {
    let field = holder.field(&property.symbol.name);
    let private = property.symbol.visibility == Visibility::Private;
    let mut code = Code::default();
    code.owner = facade.to_owned();
    let start = code.new_label();
    code.mark(start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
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
    crate::class::map_setter_body(
        &mut code,
        property.line,
        &property.symbol.name,
        descriptor,
        slot,
        facade,
        index,
        |code| load_map(code, facade, &field),
    )?;
    let end = code.new_label();
    code.mark(end);
    let annotation_class = nullability(&property.symbol.ty).filter(|_| !private);
    Ok(MethodNode {
        access: if private {
            op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
        } else {
            op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
        },
        name: crate::code::setter_name(&property.symbol.name),
        descriptor: format!("({descriptor})V"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: annotation_class
            .map(|class| vec![vec![annotation(class)]])
            .unwrap_or_default(),
        code: Some(code.finish(end)),
    })
}

/// The private `getX$delegate()` of a top-level property delegated to another top-level property: `getstatic config;
/// areturn`, on the delegate's line (probe `pm2`, `getPort$delegate`: `line 2: 0`; user delegate, probe `pvar`). `descriptor`
/// is the held property's field type (`Map`, or the user delegate's class). Only a `by` a property has one.
pub(super) fn map_property_delegate(
    facade: &str,
    property: &CheckedProperty<'_>,
    holder: &DelegateHolder,
    descriptor: &str,
) -> Result<MethodNode, String> {
    let Some(delegate) = property.delegate.as_ref() else {
        return Err(format!(
            "{}: a delegate without its expression",
            property.symbol.name
        ));
    };
    let field = holder.field(&property.symbol.name);
    let mut code = Code::default();
    code.owner = facade.to_owned();
    let start = code.new_label();
    code.mark(start);
    code.line(delegate.line());
    code.insn(Insn::Field(
        op::GETSTATIC,
        facade.to_owned(),
        field,
        descriptor.to_owned(),
    ));
    code.return_value("Ljava/lang/Object;");
    let end = code.new_label();
    code.mark(end);
    Ok(MethodNode {
        // Not `final`, unlike the accessors (derived from kotlinc output, probe `pm2`: `flags: (0x000a)`).
        access: op::ACC_PRIVATE | op::ACC_STATIC,
        name: format!(
            "{}$delegate",
            crate::mangle::getter_name(&property.symbol.name, &property.symbol.ty)
        ),
        descriptor: "()Ljava/lang/Object;".to_owned(),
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
