//! The file facade of a source file: the class that holds its top-level functions, with the
//! `main(String[])` entry point kotlinc adds for a `main` function, and `kotlin.Metadata`.

use kt_asm::annotation::AnnotationValue;
use kt_asm::opcodes as op;
use kt_asm::tree::{AnnotationNode, ClassNode, CodeNode, Insn, LocalVariableNode, MethodNode};
use kt_front::check::CheckedFunction;
use kt_metadata::{DEFAULT_FLAGS, FunctionSignature, METADATA_VERSION, encode_file_facade};

use crate::code::{self, Code};

/// Class file version of Java 8, the default JVM target of kotlinc 2.4.
const JAVA_8_MAJOR_VERSION: i32 = 52;
/// `k` of `kotlin.Metadata`: 2 marks a file facade.
const FILE_FACADE_KIND: i32 = 2;
/// `xi` of `kotlin.Metadata` for a plain file facade.
const FILE_FACADE_EXTRA_FLAGS: i32 = 48;

/// The facade's internal name for a source file: `main.kt` in package `p` is `p/MainKt`.
pub fn facade_name(package: &str, source_file: &str) -> String {
    let stem = source_file.strip_suffix(".kt").unwrap_or(source_file);
    let mut chars = stem.chars();
    let mut name = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    };
    name.push_str("Kt");
    if package.is_empty() {
        name
    } else {
        format!("{}/{name}", package.replace('.', "/"))
    }
}

pub fn class(
    facade: &str,
    source_file: &str,
    functions: &[CheckedFunction<'_>],
) -> Result<ClassNode, String> {
    let mut methods = Vec::new();
    let mut signatures = Vec::new();
    for function in functions {
        let symbol = &function.symbol;
        if !symbol.type_params.is_empty() || !symbol.params.is_empty() {
            return Err(format!(
                "{}: parameters and type parameters are not lowered yet",
                symbol.name
            ));
        }
        let descriptor = format!("(){}", code::descriptor(&symbol.return_type)?);
        let Some(expr) = &function.body.body else {
            return Err(format!("{}: a body is required", symbol.name));
        };
        let kt_front::fir::Expr::Block {
            statements,
            end_line,
            ..
        } = expr
        else {
            return Err(format!(
                "{}: an expression body is not lowered yet",
                symbol.name
            ));
        };
        let mut code = Code::default();
        code::body(&mut code, statements, *end_line)?;
        if descriptor != "()V" {
            return Err(format!(
                "{}: only Unit functions are lowered yet",
                symbol.name
            ));
        }
        code.op(op::RETURN);
        methods.push(MethodNode {
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
            name: symbol.name.clone(),
            descriptor,
            signature: None,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            invisible_parameter_annotations: Vec::new(),
            code: Some(code.finish()),
        });
        signatures.push(FunctionSignature {
            name: symbol.name.clone(),
            type_parameters: Vec::new(),
            parameters: Vec::new(),
            return_type: code::metadata_class(&symbol.return_type)?,
            return_nullable: false,
            return_arguments: Vec::new(),
            return_type_parameter: None,
            return_alias: None,
            jvm_descriptor: None,
            version_requirement: false,
            flags: DEFAULT_FLAGS,
        });
    }
    if functions
        .iter()
        .any(|function| function.symbol.name == "main")
    {
        methods.push(entry_point(facade));
    }
    let (d1, d2) = encode_file_facade(&signatures, &[], None);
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
            ("k".to_owned(), AnnotationValue::Int(FILE_FACADE_KIND)),
            (
                "xi".to_owned(),
                AnnotationValue::Int(FILE_FACADE_EXTRA_FLAGS),
            ),
            ("d1".to_owned(), strings(d1)),
            ("d2".to_owned(), strings(d2)),
        ],
    };
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER,
        name: facade.to_owned(),
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: None,
        inner_classes: Vec::new(),
        visible_annotations: vec![metadata],
        invisible_annotations: Vec::new(),
        fields: Vec::new(),
        methods,
    })
}

fn strings(values: Vec<String>) -> AnnotationValue {
    AnnotationValue::Array(values.into_iter().map(AnnotationValue::String).collect())
}

/// `public static synthetic void main(String[] args) { FacadeKt.main(); }`, with the parameter as
/// a local variable over the whole method.
fn entry_point(facade: &str) -> MethodNode {
    let code = CodeNode {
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
        invisible_parameter_annotations: Vec::new(),
        code: Some(code),
    }
}
