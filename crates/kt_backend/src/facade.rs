//! The file facade of a source file: the class that holds its top-level functions, with the
//! `main(String[])` entry point kotlinc adds for a `main` function, and `kotlin.Metadata`.

use kt_asm::annotation::AnnotationValue;
use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{AnnotationNode, ClassNode, CodeNode, Insn, LocalVariableNode, MethodNode};
use kt_front::check::CheckedFunction;
use kt_front::fir::Expr;
use kt_front::symbols::{FunctionSymbol, Modality, Origin, Owner, Visibility};
use kt_metadata::{
    ABSTRACT_MODALITY, DEFAULT_FLAGS, FunctionSignature, METADATA_VERSION, OPEN_MODALITY,
    ValueParameter, encode_file_facade,
};

use crate::code::{self, Code};

/// Class file version of Java 8, the default JVM target of kotlinc 2.4.
pub const JAVA_8_MAJOR_VERSION: i32 = 52;
/// `k` of `kotlin.Metadata`: 2 marks a file facade.
const FILE_FACADE_KIND: i32 = 2;
/// `xi` of `kotlin.Metadata` for a plain file facade.
const FILE_FACADE_EXTRA_FLAGS: i32 = 48;
/// `k` of `kotlin.Metadata` for a class.
pub const CLASS_KIND: i32 = 1;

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

/// The class of one file facade. `facades` holds the facade of every source file of the module,
/// for the calls between files.
pub fn class(
    facade: &str,
    source_file: &str,
    functions: &[CheckedFunction<'_>],
    facades: &[String],
    module: Option<&str>,
) -> Result<ClassNode, String> {
    let mut methods = Vec::new();
    let mut lambdas = Vec::new();
    let mut signatures = Vec::new();
    for function in functions {
        let (method, produced, signature) = lower_function(function, facades, None)?;
        methods.push(method);
        lambdas.extend(produced);
        methods.extend(default_method(function, facades)?);
        signatures.push(signature);
    }
    if functions
        .iter()
        .any(|function| function.symbol.name == "main")
    {
        methods.push(entry_point(facade));
    }
    methods.extend(lambdas);
    let (d1, d2) = encode_file_facade(&signatures, &[], module);
    let metadata = metadata_annotation(FILE_FACADE_KIND, d1, d2);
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

/// The `kotlin.Metadata` annotation of a class file: its kind, its metadata version, and the
/// `d1`/`d2` strings that encode the declarations.
pub fn metadata_annotation(kind: i32, d1: Vec<String>, d2: Vec<String>) -> AnnotationNode {
    AnnotationNode {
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
            ("k".to_owned(), AnnotationValue::Int(kind)),
            (
                "xi".to_owned(),
                AnnotationValue::Int(FILE_FACADE_EXTRA_FLAGS),
            ),
            ("d1".to_owned(), strings(d1)),
            ("d2".to_owned(), strings(d2)),
        ],
    }
}

fn strings(values: Vec<String>) -> AnnotationValue {
    AnnotationValue::Array(values.into_iter().map(AnnotationValue::String).collect())
}

const OBJECT: &str = "Ljava/lang/Object;";
const NOT_NULL: &str = "Lorg/jetbrains/annotations/NotNull;";
const NULLABLE: &str = "Lorg/jetbrains/annotations/Nullable;";

/// The annotation that kotlinc puts on a reference: `NotNull`, or `Nullable` when it admits `null`.
pub fn nullability(ty: &kt_front::types::Type) -> Option<&'static str> {
    if !code::descriptor(ty).is_ok_and(|d| d.starts_with('L')) {
        return None;
    }
    Some(if code::is_nullable(ty) {
        NULLABLE
    } else {
        NOT_NULL
    })
}

pub fn annotation(descriptor: &str) -> AnnotationNode {
    AnnotationNode {
        descriptor: descriptor.to_owned(),
        values: Vec::new(),
    }
}

/// A top-level function: its parameters are checked for `null` (`Intrinsics.checkNotNullParameter`)
/// and annotated, its body is lowered, and its metadata signature is returned.
/// The `$default` method of a top-level function with defaults: it takes the arguments, an `int`
/// mask of the parameters that were left out, and a `null` marker. Each defaulted parameter whose
/// bit is set takes its default value, then the function is called. kotlinc makes it public unless
/// the function is private, and writes no line numbers or local variable names for it.
pub fn default_method(
    function: &CheckedFunction<'_>,
    facades: &[String],
) -> Result<Option<MethodNode>, String> {
    let symbol = &function.symbol;
    if !function.body.defaults.iter().any(Option::is_some) {
        return Ok(None);
    }
    if !matches!(symbol.owner, Owner::Package { .. }) {
        return Err(format!(
            "{}: default arguments of members are not lowered yet",
            symbol.name
        ));
    }
    let Origin::Source { file } = symbol.origin else {
        return Err(format!(
            "{}: the file of the function is unknown",
            symbol.name
        ));
    };
    let owner = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the function is unknown", symbol.name))?;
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
    let mut slots = Vec::new();
    for (value, id) in symbol.params.iter().zip(&function.body.parameters) {
        let parameter_descriptor = code::parameter_descriptor(value)?;
        let slot = code.temporary(&parameter_descriptor);
        code.alias(*id, slot, &parameter_descriptor);
        slots.push((slot, parameter_descriptor));
    }
    let mask = code.temporary("I");
    let _marker = code.temporary("Ljava/lang/Object;");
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
        let pushed = code::expression(&mut code, facades, default)?;
        if pushed != *parameter_descriptor {
            return Err(format!(
                "{}: the default of a parameter does not have its type",
                symbol.name
            ));
        }
        code.store(parameter_descriptor, *slot);
        code.mark(unchanged);
    }
    for (slot, parameter_descriptor) in &slots {
        code.load(parameter_descriptor, *slot);
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        owner.clone(),
        symbol.name.clone(),
        descriptor.clone(),
        false,
    ));
    code.return_value(return_descriptor);
    let end = code.new_label();
    code.mark(end);
    let parameters = &descriptor[..descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")];
    let private = symbol.visibility == Visibility::Private;
    Ok(Some(MethodNode {
        access: if private {
            op::ACC_STATIC | op::ACC_SYNTHETIC
        } else {
            op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_SYNTHETIC
        },
        name: format!("{}$default", symbol.name),
        descriptor: format!("{parameters}I{OBJECT}){return_descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }))
}

/// The `Signature` attribute of a function whose parameters or return type have type arguments,
/// such as `(Ljava/util/List<Ljava/lang/String;>;)Ljava/util/List<Ljava/lang/String;>;`.
fn generic_signature(symbol: &FunctionSymbol<'_>) -> Result<Option<String>, String> {
    let generic = |ty: &kt_front::types::Type| matches!(ty, kt_front::types::Type::Class { args, .. } if !args.is_empty());
    // A `vararg` is written as its plain array descriptor, without type arguments.
    let generic_parameter = |value: &kt_front::symbols::ValueParam| {
        value.vararg_element.is_none() && generic(&value.ty)
    };
    if !symbol.params.iter().any(generic_parameter) && !generic(&symbol.return_type) {
        return Ok(None);
    }
    let mut text = String::from("(");
    for value in &symbol.params {
        text.push_str(&if value.vararg_element.is_some() {
            code::parameter_descriptor(value)?
        } else {
            code::generic_descriptor(&value.ty)?
        });
    }
    text.push(')');
    text.push_str(&code::generic_descriptor(&symbol.return_type)?);
    Ok(Some(text))
}

/// A function's method, the lambda methods made by its body (which the class lists after its
/// entry point), and its metadata signature.
pub fn lower_function(
    function: &CheckedFunction<'_>,
    facades: &[String],
    instance: Option<&str>,
) -> Result<(MethodNode, Vec<MethodNode>, FunctionSignature), String> {
    let symbol = &function.symbol;
    if !symbol.type_params.is_empty() || symbol.receiver.is_some() {
        return Err(format!(
            "{}: type parameters and receivers are not lowered yet",
            symbol.name
        ));
    }

    let descriptor = code::function_descriptor(symbol)?;
    let open = instance.is_some() && symbol.modality == Modality::Open;
    let private = symbol.visibility == Visibility::Private;
    let abstract_member = instance.is_some() && symbol.modality == Modality::Abstract;
    let return_descriptor = &descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..];

    let mut code = Code::default();
    code.set_names(&function.body.locals);
    code.owner = match (instance, &symbol.origin) {
        (Some(class), _) => class.to_owned(),
        (None, Origin::Source { file }) => facades.get(*file).cloned().unwrap_or_default(),
        (None, _) => String::new(),
    };
    code.function_name = symbol.name.clone();
    let start = code.new_label();
    code.mark(start);
    if let Some(owner) = instance {
        code.this_local(owner, start);
    }
    let mut parameter_annotations = Vec::new();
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
    for (value, id) in symbol
        .params
        .iter()
        .zip(&function.body.parameters)
        .filter(|_| !abstract_member && !private)
    {
        if nullability(&value.ty) == Some(NOT_NULL) {
            let (slot, _) = code.slot_of(*id);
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

    match &function.body.body {
        Some(Expr::Block {
            statements,
            end_line,
            ..
        }) => {
            for statement in statements {
                code::statement(&mut code, facades, statement)?;
            }
            if return_descriptor == "V" {
                code.line(*end_line);
                code.op(op::RETURN);
            }
        }
        Some(expression) => {
            code.line(expression.line());
            let pushed = code::expression(&mut code, facades, expression)?;
            code::closing_line_of(&mut code, expression);
            if return_descriptor == "V" {
                code.op(op::RETURN);
            } else if pushed == return_descriptor {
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
    let end = code.new_label();
    code.mark(end);
    let lambdas = std::mem::take(&mut code.lambdas);
    let code_node = code.finish(end);

    let return_annotations: Vec<AnnotationNode> = nullability(&symbol.return_type)
        .filter(|d| *d == NOT_NULL && !private)
        .map(annotation)
        .into_iter()
        .collect();
    let varargs = if symbol
        .params
        .iter()
        .any(|value| value.vararg_element.is_some())
    {
        op::ACC_VARARGS
    } else {
        0
    };
    let has_vararg = symbol
        .params
        .iter()
        .any(|value| value.vararg_element.is_some());
    let jvm_descriptor = descriptor.clone();
    let method = MethodNode {
        access: varargs
            | if abstract_member {
                op::ACC_PUBLIC | op::ACC_ABSTRACT
            } else if instance.is_some() {
                if private {
                    op::ACC_PRIVATE | op::ACC_FINAL
                } else if open {
                    op::ACC_PUBLIC
                } else {
                    op::ACC_PUBLIC | op::ACC_FINAL
                }
            } else if private {
                op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
            } else {
                op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
            },
        name: symbol.name.clone(),
        descriptor,
        signature: generic_signature(symbol)?,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: return_annotations,
        visible_parameter_annotations: Vec::new(),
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
        name: symbol.name.clone(),
        type_parameters: Vec::new(),
        parameters: symbol
            .params
            .iter()
            .map(|value| {
                Ok(ValueParameter {
                    name: value.name.clone(),
                    class_name: match &value.vararg_element {
                        Some(_) => "kotlin/Array".to_owned(),
                        None => code::metadata_class(&value.ty)?,
                    },
                    nullable: code::is_nullable(&value.ty),
                    type_parameter: None,
                    arguments: match &value.vararg_element {
                        Some(element) => vec![code::metadata_class(element)?],
                        None => code::type_arguments(&value.ty)?,
                    },
                    declares_default: value.has_default,
                    alias: None,
                    vararg_element: match &value.vararg_element {
                        Some(element) => Some(code::metadata_class(element)?),
                        None => None,
                    },
                })
            })
            .collect::<Result<_, String>>()?,
        return_type: code::metadata_class(&symbol.return_type)?,
        return_arguments: code::type_arguments(&symbol.return_type)?,
        return_nullable: code::is_nullable(&symbol.return_type),
        return_type_parameter: None,
        return_alias: None,
        jvm_descriptor: has_vararg.then_some(jvm_descriptor),
        version_requirement: false,
        flags: visibility_flags(symbol.visibility)
            + if abstract_member {
                ABSTRACT_MODALITY
            } else if open {
                OPEN_MODALITY
            } else {
                0
            },
    };
    Ok((method, lambdas, signature))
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

/// The metadata flags of a visibility: the default, `DEFAULT_FLAGS`, is public. Internal is 0 and
/// private is 2, as the old codegen writes them.
fn visibility_flags(visibility: Visibility) -> i32 {
    match visibility {
        Visibility::Private => 2,
        Visibility::Internal => 0,
        _ => DEFAULT_FLAGS,
    }
}
