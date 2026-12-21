use super::*;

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
pub(super) fn abstract_mutable_list_int_bridges(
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
pub(super) fn abstract_list_bridges(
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
pub(super) fn collection_stub_members(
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
pub(super) fn stub_names(symbol: &FunctionSymbol<'_>) -> Vec<String> {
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
pub(super) fn to_array_stub(
    class: &str,
    name: &str,
    descriptor: &str,
    param_names: &[String],
) -> MethodNode {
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
pub(super) fn throwing_stub(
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
pub(super) fn invoke_overrides_function_type(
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
pub(super) fn delegated_function_invoke(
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
        receiver_outer_arguments: Vec::new(),
        parameters: meta_params,
        return_type: code::metadata_class(ret)?,
        return_nullable: code::is_marked_nullable(ret),
        return_type_parameter: code::type_parameter_reference(class_scope, class_scope, ret),
        return_arguments: code::type_argument_refs(class_scope, class_scope, ret)?,
        parameter_outer_arguments: params
            .iter()
            .map(|ty| code::outer_type_argument_refs(class_scope, class_scope, ty))
            .collect::<Result<_, String>>()?,
        return_outer_arguments: code::outer_type_argument_refs(class_scope, class_scope, ret)?,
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
pub(super) fn constructor_overload_methods(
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
pub(super) fn enum_marker_constructor(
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
pub(super) fn enum_constructor_arguments_are_lowered(args: &[kt_front::fir::Argument<'_>]) -> bool {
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

#[allow(clippy::too_many_arguments)]
/// The owner of a delegated member's call on the delegate field, and whether it is an interface call.
/// A delegate expression of a class type (`: Catalog by BookList(..)`) gets `invokevirtual` on that
/// class, as kotlinc writes it; an interface-typed delegate keeps `invokeinterface` on the interface.
// Kotlin: derived from kotlinc output (sweep e12, `Shelf.class`: `BookList.getSize` with `invokevirtual`)
pub(super) fn delegation_call_owner(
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
pub(super) fn delegation_members(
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
                    receiver_outer_arguments: Vec::new(),
                    delegate_method: None,
                    type_parameter_offset: 0,
                    type_parameters: Vec::new(),
                    enum_constructor: false,
                    enhanced: false,
                    order: 0,
                    declared: u32::MAX,
                    has_field: false,
                    receiver: None,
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
                    outer_arguments: code::outer_type_argument_refs(class_scope, class_scope, ty)?,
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
pub(super) fn insert_non_declared_function(
    signatures: &mut Vec<FunctionSignature>,
    sig: FunctionSignature,
) {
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
pub(super) fn substituted_function<'a>(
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
pub(super) fn delegated_member(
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
pub(super) fn star_collection_parameter<'a>(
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

pub(super) fn member_generic_signature(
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
pub(super) fn collection_stub_generic_signature(
    member: &kt_front::symbols::FunctionSymbol<'_>,
    descriptor: &str,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<Option<String>, String> {
    let generic_params = member.name == "addAll";
    member_generic_signature_in(member, descriptor, class_scope, facades, generic_params)
}

pub(super) fn member_generic_signature_in(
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
pub(super) fn member_type_scope(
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
pub(super) fn delegated_accessor(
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
pub(super) fn delegated_forwarder(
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
