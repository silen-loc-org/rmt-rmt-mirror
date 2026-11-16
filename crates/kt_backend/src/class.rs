//! The class file of one source class: its constructor, its member functions and `kotlin.Metadata`.
//! Only the shape the fixtures use is lowered: a public final class whose only supertype is `Any`,
//! a primary constructor without parameters, no properties, and final member functions.

use kt_asm::opcodes as op;
use kt_asm::tree::{ClassNode, Insn, MethodNode};
use kt_front::check::CheckedClass;
use kt_front::symbols::{ClassKind, Modality, Visibility};
use kt_front::types::Type;
use kt_metadata::{ConstructorSignature, DEFAULT_FLAGS, encode_class};

use crate::code::Code;
use crate::facade::{CLASS_KIND, JAVA_8_MAJOR_VERSION, lower_function, metadata_annotation};

/// The class file of a source class, as a tree. `facades` names the facade of every source file.
pub fn class(
    checked: &CheckedClass<'_>,
    source_file: &str,
    facades: &[String],
    module: Option<&str>,
) -> Result<ClassNode, String> {
    let symbol = &checked.symbol;
    let name = symbol.id.internal_name();
    let only_any = symbol
        .supertypes
        .iter()
        .all(|ty| matches!(ty, Type::Class { id, .. } if id.internal_name() == "kotlin/Any"));
    if symbol.kind != ClassKind::Class
        || symbol.modality != Modality::Final
        || symbol.visibility != Visibility::Public
        || !symbol.type_params.is_empty()
        || !symbol.properties.is_empty()
        || !symbol.nested.is_empty()
        || !symbol.enum_entries.is_empty()
        || symbol.companion.is_some()
        || symbol.is_data
        || symbol.is_inner
        || !only_any
    {
        return Err(format!(
            "class {name}: only public final classes without a superclass are lowered yet"
        ));
    }
    let [constructor] = symbol.constructors.as_slice() else {
        return Err(format!("class {name}: one primary constructor is expected"));
    };
    if !constructor.params.is_empty() {
        return Err(format!(
            "class {name}: constructor parameters are not lowered yet"
        ));
    }

    let mut methods = vec![constructor_method(&name, checked.line)];
    let mut signatures = Vec::new();
    for function in &checked.functions {
        let (method, signature) = lower_function(function, facades, Some(&name))?;
        methods.push(method);
        signatures.push(signature);
    }

    let (d1, d2) = encode_class(
        &name,
        DEFAULT_FLAGS,
        "kotlin/Any",
        &[],
        Some(&ConstructorSignature {
            parameters: Vec::new(),
            descriptor: "()V".to_owned(),
            flags: DEFAULT_FLAGS,
        }),
        &[],
        &signatures,
        &[],
        &[],
        None,
        module,
        0,
    );
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER,
        name,
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: None,
        inner_classes: Vec::new(),
        visible_annotations: vec![metadata_annotation(CLASS_KIND, d1, d2)],
        invisible_annotations: Vec::new(),
        fields: Vec::new(),
        methods,
    })
}

/// `public Foo() { super(); }`: `aload_0`, `Object.<init>`, with the class declaration's line.
fn constructor_method(class: &str, line: u32) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(&format!("L{class};"), start);
    code.line(line);
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        "java/lang/Object".to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: op::ACC_PUBLIC,
        name: "<init>".to_owned(),
        descriptor: "()V".to_owned(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}
