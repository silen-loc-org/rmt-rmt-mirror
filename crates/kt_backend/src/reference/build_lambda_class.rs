use super::*;

/// The descriptor of `invoke`: the receiver and the passed parameters, and the member's result.
pub(super) fn invoke_descriptor_of(parameters: &[(String, bool)], returned: &str) -> String {
    let parameters: String = parameters
        .iter()
        .map(|(parameter, _)| parameter.as_str())
        .collect();
    format!("({parameters}){returned}")
}

/// The `kotlin.Metadata` of a synthetic class: its kind and version, and no data.
pub(super) fn synthetic_metadata(extra_flags: i32) -> AnnotationNode {
    AnnotationNode {
        descriptor: "Lkotlin/Metadata;".to_owned(),
        values: vec![
            (
                "mv".to_owned(),
                AnnotationValue::Array(
                    METADATA_VERSION
                        .iter()
                        .map(|version| AnnotationValue::Int(*version))
                        .collect(),
                ),
            ),
            ("k".to_owned(), AnnotationValue::Int(SYNTHETIC_KIND)),
            ("xi".to_owned(), AnnotationValue::Int(extra_flags)),
        ],
    }
}

/// A lambda of a public inline function's body, as kotlinc compiles it: a class of the owner (`SB$f$1`),
/// with a final field for each captured local, a constructor that stores them, and an `invoke` with the
/// body and its bridge to the erased `FunctionN.invoke`. The value is a new instance, checked to the
/// function type's interface.
pub fn lambda_class<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    number: u32,
    ordinal: u32,
) -> Result<String, String> {
    let name = invented_name(code, lambda.local_number, &lambda.local_path).map_or_else(
        || format!("{}${}${number}", code.owner, code.function_name),
        |(name, _)| name,
    );
    build_lambda_class(code, facades, lambda, name, None, ordinal, true)
}

/// Whether the lambda's Kotlin SAM returns `kotlin.Result` (`fun interface H { fun handle(x: Int): Result<String> }`):
/// its method is mangled (`handle-IoAF18A`) and returns the underlying value (`lambda.rs`, `mangled_sam_result`).
pub(crate) fn sam_result_is_kotlin_result(lambda: &Lambda<'_>) -> bool {
    lambda.sam.as_ref().is_some_and(|(_, sam)| {
        sam.origin != kt_front::symbols::Origin::Java
            && matches!(&sam.return_type, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Result")
    })
}

/// The class of a SAM conversion of a generic `fun interface` whose result is a value class over a reference
/// (`Maker<Sku> { seed -> Sku(..) }`): kotlinc writes it as a class with `INSTANCE`, the mangled method
/// (`make-2lwTowY`) and a bridge that boxes its result (derived from kotlinc output, probe `samref15u40c5a`).
pub fn sam_value_class_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    number: u32,
    ordinal: u32,
) -> Result<String, String> {
    let name = invented_name(code, lambda.local_number, &lambda.local_path).map_or_else(
        || format!("{}${}${number}", code.owner, code.function_name),
        |(name, _)| name,
    );
    build_lambda_class(code, facades, lambda, name, None, ordinal, false)
}

/// The class of a lambda whose result is `Nothing`, which kotlinc makes a class rather than an `invokedynamic`
/// method: it is not public, and its interface is raw (no generic signature).
pub fn nothing_lambda_class<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    number: u32,
    ordinal: u32,
) -> Result<String, String> {
    let name = invented_name(code, lambda.local_number, &lambda.local_path).map_or_else(
        || format!("{}${}${number}", code.owner, code.function_name),
        |(name, _)| name,
    );
    build_lambda_class(code, facades, lambda, name, None, ordinal, false)
}

/// The name of an inline function in the names of its copies: a call that passes a defaulted argument is
/// named with `$default` (`special$$inlined$enum$default$1`), as kotlinc names it.
pub(super) fn copy_root(code: &Code<'_>, root: &str) -> String {
    if code.outermost_defaulted() {
        format!("{root}$default")
    } else {
        root.to_owned()
    }
}

/// The copy, in a call of a public inline function, of the class of a reified lambda of its owner (`Main$main$$inlined$ci$1`):
/// the class of the owner's lambda with the caller's type arguments, enclosed by the caller's method.
pub(super) fn lambda_copy<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    owner_class: &str,
    ordinal: u32,
) -> Result<String, String> {
    let (root, root_owner, root_descriptor) = code.outermost_callee();
    let prefix = code
        .initializer_copy
        .as_ref()
        .map_or(code.function_name.clone(), |(prefix, _)| prefix.clone());
    let name = facades.inlined_name(&code.owner, &prefix, &copy_root(code, &root));
    build_lambda_class(
        code,
        facades,
        lambda,
        name,
        Some((owner_class.to_owned(), (root_owner, root, root_descriptor))),
        ordinal,
        true,
    )
}

pub(super) fn build_lambda_class<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    name: String,
    copy_of: Option<(String, (String, String, String))>,
    ordinal: u32,
    public: bool,
) -> Result<String, String> {
    // A copy has the caller's types for the reified type parameters of the function in its signatures; its
    // descriptors keep the erasure of the owner's types, as kotlinc's copy does.
    let lambda_ty = match &copy_of {
        Some(_) => code::substitute_reified(&lambda.ty, &code.reified),
        None => lambda.ty.clone(),
    };
    let source_class = copy_of.as_ref().map(|(source, _)| source.clone());
    let header = copy_of.as_ref().map(|(_, header)| header.clone());
    let (parameters, ret) = function_types(&lambda.ty)?;
    let (generic_parameters_ty, generic_ret) = function_types(&lambda_ty)?;
    let interface = lambda_interface(lambda, &lambda_ty)?;
    let interface_name = interface[1..interface.len() - 1].to_owned();
    // A parameter of type `Nothing` is `java.lang.Void`, as kotlinc declares it (`invoke(Ljava/lang/Void;)`).
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mapType (derived from kotlinc output, probe `j2`)
    let descriptors = parameters
        .iter()
        .map(|ty| {
            if code::is_nothing(ty) {
                Ok("Ljava/lang/Void;".to_owned())
            } else {
                code::descriptor(ty)
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    // A class lambda's `invoke` overrides the generic `FunctionN.invoke`, so its primitive result is the
    // wrapper (`invoke(I)Integer`), and a `Unit` result is `void` (`invoke(I)V`). Derived from kotlinc
    // output (probes `k1`-`k7`, `c3`-`c5`); the upstream rule was not fetched.
    // A Kotlin SAM's method with a primitive result that is not a type parameter keeps the primitive
    // (`test-txdesME(String)Z`, derived from kotlinc output, probe `tag`), as its interface declares it.
    let sam_primitive = lambda
        .sam
        .as_ref()
        .is_some_and(|(_, sam)| !crate::lambda::returns_type_parameter(&sam.return_type));
    let return_descriptor = match &ret {
        Type::Class { id, .. } if id.internal_name() == "kotlin/Unit" => "V".to_owned(),
        _ if sam_primitive && lambda_return(&ret)?.len() == 1 => lambda_return(&ret)?,
        _ => boxed(&lambda_return(&ret)?),
    };
    let method_descriptor = format!("({}){return_descriptor}", descriptors.concat());
    let erased = lambda_erased(lambda, parameters.len())?;

    let mut captured = Vec::new();
    // The generic signatures of the captured values: the field's, and the constructor parameter's with
    // declaration-site wildcards (`Function1<-TOUT;+TNEXT;>`).
    let mut field_signatures = Vec::new();
    let mut parameter_signatures = Vec::new();
    // The captured extension receivers: their place among the captures, their key and type.
    let mut receivers: Vec<(usize, u32, Type)> = Vec::new();
    // A copy's fields and constructor have no generic signatures: kotlinc's regenerated class declares
    // them with a null signature.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:generateConstructorAndFields
    let generic_captures = public && copy_of.is_none();
    // The captured locals of the lambda parameters' lambdas that the copy takes (`inlined_captures`), which the
    // call reads in the caller's frame.
    let mut inlined_captures: Vec<kt_front::fir::LocalId> = Vec::new();
    // Their declared types, which a read of a `Ref` cell's `element` checks to (`checkcast String`).
    let mut inlined_types: Vec<(kt_front::fir::LocalId, Type)> = Vec::new();
    for capture in &lambda.captures {
        match capture {
            // A lambda parameter of the inline function being expanded is not a field of the copy, but the
            // locals that the argument's lambda captures are: the copy takes them as `$<name>$inlined`, after
            // the captures before it (derived from kotlinc output, `subscribecap15u37i`: `final synthetic
            // $online$inlined`, passed by the call as `aload_1`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:generateConstructorAndFields (derived from kotlinc output)
            Capture::Local { id, .. } if code.params.contains_key(id) => {
                if copy_of.is_some()
                    && let Some((_, argument)) = code.params.get(id).cloned()
                {
                    for inner in &argument.captures {
                        let Capture::Local {
                            id: inner_id,
                            name: inner_name,
                            ty: inner_ty,
                            shared: inner_var,
                        } = inner
                        else {
                            continue;
                        };
                        // The argument was written in the caller's scope, so its captures name the caller's
                        // params (the last frame's, which the expansion saved), not this expansion's: the ids
                        // of the two collide (`hits` and `action` are both 0 in probe `p1`, row 15h243a).
                        let caller_param = code
                            .frames
                            .last()
                            .is_some_and(|frame| frame.params.contains_key(inner_id));
                        if caller_param || captured.iter().any(|(known, _, _)| known == inner_id) {
                            continue;
                        }
                        // A `var` that the copy captures is kept in a `Ref` cell that the caller and the copy share
                        // (`$hits$inlined`, `Ref$IntRef`): the field is the cell (row 15h243a1).
                        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:generateConstructorAndFields (derived from kotlinc output, probe p1)
                        // The caller's local is not in this expansion's slots: its type is the capture's.
                        let descriptor = code::captured_descriptor(inner_ty, *inner_var)?;
                        field_signatures.push(descriptor.clone());
                        parameter_signatures.push(descriptor.clone());
                        captured.push((*inner_id, format!("${inner_name}$inlined"), descriptor));
                        inlined_captures.push(*inner_id);
                        inlined_types.push((*inner_id, inner_ty.clone()));
                    }
                }
            }
            Capture::Local {
                id, name: local, ..
            } => {
                let descriptor = code::local_descriptor(code, *id)?;
                match code.types.get(id) {
                    Some(ty) if generic_captures => {
                        field_signatures.push(code::generic_type_signature(ty, &code.type_names)?);
                        parameter_signatures.push(
                            if matches!(ty, Type::Class { args, .. } if !args.is_empty()) {
                                code::parameter_generic_descriptor(ty, &code.type_names, facades)?
                            } else {
                                code::generic_type_signature(ty, &code.type_names)?
                            },
                        );
                    }
                    _ => {
                        field_signatures.push(descriptor.clone());
                        parameter_signatures.push(descriptor.clone());
                    }
                }
                captured.push((*id, format!("${local}"), descriptor));
            }
            // The `this` of the function's class is kept in `this$0`, and passed as `$receiver`.
            Capture::This if public => {
                let class = code
                    .this_class
                    .clone()
                    .ok_or_else(|| "a lambda captures `this` in a static method".to_owned())?;
                let descriptor = format!("L{class};");
                let scope = facades.class_type_scope(&class);
                let signature = if scope.is_empty() || !generic_captures {
                    descriptor.clone()
                } else {
                    let arguments: String = scope
                        .iter()
                        .map(|(_, param)| format!("T{param};"))
                        .collect();
                    format!("L{class}<{arguments}>;")
                };
                field_signatures.push(signature.clone());
                parameter_signatures.push(signature);
                captured.push((THIS_CAPTURE, "this$0".to_owned(), descriptor));
            }
            // The extension receiver of the function is kept in `$this_<function>`, and passed as
            // `$receiver`.
            Capture::Receiver { key, ty } if public => {
                let field = crate::code::receiver_capture_name(code, *key)?;
                let descriptor = code::descriptor(ty)?;
                if !generic_captures {
                    field_signatures.push(descriptor.clone());
                    parameter_signatures.push(descriptor.clone());
                    receivers.push((captured.len(), *key, ty.clone()));
                    captured.push((RECEIVER_CAPTURE, field, descriptor));
                    continue;
                }
                field_signatures.push(code::generic_type_signature(ty, &code.type_names)?);
                parameter_signatures.push(
                    if matches!(ty, Type::Class { args, .. } if !args.is_empty()) {
                        code::parameter_generic_descriptor(ty, &code.type_names, facades)?
                    } else {
                        code::generic_type_signature(ty, &code.type_names)?
                    },
                );
                receivers.push((captured.len(), *key, ty.clone()));
                captured.push((RECEIVER_CAPTURE, field, descriptor));
            }
            _ => {
                return Err(
                    "a lambda of a public inline body captures other than locals".to_owned(),
                );
            }
        }
    }
    let captured_descriptors = captured
        .iter()
        .map(|(_, _, descriptor)| descriptor.as_str())
        .collect::<String>();
    let constructor_descriptor = format!("({captured_descriptors})V");
    let constructor_signature = format!("({})V", parameter_signatures.concat());
    // A class whose signature names a reified type parameter of the function needs it reified where it
    // is made, as its body's reified operations do.
    let signature_reifies = public
        && code.type_names.iter().any(|(id, param)| {
            facades.is_reified(*id)
                && (field_signatures
                    .iter()
                    .any(|signature| signature.contains(&format!("T{param};")))
                    || code::generic_type_signature(&lambda_ty, &code.type_names)
                        .is_ok_and(|signature| signature.contains(&format!("T{param};"))))
        });

    // A copy is in the source file of the inline function that holds the lambda, with that file's
    // lines and source map, as kotlinc regenerates the class it copies (`SourceFile` "BiDiMapping.kt").
    let body_file = if copy_of.is_some() {
        code.callee_file
    } else {
        code.file
    };
    let stash = facades.begin_body(body_file);
    let lowered = lower_lambda_invoke(
        code,
        facades,
        lambda,
        &name,
        copy_of.as_ref().map(|(source, _)| source.as_str()),
        &captured,
        &receivers
            .iter()
            .map(|(at, key, _)| (*key, captured[*at].1.clone(), captured[*at].2.clone()))
            .collect::<Vec<_>>(),
        &inlined_types,
        &descriptors,
        &parameters,
        &return_descriptor,
        &method_descriptor,
        &generic_parameters_ty,
        &generic_ret,
    );
    let source_name = source_class.clone().unwrap_or_else(|| name.clone());
    let smap = crate::source_map(
        facades,
        body_file,
        &source_name,
        &facades.file_name(body_file),
        facades.line_count(body_file),
    );
    facades.end_body(body_file, stash);
    let (mut invoke, mut methods, reified, reified_enum) = lowered?;
    // A Kotlin SAM whose result is `kotlin.Result` has a mangled method whose signature keeps the generic parameters
    // and erases the result to `Object` (`(LEvent<LPayload;>;)Ljava/lang/Object;`, sweep `d40`); with no generic
    // parameter it has none (probe `p3`). Derived from kotlinc output.
    if sam_result_is_kotlin_result(lambda) {
        invoke.signature = invoke.signature.take().and_then(|signature| {
            let end = signature.rfind(')')?;
            signature[..=end]
                .contains('<')
                .then(|| format!("{}Ljava/lang/Object;", &signature[..=end]))
        });
    }
    // A lambda over value classes has the mangled `invoke` of the underlying values (`invoke-0_IN3yc`),
    // which its bridge unboxes the arguments for and boxes the result of.
    // A Java SAM's parameter is a platform type (`Flexible`); its lower bound is the value class (derived from kotlinc
    // output, probe `target/probe-15u35g2bcaba`: `compare-3l-vTnI`).
    let plain_parameters: Vec<Type> = parameters
        .iter()
        .map(|ty| match ty {
            // A platform type is nullable for the mangling (`LTag?;`, probe `target/probe-15u35g2bcaba`).
            Type::Flexible(lower, _) => {
                let mut plain = lower.as_ref().clone();
                if let Type::Class { nullable, .. } = &mut plain {
                    *nullable = true;
                }
                plain
            }
            other => other.clone(),
        })
        .collect();
    let mangled = crate::mangle::suffix(plain_parameters.iter(), &ret);
    let value = mangled.is_some();
    if let Some(suffix) = &mangled {
        // A SAM conversion's method is the SAM's name, mangled (`make-2lwTowY`, row 15u40c5a). A SAM whose own
        // name is mangled already (`test-txdesME`, row 15u40e1b1) keeps it, and needs no bridge when its
        // erasure is the method's (kotlinc writes one method there).
        let sam_mangled = lambda_method(lambda).ends_with(&format!("-{suffix}"));
        invoke.name = if sam_mangled && lambda.sam.is_some() {
            lambda_method(lambda)
        } else {
            format!("{}-{suffix}", lambda_method(lambda))
        };
        invoke.signature = None;
        let same_method = lambda.sam.is_some() && sam_mangled && erased == method_descriptor;
        let unboxed: Vec<Option<String>> = plain_parameters
            .iter()
            .map(|ty| match ty {
                Type::Class {
                    id,
                    nullable: false,
                    ..
                } if code::value_class_underlying(id).is_some() => Some(id.internal_name()),
                // A nullable value class over a reference is unboxed null-safely by the bridge (row 15u35g2bd; derived
                // from kotlinc output, probe `target/probe-15u35g2bd/g`: `checkcast Email; dup; ifnull; unbox-impl`).
                Type::Class {
                    id, nullable: true, ..
                } if code::value_class_underlying(id).is_some_and(|d| d.starts_with('L')) => {
                    Some(format!("?{}", id.internal_name()))
                }
                _ => None,
            })
            .collect();
        let invoke_name = invoke.name.clone();
        methods.push(invoke);
        match &lambda.sam {
            _ if same_method => {}
            // A SAM conversion's bridge has the SAM's name and erased parameters (`make(I)Object`), and boxes its
            // value class result (`box-impl`), as the bridge of an override does (derived from kotlinc output, probe
            // `samref15u40c5a`).
            Some((_, sam)) => methods.push(crate::class::override_bridge_with(
                &name,
                lambda.line,
                &lambda_method(lambda),
                &invoke_name,
                &erased,
                &method_descriptor,
                &sam.params
                    .iter()
                    .map(|p| p.name.clone())
                    .collect::<Vec<_>>(),
                false,
                &unboxed,
                crate::mangle::is_value(&ret).then_some(&ret),
            )?),
            None => methods.push(crate::class::function_bridge_named(
                &name,
                code.current_call_line.unwrap_or(lambda.line),
                &erased,
                (&invoke_name, &method_descriptor),
                &descriptors,
                &unboxed,
                crate::mangle::is_value(&ret).then_some(&ret),
            )?),
        }
    } else {
        methods.push(invoke);
        if erased != method_descriptor {
            let bridge_line = code.current_call_line.unwrap_or(lambda.line);
            match &lambda.sam {
                // A SAM conversion's bridge is on the conversion's own line, also in a copy (kotlinc: `line 7: 0`).
                Some((_, sam)) => methods.push(crate::class::sam_bridge(
                    &name,
                    lambda.line,
                    &erased,
                    (&lambda_method(lambda), &method_descriptor),
                    &sam.params
                        .iter()
                        .map(|p| p.name.clone())
                        .collect::<Vec<_>>(),
                )?),
                None => methods.push(crate::class::function_bridge_named(
                    &name,
                    bridge_line,
                    &erased,
                    ("invoke", &method_descriptor),
                    &descriptors,
                    &[],
                    None,
                )?),
            }
        }
    }

    let mut init = Code::default();
    let start = init.new_label();
    init.mark(start);
    init.this_local(&name, start);
    let mut slots = Vec::new();
    for (id, field, descriptor) in &captured {
        let parameter = if *id == THIS_CAPTURE || *id == RECEIVER_CAPTURE {
            "$receiver"
        } else {
            field.as_str()
        };
        // The copy's constructor lists no parameter of an inlined capture in its table (kotlinc's `<init>` of
        // `MainKt$main$$inlined$subscribe$1` has `this` only; derived from kotlinc output, `subscribecap15u37i`).
        if inlined_captures.contains(id) {
            slots.push(init.unlisted_parameter(descriptor));
        } else {
            slots.push(init.anonymous_parameter(parameter, descriptor, start));
        }
    }
    for ((_, field, descriptor), slot) in captured.iter().zip(&slots) {
        init.insn(Insn::Var(op::ALOAD, 0));
        init.load(descriptor, *slot);
        init.insn(Insn::Field(
            op::PUTFIELD,
            name.clone(),
            field.clone(),
            descriptor.clone(),
        ));
    }
    init.insn(Insn::Var(op::ALOAD, 0));
    init.insn(Insn::Method(
        op::INVOKESPECIAL,
        "java/lang/Object".to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    init.op(op::RETURN);
    let init_end = init.new_label();
    init.mark(init_end);
    let mut constructor = method(
        if public { op::ACC_PUBLIC } else { 0 },
        "<init>",
        constructor_descriptor.clone(),
        init,
        init_end,
        Vec::new(),
        Vec::new(),
    );
    if constructor_signature != constructor_descriptor {
        constructor.signature = Some(constructor_signature);
    }
    let mut all_methods = vec![constructor];
    all_methods.extend(methods);
    // A lambda without captures is one instance, which the class keeps in `INSTANCE`.
    // A copy that takes an inline function's lambda parameter is made at each call, as kotlinc makes it.
    let takes_inline_parameter = lambda.captures.iter().any(
        |capture| matches!(capture, Capture::Local { id, .. } if code.params.contains_key(id)),
    );
    let singleton = captured.is_empty() && !takes_inline_parameter;
    if singleton {
        let mut clinit = Code::default();
        let start = clinit.new_label();
        clinit.mark(start);
        // A copy that still has reified operations (made in another reified inline function) is
        // reified where it is used, not in its own initializer.
        if reified_enum && source_class.is_none() {
            clinit.insn(Insn::Method(
                op::INVOKESTATIC,
                INTRINSICS.to_owned(),
                "needClassReification".to_owned(),
                "()V".to_owned(),
                false,
            ));
        }
        clinit.insn(Insn::Type(op::NEW, name.clone()));
        clinit.op(op::DUP);
        clinit.insn(Insn::Method(
            op::INVOKESPECIAL,
            name.clone(),
            "<init>".to_owned(),
            "()V".to_owned(),
            false,
        ));
        clinit.insn(Insn::Field(
            op::PUTSTATIC,
            name.clone(),
            "INSTANCE".to_owned(),
            format!("L{name};"),
        ));
        clinit.op(op::RETURN);
        let clinit_end = clinit.new_label();
        clinit.mark(clinit_end);
        all_methods.push(method(
            op::ACC_STATIC,
            "<clinit>",
            "()V".to_owned(),
            clinit,
            clinit_end,
            Vec::new(),
            Vec::new(),
        ));
    }

    let source_file = facades.file_name(body_file);
    let source_name = source_class.clone().unwrap_or_else(|| name.clone());
    let source = smap.unwrap_or_else(|| {
        format!(
            "SMAP\n{source_file}\nKotlin\n*S Kotlin\n*F\n+ 1 {source_file}\n{source_name}\n*L\n1#1,{}:1\n*E\n",
            facades.line_count(body_file)
        )
    });
    let class = ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: if public {
            op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER
        } else {
            op::ACC_FINAL | op::ACC_SUPER
        },
        name: name.clone(),
        // A class lambda with a `Nothing` result has no generic signature: its supertype has `Nothing` in an
        // `out` position (`hasNothingInNonContravariantPosition`). A `Nothing` parameter is `in`, so its
        // signature is written (`Function1<*Ljava/lang/Integer;>`, derived from kotlinc output, probe `j2`).
        // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/IrTypeMapper.kt:writeGenericType
        // A SAM whose interface is not generic (`TagPred`) has no generic signature either: its class is
        // `implements TagPred` alone (derived from kotlinc output, probe `tagpred`, row 15u40e1b1).
        // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/IrTypeMapper.kt:writeGenericType
        // A public inline body's class of a non-generic SAM (`Runnable { action() }` in `guarded`) has no class signature
        // either (derived from kotlinc output, probe `p8`: `P8Kt$guarded$1` and its copy have none, row 15h243a).
        signature: ((public || (value || !code::is_nothing(&ret)))
            && !lambda.sam.as_ref().is_some_and(|(owner, _)| {
                sam_interface_type_names(facades, &owner.internal_name()).is_empty()
            }))
        .then(|| {
            let supertype = match &lambda.sam {
                Some((owner, _)) => sam_supertype(facades, &owner.internal_name(), &interface_name),
                // A `Nothing` parameter is `in Nothing`, which kotlinc writes as `*` (derived from kotlinc
                // output, probe `j2`: `Function1<*Ljava/lang/Integer;>`).
                None if parameters.iter().any(code::is_nothing) => {
                    // A type argument is a wrapper or a reference (`Int` is `Integer`).
                    let argument = |ty: &Type| -> Result<String, String> {
                        let text =
                            code::generic_argument_descriptor(ty, &code.type_names, facades)?;
                        Ok(if text.starts_with(['L', '[']) {
                            text
                        } else {
                            boxed(&text)
                        })
                    };
                    let mut text = format!("Ljava/lang/Object;L{interface_name}<");
                    for parameter in &parameters {
                        if code::is_nothing(parameter) {
                            text.push('*');
                        } else {
                            text.push_str(&argument(parameter)?);
                        }
                    }
                    text.push_str(&argument(&ret)?);
                    text.push_str(">;");
                    text
                }
                None => format!(
                    "Ljava/lang/Object;{}",
                    code::supertype_generic(&lambda_ty, &code.type_names, Some(facades))?
                ),
            };
            Ok::<_, String>(supertype)
        })
        .transpose()?,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: vec![interface_name],
        source_file: Some(source_file.clone()),
        source_debug: public.then(|| source.clone()),
        outer: Some((
            code.owner.clone(),
            match invented_name(code, lambda.local_number, &lambda.local_path) {
                Some((_, enclosing)) if source_class.is_none() => enclosing,
                // A copy made in a property's getter or initializer is enclosed by that method
                // (`getALLOW`, `<clinit>`).
                _ => Some((
                    code.initializer_copy
                        .as_ref()
                        .filter(|_| source_class.is_some())
                        .map_or_else(|| code.function_name.clone(), |(_, method)| method.clone()),
                    code.function_descriptor.clone(),
                )),
            },
        )),
        copy_order: header.is_some(),
        header_outer: header.map(|(owner, method, descriptor)| (owner, Some((method, descriptor)))),
        inner_classes: vec![InnerClassNode {
            name: name.clone(),
            outer: None,
            inner: None,
            access: if public {
                op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
            } else {
                op::ACC_STATIC | op::ACC_FINAL
            },
        }],
        visible_annotations: vec![synthetic_metadata(if !public {
            SYNTHETIC_EXTRA_FLAGS
        } else if source_class.is_some() && !reified {
            INLINED_COPY_EXTRA_FLAGS
        } else {
            ENUM_VALUE_OF_EXTRA_FLAGS
        })],
        invisible_annotations: if public {
            vec![AnnotationNode {
                descriptor: "Lkotlin/jvm/internal/SourceDebugExtension;".to_owned(),
                values: vec![(
                    "value".to_owned(),
                    AnnotationValue::Array(vec![AnnotationValue::String(source)]),
                )],
            }]
        } else {
            Vec::new()
        },
        fields: if singleton {
            // A SAM conversion's class with the functional interface's type parameters is generic, so its `INSTANCE`
            // has the class as its generic type (`LMainKt$main$m$1<TT;>;`; derived from kotlinc output, probe `samref15u40c5a`).
            let instance_signature = lambda.sam.as_ref().and_then(|(owner, _)| {
                let scope = sam_interface_type_names(facades, &owner.internal_name());
                (!scope.is_empty()).then(|| {
                    let arguments: String =
                        scope.iter().map(|param| format!("T{param};")).collect();
                    format!("L{name}<{arguments}>;")
                })
            });
            vec![FieldNode {
                access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
                name: "INSTANCE".to_owned(),
                descriptor: format!("L{name};"),
                signature: instance_signature,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            }]
        } else {
            captured
                .iter()
                .zip(&field_signatures)
                .map(|((_, field, descriptor), signature)| FieldNode {
                    access: op::ACC_FINAL | op::ACC_SYNTHETIC,
                    name: field.clone(),
                    descriptor: descriptor.clone(),
                    signature: (signature != descriptor).then(|| signature.clone()),
                    constant: None,
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                })
                .collect()
        },
        methods: all_methods,
    };
    if source_class.is_none() {
        facades.record_inline_lambda(
            &code.owner,
            &code.function_name,
            ordinal,
            &name,
            reified || signature_reifies,
        );
    }
    // The outer class lists the lambda's class even where its code is dead (after `TODO()`, `f<Nothing, Int>(TODO()) { 1 }`),
    // as kotlinc's class file does: the class is generated when the lambda is met (derived from kotlinc output, probe `j2`).
    if !code.inline_refs.contains(&name) {
        code.inline_refs.push(name.clone());
    }
    facades.add_synthetic(class);

    if (reified || signature_reifies) && (source_class.is_none() || reified) {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            INTRINSICS.to_owned(),
            "needClassReification".to_owned(),
            "()V".to_owned(),
            false,
        ));
    }
    if singleton {
        code.insn(Insn::Field(
            op::GETSTATIC,
            name.clone(),
            "INSTANCE".to_owned(),
            format!("L{name};"),
        ));
    } else {
        code.insn(Insn::Type(op::NEW, name.clone()));
        code.op(op::DUP);
        for (index, (id, _, _)) in captured.iter().enumerate() {
            if *id == THIS_CAPTURE {
                crate::code::load_current_this(code)?;
            } else if let Some((_, key, ty)) = receivers.iter().find(|(at, _, _)| *at == index) {
                crate::code::load_receiver(code, *key, ty)?;
            } else if inlined_captures.contains(id) {
                // The caller's local of an inlined argument's lambda is read in the caller's frame (its id is the
                // caller's, which the expansion's own locals may share).
                // A shared local passes its cell (`load_capture`), as the caller's closures do (row 15h243a1).
                code.swap_with_caller();
                let loaded = crate::code::load_capture(code, *id);
                code.swap_with_caller();
                loaded?;
            } else {
                crate::code::load_capture(code, *id)?;
            }
        }
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            name.clone(),
            "<init>".to_owned(),
            constructor_descriptor,
            false,
        ));
    }
    // The new object is passed as its class, not cast to its function interface (derived from kotlinc output, probe
    // `d`: `Bus.subscribe` has `new Bus$subscribe$1; dup; aload_1; invokespecial; invokeinterface List.add`).
    Ok(format!("L{name};"))
}

/// The generic signature of the supertype of a SAM conversion's class: the functional interface, raw, under the
/// type parameters of the SAM constructor, which are the interface's own (`<A:Ljava/lang/Object;B:...>` for
/// `Get<A, B>`, derived from kotlinc output, fixture `inlclass15g6fb2`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform (derived from kotlinc output)
/// The type parameter names of a SAM's interface: a Kotlin interface's declared names, or a Java interface's
/// (`Comparator` is `T`). A lambda class of a generic interface takes them as its own (derived from kotlinc
/// output, probes `p3`, `p5`: `MainKt$main$1<T>` with `<T:Ljava/lang/Object;>Ljava/lang/Object;Ljava/util/Comparator;`,
/// the name of the Java declaration, not of the callee's type parameter).
pub(super) fn sam_interface_type_names(facades: &Module<'_>, owner: &str) -> Vec<String> {
    let source = facades.class_type_scope(owner);
    if source.is_empty() {
        facades.classpath_type_param_names(owner)
    } else {
        source.into_iter().map(|(_, param)| param).collect()
    }
}

pub(super) fn sam_supertype(facades: &Module<'_>, owner: &str, interface: &str) -> String {
    let parameters: String = sam_interface_type_names(facades, owner)
        .iter()
        .map(|param| format!("{param}:Ljava/lang/Object;"))
        .collect();
    let parameters = if parameters.is_empty() {
        String::new()
    } else {
        format!("<{parameters}>")
    };
    format!("{parameters}Ljava/lang/Object;L{interface};")
}

/// The `invoke` of a lambda class: its body, lowered in the class (with the captured fields of its own
/// class), and the methods of the nested lambdas. Returns the flags of the body's reified operations too.
#[allow(clippy::too_many_arguments)]
pub(super) fn lower_lambda_invoke<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    name: &str,
    copy_source: Option<&str>,
    captured: &[(kt_front::fir::LocalId, String, String)],
    receivers: &[(u32, String, String)],
    inlined_types: &[(kt_front::fir::LocalId, Type)],
    descriptors: &[String],
    parameters: &[Type],
    return_descriptor: &str,
    method_descriptor: &str,
    generic_parameters: &[Type],
    generic_ret: &Type,
) -> Result<
    (
        kt_asm::tree::MethodNode,
        Vec<kt_asm::tree::MethodNode>,
        bool,
        bool,
    ),
    String,
> {
    let mut body = code.lambda_child(name);
    // A SAM whose result is `kotlin.Result` is mangled (`handle-IoAF18A`) and returns the underlying value, not its
    // box (`lambda.rs`, `mangled_sam_result`; derived from kotlinc output, probe `p3`).
    body.sam_mangled_result = sam_result_is_kotlin_result(lambda);
    if copy_source.is_some() {
        body.file = code.callee_file;
        // The call-site lambda's lines are the caller's: the copy's source map names the caller's file as a source
        // of its own, with virtual lines from the copy's file counter (`+ 2 main.kt p/MainKt`, `5:7`). The source
        // is registered only when one of its lines maps (see below).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform (derived from kotlinc output for the second source)
        body.copied_lines = Some(crate::code::BodyLines::new(
            facades.line_counter(body.file),
            0,
            0,
        ));
        // The copy's markers name the inline function it is copied from, and its locals the caller's names.
        body.callee = code.callee.clone();
        // The caller's names are kept apart from the copy's own: the two functions' ids collide (`_` of the
        // SAM lambda and `it` of the call site share an id), so the call-site lambda's body swaps them in
        // (`Code::swap_names_with_caller`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform (derived from kotlinc output)
        body.caller_names = code.frames.last().map(|frame| frame.names.clone());
        // The copies made in one caller method number their top-level markers from one counter (`$i$a$-inl-MainKt$useIt$1`,
        // then `$i$a$-inlSam-MainKt$useIt$2`), so the copy starts from the caller's counters and gives them back.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform (derived from kotlinc output)
    }
    // The inline lambda parameters the lambda captures are called in its body as the call passes them.
    for capture in &lambda.captures {
        if let Capture::Local { id, .. } = capture
            && let Some(inlined) = code.params.get(id).cloned()
        {
            body.params.insert(*id, inlined);
        }
    }
    // A body names its markers after the method of its class (`ci$lambda$0` for `SB$ci$1`): a copy after the
    // owner's class and method, as the owner's body does.
    // A copy is numbered as the class it copies (`StringBiDiMappings$caseInsensitiveEnum$1`).
    let number = copy_source
        .unwrap_or(name)
        .rsplit('$')
        .next()
        .and_then(|number| number.parse::<u32>().ok())
        .unwrap_or(1);
    let (owner, function) = match copy_source {
        Some(_) => (code.callee_owner.clone(), code.callee.clone()),
        None => (code.owner.clone(), code.function_name.clone()),
    };
    body.owner = owner;
    body.function_name = format!("{function}$lambda${}", number.saturating_sub(1));
    // The counters of the copy's own base (its markers, numbered in its body) are its own, not the caller's.
    let own_base = body.marker_base();
    if copy_source.is_some() {
        body.top_marker_counts = code
            .top_marker_counts
            .iter()
            .filter(|(base, _)| **base != own_base)
            .map(|(base, count)| (base.clone(), *count))
            .collect();
    }
    let start = body.new_label();
    body.mark(start);
    body.this_local(name, start);
    body.captured_fields = captured
        .iter()
        .filter(|(id, _, _)| *id != THIS_CAPTURE && *id != RECEIVER_CAPTURE)
        .map(|(id, field, descriptor)| (*id, (field.clone(), descriptor.clone())))
        .collect();
    body.captured_types.extend(inlined_types.iter().cloned());
    // A captured `this` is read from the class's `this$0` field.
    if let Some((_, field, descriptor)) = captured.iter().find(|(id, _, _)| *id == THIS_CAPTURE) {
        let outer = descriptor[1..descriptor.len() - 1].to_owned();
        body.outer_field = Some((outer, field.clone(), descriptor.clone()));
        body.this_class = Some(name.to_owned());
        body.this_slot = Some(0);
    }
    // A captured extension receiver is read from its field.
    if !receivers.is_empty() {
        body.receiver = None;
        for (key, field, descriptor) in receivers {
            body.receiver_fields
                .insert(*key, (field.clone(), descriptor.clone()));
        }
        body.this_class = Some(name.to_owned());
        body.this_slot = Some(0);
    }
    for (id, descriptor) in lambda.parameters.iter().zip(descriptors) {
        // An unused parameter (`_`) has no entry in the table.
        if body.names.get(id).map(String::as_str) == Some("_") {
            body.unnamed_parameter(*id, descriptor);
        } else {
            body.parameter(*id, descriptor, start);
        }
    }
    // A Java SAM's platform parameter over a reference value class is a nullable value: its property reads are
    // null-safely boxed and checked (`Code::platform_nullable_value_locals`; derived from kotlinc output, probe
    // `target/probe-15u35g2bcabaab/p1`).
    if lambda
        .sam
        .as_ref()
        .is_some_and(|(_, sam)| sam.origin == kt_front::symbols::Origin::Java)
    {
        for (id, ty) in lambda.parameters.iter().zip(parameters) {
            if let Type::Flexible(lower, _) = ty
                && let Type::Class {
                    id: class_id,
                    nullable: false,
                    ..
                } = lower.as_ref()
                && code::value_class_underlying(class_id).is_some_and(|d| d.starts_with('L'))
            {
                body.platform_nullable_value_locals.insert(*id);
            }
        }
    }
    // A non-null reference parameter is checked on entry, as a parameter of a function is.
    for (id, ty) in lambda.parameters.iter().zip(parameters) {
        let Some((slot, descriptor)) = body.slots.get(id).cloned() else {
            continue;
        };
        // So is a type parameter with a non-null bound (`TARGET : Any`).
        if descriptor.starts_with('L')
            && (matches!(
                ty,
                Type::Class {
                    nullable: false,
                    ..
                }
            ) || (matches!(ty, Type::Param { .. }) && !code::is_nullable(ty)))
        {
            let name = match body.names.get(id).map(String::as_str) {
                Some("_") => "<unused var>".to_owned(),
                Some(name) => name.to_owned(),
                None => String::new(),
            };
            body.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            body.insn(Insn::Ldc(Constant::String(name)));
            body.insn(Insn::Method(
                op::INVOKESTATIC,
                INTRINSICS.to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    crate::lambda::lower_body(
        &mut body,
        facades,
        &lambda.body,
        return_descriptor,
        lambda.line,
    )?;
    // The method's counters go back to the caller, which numbers the next copy after them.
    if copy_source.is_some() {
        for (base, count) in std::mem::take(&mut body.top_marker_counts) {
            if base != own_base {
                code.top_marker_counts.insert(base, count);
            }
        }
    }
    // The call-site lines of the copy are committed to the copy's file, as an expansion commits its lines.
    if let Some(lines) = body.copied_lines.take() {
        let mut runs = lines.into_runs();
        if !runs.is_empty() {
            let source = facades.source_id(
                body.file,
                &facades.file_name(code.file),
                facades.facade_of(code.file),
            );
            for run in &mut runs {
                run.source = source;
            }
            facades.commit_runs(body.file, 0, &runs);
        }
    }
    let end = body.new_label();
    body.mark(end);
    let reified = body.reified_marker;
    let reified_enum = body.reified_enum;
    let methods = std::mem::take(&mut body.lambdas);
    let mut invoke = method(
        op::ACC_PUBLIC | op::ACC_FINAL,
        &lambda_method(lambda),
        method_descriptor.to_owned(),
        body,
        end,
        Vec::new(),
        Vec::new(),
    );
    // A parameter's type has its declaration-site wildcards (`List<+TT;>`). A copy's are the owner's,
    // written for its type parameters, with the caller's types put in the signature for its reified
    // ones (`List<+Lorg/http4k/filter/ZipkinTraces;>` though the class is final), as kotlinc remaps the
    // signatures of the class it regenerates.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform
    let mut generic = String::new();
    for (index, ty) in generic_parameters.iter().enumerate() {
        let original = parameters.get(index).filter(|_| copy_source.is_some());
        generic.push_str(&match original {
            Some(original @ Type::Class { args, .. }) if !args.is_empty() => {
                reified_signature(code, facades, original)?
            }
            _ if matches!(ty, Type::Class { args, .. } if !args.is_empty()) => {
                code::parameter_generic_descriptor(ty, &code.type_names, facades)?
            }
            _ => code::generic_type_signature(ty, &code.type_names)?,
        });
    }
    // The result of a class lambda's `invoke` is the wrapper of a primitive (`invoke(I)Integer`), so its
    // signature is the wrapper too, and the method has no `Signature` of its own (probes `k1`, `k4`).
    let mut ret_signature = code::generic_type_signature(generic_ret, &code.type_names)?;
    if return_descriptor.starts_with('L') && !ret_signature.starts_with('L') {
        ret_signature = boxed(&ret_signature);
    }
    let generic_method = format!("({generic}){ret_signature}");
    if generic_method != method_descriptor {
        invoke.signature = Some(generic_method);
    }
    Ok((invoke, methods, reified, reified_enum))
}

/// The parameter signature of a type of an inline function's lambda in a copy of its class: the owner's
/// signature, its declaration-site wildcards chosen for the reified type parameters, which are then
/// replaced by the caller's types.
pub(super) fn reified_signature(
    code: &Code<'_>,
    facades: &Module<'_>,
    ty: &Type,
) -> Result<String, String> {
    let mut scope = code.type_names.clone();
    for (index, (id, _)) in code.reified.iter().enumerate() {
        scope.push((*id, format!("\u{0}{index}")));
    }
    let mut text = code::parameter_generic_descriptor(ty, &scope, facades)?;
    for (index, (_, argument)) in code.reified.iter().enumerate() {
        let replacement = code::generic_type_signature(argument, &code.type_names)?;
        text = text.replace(&format!("T\u{0}{index};"), &replacement);
    }
    Ok(text)
}

/// The instance of a lambda of a public inline function, in a call of it (an expansion of its body): the
/// class the owner made for the lambda with this ordinal, which the call uses (a non-reified one), or of
/// which it makes a copy (a reified one, with the caller's type arguments). None when the owner made no class.
pub fn inline_lambda_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    ordinal: u32,
) -> Result<Option<String>, String> {
    let Some((owner_class, reified)) =
        facades.inline_lambda(&code.callee_owner, &code.callee, ordinal)
    else {
        return Ok(None);
    };
    // A lambda that captures a lambda parameter of the inline function being expanded is copied at the call, as
    // kotlinc regenerates it: the parameter has no field in the copy, its calls inline the lambda the call passes.
    let captures_inline_parameter = lambda.captures.iter().any(
        |capture| matches!(capture, Capture::Local { id, .. } if code.params.contains_key(id)),
    );
    if reified || captures_inline_parameter {
        return lambda_copy(code, facades, lambda, &owner_class, ordinal).map(Some);
    }
    let name = owner_class;
    lambda_interface(lambda, &lambda.ty)?;
    let mut captured = Vec::new();
    for capture in &lambda.captures {
        let Capture::Local { id, .. } = capture else {
            return Ok(None);
        };
        captured.push((*id, code::local_descriptor(code, *id)?));
    }
    if captured.is_empty() {
        code.insn(Insn::Field(
            op::GETSTATIC,
            name.clone(),
            "INSTANCE".to_owned(),
            format!("L{name};"),
        ));
    } else {
        code.insn(Insn::Type(op::NEW, name.clone()));
        code.op(op::DUP);
        for (id, _) in &captured {
            code::load_local(code, *id)?;
        }
        let descriptor = format!(
            "({})V",
            captured
                .iter()
                .map(|(_, descriptor)| descriptor.as_str())
                .collect::<String>()
        );
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            name.clone(),
            "<init>".to_owned(),
            descriptor,
            false,
        ));
    }
    // The new object is passed as its class: a lambda passed to a generic `add` is not cast to its function
    // interface (derived from kotlinc output, probe `d`: `Bus.subscribe` has `new Bus$subscribe$1; dup; aload_1;
    // invokespecial; invokeinterface List.add` with no `checkcast Function1`).
    Ok(Some(format!("L{name};")))
}
