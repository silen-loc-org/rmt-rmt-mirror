//! Top-level `Map` delegates (row 15r44a1a7a3): `by map` (`val m: Int by mapOf("m" to 4)`, a `var` by a
//! `MutableMap`) and `by` a top-level property that holds a map (`val port: Int by config`).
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

/// Where a top-level `Map` delegate's map is read from.
pub(super) enum MapHolder {
    /// `by map`: the property's own `name$delegate` field holds the map.
    Field,
    /// `by config`: the map is the referenced top-level property's field, `config`.
    Property(String),
}

impl MapHolder {
    /// The static field the accessors and `<clinit>` read the map from.
    fn field(&self, name: &str) -> String {
        match self {
            MapHolder::Field => format!("{name}$delegate"),
            MapHolder::Property(property) => property.clone(),
        }
    }
}

/// The map holder of a top-level `Map` delegate. A `by` a top-level property of this file that is a plain property
/// (no receiver, no custom getter, no delegate, not `const`) reads that property's field. Any other expression is
/// the `Field` holder: `<clinit>` stores its value in `name$delegate`.
pub(super) fn map_holder(
    property: &CheckedProperty<'_>,
    properties: &[CheckedProperty<'_>],
) -> Result<MapHolder, String> {
    let Some(kt_front::fir::Expr::GetProperty {
        property: PropertyTarget::Property(target),
        dispatch: None,
        extension: None,
        ..
    }) = property.delegate.as_ref()
    else {
        return Ok(MapHolder::Field);
    };
    let plain = properties.iter().find(|candidate| {
        Rc::ptr_eq(&candidate.symbol, target)
            && candidate.symbol.receiver.is_none()
            && candidate.getter.is_none()
            && candidate.delegate.is_none()
            && !code::is_const_property(&candidate.symbol)
    });
    match plain {
        Some(_) => Ok(MapHolder::Property(target.name.clone())),
        None => Err(format!(
            "{}: a top-level `Map` delegate of a property that is not a plain property of this file is not lowered yet (row 15r44a1a7a3b)",
            property.symbol.name
        )),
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
    holder: &MapHolder,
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
    holder: &MapHolder,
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

/// The private `getX$delegate()` of a top-level property delegated to a map property: `getstatic config; areturn`,
/// on the delegate's line (probe `pm2`, `getPort$delegate`: `line 2: 0`). Only a `by` a property has one.
pub(super) fn map_property_delegate(
    facade: &str,
    property: &CheckedProperty<'_>,
    holder: &MapHolder,
) -> Result<MethodNode, String> {
    let Some(delegate) = property.delegate.as_ref() else {
        return Err(format!(
            "{}: a map delegate without its expression",
            property.symbol.name
        ));
    };
    let field = holder.field(&property.symbol.name);
    let mut code = Code::default();
    code.owner = facade.to_owned();
    let start = code.new_label();
    code.mark(start);
    code.line(delegate.line());
    load_map(&mut code, facade, &field);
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
