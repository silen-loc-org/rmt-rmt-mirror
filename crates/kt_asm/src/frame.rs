//! Data-flow of the operand stack and local variables, which gives the frames of
//! `StackMapTable`. Types are "abstract": a kind, an array dimension and a value (a type table
//! index, a constant or a local or stack slot), as ASM encodes them.
//!
//! ASM: org/objectweb/asm/Frame.java (ASM 9.6), ported for the `COMPUTE_ALL_FRAMES` path.

use crate::bytes::ByteVector;
use crate::descriptor;
use crate::label::Label;
use crate::opcodes as op;
use crate::symbols::{
    CONSTANT_CLASS_TAG, CONSTANT_DOUBLE_TAG, CONSTANT_FLOAT_TAG, CONSTANT_INTEGER_TAG,
    CONSTANT_LONG_TAG, CONSTANT_METHOD_HANDLE_TAG, CONSTANT_METHOD_TYPE_TAG, CONSTANT_STRING_TAG,
    Symbol, SymbolTable, TypeEntry,
};

pub const SAME_FRAME: i32 = 0;
pub const SAME_LOCALS_1_STACK_ITEM_FRAME: i32 = 64;
pub const SAME_LOCALS_1_STACK_ITEM_FRAME_EXTENDED: i32 = 247;
pub const CHOP_FRAME: i32 = 248;
pub const SAME_FRAME_EXTENDED: i32 = 251;
pub const APPEND_FRAME: i32 = 252;
pub const FULL_FRAME: i32 = 255;

const ITEM_OBJECT: i32 = 7;
const ITEM_UNINITIALIZED: i32 = 8;
const ITEM_ASM_BOOLEAN: i32 = 9;
const ITEM_ASM_BYTE: i32 = 10;
const ITEM_ASM_CHAR: i32 = 11;
const ITEM_ASM_SHORT: i32 = 12;

const DIM_SIZE: u32 = 6;
const KIND_SIZE: u32 = 4;
const FLAGS_SIZE: u32 = 2;
const VALUE_SIZE: u32 = 32 - DIM_SIZE - KIND_SIZE - FLAGS_SIZE;
const DIM_SHIFT: u32 = KIND_SIZE + FLAGS_SIZE + VALUE_SIZE;
const KIND_SHIFT: u32 = FLAGS_SIZE + VALUE_SIZE;
const FLAGS_SHIFT: u32 = VALUE_SIZE;
const DIM_MASK: i32 = (((1u32 << DIM_SIZE) - 1) << DIM_SHIFT) as i32;
const KIND_MASK: i32 = (((1u32 << KIND_SIZE) - 1) << KIND_SHIFT) as i32;
const VALUE_MASK: i32 = ((1u32 << VALUE_SIZE) - 1) as i32;
const ARRAY_OF: i32 = (1u32 << DIM_SHIFT) as i32;
const ELEMENT_OF: i32 = (-1i32) << DIM_SHIFT;
const CONSTANT_KIND: i32 = (1u32 << KIND_SHIFT) as i32;
const REFERENCE_KIND: i32 = (2u32 << KIND_SHIFT) as i32;
const UNINITIALIZED_KIND: i32 = (3u32 << KIND_SHIFT) as i32;
const FORWARD_UNINITIALIZED_KIND: i32 = (4u32 << KIND_SHIFT) as i32;
const LOCAL_KIND: i32 = (5u32 << KIND_SHIFT) as i32;
const STACK_KIND: i32 = (6u32 << KIND_SHIFT) as i32;
const TOP_IF_LONG_OR_DOUBLE_FLAG: i32 = (1u32 << FLAGS_SHIFT) as i32;

pub const TOP: i32 = CONSTANT_KIND;
pub const BOOLEAN: i32 = CONSTANT_KIND | ITEM_ASM_BOOLEAN;
pub const BYTE: i32 = CONSTANT_KIND | ITEM_ASM_BYTE;
pub const CHAR: i32 = CONSTANT_KIND | ITEM_ASM_CHAR;
pub const SHORT: i32 = CONSTANT_KIND | ITEM_ASM_SHORT;
pub const INTEGER: i32 = CONSTANT_KIND | 1;
pub const FLOAT: i32 = CONSTANT_KIND | 2;
pub const LONG: i32 = CONSTANT_KIND | 4;
pub const DOUBLE: i32 = CONSTANT_KIND | 3;
pub const NULL: i32 = CONSTANT_KIND | 5;
pub const UNINITIALIZED_THIS: i32 = CONSTANT_KIND | 6;

/// A frame computation error: a message without the method, which `MethodWriter` adds (row 15r44c7c).
pub type FrameResult<T> = Result<T, String>;

/// The symbol table and the labels a frame update touches.
pub struct Context<'a> {
    pub symbols: &'a mut SymbolTable,
    pub labels: &'a mut [Label],
}

/// The state of the operand stack and locals at one point of a basic block.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// The label that owns the frame: its offset is the frame's offset.
    pub owner: usize,
    /// `None` until a predecessor sets it (`inputLocals == null`).
    pub input_locals: Option<Vec<i32>>,
    pub input_stack: Option<Vec<i32>>,
    pub output_locals: Vec<i32>,
    pub output_stack: Vec<i32>,
    pub output_stack_start: i32,
    pub output_stack_top: i32,
    pub initializations: Vec<i32>,
}

/// The internal name between `start` and the `;` that ends the descriptor fragment.
fn class_name_fragment(buffer: &str, start: usize) -> FrameResult<&str> {
    buffer
        .get(start..buffer.len().saturating_sub(1))
        .ok_or_else(|| format!("malformed class descriptor `{buffer}`"))
}

/// `Frame.getAbstractTypeFromDescriptor`: the abstract type of the descriptor fragment at `offset`.
/// A malformed fragment is an error, not a panic (row 15r44c7c).
fn abstract_from_descriptor(
    symbols: &mut SymbolTable,
    buffer: &str,
    offset: usize,
) -> FrameResult<i32> {
    let bytes = buffer.as_bytes();
    let Some(&first) = bytes.get(offset) else {
        return Err(format!("empty descriptor `{buffer}`"));
    };
    Ok(match first {
        b'V' => 0,
        b'Z' | b'C' | b'B' | b'S' | b'I' => INTEGER,
        b'F' => FLOAT,
        b'J' => LONG,
        b'D' => DOUBLE,
        b'L' => {
            let internal = class_name_fragment(buffer, offset + 1)?;
            REFERENCE_KIND | symbols.add_type(internal)
        }
        b'[' => {
            let mut element = offset + 1;
            while bytes.get(element) == Some(&b'[') {
                element += 1;
            }
            let Some(&fragment) = bytes.get(element) else {
                return Err(format!("array descriptor without element type `{buffer}`"));
            };
            let type_value = match fragment {
                b'Z' => BOOLEAN,
                b'C' => CHAR,
                b'B' => BYTE,
                b'S' => SHORT,
                b'I' => INTEGER,
                b'F' => FLOAT,
                b'J' => LONG,
                b'D' => DOUBLE,
                b'L' => {
                    let internal = class_name_fragment(buffer, element + 1)?;
                    REFERENCE_KIND | symbols.add_type(internal)
                }
                other => return Err(format!("invalid descriptor fragment `{}`", other as char)),
            };
            (((element - offset) as i32) << DIM_SHIFT) | type_value
        }
        other => return Err(format!("invalid descriptor `{}`", other as char)),
    })
}

pub fn abstract_from_internal_name(symbols: &mut SymbolTable, internal: &str) -> i32 {
    REFERENCE_KIND | symbols.add_type(internal)
}

impl Frame {
    pub fn new(owner: usize) -> Self {
        Frame {
            owner,
            ..Frame::default()
        }
    }

    /// `setInputFrameFromDescriptor`: the locals a method starts with.
    pub fn set_input_from_descriptor(
        &mut self,
        symbols: &mut SymbolTable,
        access: i32,
        descriptor: &str,
        max_locals: usize,
    ) -> FrameResult<()> {
        let mut locals = vec![0; max_locals];
        let mut index = 0;
        if access & op::ACC_STATIC == 0 {
            locals[index] = if access & op::ACC_CONSTRUCTOR == 0 {
                let class = symbols.class_name().to_owned();
                REFERENCE_KIND | symbols.add_type(&class)
            } else {
                UNINITIALIZED_THIS
            };
            index += 1;
        }
        for argument in descriptor::argument_types(descriptor) {
            let abstract_type = abstract_from_descriptor(symbols, argument, 0)?;
            if index >= max_locals {
                return Err(format!(
                    "descriptor `{descriptor}` needs more than {max_locals} locals"
                ));
            }
            locals[index] = abstract_type;
            index += 1;
            if abstract_type == LONG || abstract_type == DOUBLE {
                if index >= max_locals {
                    return Err(format!(
                        "descriptor `{descriptor}` needs more than {max_locals} locals"
                    ));
                }
                locals[index] = TOP;
                index += 1;
            }
        }
        while index < max_locals {
            locals[index] = TOP;
            index += 1;
        }
        self.input_locals = Some(locals);
        self.input_stack = Some(Vec::new());
        Ok(())
    }

    fn input_locals(&self) -> &[i32] {
        self.input_locals.as_deref().unwrap_or(&[])
    }

    fn input_stack(&self) -> &[i32] {
        self.input_stack.as_deref().unwrap_or(&[])
    }

    pub fn input_stack_size(&self) -> usize {
        self.input_stack().len()
    }

    fn get_local(&mut self, index: usize) -> i32 {
        if index >= self.output_locals.len() {
            return LOCAL_KIND | index as i32;
        }
        let mut abstract_type = self.output_locals[index];
        if abstract_type == 0 {
            abstract_type = LOCAL_KIND | index as i32;
            self.output_locals[index] = abstract_type;
        }
        abstract_type
    }

    fn set_local(&mut self, index: usize, abstract_type: i32) {
        if index >= self.output_locals.len() {
            let new_len = (index + 1).max(2 * self.output_locals.len()).max(10);
            self.output_locals.resize(new_len, 0);
        }
        self.output_locals[index] = abstract_type;
    }

    fn push(&mut self, cx: &mut Context<'_>, abstract_type: i32) {
        let top = self.output_stack_top as usize;
        if top >= self.output_stack.len() {
            let new_len = (top + 1).max(2 * self.output_stack.len()).max(10);
            self.output_stack.resize(new_len, 0);
        }
        self.output_stack[top] = abstract_type;
        self.output_stack_top += 1;
        let size = self.output_stack_start + self.output_stack_top;
        let owner = &mut cx.labels[self.owner];
        if size > owner.output_stack_max {
            owner.output_stack_max = size;
        }
    }

    fn push_descriptor(
        &mut self,
        cx: &mut Context<'_>,
        descriptor: &str,
        offset: usize,
    ) -> FrameResult<()> {
        let abstract_type = abstract_from_descriptor(cx.symbols, descriptor, offset)?;
        if abstract_type != 0 {
            self.push(cx, abstract_type);
            if abstract_type == LONG || abstract_type == DOUBLE {
                self.push(cx, TOP);
            }
        }
        Ok(())
    }

    /// `push(symbolTable, descriptor)` for a field or a method's return type.
    fn push_value_descriptor(&mut self, cx: &mut Context<'_>, descriptor: &str) -> FrameResult<()> {
        let offset = if descriptor.starts_with('(') {
            descriptor::return_type_offset(descriptor)
        } else {
            0
        };
        self.push_descriptor(cx, descriptor, offset)
    }

    fn pop(&mut self) -> i32 {
        if self.output_stack_top > 0 {
            self.output_stack_top -= 1;
            self.output_stack[self.output_stack_top as usize]
        } else {
            self.output_stack_start -= 1;
            STACK_KIND | -self.output_stack_start
        }
    }

    fn pop_n(&mut self, elements: i32) {
        if self.output_stack_top >= elements {
            self.output_stack_top -= elements;
        } else {
            self.output_stack_start -= elements - self.output_stack_top;
            self.output_stack_top = 0;
        }
    }

    fn pop_descriptor(&mut self, descriptor: &str) {
        let first = descriptor.as_bytes()[0];
        if first == b'(' {
            self.pop_n((descriptor::arguments_and_return_sizes(descriptor) >> 2) - 1);
        } else if first == b'J' || first == b'D' {
            self.pop_n(2);
        } else {
            self.pop_n(1);
        }
    }

    fn add_initialized_type(&mut self, abstract_type: i32) {
        self.initializations.push(abstract_type);
    }

    fn get_initialized_type(
        &self,
        symbols: &mut SymbolTable,
        abstract_type: i32,
    ) -> FrameResult<i32> {
        if abstract_type == UNINITIALIZED_THIS
            || (abstract_type & (DIM_MASK | KIND_MASK)) == UNINITIALIZED_KIND
            || (abstract_type & (DIM_MASK | KIND_MASK)) == FORWARD_UNINITIALIZED_KIND
        {
            for &initialized in &self.initializations {
                let dim = initialized & DIM_MASK;
                let kind = initialized & KIND_MASK;
                let value = initialized & VALUE_MASK;
                let mut resolved = initialized;
                if kind == LOCAL_KIND {
                    resolved = dim + slot(self.input_locals(), value, "local")?;
                } else if kind == STACK_KIND {
                    let stack = self.input_stack();
                    resolved = dim + stack_slot(stack, value)?;
                }
                if abstract_type == resolved {
                    if abstract_type == UNINITIALIZED_THIS {
                        let class = symbols.class_name().to_owned();
                        return Ok(REFERENCE_KIND | symbols.add_type(&class));
                    }
                    let internal = symbols.type_value(abstract_type & VALUE_MASK).to_owned();
                    return Ok(REFERENCE_KIND | symbols.add_type(&internal));
                }
            }
        }
        Ok(abstract_type)
    }

    /// `execute`: the effect of one instruction on the frame. `arg` is the instruction's operand
    /// as ASM passes it; `symbol` is its constant-pool entry, when it has one.
    pub fn execute(
        &mut self,
        cx: &mut Context<'_>,
        opcode: i32,
        arg: i32,
        symbol: Option<&Symbol>,
    ) -> FrameResult<()> {
        match opcode {
            op::NOP
            | op::INEG
            | op::LNEG
            | op::FNEG
            | op::DNEG
            | op::I2B
            | op::I2C
            | op::I2S
            | op::GOTO
            | op::RETURN => {}
            op::ACONST_NULL => self.push(cx, NULL),
            op::ICONST_M1
            | op::ICONST_0
            | op::ICONST_1
            | op::ICONST_2
            | op::ICONST_3
            | op::ICONST_4
            | op::ICONST_5
            | op::BIPUSH
            | op::SIPUSH
            | op::ILOAD => self.push(cx, INTEGER),
            op::LCONST_0 | op::LCONST_1 | op::LLOAD => {
                self.push(cx, LONG);
                self.push(cx, TOP);
            }
            op::FCONST_0 | op::FCONST_1 | op::FCONST_2 | op::FLOAD => self.push(cx, FLOAT),
            op::DCONST_0 | op::DCONST_1 | op::DLOAD => {
                self.push(cx, DOUBLE);
                self.push(cx, TOP);
            }
            op::LDC => {
                let symbol = symbol.expect("LDC has a constant");
                match symbol.tag {
                    CONSTANT_INTEGER_TAG => self.push(cx, INTEGER),
                    CONSTANT_LONG_TAG => {
                        self.push(cx, LONG);
                        self.push(cx, TOP);
                    }
                    CONSTANT_FLOAT_TAG => self.push(cx, FLOAT),
                    CONSTANT_DOUBLE_TAG => {
                        self.push(cx, DOUBLE);
                        self.push(cx, TOP);
                    }
                    CONSTANT_CLASS_TAG => {
                        let t = REFERENCE_KIND | cx.symbols.add_type("java/lang/Class");
                        self.push(cx, t)
                    }
                    CONSTANT_STRING_TAG => {
                        let t = REFERENCE_KIND | cx.symbols.add_type("java/lang/String");
                        self.push(cx, t)
                    }
                    CONSTANT_METHOD_TYPE_TAG => {
                        let t = REFERENCE_KIND | cx.symbols.add_type("java/lang/invoke/MethodType");
                        self.push(cx, t)
                    }
                    CONSTANT_METHOD_HANDLE_TAG => {
                        let t =
                            REFERENCE_KIND | cx.symbols.add_type("java/lang/invoke/MethodHandle");
                        self.push(cx, t)
                    }
                    other => return Err(format!("unexpected constant tag {other}")),
                }
            }
            op::ALOAD => {
                let t = self.get_local(arg as usize);
                self.push(cx, t)
            }
            op::LALOAD | op::D2L => {
                self.pop_n(2);
                self.push(cx, LONG);
                self.push(cx, TOP);
            }
            op::DALOAD | op::L2D => {
                self.pop_n(2);
                self.push(cx, DOUBLE);
                self.push(cx, TOP);
            }
            op::AALOAD => {
                self.pop_n(1);
                let element = self.pop();
                let t = if element == NULL {
                    element
                } else {
                    ELEMENT_OF + element
                };
                self.push(cx, t);
            }
            op::ISTORE | op::FSTORE | op::ASTORE => {
                let value = self.pop();
                self.set_local(arg as usize, value);
                if arg > 0 {
                    self.clear_previous_wide(arg as usize);
                }
            }
            op::LSTORE | op::DSTORE => {
                self.pop_n(1);
                let value = self.pop();
                self.set_local(arg as usize, value);
                self.set_local(arg as usize + 1, TOP);
                if arg > 0 {
                    self.clear_previous_wide(arg as usize);
                }
            }
            op::IASTORE | op::BASTORE | op::CASTORE | op::SASTORE | op::FASTORE | op::AASTORE => {
                self.pop_n(3)
            }
            op::LASTORE | op::DASTORE => self.pop_n(4),
            op::POP
            | op::IFEQ
            | op::IFNE
            | op::IFLT
            | op::IFGE
            | op::IFGT
            | op::IFLE
            | op::IRETURN
            | op::FRETURN
            | op::ARETURN
            | op::TABLESWITCH
            | op::LOOKUPSWITCH
            | op::ATHROW
            | op::MONITORENTER
            | op::MONITOREXIT
            | op::IFNULL
            | op::IFNONNULL => self.pop_n(1),
            op::POP2
            | op::IF_ICMPEQ
            | op::IF_ICMPNE
            | op::IF_ICMPLT
            | op::IF_ICMPGE
            | op::IF_ICMPGT
            | op::IF_ICMPLE
            | op::IF_ACMPEQ
            | op::IF_ACMPNE
            | op::LRETURN
            | op::DRETURN => self.pop_n(2),
            op::DUP => {
                let a = self.pop();
                self.push(cx, a);
                self.push(cx, a);
            }
            op::DUP_X1 => {
                let a = self.pop();
                let b = self.pop();
                self.push(cx, a);
                self.push(cx, b);
                self.push(cx, a);
            }
            op::DUP_X2 => {
                let a = self.pop();
                let b = self.pop();
                let c = self.pop();
                self.push(cx, a);
                self.push(cx, c);
                self.push(cx, b);
                self.push(cx, a);
            }
            op::DUP2 => {
                let a = self.pop();
                let b = self.pop();
                self.push(cx, b);
                self.push(cx, a);
                self.push(cx, b);
                self.push(cx, a);
            }
            op::DUP2_X1 => {
                let a = self.pop();
                let b = self.pop();
                let c = self.pop();
                self.push(cx, b);
                self.push(cx, a);
                self.push(cx, c);
                self.push(cx, b);
                self.push(cx, a);
            }
            op::DUP2_X2 => {
                let a = self.pop();
                let b = self.pop();
                let c = self.pop();
                let d = self.pop();
                self.push(cx, b);
                self.push(cx, a);
                self.push(cx, d);
                self.push(cx, c);
                self.push(cx, b);
                self.push(cx, a);
            }
            op::SWAP => {
                let a = self.pop();
                let b = self.pop();
                self.push(cx, a);
                self.push(cx, b);
            }
            op::IALOAD
            | op::BALOAD
            | op::CALOAD
            | op::SALOAD
            | op::IADD
            | op::ISUB
            | op::IMUL
            | op::IDIV
            | op::IREM
            | op::IAND
            | op::IOR
            | op::IXOR
            | op::ISHL
            | op::ISHR
            | op::IUSHR
            | op::L2I
            | op::D2I
            | op::FCMPL
            | op::FCMPG => {
                self.pop_n(2);
                self.push(cx, INTEGER);
            }
            op::LADD
            | op::LSUB
            | op::LMUL
            | op::LDIV
            | op::LREM
            | op::LAND
            | op::LOR
            | op::LXOR => {
                self.pop_n(4);
                self.push(cx, LONG);
                self.push(cx, TOP);
            }
            op::FALOAD
            | op::FADD
            | op::FSUB
            | op::FMUL
            | op::FDIV
            | op::FREM
            | op::L2F
            | op::D2F => {
                self.pop_n(2);
                self.push(cx, FLOAT);
            }
            op::DADD | op::DSUB | op::DMUL | op::DDIV | op::DREM => {
                self.pop_n(4);
                self.push(cx, DOUBLE);
                self.push(cx, TOP);
            }
            op::LSHL | op::LSHR | op::LUSHR => {
                self.pop_n(3);
                self.push(cx, LONG);
                self.push(cx, TOP);
            }
            op::IINC => self.set_local(arg as usize, INTEGER),
            op::I2L | op::F2L => {
                self.pop_n(1);
                self.push(cx, LONG);
                self.push(cx, TOP);
            }
            op::I2F => {
                self.pop_n(1);
                self.push(cx, FLOAT);
            }
            op::I2D | op::F2D => {
                self.pop_n(1);
                self.push(cx, DOUBLE);
                self.push(cx, TOP);
            }
            op::F2I | op::ARRAYLENGTH | op::INSTANCEOF => {
                self.pop_n(1);
                self.push(cx, INTEGER);
            }
            op::LCMP | op::DCMPL | op::DCMPG => {
                self.pop_n(4);
                self.push(cx, INTEGER);
            }
            op::GETSTATIC => {
                let symbol = symbol.expect("a field");
                self.push_value_descriptor(cx, &symbol.value.clone())?;
            }
            op::PUTSTATIC => {
                let symbol = symbol.expect("a field");
                self.pop_descriptor(&symbol.value.clone());
            }
            op::GETFIELD => {
                let symbol = symbol.expect("a field");
                self.pop_n(1);
                self.push_value_descriptor(cx, &symbol.value.clone())?;
            }
            op::PUTFIELD => {
                let symbol = symbol.expect("a field");
                self.pop_descriptor(&symbol.value.clone());
                self.pop();
            }
            op::INVOKEVIRTUAL | op::INVOKESPECIAL | op::INVOKESTATIC | op::INVOKEINTERFACE => {
                let symbol = symbol.expect("a method");
                let descriptor = symbol.value.clone();
                self.pop_descriptor(&descriptor);
                if opcode != op::INVOKESTATIC {
                    let receiver = self.pop();
                    if opcode == op::INVOKESPECIAL && symbol.name.starts_with('<') {
                        self.add_initialized_type(receiver);
                    }
                }
                self.push_value_descriptor(cx, &descriptor)?;
            }
            op::INVOKEDYNAMIC => {
                let symbol = symbol.expect("an invokedynamic");
                let descriptor = symbol.value.clone();
                self.pop_descriptor(&descriptor);
                self.push_value_descriptor(cx, &descriptor)?;
            }
            op::NEW => {
                let symbol = symbol.expect("a class");
                let uninitialized =
                    UNINITIALIZED_KIND | cx.symbols.add_uninitialized_type(&symbol.value, arg);
                self.push(cx, uninitialized);
            }
            op::NEWARRAY => {
                self.pop();
                let element = match arg {
                    op::T_BOOLEAN => BOOLEAN,
                    op::T_CHAR => CHAR,
                    op::T_BYTE => BYTE,
                    op::T_SHORT => SHORT,
                    op::T_INT => INTEGER,
                    op::T_FLOAT => FLOAT,
                    op::T_DOUBLE => DOUBLE,
                    op::T_LONG => LONG,
                    other => return Err(format!("invalid array type {other}")),
                };
                self.push(cx, ARRAY_OF | element);
            }
            op::ANEWARRAY => {
                let symbol = symbol.expect("a class");
                let element = symbol.value.clone();
                self.pop();
                if element.starts_with('[') {
                    let descriptor = format!("[{element}");
                    self.push_value_descriptor(cx, &descriptor)?;
                } else {
                    let t = ARRAY_OF | REFERENCE_KIND | cx.symbols.add_type(&element);
                    self.push(cx, t);
                }
            }
            op::CHECKCAST => {
                let symbol = symbol.expect("a class");
                let cast = symbol.value.clone();
                self.pop();
                if cast.starts_with('[') {
                    self.push_value_descriptor(cx, &cast)?;
                } else {
                    let t = REFERENCE_KIND | cx.symbols.add_type(&cast);
                    self.push(cx, t);
                }
            }
            op::MULTIANEWARRAY => {
                let symbol = symbol.expect("a class");
                self.pop_n(arg);
                let descriptor = symbol.value.clone();
                self.push_value_descriptor(cx, &descriptor)?;
            }
            other => return Err(format!("unsupported opcode {other} in frame computation")),
        }
        Ok(())
    }

    /// The `setLocal(arg - 1, ...)` step after a store: a long or double before the stored local
    /// is no longer whole.
    fn clear_previous_wide(&mut self, index: usize) {
        let previous = self.get_local(index - 1);
        if previous == LONG || previous == DOUBLE {
            self.set_local(index - 1, TOP);
        } else if previous & KIND_MASK == LOCAL_KIND || previous & KIND_MASK == STACK_KIND {
            self.set_local(index - 1, previous | TOP_IF_LONG_OR_DOUBLE_FLAG);
        }
    }

    fn concrete_output_type(&self, abstract_type: i32) -> FrameResult<i32> {
        let dim = abstract_type & DIM_MASK;
        let kind = abstract_type & KIND_MASK;
        if kind == LOCAL_KIND {
            let mut concrete =
                dim + slot(self.input_locals(), abstract_type & VALUE_MASK, "local")?;
            if abstract_type & TOP_IF_LONG_OR_DOUBLE_FLAG != 0
                && (concrete == LONG || concrete == DOUBLE)
            {
                concrete = TOP;
            }
            Ok(concrete)
        } else if kind == STACK_KIND {
            let stack = self.input_stack();
            let mut concrete = dim + stack_slot(stack, abstract_type & VALUE_MASK)?;
            if abstract_type & TOP_IF_LONG_OR_DOUBLE_FLAG != 0
                && (concrete == LONG || concrete == DOUBLE)
            {
                concrete = TOP;
            }
            Ok(concrete)
        } else {
            Ok(abstract_type)
        }
    }

    /// `merge(symbolTable, dstFrame, catchTypeIndex)`: merges this frame's outgoing types into the
    /// successor's input frame; returns whether the successor changed. A successor whose frame
    /// has another size (a stack depth or a local count that differs between two paths) is an
    /// error (row 15r44c7c).
    pub fn merge_into(
        &self,
        symbols: &mut SymbolTable,
        dst: &mut Frame,
        catch_type_index: i32,
    ) -> FrameResult<bool> {
        let mut changed = false;
        let num_local = self.input_locals().len();
        if dst.input_locals.is_none() {
            dst.input_locals = Some(vec![0; num_local]);
            changed = true;
        }
        if dst.input_locals().len() != num_local {
            return Err(format!(
                "locals of {num_local} slots merge into a frame of {} slots",
                dst.input_locals().len()
            ));
        }
        for i in 0..num_local {
            let mut concrete = if i < self.output_locals.len() {
                let abstract_type = self.output_locals[i];
                if abstract_type == 0 {
                    self.input_locals()[i]
                } else {
                    self.concrete_output_type(abstract_type)?
                }
            } else {
                self.input_locals()[i]
            };
            if !self.initializations.is_empty() {
                concrete = self.get_initialized_type(symbols, concrete)?;
            }
            changed |= merge_type(
                symbols,
                concrete,
                dst.input_locals.as_mut().expect("set above"),
                i,
            )?;
        }
        if catch_type_index > 0 {
            for i in 0..num_local {
                let source = self.input_locals()[i];
                changed |= merge_type(
                    symbols,
                    source,
                    dst.input_locals.as_mut().expect("set above"),
                    i,
                )?;
            }
            if dst.input_stack.is_none() {
                dst.input_stack = Some(vec![0; 1]);
                changed = true;
            }
            if dst.input_stack().len() != 1 {
                return Err(format!(
                    "a handler's exception merges into a frame of {} stack items",
                    dst.input_stack().len()
                ));
            }
            changed |= merge_type(
                symbols,
                catch_type_index,
                dst.input_stack.as_mut().expect("set"),
                0,
            )?;
            return Ok(changed);
        }
        let num_input_stack = self.input_stack().len() as i32 + self.output_stack_start;
        if num_input_stack < 0 {
            return Err(format!(
                "stack underflow: {} pops from a {}-item input stack",
                -self.output_stack_start,
                self.input_stack().len()
            ));
        }
        let num_input_stack = num_input_stack as usize;
        let expected = num_input_stack + self.output_stack_top as usize;
        if dst.input_stack.is_none() {
            dst.input_stack = Some(vec![0; expected]);
            changed = true;
        }
        if dst.input_stack().len() != expected {
            return Err(format!(
                "stack depth {expected} merges into a frame of depth {}",
                dst.input_stack().len()
            ));
        }
        for i in 0..num_input_stack {
            let mut concrete = self.input_stack()[i];
            if !self.initializations.is_empty() {
                concrete = self.get_initialized_type(symbols, concrete)?;
            }
            changed |= merge_type(symbols, concrete, dst.input_stack.as_mut().expect("set"), i)?;
        }
        for i in 0..self.output_stack_top as usize {
            let abstract_type = self.output_stack[i];
            let mut concrete = self.concrete_output_type(abstract_type)?;
            if !self.initializations.is_empty() {
                concrete = self.get_initialized_type(symbols, concrete)?;
            }
            changed |= merge_type(
                symbols,
                concrete,
                dst.input_stack.as_mut().expect("set"),
                num_input_stack + i,
            )?;
        }
        Ok(changed)
    }

    /// `accept`: hands the frame's locals and stack, with trailing `TOP`s dropped, to `write`.
    pub fn abstract_frame(&self, labels: &[Label]) -> (i32, Vec<i32>, Vec<i32>) {
        let locals = self.input_locals();
        let mut local_types = Vec::new();
        let mut trailing_tops = 0;
        let mut i = 0;
        while i < locals.len() {
            let local = locals[i];
            i += if local == LONG || local == DOUBLE {
                2
            } else {
                1
            };
            if local == TOP {
                trailing_tops += 1;
            } else {
                local_types.extend(std::iter::repeat_n(TOP, trailing_tops));
                trailing_tops = 0;
                local_types.push(local);
            }
        }
        let mut stack_types = Vec::new();
        let stack = self.input_stack();
        let mut i = 0;
        while i < stack.len() {
            let item = stack[i];
            i += if item == LONG || item == DOUBLE { 2 } else { 1 };
            stack_types.push(item);
        }
        (labels[self.owner].bytecode_offset, local_types, stack_types)
    }
}

/// The local `index` of a frame's locals; past the end is an error (row 15r44c7c).
fn slot(types: &[i32], index: i32, what: &str) -> FrameResult<i32> {
    usize::try_from(index)
        .ok()
        .and_then(|index| types.get(index).copied())
        .ok_or_else(|| format!("{what} slot {index} is not in its {} slots", types.len()))
}

/// The stack item `value` places below the top of an input stack of `stack.len()` items; an item
/// that is not there is an error (row 15r44c7c).
fn stack_slot(stack: &[i32], value: i32) -> FrameResult<i32> {
    usize::try_from(value)
        .ok()
        .and_then(|value| stack.len().checked_sub(value))
        .and_then(|index| stack.get(index).copied())
        .ok_or_else(|| {
            format!(
                "stack item {value} is not in its {}-item input stack",
                stack.len()
            )
        })
}

/// `merge(symbolTable, sourceType, dstTypes, dstIndex)`: the type a slot holds after a merge.
fn merge_type(
    symbols: &mut SymbolTable,
    source: i32,
    dst_types: &mut [i32],
    dst_index: usize,
) -> FrameResult<bool> {
    let Some(&dst) = dst_types.get(dst_index) else {
        return Err(format!(
            "frame slot {dst_index} is past its {} slots",
            dst_types.len()
        ));
    };
    if dst == source {
        return Ok(false);
    }
    let mut src = source;
    if (source & !DIM_MASK) == NULL {
        if dst == NULL {
            return Ok(false);
        }
        src = NULL;
    }
    if dst == 0 {
        dst_types[dst_index] = src;
        return Ok(true);
    }
    let merged;
    if (dst & DIM_MASK) != 0 || (dst & KIND_MASK) == REFERENCE_KIND {
        if src == NULL {
            return Ok(false);
        } else if (src & (DIM_MASK | KIND_MASK)) == (dst & (DIM_MASK | KIND_MASK)) {
            if (dst & KIND_MASK) == REFERENCE_KIND {
                merged = (src & DIM_MASK)
                    | REFERENCE_KIND
                    | symbols.add_merged_type(src & VALUE_MASK, dst & VALUE_MASK);
            } else {
                let merged_dim = ELEMENT_OF + (src & DIM_MASK);
                merged = merged_dim | REFERENCE_KIND | symbols.add_type("java/lang/Object");
            }
        } else if (src & DIM_MASK) != 0 || (src & KIND_MASK) == REFERENCE_KIND {
            let mut src_dim = src & DIM_MASK;
            if src_dim != 0 && (src & KIND_MASK) != REFERENCE_KIND {
                src_dim += ELEMENT_OF;
            }
            let mut dst_dim = dst & DIM_MASK;
            if dst_dim != 0 && (dst & KIND_MASK) != REFERENCE_KIND {
                dst_dim += ELEMENT_OF;
            }
            merged = src_dim.min(dst_dim) | REFERENCE_KIND | symbols.add_type("java/lang/Object");
        } else {
            merged = TOP;
        }
    } else if dst == NULL {
        merged = if (src & DIM_MASK) != 0 || (src & KIND_MASK) == REFERENCE_KIND {
            src
        } else {
            TOP
        };
    } else {
        merged = TOP;
    }
    if merged != dst {
        dst_types[dst_index] = merged;
        return Ok(true);
    }
    Ok(false)
}

/// Checks that `put_abstract_type` can write `abstract_type` (row 15r44c7c): a frame type whose
/// kind or element the writer does not know, or a type-table index that is not there, is an error.
pub fn check_abstract_type(symbols: &SymbolTable, abstract_type: i32) -> FrameResult<()> {
    let dimensions = (abstract_type & DIM_MASK) >> DIM_SHIFT;
    let value = abstract_type & VALUE_MASK;
    let kind = abstract_type & KIND_MASK;
    if dimensions == 0 {
        match kind {
            CONSTANT_KIND => Ok(()),
            REFERENCE_KIND => check_type_index(symbols, value),
            UNINITIALIZED_KIND => match symbols.try_type_entry(value) {
                Some(TypeEntry::Uninitialized(..)) => Ok(()),
                _ => Err(format!("uninitialized frame type {value} is not a `new`")),
            },
            other => Err(format!("unexpected frame type kind {other:#x}")),
        }
    } else if kind == REFERENCE_KIND {
        check_type_index(symbols, value)
    } else {
        match value {
            ITEM_ASM_BOOLEAN | ITEM_ASM_BYTE | ITEM_ASM_CHAR | ITEM_ASM_SHORT | 1 | 2 | 3 | 4 => {
                Ok(())
            }
            other => Err(format!("unexpected array element {other}")),
        }
    }
}

fn check_type_index(symbols: &SymbolTable, index: i32) -> FrameResult<()> {
    match symbols.try_type_entry(index) {
        Some(_) => Ok(()),
        None => Err(format!("frame type {index} is not in the type table")),
    }
}

/// The `StackMapTable` bytes of one abstract type (`Frame.putAbstractType`). The caller has
/// checked the type with `check_abstract_type`, so the panics below cannot be reached.
pub fn put_abstract_type(symbols: &mut SymbolTable, abstract_type: i32, output: &mut ByteVector) {
    let dimensions = (abstract_type & DIM_MASK) >> DIM_SHIFT;
    if dimensions == 0 {
        let value = abstract_type & VALUE_MASK;
        match abstract_type & KIND_MASK {
            CONSTANT_KIND => {
                output.put_byte(value);
            }
            REFERENCE_KIND => {
                let internal = symbols.type_value(value).to_owned();
                let index = symbols.add_constant_class(&internal).index;
                output.put_byte(ITEM_OBJECT).put_short(index);
            }
            UNINITIALIZED_KIND => {
                let offset = match symbols.type_entry(value) {
                    TypeEntry::Uninitialized(_, offset) => *offset,
                    TypeEntry::Type(_) => panic!("an uninitialized type"),
                };
                output.put_byte(ITEM_UNINITIALIZED).put_short(offset);
            }
            other => panic!("unexpected frame type kind {other:#x}"),
        }
    } else {
        let mut descriptor = "[".repeat(dimensions as usize);
        if abstract_type & KIND_MASK == REFERENCE_KIND {
            let internal = symbols.type_value(abstract_type & VALUE_MASK).to_owned();
            descriptor.push('L');
            descriptor.push_str(&internal);
            descriptor.push(';');
        } else {
            descriptor.push(match abstract_type & VALUE_MASK {
                ITEM_ASM_BOOLEAN => 'Z',
                ITEM_ASM_BYTE => 'B',
                ITEM_ASM_CHAR => 'C',
                ITEM_ASM_SHORT => 'S',
                1 => 'I',
                2 => 'F',
                4 => 'J',
                3 => 'D',
                other => panic!("unexpected array element {other}"),
            });
        }
        let index = symbols.add_constant_class(&descriptor).index;
        output.put_byte(ITEM_OBJECT).put_short(index);
    }
}
