//! Code of one method: the instructions over labels, built from the checked tree. Each expression
//! leaves its value on the stack and reports the JVM descriptor of the value (`V` for none).

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{CodeNode, Insn};
use kt_front::fir::{Argument, Expr, Statement};
use kt_front::types::Type;

/// The instructions of a method under construction.
#[derive(Default)]
pub struct Code {
    insns: Vec<Insn>,
    label_count: usize,
    lines: Vec<(usize, u32)>,
    locals: Vec<kt_asm::tree::LocalVariableNode>,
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

    pub fn finish(self) -> CodeNode {
        CodeNode {
            label_count: self.label_count,
            insns: self.insns,
            handlers: Vec::new(),
            lines: self.lines,
            locals: self.locals,
        }
    }

    pub fn insn(&mut self, insn: Insn) {
        self.insns.push(insn);
    }

    fn push_int(&mut self, value: i32) {
        match value {
            -1..=5 => self.op(op::ICONST_0 + value),
            -128..=127 => self.insns.push(Insn::IntOp(op::BIPUSH, value)),
            -32768..=32767 => self.insns.push(Insn::IntOp(op::SIPUSH, value)),
            _ => self.insns.push(Insn::Ldc(Constant::Int(value))),
        }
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

/// Whether the value is of a category-1 type (one stack slot).
fn is_single_slot(descriptor: &str) -> bool {
    !matches!(descriptor, "J" | "D")
}

/// Lowers an expression. Returns the descriptor of the value it leaves on the stack, or `V`.
pub fn expression(code: &mut Code, expr: &Expr) -> Result<String, String> {
    match expr {
        Expr::Const { value, .. } => constant(code, value),
        Expr::Call {
            function,
            dispatch: None,
            extension: None,
            args,
            safe: false,
            ..
        } if is_println(function) => println(code, args),
        other => Err(format!("unsupported expression at line {}", other.line())),
    }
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

fn is_println(function: &kt_front::symbols::FunctionSymbol<'_>) -> bool {
    function.name == "println"
        && matches!(&function.owner, kt_front::symbols::Owner::Package { package, .. } if package == "kotlin.io")
}

/// `println(value)` on `System.out`: a parameter or local is loaded after `System.out`, any other
/// value is computed first and `swap` puts the stream under it.
fn println(code: &mut Code, args: &[Argument<'_>]) -> Result<String, String> {
    let [Argument::Value(value)] = args else {
        return Err("println takes one argument in this back end".to_owned());
    };
    let direct = matches!(value, Expr::GetLocal { .. });
    let out = |code: &mut Code| {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "java/lang/System".to_owned(),
            "out".to_owned(),
            "Ljava/io/PrintStream;".to_owned(),
        ));
    };
    if direct {
        out(code);
    }
    let pushed = expression(code, value)?;
    if !direct {
        if !is_single_slot(&pushed) {
            return Err("println of a long or double is not lowered yet".to_owned());
        }
        out(code);
        code.op(op::SWAP);
    }
    let parameter = match pushed.as_str() {
        "I" | "Z" | "C" | "J" | "D" | "F" => pushed.clone(),
        _ => "Ljava/lang/Object;".to_owned(),
    };
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/io/PrintStream".to_owned(),
        "println".to_owned(),
        format!("({parameter})V"),
        false,
    ));
    Ok("V".to_owned())
}

/// A function body: each statement starts a line, the closing line is the block's end, and a
/// function returning `Unit` ends with `return`.
pub fn body(code: &mut Code, statements: &[Statement<'_>], end_line: u32) -> Result<(), String> {
    for statement in statements {
        match statement {
            Statement::Expr(expr) => {
                code.line(expr.line());
                let pushed = expression(code, expr)?;
                if pushed != "V" {
                    return Err("discarded values are not lowered yet".to_owned());
                }
            }
            _ => return Err("this statement is not lowered yet".to_owned()),
        }
    }
    code.line(end_line);
    Ok(())
}
