use super::*;

/// The class of the default methods of an interface: `Iface$DefaultImpls`.
pub(super) fn default_impls_id(interface: &kt_front::names::ClassId) -> kt_front::names::ClassId {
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
pub(super) fn default_impls_signature<'a>(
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

pub(super) fn default_impls_signature_substituted<'a>(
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
pub(super) fn inherited_defaults<'a>(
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
pub(super) fn inherited_line(checked: &CheckedClass<'_>) -> u32 {
    checked.start_line
}

pub(super) fn substituted_default_signature(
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
pub(super) fn result_of(descriptor: &str) -> &str {
    &descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
}

/// Whether the last parameter is a `vararg`: such a method has `ACC_VARARGS`, including the
/// synthetic `$DefaultImpls`, `access$...$jd` and inherited bridge methods of an interface default.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/FunctionCodegen.kt:calculateMethodFlags
// (`ACC_VARARGS` only when the last parameter is the `vararg`; checked against kotlinc on `$DefaultImpls`, the bridges and `access$...$jd`).
pub(super) fn last_is_vararg(params: &[kt_front::symbols::ValueParam]) -> bool {
    params
        .last()
        .is_some_and(|parameter| parameter.vararg_element.is_some())
}

/// `public static R access$name$jd(Iface $this, params...)` in the interface: calls the default
/// method of the interface with the parameters, which `$DefaultImpls` calls.
pub(super) fn default_access_bridge(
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
pub(super) fn default_impls_method(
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
pub(super) fn inherited_default_bridge(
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

pub(super) fn interface_supertypes(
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

/// The `Signature` of a field or a getter of a property type that is generic, or a type parameter.
pub(super) fn generic_property_signature(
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
pub(super) fn parameter_generic_signature(
    ty: &Type,
    facades: &Module<'_>,
) -> Result<Option<String>, String> {
    parameter_generic_signature_in(ty, &[], facades)
}

pub(super) fn parameter_generic_signature_in(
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
pub(super) fn generic_needed(ty: &Type, scope: &[(kt_front::types::TypeParamId, String)]) -> bool {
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
pub(super) fn metadata_type_parameters(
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
pub(super) fn has_nothing_out(ty: &Type, facades: &Module<'_>) -> bool {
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

pub(super) fn supertype_signature(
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
    // A superclass that is an inner class named with its outer type's arguments is generic too (`Outer<String>.In`,
    // probe `sup`).
    let generic_superclass = supertypes.iter().find(|ty| {
        matches!(ty, Type::Class { id, args, .. }
            if !facades.is_interface(&id.internal_name())
                && id.internal_name() != "kotlin/Any"
                && (!args.is_empty() || !ty.outer_args().is_empty()))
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
pub(super) fn inherited_default_forwarders<'a>(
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
pub(super) fn function_type_invoke_bridge(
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
pub(super) fn collect_type_params(ty: &Type, out: &mut Vec<kt_front::types::TypeParamId>) {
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
/// The class whose `this` an anonymous object captures: the enclosing class, or the owner of the property
/// whose initializer the object is in. An object in a function's `this` is refused.
fn captured_this_class(checked: &CheckedClass<'_>, name: &str) -> Result<String, String> {
    match checked.enclosing.as_ref().map(|e| &e.owner) {
        Some(Owner::Class(class)) => Ok(class.internal_name()),
        None if checked.property_owner.is_some() => Ok(checked
            .property_owner
            .as_ref()
            .map(|class| class.internal_name())
            .unwrap_or_default()),
        _ => Err(format!(
            "{name}: an anonymous object that uses the `this` of a function is not lowered yet"
        )),
    }
}

/// The generic form of a captured `this` of the class `outer` (`LBox<TT;>;`), when the class has type
/// parameters.
fn this_generic_signature(outer: &str, facades: &Module<'_>) -> Option<String> {
    let scope = facades.class_type_scope(outer);
    (!scope.is_empty()).then(|| {
        let arguments: String = scope.iter().map(|(_, name)| format!("T{name};")).collect();
        format!("L{outer}<{arguments}>;")
    })
}

pub(super) fn anonymous_class<'a>(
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
        Some(ty) => match code::metadata_outer(facades, ty)? {
            Some(outer) => Some((
                outer,
                code::outer_argument_refs(&enclosing_scope, &enclosing_scope, ty)?,
            )),
            None => None,
        },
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
                    outer_this: false,
                });
                continue;
            }
            if let Capture::This = capture {
                // A `this` that only the constructor reads (the initializers of `val cur = head`) is a constructor
                // parameter `$receiver` with no `this$0` field (derived from kotlinc output, probe r6:
                // `Stack$iter$1.<init>(LStack;)V` reads `$receiver` for `access$getHead$p` and stores nothing).
                let outer = captured_this_class(checked, &name)?;
                captured_values.push(AnonymousParameter {
                    field: None,
                    parameter: "$receiver".to_owned(),
                    descriptor: format!("L{outer};"),
                    local: None,
                    generic: this_generic_signature(&outer, facades),
                    receiver: None,
                    outer_this: true,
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
                outer_this: false,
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
                let outer = captured_this_class(checked, &name)?;
                let descriptor = format!("L{outer};");
                fields.outer = Some((outer, "this$0".to_owned(), descriptor.clone()));
                ("this$0".to_owned(), "$receiver".to_owned(), descriptor)
            }
        };
        // The `this` of a generic class is the class with its own type parameters
        // (`BiDiLensSpec<TIN;TOUT;>`).
        let this_generic = match capture {
            Capture::This => this_generic_signature(&descriptor[1..descriptor.len() - 1], facades),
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
            outer_this: matches!(capture, Capture::This),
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
            outer_this: false,
        });
    }
    // The body properties with an initializer are fields, set by the constructor after the superclass
    // call, as a named class's are. kotlinc lists declared property fields before synthetic captures.
    let mut property_fields = Vec::new();
    let mut property_signatures = Vec::new();
    for initialized in &checked.property_initializers {
        // A delegate is lowered as a class's: a `name$delegate` field, read by the getter. A `lazy` one has a `Lazy`
        // field; a user class's `val` has its own type, and the object's `$$delegatedProperties` lists it. A `var`
        // of a user class, and `Map` and `Delegates` delegates, are not lowered yet.
        let delegated = initialized.delegate.is_some();
        let lazy_delegate = initialized.delegate.as_ref().is_some_and(
            |delegate| matches!(delegate, Expr::Call { function, .. } if function.name == "lazy"),
        );
        let user_delegate = initialized
            .delegate_accessors
            .as_ref()
            .is_some_and(|accessors| !accessors.interface && !accessors.map);
        if delegated && !lazy_delegate && !(user_delegate && !initialized.symbol.is_var) {
            return Err(format!(
                "{}: a delegated property of an anonymous object is not lowered yet (only `lazy` and a user class's `val`)",
                initialized.symbol.name
            ));
        }
        // The field of the delegate: `Lazy` for `lazy`, else the delegate's own type (`delegate_field_descriptor`).
        let delegate_field = match initialized.delegate.as_ref() {
            Some(delegate) if user_delegate => Some(delegate_field_descriptor(
                &checked.property_initializers,
                &initialized.symbol.name,
                delegate,
            )?),
            Some(_) => Some(LAZY.to_owned()),
            None => None,
        };
        // A property without an initializer is a computed one: it has no field, and its getter is written.
        // Without a getter it is not written (not lowered). A delegated property has its field, the delegate.
        let computed = initialized.initializer.is_none() && !delegated;
        if computed && initialized.getter.is_none() {
            // Without an initializer and a getter the property has a backing field, which an init block sets
            // (`private var cur: Int` then `init { cur = 4 }`, probe p8). Writing no field there makes the
            // constructor's `putfield` fail at run time (`NoSuchFieldError`), so it is refused (child row).
            return Err(format!(
                "{}: a property without an initializer in an anonymous object is not lowered yet",
                initialized.symbol.name
            ));
        }
        let property = &initialized.symbol;
        // A `@JvmField` property of an anonymous object is a field with no accessors: `protected` stays protected,
        // `internal` is public (derived from kotlinc output, probes `q1`, `c1`). Other visibilities are refused.
        let jvm_field = code::is_jvm_field(property);
        if jvm_field
            && !matches!(
                property.visibility,
                Visibility::Public | Visibility::Protected | Visibility::Internal
            )
        {
            return Err(format!(
                "{}: a `@JvmField` property of an anonymous object that is private is not lowered yet",
                property.name
            ));
        }
        let descriptor = code::descriptor(&property.ty)?;
        if computed && property.is_var {
            return Err(format!(
                "{}: a `var` with a computed getter in an anonymous object is not lowered yet (row 15u39h2)",
                property.name
            ));
        }
        if let Some(field_descriptor) = &delegate_field {
            // Derived from kotlinc output (probe `pa1`): `private final kotlin.Lazy v$delegate`, no annotation.
            property_fields.push(FieldNode {
                access: op::ACC_PRIVATE | op::ACC_FINAL,
                name: format!("{}$delegate", property.name),
                descriptor: field_descriptor.clone(),
                signature: None,
                constant: None::<Constant>,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            });
        } else if !computed {
            property_fields.push(FieldNode {
                access: match (jvm_field, property.is_var) {
                    (true, true) if property.visibility == Visibility::Protected => {
                        op::ACC_PROTECTED
                    }
                    (true, true) => op::ACC_PUBLIC,
                    (true, false) if property.visibility == Visibility::Protected => {
                        op::ACC_PROTECTED | op::ACC_FINAL
                    }
                    (true, false) => op::ACC_PUBLIC | op::ACC_FINAL,
                    (false, true) => op::ACC_PRIVATE,
                    (false, false) => op::ACC_PRIVATE | op::ACC_FINAL,
                },
                name: property.name.clone(),
                descriptor: descriptor.clone(),
                signature: generic_property_signature(&property.ty, &enclosing_scope, facades)?,
                constant: None::<Constant>,
                visible_annotations: Vec::new(),
                invisible_annotations: if jvm_field {
                    vec![crate::facade::annotation("Lkotlin/jvm/JvmField;")]
                } else {
                    Vec::new()
                },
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
            receiver_outer_arguments: Vec::new(),
            delegate_method: None,
            type_parameter_offset: 0,
            type_parameters: Vec::new(),
            enum_constructor: false,
            declared: property
                .declaration
                .map_or(initialized.line, |declaration| declaration.line),
            order: property
                .declaration
                .map_or(0, |declaration| declaration.order),
            has_field: !computed,
            receiver: None,
            field_name: delegated.then(|| format!("{}$delegate", property.name)),
            explicit_accessor_flags: false,
            setter_flags: 0,
            setter_parameter: None,
            // A written getter is not the default: its flags are that and its visibility (as a named class's).
            getter_flags: if computed || delegated {
                0x40 | (visibility_bits(property.visibility) << 1)
                    | if overriding { OPEN_BITS } else { 0 }
            } else {
                0
            },
            arguments: code::type_argument_refs(&enclosing_scope, &[], &property.ty)?,
            outer_arguments: code::outer_type_argument_refs(&enclosing_scope, &[], &property.ty)?,
            type_parameter: code::type_parameter_reference(&enclosing_scope, &[], &property.ty),
            // An anonymous class's type does not map back to its descriptor, which is written, and so is
            // a descriptor the class id does not map to (`field_descriptor_written`).
            // Kotlin: compiler/fir/fir2ir/jvm-backend/src/org/jetbrains/kotlin/fir/backend/jvm/FirJvmSerializerExtension.kt:requiresPropertySignature
            field_descriptor: if let Some(field_descriptor) = &delegate_field {
                Some(field_descriptor.clone())
            } else {
                (!computed
                    && (anonymous_class_type(&property.ty)
                        || field_descriptor_written(&property.ty, &descriptor)))
                .then(|| descriptor.clone())
            },
            // A `val` with a literal initializer sets `HAS_CONSTANT` (as a named class's does, `has_constant_initializer`).
            // A delegated property sets `IS_DELEGATED` (`1 << 15`) with its visibility, as a named class's does.
            flags: (if delegated {
                512 | (visibility_bits(property.visibility) << 1)
                    | (1 << 15)
                    | if overriding { OPEN_BITS } else { 0 }
            } else if private {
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
            // A private delegated property has its getter (it calls the delegate), which its metadata names.
            getter_name: if private && !delegated {
                String::new()
            } else {
                crate::mangle::getter_name(&property.name, &property.ty)
            },
            getter_descriptor: if private && !delegated {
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
        // A `@JvmField` property has no accessors: its metadata names none, writes its accessor flags (public `6`)
        // and `hasAnnotations` in its flags, and the `JvmField` backing annotation (derived from kotlinc output, probe
        // `q1`, as `class/lower.rs` writes a named class's).
        if jvm_field && let Some(signature) = property_signatures.last_mut() {
            signature.explicit_accessor_flags = true;
            signature.getter_flags = visibility_bits(property.visibility) << 1;
            if property.is_var {
                signature.setter_flags = visibility_bits(property.visibility) << 1;
            }
            // The visibility bits of the flags are `6` public, `4` protected, `0` internal, over `512` (probe `c1`).
            signature.flags =
                ((signature.flags | 512) & !6) | (visibility_bits(property.visibility) << 1) | 1;
            signature.backing_field_annotations =
                vec![kt_metadata::MetaAnnotation::new("kotlin/jvm/JvmField")];
            signature.getter_name = String::new();
            signature.getter_descriptor = String::new();
            signature.setter_name = String::new();
            signature.setter_descriptor = String::new();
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
    // A user class's delegate lists its property in `$$delegatedProperties`, the object's first field, built by its
    // `<clinit>` after the other methods (as a class's, `class/lower.rs`; derived from kotlinc output, probe `pa3`).
    let user_delegates = !user_delegate_entries(&checked.property_initializers)?.is_empty();
    if user_delegates {
        property_fields.insert(
            0,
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
        // A `@JvmField` property has no getter or setter method (derived from kotlinc output, probe `q1`).
        // A delegated property's getter is written even when it is private (it calls the delegate's `getValue`).
        let delegated = initialized.delegate.is_some();
        if (initialized.symbol.visibility == Visibility::Private && !delegated)
            || (initialized.initializer.is_none() && initialized.getter.is_none() && !delegated)
            || code::is_jvm_field(&initialized.symbol)
        {
            continue;
        }
        let property = &initialized.symbol;
        let descriptor = code::descriptor(&property.ty)?;
        let getter = crate::mangle::getter_name(&property.name, &property.ty);
        let line = property.declaration.map_or(initialized.line, |d| d.line);
        // A computed getter is written from its expression, reading the captured values through the object's fields.
        let computed = initialized.initializer.is_none() && !delegated;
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
        let mut method = if let Some(accessors) = initialized
            .delegate_accessors
            .as_ref()
            .filter(|_| delegated)
        {
            // A user class's delegate: `this.x$delegate.getValue(this, $$delegatedProperties[index])` (as a class's getter).
            let (get, _) = accessor_descriptors(accessors, &property.name, &descriptor)?;
            let delegate_field = match initialized.delegate.as_ref() {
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
                &getter,
                &descriptor,
                (&delegate_field, &get),
                &delegate_read_field(checked, &property.name),
                user_delegate_index(checked, &property.name),
                false,
                None,
            )
        } else if delegated {
            // The platform check of a `lazy` whose initializer's value is a Java call's result (as a class's getter).
            let platform = initialized
                .delegate
                .as_ref()
                .and_then(lazy_platform_text)
                .filter(|_| !code::is_nullable(&property.ty));
            delegated_getter(
                &name,
                line,
                property,
                &getter,
                &getter_type,
                platform.as_deref(),
                false,
            )?
        } else {
            getter_method(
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
            )?
        };
        if !delegated {
            method.invisible_annotations.clear();
        }
        method.signature = generic_property_signature(&property.ty, &enclosing_scope, facades)?
            .map(|signature| format!("(){signature}"));
        methods.push(method);
        // A non-private `var` has its `setX` after its getter, as a named class's (`class.rs:setter_method`).
        if property.is_var {
            let mut setter = setter_method(
                &name,
                code::default_setter_line(property, line),
                property,
                &descriptor,
                facades,
            );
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
        superclass_outer
            .as_ref()
            .map(|(outer, arguments)| (outer.as_str(), arguments.as_slice())),
        // A superclass that is a local class of a function is written as a plain local name (probe `openobj`).
        facades.is_declared_local(&superclass),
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
                // A `@JvmField` field keeps its `JvmField` annotation (derived from kotlinc output, probe `q1`).
                field
                    .invisible_annotations
                    .retain(|annotation| annotation.descriptor == "Lkotlin/jvm/JvmField;");
                field
            })
            .collect()
    };
    if user_delegates {
        methods.push(delegated_refs_initializer(
            &name,
            &class_delegated_refs(checked)?,
        ));
    }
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

/// The synthetic constructor that takes the parameters with a mask of the defaulted ones and a
/// `DefaultConstructorMarker`: each defaulted parameter whose bit is set gets its default, then the
/// constructor with all parameters is called.
/// `public C() { this(0/null..., (1<<n)-1, null); }` when all primary constructor params have defaults.
pub(super) fn zero_arg_default_constructor(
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

pub(super) fn inherited_bridge_signature<'a>(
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
