use super::*;

/// The function flags of an override of `toString`, `hashCode` or `equals` of `Any`: its return
/// value is `MustUse` (`ReturnValueStatus.MUST_USE`, bit 16), and `equals` is an `operator`, which
/// its overrides inherit (bit 8). Zero for any other function.
pub(super) fn any_member_flags(name: &str, descriptor: &str) -> i32 {
    const MUST_USE_RETURN_VALUE: i32 = 1 << 16;
    const OPERATOR: i32 = 1 << 8;
    match (name, descriptor) {
        ("toString", "()Ljava/lang/String;") | ("hashCode", "()I") => MUST_USE_RETURN_VALUE,
        ("equals", "(Ljava/lang/Object;)Z") | ("iterator", "()Ljava/util/Iterator;") => {
            MUST_USE_RETURN_VALUE | OPERATOR
        }
        ("getValue", desc) if desc.contains("Lkotlin/reflect/KProperty;)") => {
            MUST_USE_RETURN_VALUE | OPERATOR
        }
        ("compareTo", desc) if desc.ends_with(")I") => MUST_USE_RETURN_VALUE | OPERATOR,
        _ => 0,
    }
}

/// `public static synthetic void main(String[] args) { FacadeKt.main(); }`, with the parameter as
/// a local variable over the whole method.
pub(super) fn entry_point(facade: &str) -> MethodNode {
    let code = CodeNode {
        inline_refs: Vec::new(),
        slot_overflow: false,
        label_count: 2,
        insns: vec![
            Insn::Label(0),
            Insn::Method(
                op::INVOKESTATIC,
                facade.to_owned(),
                "main".to_owned(),
                "()V".to_owned(),
                false,
            ),
            Insn::Op(op::RETURN),
            Insn::Label(1),
        ],
        handlers: Vec::new(),
        lines: Vec::new(),
        locals: vec![LocalVariableNode {
            name: "args".to_owned(),
            descriptor: "[Ljava/lang/String;".to_owned(),
            signature: None,
            start: 0,
            end: 1,
            index: 0,
        }],
    };
    MethodNode {
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC,
        name: "main".to_owned(),
        descriptor: "([Ljava/lang/String;)V".to_owned(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code),
    }
}

/// Makes `class` a part of the multifile class `facade`: final, super and synthetic, its metadata
/// kind 5 with the facade's internal name in `xs`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/GenerateMultifileFacades.kt:generateMultifileFacades
// (the part keeps its class, flagged synthetic; the facade is `JVM_MULTIFILE_CLASS`). Shape derived from kotlinc
// output: `p/q/Util__MainKt` has `k=5`, `xs="p/q/Util"` after `d2`, and flags `0x1030`.
pub fn multifile_part(class: &mut ClassNode, facade: &str) {
    class.access = op::ACC_FINAL | op::ACC_SUPER | op::ACC_SYNTHETIC;
    if let Some(metadata) = class.visible_annotations.first_mut() {
        for (name, value) in &mut metadata.values {
            if name == "k" {
                *value = AnnotationValue::Int(MULTIFILE_PART_KIND);
            }
        }
        metadata
            .values
            .push(("xs".to_owned(), AnnotationValue::String(facade.to_owned())));
    }
}

/// The stubs of a multifile facade for a part: each public static method of the part, with the
/// part's descriptor and annotations, that calls the part's method with its parameters and returns
/// its value. The stubs are on line 1, the file's first line.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/GenerateMultifileFacades.kt:createMultifileDelegateIfNeeded
// (a public member of a part gets a delegate in the facade; derived from kotlinc output for `greet()`,
// `public static final` with `invokestatic p/q/Util__MainKt.greet`, `@NotNull` kept, line 1).
pub fn multifile_stubs(part: &ClassNode) -> Vec<MethodNode> {
    part.methods
        .iter()
        .filter(|method| {
            method.access & op::ACC_PUBLIC != 0
                && method.access & op::ACC_STATIC != 0
                && !method.name.contains('$')
                && method.name != "<clinit>"
        })
        .map(|method| {
            let mut insns = vec![Insn::Label(0)];
            let (mut slot, ret) = (0, return_opcode(&method.descriptor));
            let mut locals = Vec::new();
            for kind in parameter_loads(&method.descriptor) {
                insns.push(Insn::Var(kind, slot));
                // The parameters keep the part's names, over the whole stub.
                if let Some(local) = method
                    .code
                    .as_ref()
                    .and_then(|code| code.locals.iter().find(|local| local.index == slot))
                {
                    locals.push(LocalVariableNode {
                        name: local.name.clone(),
                        descriptor: local.descriptor.clone(),
                        signature: local.signature.clone(),
                        start: 0,
                        end: 1,
                        index: slot,
                    });
                }
                slot += if kind == op::LLOAD || kind == op::DLOAD {
                    2
                } else {
                    1
                };
            }
            insns.push(Insn::Method(
                op::INVOKESTATIC,
                part.name.clone(),
                method.name.clone(),
                method.descriptor.clone(),
                false,
            ));
            insns.push(Insn::Op(ret));
            insns.push(Insn::Label(1));
            MethodNode {
                access: method.access,
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: method.invisible_annotations.clone(),
                // The parameters keep the part's annotations (`@NotNull` / `@Nullable` on a `String`).
                visible_parameter_annotations: method.visible_parameter_annotations.clone(),
                invisible_parameter_annotations: method.invisible_parameter_annotations.clone(),
                annotable_parameters: method.annotable_parameters,
                code: Some(CodeNode {
                    inline_refs: Vec::new(),
                    slot_overflow: false,
                    label_count: 2,
                    insns,
                    handlers: Vec::new(),
                    lines: vec![(0, 1)],
                    locals,
                }),
            }
        })
        .collect()
}

/// Calls of a part's public functions go to its facade, from any class of the module, as kotlinc has
/// them (`invokestatic p/q/Util.greet`, also from the other parts). A part's private functions and
/// lambdas, whose names carry a `$`, stay on the part.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/GenerateMultifileFacades.kt:UpdateFunctionCallSites.visitCall
// (a call to a function with a delegate in the facade is redirected to it, in any file). Derived from kotlinc
// output: `main()` and the part's entry point call `p/q/Util.greet` and `p/q/Util.main`.
pub fn multifile_calls_to_facade(
    class: &mut ClassNode,
    parts: &std::collections::HashMap<String, String>,
) {
    for method in &mut class.methods {
        let Some(code) = &mut method.code else {
            continue;
        };
        for insn in &mut code.insns {
            if let Insn::Method(op::INVOKESTATIC, owner, name, _, _) = insn
                && let Some(facade) = parts.get(owner.as_str())
                && !name.contains('$')
            {
                *owner = facade.clone();
            }
        }
    }
}

/// The load instruction of each parameter of a method descriptor, in order.
pub(super) fn parameter_loads(descriptor: &str) -> Vec<i32> {
    let bytes = descriptor.as_bytes();
    let mut loads = Vec::new();
    let mut index = 1;
    while index < bytes.len() && bytes[index] != b')' {
        let mut array = false;
        while bytes[index] == b'[' {
            array = true;
            index += 1;
        }
        let load = if array {
            op::ALOAD
        } else {
            match bytes[index] {
                b'J' => op::LLOAD,
                b'F' => op::FLOAD,
                b'D' => op::DLOAD,
                b'L' => op::ALOAD,
                _ => op::ILOAD,
            }
        };
        if bytes[index] == b'L' {
            while bytes[index] != b';' {
                index += 1;
            }
        }
        loads.push(load);
        index += 1;
    }
    loads
}

/// The return instruction of a method descriptor.
pub(super) fn return_opcode(descriptor: &str) -> i32 {
    match descriptor
        .rsplit(')')
        .next()
        .and_then(|ret| ret.bytes().next())
    {
        Some(b'V') => op::RETURN,
        Some(b'J') => op::LRETURN,
        Some(b'F') => op::FRETURN,
        Some(b'D') => op::DRETURN,
        Some(b'L' | b'[') => op::ARETURN,
        _ => op::IRETURN,
    }
}

/// The facade of a multifile class: public final, holding the stubs, and its `kotlin.Metadata`
/// with the parts (`k=4`, `d1` the parts' internal names, no `d2`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/GenerateMultifileFacades.kt:generateMultifileFacades
// Derived from kotlinc output: `p/q/Util` has flags `0x0031`, `k=4`, `xi=48`, `d1=["p/q/Util__MainKt"]`.
pub fn multifile_facade(
    facade: &str,
    source_file: Option<&str>,
    parts: &[String],
    methods: Vec<MethodNode>,
    fields: Vec<FieldNode>,
) -> ClassNode {
    let metadata = AnnotationNode {
        descriptor: "Lkotlin/Metadata;".to_owned(),
        values: vec![
            (
                "mv".to_owned(),
                AnnotationValue::Array(
                    METADATA_VERSION
                        .iter()
                        .map(|v| AnnotationValue::Int(*v))
                        .collect(),
                ),
            ),
            ("k".to_owned(), AnnotationValue::Int(MULTIFILE_FACADE_KIND)),
            (
                "xi".to_owned(),
                AnnotationValue::Int(FILE_FACADE_EXTRA_FLAGS),
            ),
            ("d1".to_owned(), strings(parts.to_vec())),
        ],
    };
    ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER,
        name: facade.to_owned(),
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: source_file.map(str::to_owned),
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: Vec::new(),
        visible_annotations: vec![metadata],
        invisible_annotations: Vec::new(),
        fields,
        methods,
    }
}

/// The metadata flags of a visibility: the default, `DEFAULT_FLAGS`, is public. Internal is 0 and
/// private is 2, as the old codegen writes them.
pub(super) fn visibility_flags(visibility: Visibility) -> i32 {
    match visibility {
        Visibility::Private => 2,
        Visibility::Protected => 4,
        Visibility::Internal => 0,
        _ => DEFAULT_FLAGS,
    }
}

/// Whether a type is a nullable primitive class (`Int?`): the JVM boxes it, which Kotlin's type does
/// not say, so kotlinc writes the JVM signature of a function that has one.
/// A result that is the platform type of a Java wrapper of a primitive (`Int!` of `Integer.valueOf`),
/// which the class file declares as the wrapper, so its signature is written.
pub(super) fn platform_wrapper_result(ty: &kt_front::types::Type) -> bool {
    matches!(
        ty,
        kt_front::types::Type::Flexible(lower, _)
            if matches!(lower.as_ref(), kt_front::types::Type::Class { id, nullable: false, .. }
                if id.package == "kotlin"
                    && matches!(id.relative.as_str(), "Int" | "Long" | "Boolean" | "Char" | "Double" | "Float" | "Short" | "Byte"))
    )
}

pub(crate) fn nullable_primitive(ty: &kt_front::types::Type) -> bool {
    matches!(
        ty,
        kt_front::types::Type::Class { id, nullable: true, .. }
            if id.package == "kotlin"
                && matches!(
                    id.relative.as_str(),
                    "Int" | "Long" | "Boolean" | "Char" | "Double" | "Float" | "Short" | "Byte"
                )
    )
}

/// Whether a value is read from the class of a reified type parameter (`E::class.java.name`, `E::class.java.getName()`):
/// its receiver chain ends at a class literal of a type parameter.
pub(crate) fn platform_on_reified_class(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::ClassLiteral {
            class: kt_front::types::Type::Param { .. },
            bound: None,
            ..
        } => true,
        Expr::GetProperty {
            dispatch: Some(receiver),
            ..
        }
        | Expr::GetProperty {
            extension: Some(receiver),
            ..
        }
        | Expr::Call {
            dispatch: Some(receiver),
            ..
        } => platform_on_reified_class(receiver),
        _ => false,
    }
}
