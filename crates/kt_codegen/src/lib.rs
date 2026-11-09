//! Lowers the parsed Kotlin AST to the JVM class file and metadata that kotlinc 2.4.21 writes for a
//! file facade.

use std::fmt;

use kt_classfile::{AnnotationValue, ClassWriter, IntCompare, IntOp, MethodWriter};
use kt_metadata::{
    FunctionSignature, METADATA_VERSION, ValueParameter, encode_file_facade, serialize_module,
};
use kt_syntax::{BinaryOp, Call, CompareOp, Condition, Expr, File, Function, Part, Statement};

const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;
const ACC_FINAL: u16 = 0x0010;
const ACC_SUPER: u16 = 0x0020;
const ACC_SYNTHETIC: u16 = 0x1000;

/// Class file version of Java 8, the default JVM target of kotlinc 2.4.
const JAVA_8_MAJOR_VERSION: u16 = 52;
/// `k` of `kotlin.Metadata`: 2 marks a file facade.
const FILE_FACADE_KIND: i32 = 2;
/// `xi` of `kotlin.Metadata` for a plain file facade.
const FILE_FACADE_EXTRA_FLAGS: i32 = 48;

const INTRINSICS: &str = "kotlin/jvm/internal/Intrinsics";
const NOT_NULL_ANNOTATION: &str = "Lorg/jetbrains/annotations/NotNull;";
const STRING_BUILDER: &str = "java/lang/StringBuilder";
const STRING_DESCRIPTOR: &str = "Ljava/lang/String;";
const PRINT_STREAM: &str = "java/io/PrintStream";
const SYSTEM_OUT: (&str, &str, &str) = ("java/lang/System", "out", "Ljava/io/PrintStream;");

#[derive(Debug, Clone)]
pub struct Options {
    /// File name of the source, such as `main.kt`. It names the facade class and the SourceFile.
    pub source_file: String,
    /// Module name, which names the `.kotlin_module` file. kotlinc uses `main` by default.
    pub module_name: String,
}

/// A generated file, relative to the output directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodegenError {
    pub line: u32,
    pub message: String,
}

impl fmt::Display for CodegenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for CodegenError {}

/// The types the subset knows about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ty {
    Unit,
    Int,
    String,
}

impl Ty {
    fn from_name(name: &str) -> Option<Ty> {
        match name {
            "Unit" => Some(Ty::Unit),
            "Int" => Some(Ty::Int),
            "String" => Some(Ty::String),
            _ => None,
        }
    }

    fn descriptor(self) -> &'static str {
        match self {
            Ty::Unit => "V",
            Ty::Int => "I",
            Ty::String => STRING_DESCRIPTOR,
        }
    }

    /// JVM internal name of the class kotlinc records for this type in the metadata.
    fn metadata_class(self) -> &'static str {
        match self {
            Ty::Unit => "kotlin/Unit",
            Ty::Int => "kotlin/Int",
            Ty::String => "kotlin/String",
        }
    }
}

/// Everything lowering needs to know about the file's functions.
struct Context {
    facade: String,
    functions: Vec<Signature>,
}

struct Signature {
    name: String,
    parameter_names: Vec<String>,
    parameters: Vec<Ty>,
    return_type: Ty,
}

/// The parameters of the function being lowered. Parameter `i` is in slot `i`, because every
/// supported parameter type takes one slot.
struct Scope {
    parameters: Vec<(String, Ty)>,
}

impl Scope {
    fn lookup(&self, name: &str) -> Option<(u8, Ty)> {
        self.parameters
            .iter()
            .position(|(parameter, _)| parameter == name)
            .map(|index| {
                (
                    u8::try_from(index).expect("too many parameters"),
                    self.parameters[index].1,
                )
            })
    }
}

pub fn compile(file: &File, options: &Options) -> Result<Vec<Output>, CodegenError> {
    let first_line = file.functions.first().map_or(1, |function| function.line);
    if file.functions.is_empty() {
        return Err(unsupported(first_line, "files without top-level functions"));
    }
    let mut signatures = Vec::with_capacity(file.functions.len());
    for (index, function) in file.functions.iter().enumerate() {
        if file.functions[..index]
            .iter()
            .any(|f| f.name == function.name)
        {
            return Err(unsupported(function.line, "overloaded functions"));
        }
        signatures.push(signature_of(function)?);
    }
    let facade = facade_class_name(&options.source_file);
    let context = Context {
        facade: facade.clone(),
        functions: signatures,
    };

    for function in &file.functions {
        check_function(&context, function)?;
    }

    let mut class = ClassWriter::new(
        ACC_PUBLIC | ACC_FINAL | ACC_SUPER,
        &facade,
        "java/lang/Object",
        JAVA_8_MAJOR_VERSION,
    );
    for function in &file.functions {
        lower_function(&mut class, &context, function);
    }
    if file.functions.iter().any(|f| f.name == "main") {
        add_main_entry_point(&mut class, &facade);
    }

    let metadata: Vec<FunctionSignature> =
        context.functions.iter().map(metadata_signature).collect();
    let (d1, d2) = encode_file_facade(&metadata);
    class.visit_annotation(
        "Lkotlin/Metadata;",
        vec![
            ("mv", AnnotationValue::Ints(METADATA_VERSION.to_vec())),
            ("k", AnnotationValue::Int(FILE_FACADE_KIND)),
            ("xi", AnnotationValue::Int(FILE_FACADE_EXTRA_FLAGS)),
            ("d1", AnnotationValue::Strings(d1)),
            ("d2", AnnotationValue::Strings(d2)),
        ],
    );
    class.visit_source(&options.source_file);

    Ok(vec![
        Output {
            path: format!("{facade}.class"),
            bytes: class.to_bytes(),
        },
        Output {
            path: format!("META-INF/{}.kotlin_module", options.module_name),
            bytes: serialize_module("", &[facade.as_str()]),
        },
    ])
}

/// The JVM class of a file facade: the file name without `.kt`, capitalized, plus `Kt`.
pub fn facade_class_name(source_file: &str) -> String {
    let stem = source_file.strip_suffix(".kt").unwrap_or(source_file);
    let mut chars = stem.chars();
    let mut name = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    };
    name.push_str("Kt");
    name
}

fn signature_of(function: &Function) -> Result<Signature, CodegenError> {
    let return_type = match &function.return_type {
        None => Ty::Unit,
        Some(name) => match Ty::from_name(name) {
            Some(Ty::String) | None => {
                return Err(unsupported(function.line, format!("return type `{name}`")));
            }
            Some(ty) => ty,
        },
    };
    let mut parameters = Vec::with_capacity(function.parameters.len());
    let parameter_names = function.parameters.iter().map(|p| p.name.clone()).collect();
    for parameter in &function.parameters {
        match Ty::from_name(&parameter.type_name) {
            Some(Ty::Unit) | None => {
                return Err(unsupported(
                    parameter.line,
                    format!("parameter type `{}`", parameter.type_name),
                ));
            }
            Some(ty) => parameters.push(ty),
        }
    }
    Ok(Signature {
        name: function.name.clone(),
        parameter_names,
        parameters,
        return_type,
    })
}

fn metadata_signature(signature: &Signature) -> FunctionSignature {
    FunctionSignature {
        name: signature.name.clone(),
        parameters: signature
            .parameters
            .iter()
            .zip(&signature.parameter_names)
            .map(|(ty, name)| ValueParameter {
                name: name.clone(),
                class_name: ty.metadata_class().to_owned(),
            })
            .collect(),
        return_type: signature.return_type.metadata_class().to_owned(),
    }
}

/// Checks a function's body, so that lowering never has to guess.
fn check_function(context: &Context, function: &Function) -> Result<(), CodegenError> {
    let signature = context
        .functions
        .iter()
        .find(|signature| signature.name == function.name)
        .expect("every function has a signature");
    let scope = scope_of(function, signature);
    check_statements(context, &scope, signature, &function.body)?;
    if signature.return_type != Ty::Unit && !always_returns(&function.body) {
        return Err(unsupported(
            function.end_line,
            "a function body that does not end in return",
        ));
    }
    Ok(())
}

fn scope_of(function: &Function, signature: &Signature) -> Scope {
    Scope {
        parameters: function
            .parameters
            .iter()
            .zip(&signature.parameters)
            .map(|(parameter, ty)| (parameter.name.clone(), *ty))
            .collect(),
    }
}

fn check_statements(
    context: &Context,
    scope: &Scope,
    signature: &Signature,
    statements: &[Statement],
) -> Result<(), CodegenError> {
    for statement in statements {
        match statement {
            Statement::Expr { expr, line } => match expr {
                Expr::Call(call) if call.callee == "println" => {
                    check_println(context, scope, call, *line)?
                }
                Expr::Call(_) => {
                    check_value(context, scope, expr, *line)?;
                }
                _ => return Err(unsupported(*line, "expression statements other than calls")),
            },
            Statement::Return { value, line } => match (value, signature.return_type) {
                (None, Ty::Unit) => {}
                (Some(value), Ty::Int) => {
                    if check_value(context, scope, value, *line)? != Ty::Int {
                        return Err(unsupported(*line, "returning a value of another type"));
                    }
                }
                _ => return Err(unsupported(*line, "return with a value of another type")),
            },
            Statement::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                check_condition(context, scope, condition)?;
                check_statements(context, scope, signature, then_body)?;
                if let Some(else_body) = else_body {
                    check_statements(context, scope, signature, else_body)?;
                }
            }
        }
    }
    Ok(())
}

fn check_condition(
    context: &Context,
    scope: &Scope,
    condition: &Condition,
) -> Result<(), CodegenError> {
    let left = check_value(context, scope, &condition.left, condition.line)?;
    let right = check_value(context, scope, &condition.right, condition.line)?;
    if left == Ty::Int && right == Ty::Int {
        Ok(())
    } else {
        Err(unsupported(
            condition.line,
            "comparison of values other than Int",
        ))
    }
}

/// Whether every path through `statements` ends in a `return`.
fn always_returns(statements: &[Statement]) -> bool {
    match statements.last() {
        Some(Statement::Return { .. }) => true,
        Some(Statement::If {
            then_body,
            else_body: Some(else_body),
            ..
        }) => always_returns(then_body) && always_returns(else_body),
        _ => false,
    }
}

fn check_println(
    context: &Context,
    scope: &Scope,
    call: &Call,
    line: u32,
) -> Result<(), CodegenError> {
    match call.args.as_slice() {
        [arg] => match check_value(context, scope, arg, line)? {
            Ty::String | Ty::Int => Ok(()),
            Ty::Unit => Err(unsupported(line, "printing a Unit value")),
        },
        _ => Err(unsupported(line, "println with other than one argument")),
    }
}

/// Returns the type of a value expression, checking everything it refers to.
fn check_value(
    context: &Context,
    scope: &Scope,
    value: &Expr,
    line: u32,
) -> Result<Ty, CodegenError> {
    match value {
        Expr::String(_) => Ok(Ty::String),
        Expr::Int(_) => Ok(Ty::Int),
        Expr::Template(parts) => {
            for part in parts {
                if let Part::Name(name) = part {
                    match scope.lookup(name) {
                        Some((_, Ty::String)) => {}
                        Some(_) => {
                            return Err(unsupported(line, "templates over non-String values"));
                        }
                        None => return Err(unsupported(line, format!("reference to `{name}`"))),
                    }
                }
            }
            Ok(Ty::String)
        }
        Expr::Name(name) => scope
            .lookup(name)
            .map(|(_, ty)| ty)
            .ok_or_else(|| unsupported(line, format!("reference to `{name}`"))),
        Expr::Binary {
            left, right, line, ..
        } => {
            let left_ty = check_value(context, scope, left, *line)?;
            let right_ty = check_value(context, scope, right, *line)?;
            if left_ty == Ty::Int && right_ty == Ty::Int {
                Ok(Ty::Int)
            } else {
                Err(unsupported(*line, "arithmetic on values other than Int"))
            }
        }
        Expr::Call(call) => {
            if call.callee == "println" {
                return Err(unsupported(call.line, "println used as a value"));
            }
            let callee = context
                .functions
                .iter()
                .find(|signature| signature.name == call.callee)
                .ok_or_else(|| unsupported(call.line, format!("call to `{}`", call.callee)))?;
            if callee.parameters.len() != call.args.len() {
                return Err(unsupported(
                    call.line,
                    format!(
                        "call to `{}` with {} arguments",
                        call.callee,
                        call.args.len()
                    ),
                ));
            }
            for (arg, expected) in call.args.iter().zip(&callee.parameters) {
                if check_value(context, scope, arg, call.line)? != *expected {
                    return Err(unsupported(call.line, "argument of another type"));
                }
            }
            Ok(callee.return_type)
        }
    }
}

fn lower_function(class: &mut ClassWriter, context: &Context, function: &Function) {
    let signature = context
        .functions
        .iter()
        .find(|signature| signature.name == function.name)
        .expect("every function has a signature");
    let descriptor = function_descriptor(&signature.parameters, signature.return_type);
    let mut method = class.method(
        ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        &function.name,
        &descriptor,
    );
    let scope = scope_of(function, signature);
    for (index, (_, ty)) in scope.parameters.iter().enumerate() {
        if *ty == Ty::String {
            method.parameter_annotation(index, NOT_NULL_ANNOTATION);
        }
    }
    for (slot, (name, ty)) in scope.parameters.iter().enumerate() {
        if *ty == Ty::String {
            let slot = u8::try_from(slot).expect("too many parameters");
            method.load_reference(slot);
            method.ldc_string(name);
            method.invoke_static(
                INTRINSICS,
                "checkNotNullParameter",
                "(Ljava/lang/Object;Ljava/lang/String;)V",
            );
        }
    }

    let mut frame = Frame::new(scope.parameters.len());
    lower_statements(&mut method, context, &scope, &mut frame, &function.body);
    if !always_returns(&function.body) {
        method.line(function.end_line);
        method.return_void();
    }

    method.set_max_locals(frame.max_slots);
    for (slot, (name, ty)) in scope.parameters.iter().enumerate() {
        let slot = u16::try_from(slot).expect("too many parameters");
        method.local_variable(name, ty.descriptor(), slot);
    }
    let finished = method.finish();
    class.add_method(finished);
}

/// Slots of the method being written: parameters first, then temporaries for each statement.
struct Frame {
    parameter_slots: u8,
    next_temp: u8,
    max_slots: u16,
}

impl Frame {
    fn new(parameters: usize) -> Self {
        let parameter_slots = u8::try_from(parameters).expect("too many parameters");
        Self {
            parameter_slots,
            next_temp: parameter_slots,
            max_slots: u16::from(parameter_slots),
        }
    }

    fn temporary(&mut self) -> u8 {
        let slot = self.next_temp;
        self.next_temp += 1;
        self.max_slots = self.max_slots.max(u16::from(self.next_temp));
        slot
    }
}

fn function_descriptor(parameters: &[Ty], return_type: Ty) -> String {
    let mut descriptor = String::from("(");
    for ty in parameters {
        descriptor.push_str(ty.descriptor());
    }
    descriptor.push(')');
    descriptor.push_str(return_type.descriptor());
    descriptor
}

/// The `public static void main(String[])` kotlinc adds for `fun main()`. It comes after all the
/// other functions.
fn add_main_entry_point(class: &mut ClassWriter, facade: &str) {
    let mut entry = class.method(
        ACC_PUBLIC | ACC_STATIC | ACC_SYNTHETIC,
        "main",
        "([Ljava/lang/String;)V",
    );
    entry.invoke_static(facade, "main", "()V");
    entry.return_void();
    entry.local_variable("args", "[Ljava/lang/String;", 0);
    entry.set_max_locals(1);
    let finished = entry.finish();
    class.add_method(finished);
}

fn lower_statements(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    frame: &mut Frame,
    statements: &[Statement],
) {
    for statement in statements {
        frame.next_temp = frame.parameter_slots;
        lower_statement(method, context, scope, frame, statement);
    }
}

fn lower_statement(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    frame: &mut Frame,
    statement: &Statement,
) {
    match statement {
        Statement::Expr {
            expr: Expr::Call(call),
            line,
        } => {
            if call.callee == "println" {
                lower_println(method, context, scope, frame, &call.args[0], *line);
            } else {
                method.line(*line);
                let ty = push_value(method, context, scope, &Expr::Call(call.clone()));
                if ty != Ty::Unit {
                    method.pop();
                }
            }
        }
        Statement::Expr { .. } => unreachable!("checked before lowering"),
        Statement::Return { value, line } => {
            method.line(*line);
            match value {
                None => method.return_void(),
                Some(value) => {
                    push_value(method, context, scope, value);
                    method.return_int();
                }
            }
        }
        Statement::If {
            condition,
            then_body,
            else_body,
            line,
        } => lower_if(
            method,
            context,
            scope,
            frame,
            condition,
            then_body,
            else_body.as_deref(),
            *line,
        ),
    }
}

/// Lowers `if`. The condition jumps past the then block when it is false, which is the negated
/// comparison kotlinc emits. A then block that falls through jumps over the else block.
#[allow(clippy::too_many_arguments)]
fn lower_if(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    frame: &mut Frame,
    condition: &Condition,
    then_body: &[Statement],
    else_body: Option<&[Statement]>,
    line: u32,
) {
    method.line(line);
    let else_label = method.new_label();
    push_value(method, context, scope, &condition.left);
    push_value(method, context, scope, &condition.right);
    method.jump_if_int(int_compare(condition.op).negate(), else_label);
    lower_statements(method, context, scope, frame, then_body);
    match else_body {
        None => method.place(else_label),
        Some(else_body) => {
            let end = method.new_label();
            let then_falls_through = !always_returns(then_body);
            if then_falls_through {
                method.goto(end);
            }
            method.place(else_label);
            lower_statements(method, context, scope, frame, else_body);
            if then_falls_through {
                method.place(end);
            }
        }
    }
}

fn int_compare(op: CompareOp) -> IntCompare {
    match op {
        CompareOp::Eq => IntCompare::Eq,
        CompareOp::Ne => IntCompare::Ne,
        CompareOp::Lt => IntCompare::Lt,
        CompareOp::Le => IntCompare::Le,
        CompareOp::Gt => IntCompare::Gt,
        CompareOp::Ge => IntCompare::Ge,
    }
}

/// Lowers `println(<value>)`.
///
/// A parameter is loaded after `System.out`. A `String` value is computed first and `System.out` is
/// swapped under it. An `Int` call or expression is stored in a temporary local first.
fn lower_println(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    frame: &mut Frame,
    arg: &Expr,
    line: u32,
) {
    method.line(line);
    let (owner, name, field) = SYSTEM_OUT;
    match (arg, check_value_for_lowering(context, scope, arg)) {
        (Expr::Name(name_of_parameter), Ty::String) => {
            method.get_static(owner, name, field);
            let (slot, _) = scope.lookup(name_of_parameter).expect("checked");
            method.load_reference(slot);
            method.invoke_virtual(PRINT_STREAM, "println", "(Ljava/lang/Object;)V");
        }
        (Expr::Name(name_of_parameter), Ty::Int) => {
            method.get_static(owner, name, field);
            let (slot, _) = scope.lookup(name_of_parameter).expect("checked");
            method.load_int(slot);
            method.invoke_virtual(PRINT_STREAM, "println", "(I)V");
        }
        (value, Ty::Int) => {
            push_value(method, context, scope, value);
            let slot = frame.temporary();
            method.store_int(slot);
            method.get_static(owner, name, field);
            method.load_int(slot);
            method.invoke_virtual(PRINT_STREAM, "println", "(I)V");
        }
        (value, _) => {
            push_value(method, context, scope, value);
            method.get_static(owner, name, field);
            method.swap();
            method.invoke_virtual(PRINT_STREAM, "println", "(Ljava/lang/Object;)V");
        }
    }
}

/// The type of a value that has passed `check_value`.
fn check_value_for_lowering(context: &Context, scope: &Scope, value: &Expr) -> Ty {
    check_value(context, scope, value, 0).expect("checked before lowering")
}

/// Pushes the value of an expression and returns its type.
fn push_value(method: &mut MethodWriter<'_>, context: &Context, scope: &Scope, value: &Expr) -> Ty {
    match value {
        Expr::String(text) => {
            method.ldc_string(text);
            Ty::String
        }
        Expr::Int(number) => {
            method.push_int(*number);
            Ty::Int
        }
        Expr::Name(name) => {
            let (slot, ty) = scope.lookup(name).expect("checked");
            match ty {
                Ty::Int => method.load_int(slot),
                _ => method.load_reference(slot),
            }
            ty
        }
        Expr::Template(parts) => {
            push_template(method, scope, parts);
            Ty::String
        }
        Expr::Binary {
            op, left, right, ..
        } => {
            push_value(method, context, scope, left);
            push_value(method, context, scope, right);
            method.int_op(int_op(*op));
            Ty::Int
        }
        Expr::Call(call) => {
            let callee = context
                .functions
                .iter()
                .find(|signature| signature.name == call.callee)
                .expect("checked");
            for arg in &call.args {
                push_value(method, context, scope, arg);
            }
            let descriptor = function_descriptor(&callee.parameters, callee.return_type);
            method.invoke_static(&context.facade, &callee.name, &descriptor);
            callee.return_type
        }
    }
}

fn int_op(op: BinaryOp) -> IntOp {
    match op {
        BinaryOp::Add => IntOp::Add,
        BinaryOp::Subtract => IntOp::Subtract,
        BinaryOp::Multiply => IntOp::Multiply,
        BinaryOp::Divide => IntOp::Divide,
        BinaryOp::Remainder => IntOp::Remainder,
    }
}

/// Pushes a template. A single `$name` is `String.valueOf`. Other templates are built with a
/// `StringBuilder`: a one-character literal is appended as a `char`, a longer one as a `String`, and
/// each reference as a `String`.
fn push_template(method: &mut MethodWriter<'_>, scope: &Scope, parts: &[Part]) {
    if let [Part::Name(name)] = parts {
        let (slot, _) = scope.lookup(name).expect("checked");
        method.load_reference(slot);
        method.invoke_static(
            "java/lang/String",
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
        );
        return;
    }
    method.new_object(STRING_BUILDER);
    method.dup();
    method.invoke_special(STRING_BUILDER, "<init>", "()V");
    for part in parts {
        match part {
            Part::Text(text) if text.chars().count() == 1 => {
                let code = text.chars().next().map_or(0, |c| c as i32);
                method.push_int(code);
                method.invoke_virtual(STRING_BUILDER, "append", "(C)Ljava/lang/StringBuilder;");
            }
            Part::Text(text) => {
                method.ldc_string(text);
                method.invoke_virtual(
                    STRING_BUILDER,
                    "append",
                    "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
                );
            }
            Part::Name(name) => {
                let (slot, _) = scope.lookup(name).expect("checked");
                method.load_reference(slot);
                method.invoke_virtual(
                    STRING_BUILDER,
                    "append",
                    "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
                );
            }
        }
    }
    method.invoke_virtual(STRING_BUILDER, "toString", "()Ljava/lang/String;");
}

fn unsupported(line: u32, what: impl Into<String>) -> CodegenError {
    CodegenError {
        line,
        message: format!("{} is not supported yet", what.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::facade_class_name;

    #[test]
    fn facade_names() {
        assert_eq!(facade_class_name("main.kt"), "MainKt");
        assert_eq!(facade_class_name("util.kt"), "UtilKt");
    }
}
