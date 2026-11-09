use crate::constant_pool::ConstantPool;

const LDC: u8 = 0x12;
const LDC_W: u8 = 0x13;
const ICONST_0: u8 = 0x03;
const BIPUSH: u8 = 0x10;
const SIPUSH: u8 = 0x11;
const ILOAD: u8 = 0x15;
const ILOAD_0: u8 = 0x1a;
const ALOAD: u8 = 0x19;
const ALOAD_0: u8 = 0x2a;
const ISTORE: u8 = 0x36;
const ISTORE_0: u8 = 0x3b;
const IF_ICMPEQ: u8 = 0x9f;
const IF_ICMPNE: u8 = 0xa0;
const IF_ICMPLT: u8 = 0xa1;
const IF_ICMPGE: u8 = 0xa2;
const IF_ICMPGT: u8 = 0xa3;
const IF_ICMPLE: u8 = 0xa4;
const GOTO: u8 = 0xa7;
const IRETURN: u8 = 0xac;
const RETURN: u8 = 0xb1;
const GETSTATIC: u8 = 0xb2;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKESTATIC: u8 = 0xb8;
const NEW: u8 = 0xbb;
const DUP: u8 = 0x59;
const POP: u8 = 0x57;
const SWAP: u8 = 0x5f;
const IADD: u8 = 0x60;
const ISUB: u8 = 0x64;
const IMUL: u8 = 0x68;
const IDIV: u8 = 0x6c;
const IREM: u8 = 0x70;

/// A method whose code is complete. Pass it to `ClassWriter::add_method`.
pub struct Method {
    pub(crate) access: u16,
    pub(crate) name: u16,
    pub(crate) descriptor: u16,
    pub(crate) code: Code,
    pub(crate) parameter_annotations: Vec<Vec<u16>>,
}

pub(crate) struct Code {
    pub max_stack: u16,
    pub max_locals: u16,
    pub bytes: Vec<u8>,
    pub lines: Vec<(u16, u16)>,
    pub locals: Vec<LocalVariable>,
    /// Offsets of the branch targets, which get a frame in the StackMapTable.
    pub frames: Vec<u16>,
}

pub(crate) struct LocalVariable {
    pub name: u16,
    pub descriptor: u16,
    pub slot: u16,
}

/// An `int` arithmetic instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

/// An integer comparison, as used by `if_icmp<cond>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntCompare {
    Eq,
    Ne,
    Lt,
    Ge,
    Gt,
    Le,
}

impl IntCompare {
    pub fn negate(self) -> Self {
        match self {
            IntCompare::Eq => IntCompare::Ne,
            IntCompare::Ne => IntCompare::Eq,
            IntCompare::Lt => IntCompare::Ge,
            IntCompare::Ge => IntCompare::Lt,
            IntCompare::Gt => IntCompare::Le,
            IntCompare::Le => IntCompare::Gt,
        }
    }

    fn opcode(self) -> u8 {
        match self {
            IntCompare::Eq => IF_ICMPEQ,
            IntCompare::Ne => IF_ICMPNE,
            IntCompare::Lt => IF_ICMPLT,
            IntCompare::Ge => IF_ICMPGE,
            IntCompare::Gt => IF_ICMPGT,
            IntCompare::Le => IF_ICMPLE,
        }
    }
}

/// A position in the code, which jumps refer to before it is placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label(usize);

/// Writes the code of one method. Constant pool entries are requested as instructions are emitted,
/// in the same order ASM requests them.
pub struct MethodWriter<'a> {
    pool: &'a mut ConstantPool,
    access: u16,
    name: u16,
    descriptor: u16,
    code: Vec<u8>,
    depth: i32,
    max_stack: i32,
    max_locals: u16,
    lines: Vec<(u16, u16)>,
    locals: Vec<LocalVariable>,
    parameter_annotations: Vec<Vec<u16>>,
    labels: Vec<Option<usize>>,
    /// Jump operands to patch: (instruction offset, operand offset, target).
    fixups: Vec<(usize, usize, Label)>,
    frames: Vec<usize>,
}

impl<'a> MethodWriter<'a> {
    pub(crate) fn new(pool: &'a mut ConstantPool, access: u16, name: u16, descriptor: u16) -> Self {
        Self {
            pool,
            access,
            name,
            descriptor,
            code: Vec::new(),
            depth: 0,
            max_stack: 0,
            max_locals: 0,
            lines: Vec::new(),
            locals: Vec::new(),
            parameter_annotations: Vec::new(),
            labels: Vec::new(),
            fixups: Vec::new(),
            frames: Vec::new(),
        }
    }

    pub fn ldc_string(&mut self, value: &str) {
        let index = self.pool.string(value);
        match u8::try_from(index) {
            Ok(small) => self.emit(&[LDC, small], 1),
            Err(_) => {
                let [high, low] = index.to_be_bytes();
                self.emit(&[LDC_W, high, low], 1);
            }
        }
    }

    /// Loads the reference in `slot`.
    pub fn load_reference(&mut self, slot: u8) {
        if slot < 4 {
            self.emit(&[ALOAD_0 + slot], 1);
        } else {
            self.emit(&[ALOAD, slot], 1);
        }
    }

    pub fn get_static(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.field_ref(owner, name, descriptor);
        self.emit_indexed(GETSTATIC, index, 1);
    }

    pub fn swap(&mut self) {
        self.emit(&[SWAP], 0);
    }

    pub fn invoke_virtual(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.method_ref(owner, name, descriptor);
        let (arguments, returned) = descriptor_slots(descriptor);
        self.emit_indexed(INVOKEVIRTUAL, index, returned - arguments - 1);
    }

    pub fn invoke_static(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.method_ref(owner, name, descriptor);
        let (arguments, returned) = descriptor_slots(descriptor);
        self.emit_indexed(INVOKESTATIC, index, returned - arguments);
    }

    pub fn return_void(&mut self) {
        self.emit(&[RETURN], 0);
    }

    /// Allocates an uninitialized instance of `class`, which must then be initialized.
    pub fn new_object(&mut self, class: &str) {
        let index = self.pool.class(class);
        self.emit_indexed(NEW, index, 1);
    }

    pub fn dup(&mut self) {
        self.emit(&[DUP], 1);
    }

    pub fn invoke_special(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.method_ref(owner, name, descriptor);
        let (arguments, returned) = descriptor_slots(descriptor);
        self.emit_indexed(INVOKESPECIAL, index, returned - arguments - 1);
    }

    /// Pushes an integer constant, using the shortest form.
    pub fn push_int(&mut self, value: i32) {
        if (-1..=5).contains(&value) {
            let opcode = (i32::from(ICONST_0) + value) as u8;
            self.emit(&[opcode], 1);
        } else if let Ok(byte) = i8::try_from(value) {
            self.emit(&[BIPUSH, byte as u8], 1);
        } else if let Ok(short) = i16::try_from(value) {
            let [high, low] = short.to_be_bytes();
            self.emit(&[SIPUSH, high, low], 1);
        } else {
            let index = self.pool.integer(value);
            match u8::try_from(index) {
                Ok(small) => self.emit(&[LDC, small], 1),
                Err(_) => {
                    let [high, low] = index.to_be_bytes();
                    self.emit(&[LDC_W, high, low], 1);
                }
            }
        }
    }

    /// Loads the `int` in `slot`.
    pub fn load_int(&mut self, slot: u8) {
        if slot < 4 {
            self.emit(&[ILOAD_0 + slot], 1);
        } else {
            self.emit(&[ILOAD, slot], 1);
        }
    }

    /// Stores the `int` on top of the stack into `slot`.
    pub fn store_int(&mut self, slot: u8) {
        if slot < 4 {
            self.emit(&[ISTORE_0 + slot], -1);
        } else {
            self.emit(&[ISTORE, slot], -1);
        }
    }

    pub fn int_op(&mut self, op: IntOp) {
        let opcode = match op {
            IntOp::Add => IADD,
            IntOp::Subtract => ISUB,
            IntOp::Multiply => IMUL,
            IntOp::Divide => IDIV,
            IntOp::Remainder => IREM,
        };
        self.emit(&[opcode], -1);
    }

    pub fn return_int(&mut self) {
        self.emit(&[IRETURN], -1);
    }

    /// Discards the value on top of the stack.
    pub fn pop(&mut self) {
        self.emit(&[POP], -1);
    }

    /// Creates a label that jumps can refer to before it is placed.
    pub fn new_label(&mut self) -> Label {
        self.labels.push(None);
        Label(self.labels.len() - 1)
    }

    /// Places `label` at the next instruction. It becomes a stack map frame.
    pub fn place(&mut self, label: Label) {
        assert!(self.labels[label.0].is_none(), "label placed twice");
        self.labels[label.0] = Some(self.code.len());
        self.frames.push(self.code.len());
    }

    /// Jumps to `target` when the two `int`s on the stack satisfy `condition`.
    pub fn jump_if_int(&mut self, condition: IntCompare, target: Label) {
        self.emit_jump(condition.opcode(), target, -2);
    }

    pub fn goto(&mut self, target: Label) {
        self.emit_jump(GOTO, target, 0);
    }

    /// Maps the following instructions to a source line.
    pub fn line(&mut self, line: u32) {
        let pc = u16::try_from(self.code.len()).expect("method code exceeds 65535 bytes");
        let line = u16::try_from(line).expect("line number exceeds 65535");
        self.lines.push((pc, line));
    }

    pub fn set_max_locals(&mut self, count: u16) {
        self.max_locals = count;
    }

    /// Declares a local that covers the whole method body.
    pub fn local_variable(&mut self, name: &str, descriptor: &str, slot: u16) {
        let name = self.pool.utf8(name);
        let descriptor = self.pool.utf8(descriptor);
        self.locals.push(LocalVariable {
            name,
            descriptor,
            slot,
        });
    }

    /// Declares an annotation on parameter `parameter`. Only the annotation type is written.
    pub fn parameter_annotation(&mut self, parameter: usize, descriptor: &str) {
        let index = self.pool.utf8(descriptor);
        if self.parameter_annotations.len() <= parameter {
            self.parameter_annotations.resize(parameter + 1, Vec::new());
        }
        self.parameter_annotations[parameter].push(index);
    }

    pub fn finish(mut self) -> Method {
        for (instruction, operand, label) in std::mem::take(&mut self.fixups) {
            let target = self.labels[label.0].expect("jump to a label that was never placed");
            let offset = i16::try_from(target as i64 - instruction as i64)
                .expect("jump offset exceeds 16 bits");
            self.code[operand..operand + 2].copy_from_slice(&offset.to_be_bytes());
        }
        let mut frames: Vec<u16> = self
            .frames
            .iter()
            .map(|pc| u16::try_from(*pc).expect("method code exceeds 65535 bytes"))
            .collect();
        frames.sort_unstable();
        frames.dedup();
        assert!(
            frames
                .last()
                .is_none_or(|pc| usize::from(*pc) < self.code.len()),
            "a label was placed after the last instruction"
        );
        Method {
            access: self.access,
            name: self.name,
            descriptor: self.descriptor,
            code: Code {
                max_stack: u16::try_from(self.max_stack).expect("operand stack too deep"),
                max_locals: self.max_locals,
                bytes: self.code,
                lines: self.lines,
                locals: self.locals,
                frames,
            },
            parameter_annotations: self.parameter_annotations,
        }
    }

    fn emit(&mut self, bytes: &[u8], stack_delta: i32) {
        self.code.extend_from_slice(bytes);
        self.depth += stack_delta;
        self.max_stack = self.max_stack.max(self.depth);
    }

    fn emit_indexed(&mut self, opcode: u8, index: u16, stack_delta: i32) {
        let [high, low] = index.to_be_bytes();
        self.emit(&[opcode, high, low], stack_delta);
    }

    fn emit_jump(&mut self, opcode: u8, target: Label, stack_delta: i32) {
        let instruction = self.code.len();
        self.fixups.push((instruction, instruction + 1, target));
        self.emit(&[opcode, 0, 0], stack_delta);
    }
}

/// Returns the operand stack slots taken by the arguments and by the return value of a method
/// descriptor.
fn descriptor_slots(descriptor: &str) -> (i32, i32) {
    let bytes = descriptor.as_bytes();
    let close = descriptor.find(')').expect("method descriptor without `)`");
    let mut arguments = 0;
    let mut i = 1;
    while i < close {
        match bytes[i] {
            b'[' => {
                while bytes[i] == b'[' {
                    i += 1;
                }
                i = skip_type(descriptor, i);
                arguments += 1;
            }
            b'L' => {
                i = skip_type(descriptor, i);
                arguments += 1;
            }
            b'J' | b'D' => {
                i += 1;
                arguments += 2;
            }
            _ => {
                i += 1;
                arguments += 1;
            }
        }
    }
    let returned = match bytes[close + 1] {
        b'V' => 0,
        b'J' | b'D' => 2,
        _ => 1,
    };
    (arguments, returned)
}

fn skip_type(descriptor: &str, start: usize) -> usize {
    match descriptor.as_bytes()[start] {
        b'L' => {
            descriptor[start..]
                .find(';')
                .expect("unterminated class name in descriptor")
                + start
                + 1
        }
        _ => start + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::descriptor_slots;

    #[test]
    fn slots_of_descriptors() {
        assert_eq!(descriptor_slots("()V"), (0, 0));
        assert_eq!(descriptor_slots("(Ljava/lang/Object;)V"), (1, 0));
        assert_eq!(descriptor_slots("([Ljava/lang/String;)V"), (1, 0));
        assert_eq!(descriptor_slots("(JD)J"), (4, 2));
    }
}
