//! Code of one method: the instructions over labels, built from the checked tree. Each expression
//! leaves its value on the stack and reports the JVM descriptor of the value (`V` for none).

use std::collections::HashMap;

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{CodeNode, Insn, LocalVariableNode};
use kt_front::fir::{Argument, Expr, LocalId, Statement};
use kt_front::symbols::{FunctionSymbol, Origin, Owner};
use kt_front::types::Type;

/// The instructions of a method under construction.
#[derive(Default)]
pub struct Code {
    insns: Vec<Insn>,
    label_count: usize,
    lines: Vec<(usize, u32)>,
    locals: Vec<LocalVariableNode>,
    /// The JVM slot and descriptor of each local of the body.
    slots: HashMap<LocalId, (u16, String)>,
    /// The first slot that is free: temporaries are allocated from it and freed after a statement.
    next_slot: u16,
}

impl Code {
    pub fn new_label(&mut self) -> usize {
        self.label_count += 1;
        self.label_count - 1
    }

    pub fn mark(&mut self, label: usize) {
        self.insns.push(Insn::Label(label));
    }

    /// Starts a line: a label at the current position, with the line number.
    pub fn line(&mut self, line: u32) {
        let label = self.new_label();
        self.mark(label);
        self.lines.push((label, line));
    }

    pub fn op(&mut self, opcode: i32) {
        self.insns.push(Insn::Op(opcode));
    }

    pub fn insn(&mut self, insn: Insn) {
        self.insns.push(insn);
    }

    /// Declares a parameter of the body in the next free slot. Its scope runs from `start` to the
    /// end of the method (see `finish`).
    pub fn parameter(&mut self, id: LocalId, name: &str, descriptor: &str, start: usize) {
        let slot = self.next_slot;
        self.slots.insert(id, (slot, descriptor.to_owned()));
        self.locals.push(LocalVariableNode {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        });
        self.next_slot += width(descriptor);
    }

    /// The slot and descriptor of a local that has been declared.
    pub fn slot_of(&self, id: LocalId) -> (u16, String) {
        self.slots
            .get(&id)
            .cloned()
            .expect("a parameter is declared before it is used")
    }

    /// Allocates a temporary of the given descriptor; it is freed by `free_temporaries`.
    fn temporary(&mut self, descriptor: &str) -> u16 {
        let slot = self.next_slot;
        self.next_slot += width(descriptor);
        slot
    }

    pub fn save_slots(&self) -> u16 {
        self.next_slot
    }

    pub fn free_temporaries(&mut self, saved: u16) {
        self.next_slot = saved;
    }

    /// The code, whose local variables end at the label `end`, which is the last one.
    pub fn finish(self, end: usize) -> CodeNode {
        let mut locals = self.locals;
        for local in &mut locals {
            local.end = end;
        }
        CodeNode {
            label_count: self.label_count,
            insns: self.insns,
            handlers: Vec::new(),
            lines: self.lines,
            locals,
        }
    }

    pub fn push_int(&mut self, value: i32) {
        match value {
            -1..=5 => self.op(op::ICONST_0 + value),
            -128..=127 => self.insn(Insn::IntOp(op::BIPUSH, value)),
            -32768..=32767 => self.insn(Insn::IntOp(op::SIPUSH, value)),
            _ => self.insn(Insn::Ldc(Constant::Int(value))),
        }
    }

    fn load(&mut self, descriptor: &str, slot: u16) {
        self.insn(Insn::Var(load_opcode(descriptor), i32::from(slot)));
    }

    fn store(&mut self, descriptor: &str, slot: u16) {
        self.insn(Insn::Var(store_opcode(descriptor), i32::from(slot)));
    }

    /// The return of a value of this descriptor (`RETURN` for `V`).
    pub fn return_value(&mut self, descriptor: &str) {
        self.op(match descriptor {
            "V" => op::RETURN,
            "J" => op::LRETURN,
            "F" => op::FRETURN,
            "D" => op::DRETURN,
            d if is_primitive_int(d) => op::IRETURN,
            _ => op::ARETURN,
        });
    }
}

fn width(descriptor: &str) -> u16 {
    match descriptor {
        "V" => 0,
        "J" | "D" => 2,
        _ => 1,
    }
}

fn is_primitive_int(descriptor: &str) -> bool {
    matches!(descriptor, "I" | "Z" | "C" | "B" | "S")
}

fn load_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "J" => op::LLOAD,
        "F" => op::FLOAD,
        "D" => op::DLOAD,
        d if is_primitive_int(d) => op::ILOAD,
        _ => op::ALOAD,
    }
}

fn store_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "J" => op::LSTORE,
        "F" => op::FSTORE,
        "D" => op::DSTORE,
        d if is_primitive_int(d) => op::ISTORE,
        _ => op::ASTORE,
    }
}

/// Whether the type admits `null`.
pub fn is_nullable(ty: &Type) -> bool {
    match ty {
        Type::Class { nullable, .. } | Type::Param { nullable, .. } => *nullable,
        _ => true,
    }
}

/// The JVM descriptor of a value type, as far as the back end lowers types so far.
pub fn descriptor(ty: &Type) -> Result<String, String> {
    match ty {
        Type::Class { id, .. } => Ok(match id.internal_name().as_str() {
            "kotlin/Unit" | "kotlin/Nothing" => "V".to_owned(),
            "kotlin/Int" => "I".to_owned(),
            "kotlin/Boolean" => "Z".to_owned(),
            "kotlin/Char" => "C".to_owned(),
            "kotlin/Long" => "J".to_owned(),
            "kotlin/Double" => "D".to_owned(),
            "kotlin/Float" => "F".to_owned(),
            "kotlin/String" => "Ljava/lang/String;".to_owned(),
            "kotlin/Any" => "Ljava/lang/Object;".to_owned(),
            other => format!("L{other};"),
        }),
        other => Err(format!("unsupported type {other:?}")),
    }
}

/// The metadata name of a class type: the JVM internal name of the Kotlin class, such as
/// `kotlin/String`.
pub fn metadata_class(ty: &Type) -> Result<String, String> {
    match ty {
        Type::Class { id, .. } => Ok(id.internal_name()),
        other => Err(format!("unsupported type {other:?}")),
    }
}

/// The descriptor of a function's parameters and return type, from its signature.
pub fn function_descriptor(function: &FunctionSymbol<'_>) -> Result<String, String> {
    let mut text = String::from("(");
    for parameter in &function.params {
        if parameter.vararg_element.is_some() {
            return Err(format!(
                "{}: vararg parameters are not lowered yet",
                function.name
            ));
        }
        text.push_str(&descriptor(&parameter.ty)?);
    }
    text.push(')');
    text.push_str(&descriptor(&function.return_type)?);
    Ok(text)
}

/// Lowers an expression. Returns the descriptor of the value it leaves on the stack, or `V`.
pub fn expression(code: &mut Code, facades: &[String], expr: &Expr<'_>) -> Result<String, String> {
    match expr {
        Expr::Const { value, .. } => constant(code, value),
        Expr::GetLocal { id, .. } => {
            let (slot, descriptor) = code
                .slots
                .get(id)
                .cloned()
                .ok_or_else(|| "a local variable is not lowered yet".to_owned())?;
            code.load(&descriptor, slot);
            Ok(descriptor)
        }
        Expr::Call {
            function,
            dispatch,
            extension: None,
            args,
            safe: false,
            ..
        } => {
            if dispatch.is_none() && is_println(function) {
                return println(code, facades, args);
            }
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && class.internal_name() == "kotlin/Int"
                && let Some(opcode) = int_operator(&function.name)
            {
                return int_operation(code, facades, receiver, args, opcode);
            }
            if let (None, Origin::Source { file }) = (dispatch, &function.origin) {
                return call_source_function(code, facades, function, *file, args);
            }
            Err(format!(
                "unsupported call of `{}` at line {}",
                function.name,
                expr.line()
            ))
        }
        Expr::Template { parts, .. } => template(code, facades, parts),
        Expr::If {
            condition,
            then,
            otherwise,
            ty,
            ..
        } if is_unit(ty) => {
            if_statement(code, facades, condition, then, otherwise.as_deref())?;
            Ok("V".to_owned())
        }
        Expr::Return { value, .. } => {
            match value {
                Some(value) => {
                    let descriptor = expression(code, facades, value)?;
                    code.return_value(&descriptor);
                }
                None => code.op(op::RETURN),
            }
            Ok("V".to_owned())
        }
        other => Err(format!("unsupported expression at line {}", other.line())),
    }
}

/// A string template. A single value is `String.valueOf`; otherwise a `StringBuilder` gets each
/// part: a one-character text as a `char`, other text as a `String`, and values by their type.
fn template(code: &mut Code, facades: &[String], parts: &[Expr<'_>]) -> Result<String, String> {
    if let [single] = parts {
        let descriptor = expression(code, facades, single)?;
        let parameter = if descriptor == "I" {
            "I"
        } else {
            "Ljava/lang/Object;"
        };
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "java/lang/String".to_owned(),
            "valueOf".to_owned(),
            format!("({parameter})Ljava/lang/String;"),
            false,
        ));
        return Ok("Ljava/lang/String;".to_owned());
    }
    let builder = "java/lang/StringBuilder";
    code.insn(Insn::Type(op::NEW, builder.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        builder.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    for part in parts {
        let parameter = match part {
            Expr::Const {
                value: kt_front::fir::Constant::String(text),
                ..
            } => {
                let mut chars = text.encode_utf16();
                match (chars.next(), chars.next()) {
                    (Some(unit), None) => {
                        code.push_int(i32::from(unit));
                        "C".to_owned()
                    }
                    _ => {
                        code.insn(Insn::Ldc(Constant::String(text.clone())));
                        "Ljava/lang/String;".to_owned()
                    }
                }
            }
            other => {
                let descriptor = expression(code, facades, other)?;
                match descriptor.as_str() {
                    "I" | "Z" | "C" | "J" | "D" | "F" | "Ljava/lang/String;" => descriptor,
                    _ => "Ljava/lang/Object;".to_owned(),
                }
            }
        };
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            builder.to_owned(),
            "append".to_owned(),
            format!("({parameter})Ljava/lang/StringBuilder;"),
            false,
        ));
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        builder.to_owned(),
        "toString".to_owned(),
        "()Ljava/lang/String;".to_owned(),
        false,
    ));
    Ok("Ljava/lang/String;".to_owned())
}

fn constant(code: &mut Code, value: &kt_front::fir::Constant) -> Result<String, String> {
    use kt_front::fir::Constant as C;
    match value {
        C::String(text) => {
            code.insn(Insn::Ldc(Constant::String(text.clone())));
            Ok("Ljava/lang/String;".to_owned())
        }
        C::Int(number) => {
            code.push_int(*number);
            Ok("I".to_owned())
        }
        C::Boolean(flag) => {
            code.push_int(i32::from(*flag));
            Ok("Z".to_owned())
        }
        other => Err(format!("unsupported constant {other:?}")),
    }
}

fn is_println(function: &FunctionSymbol<'_>) -> bool {
    function.name == "println"
        && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.io")
}

fn int_operator(name: &str) -> Option<i32> {
    Some(match name {
        "plus" => op::IADD,
        "minus" => op::ISUB,
        "times" => op::IMUL,
        "div" => op::IDIV,
        "rem" => op::IREM,
        _ => return None,
    })
}

fn int_operation(
    code: &mut Code,
    facades: &[String],
    receiver: &Expr<'_>,
    args: &[Argument<'_>],
    opcode: i32,
) -> Result<String, String> {
    let [Argument::Value(argument)] = args else {
        return Err("an Int operator takes one argument".to_owned());
    };
    if expression(code, facades, receiver)? != "I" || expression(code, facades, argument)? != "I" {
        return Err("an Int operator over other types is not lowered yet".to_owned());
    }
    code.op(opcode);
    Ok("I".to_owned())
}

fn call_source_function(
    code: &mut Code,
    facades: &[String],
    function: &FunctionSymbol<'_>,
    file: usize,
    args: &[Argument<'_>],
) -> Result<String, String> {
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the function is unknown", function.name))?;
    for argument in args {
        let Argument::Value(value) = argument else {
            return Err(format!(
                "{}: only plain arguments are lowered yet",
                function.name
            ));
        };
        expression(code, facades, value)?;
    }
    let descriptor = function_descriptor(function)?;
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        facade.clone(),
        function.name.clone(),
        descriptor.clone(),
        false,
    ));
    Ok(descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned())
}

/// `println(value)` on `System.out`. A parameter or local is loaded after `System.out`; an `Int`
/// that is not one goes through a temporary local; any other value is computed first and `swap`
/// puts the stream under it.
fn println(code: &mut Code, facades: &[String], args: &[Argument<'_>]) -> Result<String, String> {
    let [Argument::Value(value)] = args else {
        return Err("println takes one argument in this back end".to_owned());
    };
    let out = |code: &mut Code| {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "java/lang/System".to_owned(),
            "out".to_owned(),
            "Ljava/io/PrintStream;".to_owned(),
        ));
    };
    let print = |code: &mut Code, parameter: &str| {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/io/PrintStream".to_owned(),
            "println".to_owned(),
            format!("({parameter})V"),
            false,
        ));
    };
    if matches!(value, Expr::GetLocal { .. }) {
        out(code);
        let pushed = expression(code, facades, value)?;
        print(code, &print_parameter(&pushed)?);
        return Ok("V".to_owned());
    }
    let saved = code.save_slots();
    let pushed = expression(code, facades, value)?;
    if pushed == "I" {
        let temporary = code.temporary("I");
        code.store("I", temporary);
        out(code);
        code.load("I", temporary);
    } else {
        if !width_one(&pushed) {
            return Err("println of a long or double is not lowered yet".to_owned());
        }
        out(code);
        code.op(op::SWAP);
    }
    print(code, &print_parameter(&pushed)?);
    code.free_temporaries(saved);
    Ok("V".to_owned())
}

fn width_one(descriptor: &str) -> bool {
    width(descriptor) == 1
}

/// The parameter type of `println` for a value: its primitive type, or `Object` for references.
fn print_parameter(descriptor: &str) -> Result<String, String> {
    Ok(match descriptor {
        "I" | "Z" | "C" | "J" | "D" | "F" => descriptor.to_owned(),
        "V" => return Err("println of a value without a type".to_owned()),
        _ => "Ljava/lang/Object;".to_owned(),
    })
}

fn is_unit(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")
}

/// `if (condition) then else otherwise` as a statement. The condition jumps to the `else` (or the
/// end) on its negation; the `then` branch ends with a `goto` unless it returns.
fn if_statement(
    code: &mut Code,
    facades: &[String],
    condition: &Expr<'_>,
    then: &Expr<'_>,
    otherwise: Option<&Expr<'_>>,
) -> Result<(), String> {
    let else_label = code.new_label();
    jump(code, facades, condition, else_label, false)?;
    branch(code, facades, then)?;
    match otherwise {
        Some(otherwise) => {
            let end = code.new_label();
            if !ends_with_return(then) {
                code.insn(Insn::Jump(op::GOTO, end));
            }
            code.mark(else_label);
            branch(code, facades, otherwise)?;
            code.mark(end);
        }
        None => code.mark(else_label),
    }
    Ok(())
}

/// A branch of an `if`: a block's statements, or one expression as a statement.
fn branch(code: &mut Code, facades: &[String], expr: &Expr<'_>) -> Result<(), String> {
    match expr {
        Expr::Block { statements, .. } => {
            for statement_ in statements {
                statement(code, facades, statement_)?;
            }
            Ok(())
        }
        other => statement(code, facades, &Statement::Expr(other.clone())),
    }
}

fn ends_with_return(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Return { .. } => true,
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if ends_with_return(last))
        }
        _ => false,
    }
}

/// Jumps to `label` when the condition is `when_true`, and falls through otherwise. Comparisons of
/// `Int` and `Boolean` values are one `if_icmp`; `&&` and `||` jump as kotlinc does.
fn jump(
    code: &mut Code,
    facades: &[String],
    condition: &Expr<'_>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::{ComparisonOperator as Cmp, EqualityOperator as Eq};
    match condition {
        Expr::Comparison {
            operator,
            left,
            right,
            ..
        } => {
            operands(code, facades, left, right)?;
            let operator = match (operator, when_true) {
                (Cmp::Less, true) | (Cmp::GreaterOrEqual, false) => op::IF_ICMPLT,
                (Cmp::Less, false) | (Cmp::GreaterOrEqual, true) => op::IF_ICMPGE,
                (Cmp::Greater, true) | (Cmp::LessOrEqual, false) => op::IF_ICMPGT,
                (Cmp::Greater, false) | (Cmp::LessOrEqual, true) => op::IF_ICMPLE,
            };
            code.insn(Insn::Jump(operator, label));
            Ok(())
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } => {
            operands(code, facades, left, right)?;
            let equal = matches!(operator, Eq::Equals | Eq::Identity);
            let jump_when_equal = equal == when_true;
            code.insn(Insn::Jump(
                if jump_when_equal {
                    op::IF_ICMPEQ
                } else {
                    op::IF_ICMPNE
                },
                label,
            ));
            Ok(())
        }
        Expr::And { left, right, .. } if !when_true => {
            jump(code, facades, left, label, false)?;
            jump(code, facades, right, label, false)
        }
        Expr::Or { left, right, .. } if when_true => {
            jump(code, facades, left, label, true)?;
            jump(code, facades, right, label, true)
        }
        Expr::And { left, right, .. } => {
            let skip = code.new_label();
            jump(code, facades, left, skip, false)?;
            jump(code, facades, right, label, true)?;
            code.mark(skip);
            Ok(())
        }
        Expr::Or { left, right, .. } => {
            let skip = code.new_label();
            jump(code, facades, left, skip, true)?;
            jump(code, facades, right, label, false)?;
            code.mark(skip);
            Ok(())
        }
        other => {
            let descriptor = expression(code, facades, other)?;
            if descriptor != "Z" {
                return Err("a condition that is not Boolean is not lowered yet".to_owned());
            }
            code.insn(Insn::Jump(
                if when_true { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
    }
}

/// Pushes two `Int` (or `Boolean`) operands of a comparison.
fn operands(
    code: &mut Code,
    facades: &[String],
    left: &Expr<'_>,
    right: &Expr<'_>,
) -> Result<(), String> {
    let first = expression(code, facades, left)?;
    let second = expression(code, facades, right)?;
    if first != second || !matches!(first.as_str(), "I" | "Z" | "C") {
        return Err("a comparison of other types is not lowered yet".to_owned());
    }
    Ok(())
}

/// A statement of a block. Each one starts a line; temporaries of a statement are freed after it.
pub fn statement(
    code: &mut Code,
    facades: &[String],
    statement: &Statement<'_>,
) -> Result<(), String> {
    match statement {
        Statement::Expr(Expr::If {
            condition,
            then,
            otherwise,
            line,
            ..
        }) => {
            code.line(*line);
            if_statement(code, facades, condition, then, otherwise.as_deref())
        }
        Statement::Expr(Expr::Block { statements, .. }) => {
            for inner in statements {
                self::statement(code, facades, inner)?;
            }
            Ok(())
        }
        Statement::Expr(expr) => {
            code.line(expr.line());
            let saved = code.save_slots();
            let pushed = expression(code, facades, expr)?;
            if pushed != "V" {
                return Err("discarded values are not lowered yet".to_owned());
            }
            code.free_temporaries(saved);
            Ok(())
        }
        _ => Err("this statement is not lowered yet".to_owned()),
    }
}
