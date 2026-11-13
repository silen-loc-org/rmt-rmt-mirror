use crate::class_writer::stack_map_body;
use crate::constant_pool::{Bootstrap, ConstantPool};

const ACONST_NULL: u8 = 0x01;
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
const ASTORE: u8 = 0x3a;
const ASTORE_0: u8 = 0x4b;
const IINC: u8 = 0x84;
const IFEQ: u8 = 0x99;
const IF_ICMPEQ: u8 = 0x9f;
const IF_ICMPNE: u8 = 0xa0;
const IF_ICMPLT: u8 = 0xa1;
const IF_ICMPGE: u8 = 0xa2;
const IF_ICMPGT: u8 = 0xa3;
const IF_ICMPLE: u8 = 0xa4;
const IFNONNULL: u8 = 0xc7;
const GOTO: u8 = 0xa7;
const TABLESWITCH: u8 = 0xaa;
const LOOKUPSWITCH: u8 = 0xab;
const IRETURN: u8 = 0xac;
const ARETURN: u8 = 0xb0;
const RETURN: u8 = 0xb1;
const GETSTATIC: u8 = 0xb2;
const PUTFIELD: u8 = 0xb5;
const PUTSTATIC: u8 = 0xb3;
const GETFIELD: u8 = 0xb4;
const NOP: u8 = 0x00;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKESTATIC: u8 = 0xb8;
const INVOKEINTERFACE: u8 = 0xb9;
const INVOKEDYNAMIC: u8 = 0xba;
const NEW: u8 = 0xbb;
const CHECKCAST: u8 = 0xc0;
const ANEWARRAY: u8 = 0xbd;
const AASTORE: u8 = 0x53;
const INSTANCEOF: u8 = 0xc1;
const ATHROW: u8 = 0xbf;
const IF_ACMPEQ: u8 = 0xa5;
const IF_ACMPNE: u8 = 0xa6;
const IAND: u8 = 0x7e;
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
    pub(crate) annotations: Vec<u16>,
    pub(crate) signature: Option<u16>,
}

pub(crate) struct Code {
    pub max_stack: u16,
    pub max_locals: u16,
    pub bytes: Vec<u8>,
    pub lines: Vec<(u16, u16)>,
    pub locals: Vec<LocalEntry>,
    pub entry_locals: Vec<VerificationType>,
    pub frames: Vec<Frame>,
}

pub(crate) struct LocalEntry {
    pub name: u16,
    pub descriptor: u16,
    pub slot: u16,
    pub start: u16,
    pub end: u16,
}

/// A local variable whose names are not in the constant pool yet. They are added when the method
/// is finished, in the order the table lists them, as kotlinc does.
struct PendingLocal {
    name: String,
    descriptor: String,
    slot: u16,
    start: u16,
    end: u16,
}

/// The type of a local or stack value in a stack map frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerificationType {
    /// The slot holds no value on every path to the frame.
    Top,
    Integer,
    Object(String),
}

/// A stack map frame at a branch target: the locals definitely assigned there and the stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    pub pc: u16,
    pub locals: Vec<VerificationType>,
    pub stack: Vec<VerificationType>,
}

/// An `int` arithmetic instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    And,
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

    /// The `if<cond>` opcode that compares one `int` with zero.
    fn zero_opcode(self) -> u8 {
        IFEQ + match self {
            IntCompare::Eq => 0,
            IntCompare::Ne => 1,
            IntCompare::Lt => 2,
            IntCompare::Ge => 3,
            IntCompare::Gt => 4,
            IntCompare::Le => 5,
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

/// The state a jump carries to its target.
#[derive(Clone)]
struct Snapshot {
    locals: Vec<VerificationType>,
    stack: Vec<VerificationType>,
}

#[derive(Default)]
struct LabelState {
    pc: Option<usize>,
    incoming: Vec<Snapshot>,
}

/// Writes the code of one method. Constant pool entries are requested as instructions are emitted,
/// in the same order ASM requests them.
pub struct MethodWriter<'a> {
    pool: &'a mut ConstantPool,
    access: u16,
    name: u16,
    descriptor: u16,
    code: Vec<u8>,
    /// Types of the operand stack.
    stack: Vec<VerificationType>,
    max_stack: usize,
    max_locals: u16,
    lines: Vec<(u16, u16)>,
    /// Maps the lines given to `line` and `force_line` to output lines, for inlined code.
    line_map: Option<(u32, u32)>,
    parameter_annotations: Vec<Vec<u16>>,
    annotations: Vec<u16>,
    /// The generic signature of the method, which the `Signature` attribute holds.
    signature: Option<u16>,
    labels: Vec<LabelState>,
    /// Jump operands to patch: (instruction offset, operand offset, target).
    fixups: Vec<(usize, usize, Label)>,
    /// Offsets of switch targets, which are 4 bytes wide: (instruction, operand, target).
    wide_fixups: Vec<(usize, usize, Label)>,
    frames: Vec<Frame>,
    /// Locals definitely assigned at the current point, or `None` after an unconditional jump.
    state: Option<Vec<VerificationType>>,
    entry_locals: Vec<VerificationType>,
    /// Locals whose scope is open, in declaration order.
    open_locals: Vec<PendingLocal>,
    /// Locals whose scope has closed, in the order they closed.
    closed_locals: Vec<PendingLocal>,
    /// Parameters, which cover the whole method.
    parameters: Vec<PendingLocal>,
}

impl<'a> MethodWriter<'a> {
    pub(crate) fn new(pool: &'a mut ConstantPool, access: u16, name: u16, descriptor: u16) -> Self {
        Self {
            pool,
            access,
            name,
            descriptor,
            code: Vec::new(),
            stack: Vec::new(),
            max_stack: 0,
            max_locals: 0,
            lines: Vec::new(),
            line_map: None,
            parameter_annotations: Vec::new(),
            annotations: Vec::new(),
            signature: None,
            labels: Vec::new(),
            fixups: Vec::new(),
            wide_fixups: Vec::new(),
            frames: Vec::new(),
            state: Some(Vec::new()),
            entry_locals: Vec::new(),
            open_locals: Vec::new(),
            closed_locals: Vec::new(),
            parameters: Vec::new(),
        }
    }

    /// Sets the locals the method starts with, which are its parameters.
    pub fn set_entry_locals(&mut self, locals: Vec<VerificationType>) {
        self.state = Some(locals.clone());
        self.entry_locals = locals;
    }

    /// Loads the `Class` constant of `class`, such as `Color` for `Color::class`.
    pub fn ldc_class(&mut self, class: &str) {
        let index = self.pool.class(class);
        match u8::try_from(index) {
            Ok(small) => self.emit(&[LDC, small]),
            Err(_) => {
                let [high, low] = index.to_be_bytes();
                self.emit(&[LDC_W, high, low]);
            }
        }
        self.push(VerificationType::Object("java/lang/Class".to_owned()));
    }

    pub fn ldc_string(&mut self, value: &str) {
        let index = self.pool.string(value);
        match u8::try_from(index) {
            Ok(small) => self.emit(&[LDC, small]),
            Err(_) => {
                let [high, low] = index.to_be_bytes();
                self.emit(&[LDC_W, high, low]);
            }
        }
        self.push(VerificationType::Object("java/lang/String".to_owned()));
    }

    /// Loads the reference in `slot`. Its type is the one the local has at this point.
    pub fn load_reference(&mut self, slot: u8) {
        let ty = self
            .state
            .as_ref()
            .and_then(|locals| locals.get(usize::from(slot)).cloned())
            .filter(|ty| *ty != VerificationType::Top)
            .unwrap_or_else(|| VerificationType::Object("java/lang/Object".to_owned()));
        if slot < 4 {
            self.emit(&[ALOAD_0 + slot]);
        } else {
            self.emit(&[ALOAD, slot]);
        }
        self.push(ty);
    }

    /// Pushes the `null` reference.
    pub fn push_null(&mut self) {
        self.emit(&[ACONST_NULL]);
        self.push(VerificationType::Object("java/lang/Object".to_owned()));
    }

    pub fn get_static(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.field_ref(owner, name, descriptor);
        self.emit_indexed(GETSTATIC, index);
        if let Some(ty) = type_of_descriptor(descriptor) {
            self.push(ty);
        }
    }

    /// Pops the object reference on top of the stack and pushes the field `name` of it.
    pub fn get_field(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.field_ref(owner, name, descriptor);
        self.emit_indexed(GETFIELD, index);
        self.drop_values(1);
        if let Some(ty) = type_of_descriptor(descriptor) {
            self.push(ty);
        }
    }

    /// Pops the value and the object reference below it, and stores the value in the field.
    pub fn put_static(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.field_ref(owner, name, descriptor);
        self.emit_indexed(PUTSTATIC, index);
        self.drop_values(1);
    }

    pub fn put_field(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.field_ref(owner, name, descriptor);
        self.emit_indexed(PUTFIELD, index);
        self.drop_values(2);
    }

    pub fn swap(&mut self) {
        self.emit(&[SWAP]);
        let len = self.stack.len();
        if len >= 2 {
            self.stack.swap(len - 1, len - 2);
        }
    }

    pub fn invoke_virtual(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.method_ref(owner, name, descriptor);
        self.emit_indexed(INVOKEVIRTUAL, index);
        self.drop_values(argument_count(descriptor) + 1);
        self.push_return(descriptor);
    }

    pub fn invoke_static(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.method_ref(owner, name, descriptor);
        self.emit_indexed(INVOKESTATIC, index);
        self.drop_values(argument_count(descriptor));
        self.push_return(descriptor);
    }

    pub fn invoke_interface(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.interface_method_ref(owner, name, descriptor);
        let count = u8::try_from(argument_count(descriptor) + 1).expect("too many arguments");
        let [high, low] = index.to_be_bytes();
        self.emit(&[INVOKEINTERFACE, high, low, count, 0]);
        self.drop_values(argument_count(descriptor) + 1);
        self.push_return(descriptor);
    }

    /// Calls the call site that `bootstrap` links for `name` with `descriptor`. The call site
    /// takes its operands from the stack, which this call does not use.
    pub fn invoke_dynamic(&mut self, name: &str, descriptor: &str, bootstrap: &Bootstrap) {
        let bootstrap = self.pool.bootstrap_method(bootstrap);
        let index = self.pool.invoke_dynamic(bootstrap, name, descriptor);
        let [high, low] = index.to_be_bytes();
        self.emit(&[INVOKEDYNAMIC, high, low, 0, 0]);
        self.drop_values(argument_count(descriptor));
        self.push_return(descriptor);
    }

    pub fn return_void(&mut self) {
        self.emit(&[RETURN]);
        self.state = None;
    }

    /// Throws the reference on top of the stack. The code after it is unreachable.
    pub fn throw(&mut self) {
        self.drop_values(1);
        self.emit(&[ATHROW]);
        self.state = None;
    }

    /// Allocates an uninitialized instance of `class`, which must then be initialized.
    pub fn new_object(&mut self, class: &str) {
        let index = self.pool.class(class);
        self.emit_indexed(NEW, index);
        self.push(VerificationType::Object(class.to_owned()));
    }

    /// Replaces the reference on top of the stack with an `int`: 1 if it is an instance of `class`,
    /// 0 otherwise. A null reference is not an instance.
    pub fn instance_of(&mut self, class: &str) {
        let index = self.pool.class(class);
        self.emit_indexed(INSTANCEOF, index);
        self.stack.pop();
        self.push(VerificationType::Integer);
    }

    /// Jumps to `target` when the two references on the stack are the same object (`equal`) or
    /// are not.
    pub fn jump_if_same(&mut self, equal: bool, target: Label) {
        self.drop_values(2);
        self.emit_jump(if equal { IF_ACMPEQ } else { IF_ACMPNE }, target);
    }

    /// Replaces the `int` length on top of the stack with a new array of `element` references.
    pub fn new_reference_array(&mut self, element: &str) {
        let index = self.pool.class(element);
        self.emit_indexed(ANEWARRAY, index);
        self.stack.pop();
        self.push(VerificationType::Object(format!("[L{element};")));
    }

    /// Stores the reference on top of the stack into an array element: the array, the index and the
    /// value are on the stack, in that order.
    pub fn store_reference_element(&mut self) {
        self.emit(&[AASTORE]);
        self.drop_values(3);
    }

    /// Casts the reference on top of the stack to `class`, which it is known to be an instance of.
    pub fn check_cast(&mut self, class: &str) {
        let index = self.pool.class(class);
        self.emit_indexed(CHECKCAST, index);
        self.stack.pop();
        self.push(VerificationType::Object(class.to_owned()));
    }

    pub fn dup(&mut self) {
        self.emit(&[DUP]);
        if let Some(top) = self.stack.last().cloned() {
            self.push(top);
        }
    }

    /// Discards the value on top of the stack.
    pub fn pop(&mut self) {
        self.emit(&[POP]);
        self.stack.pop();
    }

    pub fn invoke_special(&mut self, owner: &str, name: &str, descriptor: &str) {
        let index = self.pool.method_ref(owner, name, descriptor);
        self.emit_indexed(INVOKESPECIAL, index);
        self.drop_values(argument_count(descriptor) + 1);
        self.push_return(descriptor);
    }

    /// Pushes an integer constant, using the shortest form.
    pub fn push_int(&mut self, value: i32) {
        if (-1..=5).contains(&value) {
            let opcode = (i32::from(ICONST_0) + value) as u8;
            self.emit(&[opcode]);
        } else if let Ok(byte) = i8::try_from(value) {
            self.emit(&[BIPUSH, byte as u8]);
        } else if let Ok(short) = i16::try_from(value) {
            let [high, low] = short.to_be_bytes();
            self.emit(&[SIPUSH, high, low]);
        } else {
            let index = self.pool.integer(value);
            match u8::try_from(index) {
                Ok(small) => self.emit(&[LDC, small]),
                Err(_) => {
                    let [high, low] = index.to_be_bytes();
                    self.emit(&[LDC_W, high, low]);
                }
            }
        }
        self.push(VerificationType::Integer);
    }

    /// Loads the `int` in `slot`.
    pub fn load_int(&mut self, slot: u8) {
        if slot < 4 {
            self.emit(&[ILOAD_0 + slot]);
        } else {
            self.emit(&[ILOAD, slot]);
        }
        self.push(VerificationType::Integer);
    }

    /// Stores the `int` on top of the stack into `slot`.
    pub fn store_int(&mut self, slot: u8) {
        if slot < 4 {
            self.emit(&[ISTORE_0 + slot]);
        } else {
            self.emit(&[ISTORE, slot]);
        }
        self.stack.pop();
        self.assign(slot, VerificationType::Integer);
    }

    /// Stores the reference on top of the stack into `slot`. `class` is its type in stack map frames.
    pub fn store_reference(&mut self, slot: u8, class: &str) {
        if slot < 4 {
            self.emit(&[ASTORE_0 + slot]);
        } else {
            self.emit(&[ASTORE, slot]);
        }
        self.stack.pop();
        self.assign(slot, VerificationType::Object(class.to_owned()));
    }

    /// Adds a constant to the `int` in `slot` in place.
    pub fn increment_int(&mut self, slot: u8, amount: i8) {
        self.emit(&[IINC, slot, amount as u8]);
    }

    pub fn int_op(&mut self, op: IntOp) {
        let opcode = match op {
            IntOp::Add => IADD,
            IntOp::Subtract => ISUB,
            IntOp::Multiply => IMUL,
            IntOp::Divide => IDIV,
            IntOp::Remainder => IREM,
            IntOp::And => IAND,
        };
        self.emit(&[opcode]);
        self.drop_values(2);
        self.push(VerificationType::Integer);
    }

    pub fn return_int(&mut self) {
        self.emit(&[IRETURN]);
        self.drop_values(1);
        self.state = None;
    }

    pub fn return_reference(&mut self) {
        self.emit(&[ARETURN]);
        self.drop_values(1);
        self.state = None;
    }

    /// Declares the generic signature of the method, such as `<T:Ljava/lang/Object;>(TT;)TT;`.
    pub fn signature(&mut self, value: &str) {
        self.signature = Some(self.pool.utf8(value));
    }

    /// Declares an annotation on the method itself. Only the annotation type is written.
    pub fn method_annotation(&mut self, descriptor: &str) {
        let index = self.pool.utf8(descriptor);
        self.annotations.push(index);
    }

    /// Creates a label that jumps can refer to before it is placed.
    pub fn new_label(&mut self) -> Label {
        self.labels.push(LabelState::default());
        Label(self.labels.len() - 1)
    }

    /// Places `label` at the next instruction. Jumps to it that come earlier have already been
    /// recorded, so the state there is the one every path agrees on.
    pub fn place(&mut self, label: Label) {
        let pc = self.place_label(label);
        if let Some((locals, stack)) = self.merged_state(label) {
            if !self.labels[label.0].incoming_taken_empty() {
                self.frames.push(Frame {
                    pc,
                    locals: locals.clone(),
                    stack: stack.clone(),
                });
            }
            self.state = Some(locals);
            self.stack = stack;
        } else {
            self.state = None;
        }
    }

    /// Places the head of a loop. Its back edge is emitted after it, so it always gets a frame.
    pub fn place_loop_head(&mut self, label: Label) {
        let pc = self.place_label(label);
        let merged = self.merged_state(label);
        let (locals, stack) = match merged {
            Some(merged) => merged,
            None => (self.state.clone().unwrap_or_default(), self.stack.clone()),
        };
        if self.frames.last().is_none_or(|frame| frame.pc != pc) {
            self.frames.push(Frame {
                pc,
                locals: locals.clone(),
                stack: stack.clone(),
            });
        }
        self.state = Some(locals);
        self.stack = stack;
    }

    /// Jumps to `target` when the two `int`s on the stack satisfy `condition`.
    pub fn jump_if_int(&mut self, condition: IntCompare, target: Label) {
        self.drop_values(2);
        self.emit_jump(condition.opcode(), target);
    }

    /// Jumps to `target` when the `int` on top of the stack satisfies `condition` against zero.
    pub fn jump_if_zero(&mut self, condition: IntCompare, target: Label) {
        self.drop_values(1);
        self.emit_jump(condition.zero_opcode(), target);
    }

    /// `tableswitch` on the `int` on top of the stack. The values `low..=high` jump to `targets`
    /// in order, and every other value to `default`.
    pub fn table_switch(&mut self, low: i32, high: i32, default: Label, targets: &[Label]) {
        self.drop_values(1);
        let instruction = self.code.len();
        self.emit(&[TABLESWITCH]);
        self.pad_switch();
        self.wide_jump(instruction, default);
        self.emit(&low.to_be_bytes());
        self.emit(&high.to_be_bytes());
        for target in targets {
            self.wide_jump(instruction, *target);
        }
        self.state = None;
    }

    /// `lookupswitch` on the `int` on top of the stack. `pairs` are sorted by their keys; a value
    /// that matches none goes to `default`.
    pub fn lookup_switch(&mut self, default: Label, pairs: &[(i32, Label)]) {
        self.drop_values(1);
        let instruction = self.code.len();
        self.emit(&[LOOKUPSWITCH]);
        self.pad_switch();
        self.wide_jump(instruction, default);
        self.emit(&(pairs.len() as i32).to_be_bytes());
        for (key, target) in pairs {
            self.emit(&key.to_be_bytes());
            self.wide_jump(instruction, *target);
        }
        self.state = None;
    }

    /// Jumps to `target` when the reference on top of the stack is not null.
    pub fn jump_if_nonnull(&mut self, target: Label) {
        self.drop_values(1);
        self.emit_jump(IFNONNULL, target);
    }

    pub fn goto(&mut self, target: Label) {
        self.emit_jump(GOTO, target);
        self.state = None;
    }

    /// Maps the following instructions to a source line. A line that is the same as the last one
    /// mapped is not repeated, as kotlinc does.
    /// Maps the lines of inlined code: a line `l` becomes `output + (l - source)` for `(source, output)`.
    /// Returns the previous map, to restore with another call.
    pub fn set_line_map(&mut self, map: Option<(u32, u32)>) -> Option<(u32, u32)> {
        std::mem::replace(&mut self.line_map, map)
    }

    fn mapped(&self, line: u32) -> u32 {
        match self.line_map {
            Some((source, output)) => output + line - source,
            None => line,
        }
    }

    pub fn nop(&mut self) {
        self.emit(&[NOP]);
    }

    pub fn line(&mut self, line: u32) {
        let pc = u16::try_from(self.code.len()).expect("method code exceeds 65535 bytes");
        let line = u16::try_from(self.mapped(line)).expect("line number exceeds 65535");
        if self.lines.last().is_some_and(|&(_, last)| last == line) {
            return;
        }
        self.lines.push((pc, line));
    }

    /// Marks `line` at the current position even when the line before it is the same, as kotlinc
    /// does before the implicit `Unit` return of a lambda.
    pub fn force_line(&mut self, line: u32) {
        let pc = u16::try_from(self.code.len()).expect("method code exceeds 65535 bytes");
        let line = u16::try_from(self.mapped(line)).expect("line number exceeds 65535");
        match self.lines.last_mut() {
            Some(last) if last.0 == pc => last.1 = line,
            _ => self.lines.push((pc, line)),
        }
    }

    /// Sets the number of local slots. A store into a slot above it raises the count, so that a
    /// temporary that a lowering allocated in a copy of its scope is still counted.
    pub fn set_max_locals(&mut self, count: u16) {
        self.max_locals = self.max_locals.max(count);
    }

    /// Starts the scope of a local at the current position. Call it after the local is stored.
    pub fn declare_local(&mut self, name: &str, descriptor: &str, slot: u16) {
        let start = u16::try_from(self.code.len()).expect("method code exceeds 65535 bytes");
        self.open_locals.push(PendingLocal {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            slot,
            start,
            end: start,
        });
    }

    /// The number of open local scopes, to pass to `close_scope` when a block ends.
    pub fn scope_mark(&self) -> usize {
        self.open_locals.len()
    }

    /// Ends the scopes of the locals declared after `mark`.
    pub fn close_scope(&mut self, mark: usize) {
        let end = u16::try_from(self.code.len()).expect("method code exceeds 65535 bytes");
        for mut local in self.open_locals.split_off(mark) {
            local.end = end;
            self.closed_locals.push(local);
        }
    }

    /// Ends the scope of the open local `name` in `slot`, out of the order of declaration: the
    /// closed locals are listed in the order they are closed.
    pub fn close_local(&mut self, name: &str, slot: u16) {
        let end = u16::try_from(self.code.len()).expect("method code exceeds 65535 bytes");
        let index = self
            .open_locals
            .iter()
            .rposition(|local| local.name == name && local.slot == slot)
            .expect("the local is open");
        let mut local = self.open_locals.remove(index);
        local.end = end;
        self.closed_locals.push(local);
    }

    /// Declares a parameter. Its scope covers the whole method.
    pub fn local_variable(&mut self, name: &str, descriptor: &str, slot: u16) {
        self.parameters.push(PendingLocal {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            slot,
            start: 0,
            end: 0,
        });
    }

    /// Makes room for `count` parameters in the parameter annotations, so that a method with an
    /// annotated parameter lists all of its parameters.
    pub fn reserve_parameters(&mut self, count: usize) {
        if self.parameter_annotations.len() < count {
            self.parameter_annotations.resize(count, Vec::new());
        }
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
        let code_length = u16::try_from(self.code.len()).expect("method code exceeds 65535 bytes");
        self.close_scope(0);
        for mut parameter in std::mem::take(&mut self.parameters) {
            parameter.end = code_length;
            self.closed_locals.push(parameter);
        }
        let closed = std::mem::take(&mut self.closed_locals);
        let mut locals = Vec::with_capacity(closed.len());
        for local in closed {
            locals.push(LocalEntry {
                name: self.pool.utf8(&local.name),
                descriptor: self.pool.utf8(&local.descriptor),
                slot: local.slot,
                start: local.start,
                end: local.end,
            });
        }
        for (instruction, operand, label) in std::mem::take(&mut self.fixups) {
            let target = self.labels[label.0]
                .pc
                .expect("jump to a label that was never placed");
            let offset = i16::try_from(target as i64 - instruction as i64)
                .expect("jump offset exceeds 16 bits");
            self.code[operand..operand + 2].copy_from_slice(&offset.to_be_bytes());
        }
        for (instruction, operand, label) in std::mem::take(&mut self.wide_fixups) {
            let target = self.labels[label.0]
                .pc
                .expect("jump to a label that was never placed");
            let offset = i32::try_from(target as i64 - instruction as i64)
                .expect("switch offset exceeds 32 bits");
            self.code[operand..operand + 4].copy_from_slice(&offset.to_be_bytes());
        }
        let mut frames: Vec<Frame> = Vec::new();
        for frame in std::mem::take(&mut self.frames) {
            match frames.last() {
                Some(last) if last.pc == frame.pc => *frames.last_mut().expect("checked") = frame,
                _ => frames.push(frame),
            }
        }
        assert!(
            frames.last().is_none_or(|frame| frame.pc < code_length),
            "a label was placed after the last instruction"
        );
        // The classes that the frames write are added to the pool now, as kotlinc does. A frame that
        // repeats the previous one writes no types, so it adds nothing.
        stack_map_body(&mut *self.pool, &self.entry_locals, &frames);
        Method {
            access: self.access,
            name: self.name,
            descriptor: self.descriptor,
            code: Code {
                max_stack: u16::try_from(self.max_stack).expect("operand stack too deep"),
                max_locals: self.max_locals,
                bytes: self.code,
                lines: self.lines,
                locals,
                entry_locals: self.entry_locals,
                frames,
            },
            parameter_annotations: self.parameter_annotations,
            annotations: self.annotations,
            signature: self.signature,
        }
    }

    /// Records the pc of `label` and returns it.
    fn place_label(&mut self, label: Label) -> u16 {
        let state = &mut self.labels[label.0];
        assert!(state.pc.is_none(), "label placed twice");
        state.pc = Some(self.code.len());
        u16::try_from(self.code.len()).expect("method code exceeds 65535 bytes")
    }

    /// The locals and stack that every jump to `label`, and the fall-through if any, agree on.
    fn merged_state(
        &mut self,
        label: Label,
    ) -> Option<(Vec<VerificationType>, Vec<VerificationType>)> {
        let incoming = std::mem::take(&mut self.labels[label.0].incoming);
        let mut locals = self.state.clone();
        let mut stack = self.state.as_ref().map(|_| self.stack.clone());
        for snapshot in &incoming {
            locals = Some(match locals {
                None => snapshot.locals.clone(),
                Some(current) => intersect(&current, &snapshot.locals),
            });
            if stack.is_none() {
                stack = Some(snapshot.stack.clone());
            }
        }
        self.labels[label.0].incoming = incoming;
        locals.zip(stack)
    }

    fn assign(&mut self, slot: u8, ty: VerificationType) {
        self.max_locals = self.max_locals.max(u16::from(slot) + 1);
        if let Some(state) = &mut self.state {
            let slot = usize::from(slot);
            if state.len() <= slot {
                state.resize(slot + 1, VerificationType::Top);
            }
            state[slot] = ty;
        }
    }

    fn push(&mut self, ty: VerificationType) {
        self.stack.push(ty);
        self.max_stack = self.max_stack.max(self.stack.len());
    }

    fn drop_values(&mut self, count: usize) {
        let length = self.stack.len().saturating_sub(count);
        self.stack.truncate(length);
    }

    fn push_return(&mut self, descriptor: &str) {
        let close = descriptor.find(')').expect("method descriptor without `)`");
        if let Some(ty) = type_of_descriptor(&descriptor[close + 1..]) {
            self.push(ty);
        }
    }

    fn emit(&mut self, bytes: &[u8]) {
        self.code.extend_from_slice(bytes);
    }

    /// Pads the code to a multiple of 4 bytes, where a switch's operands begin.
    fn pad_switch(&mut self) {
        while !self.code.len().is_multiple_of(4) {
            self.emit(&[0]);
        }
    }

    /// Emits a 4-byte offset to `target` from the switch at `instruction`, and records the state the
    /// switch carries to the target.
    fn wide_jump(&mut self, instruction: usize, target: Label) {
        let operand = self.code.len();
        self.wide_fixups.push((instruction, operand, target));
        if let Some(locals) = self.state.clone() {
            self.labels[target.0].incoming.push(Snapshot {
                locals,
                stack: self.stack.clone(),
            });
        }
        self.emit(&[0, 0, 0, 0]);
    }

    fn emit_indexed(&mut self, opcode: u8, index: u16) {
        let [high, low] = index.to_be_bytes();
        self.emit(&[opcode, high, low]);
    }

    /// Emits a jump and records the state it carries. The caller has already popped its operands.
    fn emit_jump(&mut self, opcode: u8, target: Label) {
        let instruction = self.code.len();
        self.fixups.push((instruction, instruction + 1, target));
        if let Some(locals) = self.state.clone() {
            self.labels[target.0].incoming.push(Snapshot {
                locals,
                stack: self.stack.clone(),
            });
        }
        self.emit(&[opcode, 0, 0]);
    }
}

impl LabelState {
    fn incoming_taken_empty(&self) -> bool {
        self.incoming.is_empty()
    }
}

/// The verification type of a value with the given field or return descriptor, or `None` for
/// `void`.
fn type_of_descriptor(descriptor: &str) -> Option<VerificationType> {
    match descriptor.as_bytes().first()? {
        b'V' => None,
        b'L' => Some(VerificationType::Object(
            descriptor[1..descriptor.len() - 1].to_owned(),
        )),
        b'[' => Some(VerificationType::Object(descriptor.to_owned())),
        _ => Some(VerificationType::Integer),
    }
}

/// The number of arguments of a method descriptor.
fn argument_count(descriptor: &str) -> usize {
    let bytes = descriptor.as_bytes();
    let close = descriptor.find(')').expect("method descriptor without `)`");
    let mut count = 0;
    let mut i = 1;
    while i < close {
        while bytes[i] == b'[' {
            i += 1;
        }
        if bytes[i] == b'L' {
            i += descriptor[i..]
                .find(';')
                .expect("unterminated class name in descriptor")
                + 1;
        } else {
            i += 1;
        }
        count += 1;
    }
    count
}

/// The locals that both inputs agree on. A slot where they differ, or where one has no value,
/// becomes `Top`.
fn intersect(a: &[VerificationType], b: &[VerificationType]) -> Vec<VerificationType> {
    (0..a.len().min(b.len()))
        .map(|slot| {
            if a[slot] == b[slot] {
                a[slot].clone()
            } else {
                VerificationType::Top
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{VerificationType, argument_count, intersect, type_of_descriptor};

    #[test]
    fn argument_counts() {
        assert_eq!(argument_count("()V"), 0);
        assert_eq!(argument_count("(Ljava/lang/Object;)V"), 1);
        assert_eq!(argument_count("([Ljava/lang/String;I)V"), 2);
    }

    #[test]
    fn descriptor_types() {
        assert_eq!(type_of_descriptor("V"), None);
        assert_eq!(type_of_descriptor("I"), Some(VerificationType::Integer));
        assert_eq!(
            type_of_descriptor("Ljava/lang/String;"),
            Some(VerificationType::Object("java/lang/String".to_owned()))
        );
    }

    #[test]
    fn intersection_keeps_agreeing_slots() {
        let a = [VerificationType::Integer, VerificationType::Integer];
        let b = [VerificationType::Integer];
        assert_eq!(intersect(&a, &b), vec![VerificationType::Integer]);
    }
}
