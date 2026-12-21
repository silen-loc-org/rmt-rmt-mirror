use super::*;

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
pub(super) fn unboxed_value(ty: &kt_front::types::Type) -> bool {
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
pub(super) fn signature_type_end(bytes: &[u8], mut index: usize) -> Option<usize> {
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
pub(super) fn mentions_nothing_argument(ty: &kt_front::types::Type) -> bool {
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
pub(super) fn unboxed_result(ty: &kt_front::types::Type) -> bool {
    matches!(ty, kt_front::types::Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Result")
}

/// A parameter, receiver or return type of a signature: a non-null `Result` is its `Object`.
pub(super) fn top_level_signature<'a>(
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

pub(super) fn generic_signature<'a>(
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
pub(super) fn generic_type(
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
pub(super) fn erases_type_parameter(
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
pub(super) fn type_parameter_name(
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
pub(super) fn mentioned_class_params(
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

pub(super) fn type_parameter_names<'a>(symbol: &FunctionSymbol<'a>) -> Result<Vec<String>, String> {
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

/// The names of a property's own type parameters with their ids, the scope that its types refer to them
/// by (`<T>` of `val <T> List<T>.middle`).
pub(super) fn property_scope<'a>(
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
pub(super) fn property_type_parameter_names<'a>(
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
pub(super) fn is_any_bound(bound: &kt_front::types::Type) -> bool {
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
pub(super) fn is_default_any_bound(bound: &kt_front::types::Type) -> bool {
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
            // A local of a local takes the owner of the enclosing local (a member's class, or the file's facade).
            let owner = match instance {
                Some(class) => class.to_owned(),
                None => fields
                    .local_owner
                    .clone()
                    .unwrap_or_else(|| facades.get(*file).cloned().unwrap_or_default()),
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
            // The class is the member's, or, for a local of a local, the class the enclosing local takes as its
            // `this$0` (derived from kotlinc output: probe `p1`, `run$outer$inner(LC;I)I` after `run$outer(LC;I)I`).
            // In a top-level function there is no class.
            let enclosing_this = instance
                .map(str::to_owned)
                .or_else(|| fields.local_this.clone());
            if captures.iter().any(|capture| match capture {
                Capture::Local { .. } => false,
                Capture::This => enclosing_this.is_none(),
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
                local_this: enclosing_this,
                type_params: enclosing_params,
                ..Fields::default()
            };
            // Registered before its body is lowered, so that a call of the local inside its own
            // body (a recursive local function) finds the method.
            facades.register_local(key, &owner, &name, captures.clone());
            facades.register_local_capture_names(
                key,
                capture_parameter_names(captures, &function.body.locals),
            );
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
            let (method, mut produced, _) = lowered?;
            // The local functions of this local come first: kotlinc lifts a local after the locals it declares
            // (derived from kotlinc output: probe `p4`, `run$outer$inner(I)I` before `run$outer(LC;I)I`). Its
            // produced methods start with those of its nested locals, `local_method_count` of them.
            let nested = local_method_count(body).min(produced.len());
            let rest = produced.split_off(nested);
            local_methods.extend(produced);
            // kotlinc writes the local functions before the body's lambdas, and their lambdas after.
            local_methods.push(method);
            local_lambdas.extend(rest);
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
    code.value_member_lambda_base = fields
        .value_underlying
        .as_ref()
        .map(|_| code::method_name(symbol).replace('-', "_"));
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
        code.inline_method = true;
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
                code.join_sink_non_null = !code::is_nullable(&symbol.return_type);
                // A Java generic call returned as its non-null value class is read by the return (row 15u40c3d).
                let outer_java_use = code.java_value_use;
                if code::java_value_return_use(expression, return_descriptor) {
                    code.java_value_use = Some((
                        std::ptr::from_ref::<kt_front::fir::Expr<'_>>(expression) as usize,
                        code::JavaValueUse::NonNull,
                    ));
                }
                let lowered =
                    code::expression_returning(&mut code, facades, expression, return_descriptor);
                code.java_value_use = outer_java_use;
                code.join_sink_non_null = false;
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
            // A platform join (an `if` or `when` of platform branches) given to a non-null return is checked as a local
            // is (`check_join_value`).
            if pushed.starts_with('L')
                && return_descriptor.starts_with('L')
                && !checked_before_cast
                && !code::is_nullable(&symbol.return_type)
                && code::is_platform_join(expression)
            {
                code::check_join_value(&mut code);
            }
            // A body that never returns (`= error(..)`) ends with its `athrow`: no return follows.
            if code::is_nothing(&expression.ty()) {
                // A call of a function returning `Nothing` ends with kotlinc's exception (or its own `athrow`), not a
                // return (`nothing_call_end`).
                code::nothing_call_end(&mut code, expression, &pushed);
            } else if checked_before_cast {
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
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/PopBackwardPropagationTransformer.kt:transform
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
            } else if pushed.starts_with('L')
                && matches!(return_descriptor, "I" | "J" | "F" | "D")
                && (code::is_erased_property(expression) || code::is_erased_call(expression))
            {
                // An erased value of a type parameter read as a primitive result (`= W(3).v` of a `W<Int>`):
                // `checkcast Number; intValue; ireturn`, as a `val` of that type is read (row 15u38u5f, the
                // inner class of row 15u38u5 too). The erasure is the bound's when the parameter has one
                // (`T : Comparable<T>` erases to `Comparable`, row 15u37l2m: `getBest(..)Ljava/lang/Comparable;`
                // then `checkcast Number; intValue; ireturn`, derived from kotlinc output, probe `pt`).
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
    // A top-level function's are noted for its facade, which writes them before its lambdas (row 15u35a5a).
    let owner = match (instance, symbol.origin) {
        (Some(class), _) => Some(class),
        (None, Origin::Source { file }) => Some(facades.facade_of(file)),
        _ => None,
    };
    if let Some(class) = owner {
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
        let flags = any_member_flags(&symbol.name, &descriptor);
        // A `getValue` is must-use only as an override of a library member, which `library_return_status` reads. An
        // override of a source interface's `getValue` keeps its `operator` and has no must-use bit (derived from kotlinc
        // output, probe `popr3`: `override operator fun getValue(Any?, KProperty<*>): Int` of `interface I` is `0x116`).
        const MUST_USE_BIT: i32 = 1 << 16;
        if symbol.name == "getValue" && fields.library_return_status == 0 {
            flags & !MUST_USE_BIT
        } else {
            flags
        }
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
        receiver_outer_arguments: match &symbol.receiver {
            Some(receiver) => {
                code::outer_type_argument_refs(&fields.type_params, &scope, receiver)?
            }
            None => Vec::new(),
        },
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
        // A `vararg` is not written with its outer arguments yet: its scan refuses it (row 15u20j1a).
        parameter_outer_arguments: symbol
            .params
            .iter()
            .map(|value| match &value.vararg_element {
                Some(_) => Ok(Vec::new()),
                None => code::outer_type_argument_refs(&fields.type_params, &scope, &value.ty),
            })
            .collect::<Result<_, String>>()?,
        return_outer_arguments: code::outer_type_argument_refs(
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

/// The methods a local function's body lowers to, its nested locals' included: one per local, the nested
/// ones of each local before it (`lower_function` writes them in this order).
fn local_method_count(body: &kt_front::fir::Body<'_>) -> usize {
    let Some(Expr::Block { statements, .. }) = &body.body else {
        return 0;
    };
    statements
        .iter()
        .map(|statement| match statement {
            Statement::Function { function, body, .. }
                if matches!(function.owner, Owner::Local(_)) =>
            {
                1 + local_method_count(body)
            }
            _ => 0,
        })
        .sum()
}
