//! The method writer: instructions, labels, the flow graph, and the frames and attributes of one
//! method, computed as ASM's `MethodWriter` does with `COMPUTE_FRAMES | COMPUTE_MAXS`.
//!
//! ASM: org/objectweb/asm/MethodWriter.java (ASM 9.6), `COMPUTE_ALL_FRAMES` path. The frames that
//! `visitFrame` would receive are not used: kotlinc's frames come from this computation.

use crate::annotation::{self, AnnotationValue};
use crate::bytes::ByteVector;
use crate::descriptor;
use crate::frame::{self, Context, Frame};
use crate::label::{EDGE_JUMP, EMPTY_LIST, Edge, FLAG_JUMP_TARGET, FLAG_REACHABLE, Label};
use crate::opcodes as op;
use crate::symbols::{
    CONSTANT_DOUBLE_TAG, CONSTANT_LONG_TAG, Constant, Handle, Symbol, SymbolTable,
};

/// An exception handler (`Handler`): a range of labels, the handler's label and its class.
#[derive(Debug, Clone)]
struct Handler {
    start: usize,
    end: usize,
    handler: usize,
    catch_type: i32,
    catch_descriptor: Option<String>,
}

/// A method as it is being written. Its constants are added to the class's symbol table as the
/// visits happen, so the constant pool follows kotlinc's order.
pub struct MethodWriter {
    access: i32,
    name: String,
    descriptor: String,
    name_index: i32,
    descriptor_index: i32,
    signature_index: i32,
    exception_indexes: Vec<i32>,
    max_stack: i32,
    max_locals: i32,
    code: Vec<u8>,
    handlers: Vec<Handler>,
    line_numbers: ByteVector,
    line_number_count: i32,
    local_variables: ByteVector,
    local_variable_count: i32,
    local_variable_types: ByteVector,
    local_variable_type_count: i32,
    stack_map: ByteVector,
    stack_map_count: i32,
    current_frame: Vec<i32>,
    previous_frame: Option<Vec<i32>>,
    visible_annotations: Vec<ByteVector>,
    invisible_annotations: Vec<ByteVector>,
    /// The parameter annotations, per parameter, for visible and invisible annotations.
    visible_parameter_annotations: Vec<Vec<ByteVector>>,
    invisible_parameter_annotations: Vec<Vec<ByteVector>>,
    /// The parameter count of the parameter annotation tables, when it is not the descriptor's count.
    annotable_parameters: Option<usize>,
    labels: Vec<Label>,
    frames: Vec<Frame>,
    first_block: usize,
    last_block: Option<usize>,
    current_block: Option<usize>,
    last_bytecode_offset: i32,
    /// The first inconsistency found while the code is visited (row 15r44c7c): the reason, which
    /// `visit_maxs` reports with the method's name. Later visits do not run the frame computation.
    error: Option<String>,
    /// The first index or increment that does not fit its `u2` or `i16` field (row 15r44c7e): such
    /// a value is written truncated, so `visit_maxs` reports it instead of the bytes.
    limit_error: Option<String>,
    /// The code needs more than 65535 local variable slots (row 15r44c7e1), which `visit_maxs` reports.
    slot_overflow: bool,
}

/// A local variable's entry: its name, descriptor and optional generic signature, the labels that
/// bound its scope, and its slot.
#[derive(Debug, Clone, Copy)]
pub struct LocalVariable<'a> {
    pub name: &'a str,
    pub descriptor: &'a str,
    pub signature: Option<&'a str>,
    pub start: usize,
    pub end: usize,
    pub index: i32,
}

impl MethodWriter {
    /// `new MethodWriter(...)`: adds the method's name, descriptor, signature and exceptions to the
    /// symbol table, and starts the flow graph with its first block.
    pub fn new(
        symbols: &mut SymbolTable,
        access: i32,
        name: &str,
        descriptor: &str,
        signature: Option<&str>,
        exceptions: &[&str],
    ) -> Self {
        let access = if name == "<init>" {
            access | op::ACC_CONSTRUCTOR
        } else {
            access
        };
        let name_index = symbols.add_constant_utf8(name);
        let descriptor_index = symbols.add_constant_utf8(descriptor);
        let signature_index = match signature {
            Some(signature) => symbols.add_constant_utf8(signature),
            None => 0,
        };
        let exception_indexes = exceptions
            .iter()
            .map(|exception| symbols.add_constant_class(exception).index)
            .collect();
        let arguments_size = descriptor::arguments_and_return_sizes(descriptor) >> 2;
        let arguments_size = if access & op::ACC_STATIC != 0 {
            arguments_size - 1
        } else {
            arguments_size
        };
        let mut writer = MethodWriter {
            access,
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            name_index,
            descriptor_index,
            signature_index,
            exception_indexes,
            max_stack: 0,
            max_locals: arguments_size,
            code: Vec::new(),
            handlers: Vec::new(),
            line_numbers: ByteVector::new(),
            line_number_count: 0,
            local_variables: ByteVector::new(),
            local_variable_count: 0,
            local_variable_types: ByteVector::new(),
            local_variable_type_count: 0,
            stack_map: ByteVector::new(),
            stack_map_count: 0,
            current_frame: Vec::new(),
            previous_frame: None,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            invisible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            labels: Vec::new(),
            frames: Vec::new(),
            first_block: 0,
            last_block: None,
            current_block: None,
            last_bytecode_offset: 0,
            error: None,
            limit_error: None,
            slot_overflow: false,
        };
        let first = writer.new_label();
        writer.first_block = first;
        writer.visit_label(first);
        writer
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn descriptor(&self) -> &str {
        &self.descriptor
    }

    pub fn new_label(&mut self) -> usize {
        self.labels.push(Label::default());
        self.labels.len() - 1
    }

    fn offset(&self) -> i32 {
        self.code.len() as i32
    }

    /// `getCanonicalInstance`: the label that owns the frame of a label's block.
    fn canonical(&self, label: usize) -> usize {
        match self.labels[label].frame {
            Some(frame) => self.frames[frame].owner,
            None => label,
        }
    }

    fn current_frame_index(&self) -> usize {
        let block = self.current_block.expect("a current block");
        self.labels[block].frame.expect("a block has a frame")
    }

    /// Records the first error of the method (row 15r44c7c); later errors are not kept.
    fn fail(&mut self, reason: String) {
        self.error.get_or_insert(reason);
    }

    /// Runs `frame.execute` on the current block's frame.
    fn execute(
        &mut self,
        symbols: &mut SymbolTable,
        opcode: i32,
        arg: i32,
        symbol: Option<&Symbol>,
    ) {
        if self.error.is_some() {
            return;
        }
        let frame = self.current_frame_index();
        let mut cx = Context {
            symbols,
            labels: &mut self.labels,
        };
        if let Err(reason) = self.frames[frame].execute(&mut cx, opcode, arg, symbol) {
            self.fail(reason);
        }
    }

    fn add_successor(&mut self, info: i32, successor: usize) {
        let block = self.current_block.expect("a current block");
        self.labels[block]
            .outgoing_edges
            .push(Edge { info, successor });
    }

    pub fn visit_insn(&mut self, symbols: &mut SymbolTable, opcode: i32) {
        self.last_bytecode_offset = self.offset();
        self.code.push(opcode as u8);
        if self.current_block.is_some() {
            self.execute(symbols, opcode, 0, None);
            if (op::IRETURN..=op::RETURN).contains(&opcode) || opcode == op::ATHROW {
                self.end_block_without_successor();
            }
        }
    }

    pub fn visit_int_insn(&mut self, symbols: &mut SymbolTable, opcode: i32, operand: i32) {
        self.last_bytecode_offset = self.offset();
        if opcode == op::SIPUSH {
            if i16::try_from(operand).is_err() && self.limit_error.is_none() {
                self.limit_error = Some(format!(
                    "sipush operand {operand} is outside 16 bits (row 15r44c7e)"
                ));
            }
            self.code.push(opcode as u8);
            self.code.extend_from_slice(&(operand as i16).to_be_bytes());
        } else {
            self.code.push(opcode as u8);
            self.code.push(operand as u8);
        }
        if self.current_block.is_some() {
            self.execute(symbols, opcode, operand, None);
        }
    }

    /// Notes a local variable index that does not fit a `u2` (row 15r44c7e).
    fn note_index(&mut self, index: i32) {
        if !(0..=65535).contains(&index) && self.limit_error.is_none() {
            self.limit_error = Some(format!(
                "local variable index {index} is over 65535 (row 15r44c7e)"
            ));
        }
    }

    pub fn visit_var_insn(&mut self, symbols: &mut SymbolTable, opcode: i32, var: i32) {
        self.last_bytecode_offset = self.offset();
        if var >= 256 {
            self.note_index(var);
        }
        if var < 4 && opcode != op::RET {
            let optimized = if opcode < op::ISTORE {
                op::ILOAD_0 + ((opcode - op::ILOAD) << 2) + var
            } else {
                op::ISTORE_0 + ((opcode - op::ISTORE) << 2) + var
            };
            self.code.push(optimized as u8);
        } else if var >= 256 {
            self.code.push(op::WIDE as u8);
            self.code.push(opcode as u8);
            self.code.extend_from_slice(&(var as u16).to_be_bytes());
        } else {
            self.code.push(opcode as u8);
            self.code.push(var as u8);
        }
        if self.current_block.is_some() {
            self.execute(symbols, opcode, var, None);
        }
        let current_max = if matches!(opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE) {
            var + 2
        } else {
            var + 1
        };
        self.max_locals = self.max_locals.max(current_max);
        if opcode >= op::ISTORE && self.first_handler_exists() {
            let label = self.new_label();
            self.visit_label(label);
        }
    }

    fn first_handler_exists(&self) -> bool {
        !self.handlers.is_empty()
    }

    pub fn visit_type_insn(&mut self, symbols: &mut SymbolTable, opcode: i32, class: &str) {
        self.last_bytecode_offset = self.offset();
        let symbol = symbols.add_constant_class(class);
        self.code.push(opcode as u8);
        self.code
            .extend_from_slice(&(symbol.index as u16).to_be_bytes());
        if self.current_block.is_some() {
            let offset = self.last_bytecode_offset;
            self.execute(symbols, opcode, offset, Some(&symbol));
        }
    }

    pub fn visit_field_insn(
        &mut self,
        symbols: &mut SymbolTable,
        opcode: i32,
        owner: &str,
        name: &str,
        descriptor: &str,
    ) {
        self.last_bytecode_offset = self.offset();
        let symbol = symbols.add_constant_fieldref(owner, name, descriptor);
        self.code.push(opcode as u8);
        self.code
            .extend_from_slice(&(symbol.index as u16).to_be_bytes());
        if self.current_block.is_some() {
            self.execute(symbols, opcode, 0, Some(&symbol));
        }
    }

    pub fn visit_method_insn(
        &mut self,
        symbols: &mut SymbolTable,
        opcode: i32,
        owner: &str,
        name: &str,
        descriptor: &str,
        is_interface: bool,
    ) {
        self.last_bytecode_offset = self.offset();
        let symbol = symbols.add_constant_methodref(owner, name, descriptor, is_interface);
        self.code.push(opcode as u8);
        self.code
            .extend_from_slice(&(symbol.index as u16).to_be_bytes());
        if opcode == op::INVOKEINTERFACE {
            self.code
                .push((symbol.arguments_and_return_sizes() >> 2) as u8);
            self.code.push(0);
        }
        if self.current_block.is_some() {
            self.execute(symbols, opcode, 0, Some(&symbol));
        }
    }

    pub fn visit_invoke_dynamic_insn(
        &mut self,
        symbols: &mut SymbolTable,
        name: &str,
        descriptor: &str,
        bootstrap: &Handle,
        arguments: &[Constant],
    ) {
        self.last_bytecode_offset = self.offset();
        let symbol = symbols.add_constant_invoke_dynamic(name, descriptor, bootstrap, arguments);
        self.code.push(op::INVOKEDYNAMIC as u8);
        self.code
            .extend_from_slice(&(symbol.index as u16).to_be_bytes());
        self.code.extend_from_slice(&[0, 0]);
        if self.current_block.is_some() {
            self.execute(symbols, op::INVOKEDYNAMIC, 0, Some(&symbol));
        }
    }

    pub fn visit_jump_insn(&mut self, symbols: &mut SymbolTable, opcode: i32, label: usize) {
        self.last_bytecode_offset = self.offset();
        if self.labels[label].is_resolved()
            && self.labels[label].bytecode_offset - self.offset() < i32::from(i16::MIN)
        {
            self.fail("a backward jump beyond 32 KiB is not supported yet".to_owned());
            return;
        }
        self.code.push(opcode as u8);
        let source = self.code.len() as i32 - 1;
        let mut code = std::mem::take(&mut self.code);
        self.labels[label].put(&mut code, source, false);
        self.code = code;
        if self.current_block.is_some() {
            let next = if opcode != op::GOTO {
                Some(self.new_label())
            } else {
                None
            };
            self.execute(symbols, opcode, 0, None);
            let target = self.canonical(label);
            self.labels[target].flags |= FLAG_JUMP_TARGET;
            self.add_successor(EDGE_JUMP, label);
            if let Some(next) = next {
                self.visit_label(next);
            }
            if opcode == op::GOTO {
                self.end_block_without_successor();
            }
        }
    }

    /// `visitLabel`: starts a basic block, or joins the one that begins at the same offset.
    pub fn visit_label(&mut self, label: usize) {
        let offset = self.offset();
        let mut code = std::mem::take(&mut self.code);
        let resolved = self.labels[label].resolve(&mut code, &mut self.stack_map.data, offset);
        self.code = code;
        if let Err(reason) = resolved {
            self.fail(reason);
        }
        if let Some(current) = self.current_block {
            if self.labels[label].bytecode_offset == self.labels[current].bytecode_offset {
                let flags = self.labels[label].flags & FLAG_JUMP_TARGET;
                self.labels[current].flags |= flags;
                self.labels[label].frame = self.labels[current].frame;
                return;
            }
            self.add_successor(EDGE_JUMP, label);
        }
        if let Some(last) = self.last_block {
            if self.labels[label].bytecode_offset == self.labels[last].bytecode_offset {
                let flags = self.labels[label].flags & FLAG_JUMP_TARGET;
                self.labels[last].flags |= flags;
                self.labels[label].frame = self.labels[last].frame;
                self.current_block = Some(last);
                return;
            }
            self.labels[last].next_basic_block = Some(label);
        }
        self.last_block = Some(label);
        self.current_block = Some(label);
        self.frames.push(Frame::new(label));
        self.labels[label].frame = Some(self.frames.len() - 1);
    }

    pub fn visit_ldc_insn(&mut self, symbols: &mut SymbolTable, value: &Constant) {
        self.last_bytecode_offset = self.offset();
        let symbol = symbols.add_constant(value);
        let long_or_double = symbol.tag == CONSTANT_LONG_TAG || symbol.tag == CONSTANT_DOUBLE_TAG;
        if long_or_double {
            self.code.push(op::LDC2_W as u8);
            self.code
                .extend_from_slice(&(symbol.index as u16).to_be_bytes());
        } else if symbol.index >= 256 {
            self.code.push(op::LDC_W as u8);
            self.code
                .extend_from_slice(&(symbol.index as u16).to_be_bytes());
        } else {
            self.code.push(op::LDC as u8);
            self.code.push(symbol.index as u8);
        }
        if self.current_block.is_some() {
            self.execute(symbols, op::LDC, 0, Some(&symbol));
        }
    }

    pub fn visit_iinc_insn(&mut self, symbols: &mut SymbolTable, var: i32, increment: i32) {
        self.last_bytecode_offset = self.offset();
        if var > 255 || !(-128..=127).contains(&increment) {
            self.note_index(var);
            if !(-32768..=32767).contains(&increment) && self.limit_error.is_none() {
                self.limit_error = Some(format!(
                    "iinc increment {increment} is outside 16 bits (row 15r44c7e)"
                ));
            }
            self.code.push(op::WIDE as u8);
            self.code.push(op::IINC as u8);
            self.code.extend_from_slice(&(var as u16).to_be_bytes());
            self.code
                .extend_from_slice(&(increment as i16).to_be_bytes());
        } else {
            self.code.push(op::IINC as u8);
            self.code.push(var as u8);
            self.code.push(increment as i8 as u8);
        }
        if self.current_block.is_some() {
            self.execute(symbols, op::IINC, var, None);
        }
        self.max_locals = self.max_locals.max(var + 1);
    }

    fn pad_to_four(&mut self) {
        let padding = (4 - self.code.len() % 4) % 4;
        self.code.extend(std::iter::repeat_n(0, padding));
    }

    pub fn visit_table_switch_insn(
        &mut self,
        symbols: &mut SymbolTable,
        min: i32,
        max: i32,
        default: usize,
        labels: &[usize],
    ) {
        self.last_bytecode_offset = self.offset();
        self.code.push(op::TABLESWITCH as u8);
        self.pad_to_four();
        let mut code = std::mem::take(&mut self.code);
        self.labels[default].put(&mut code, self.last_bytecode_offset, true);
        code.extend_from_slice(&min.to_be_bytes());
        code.extend_from_slice(&max.to_be_bytes());
        for &label in labels {
            self.labels[label].put(&mut code, self.last_bytecode_offset, true);
        }
        self.code = code;
        self.visit_switch(symbols, default, labels);
    }

    pub fn visit_lookup_switch_insn(
        &mut self,
        symbols: &mut SymbolTable,
        default: usize,
        keys: &[i32],
        labels: &[usize],
    ) {
        self.last_bytecode_offset = self.offset();
        self.code.push(op::LOOKUPSWITCH as u8);
        self.pad_to_four();
        let mut code = std::mem::take(&mut self.code);
        self.labels[default].put(&mut code, self.last_bytecode_offset, true);
        code.extend_from_slice(&(labels.len() as i32).to_be_bytes());
        for (key, &label) in keys.iter().zip(labels) {
            code.extend_from_slice(&key.to_be_bytes());
            self.labels[label].put(&mut code, self.last_bytecode_offset, true);
        }
        self.code = code;
        self.visit_switch(symbols, default, labels);
    }

    fn visit_switch(&mut self, symbols: &mut SymbolTable, default: usize, labels: &[usize]) {
        if self.current_block.is_some() {
            self.execute(symbols, op::LOOKUPSWITCH, 0, None);
            self.add_successor(EDGE_JUMP, default);
            let target = self.canonical(default);
            self.labels[target].flags |= FLAG_JUMP_TARGET;
            for &label in labels {
                self.add_successor(EDGE_JUMP, label);
                let target = self.canonical(label);
                self.labels[target].flags |= FLAG_JUMP_TARGET;
            }
            self.end_block_without_successor();
        }
    }

    pub fn visit_multi_anewarray_insn(
        &mut self,
        symbols: &mut SymbolTable,
        descriptor: &str,
        dimensions: i32,
    ) {
        self.last_bytecode_offset = self.offset();
        let symbol = symbols.add_constant_class(descriptor);
        self.code.push(op::MULTIANEWARRAY as u8);
        self.code
            .extend_from_slice(&(symbol.index as u16).to_be_bytes());
        self.code.push(dimensions as u8);
        if self.current_block.is_some() {
            self.execute(symbols, op::MULTIANEWARRAY, dimensions, Some(&symbol));
        }
    }

    pub fn visit_try_catch_block(
        &mut self,
        symbols: &mut SymbolTable,
        start: usize,
        end: usize,
        handler: usize,
        catch_type: Option<&str>,
    ) {
        let catch_index = match catch_type {
            Some(name) => symbols.add_constant_class(name).index,
            None => 0,
        };
        self.handlers.push(Handler {
            start,
            end,
            handler,
            catch_type: catch_index,
            catch_descriptor: catch_type.map(str::to_owned),
        });
    }

    pub fn visit_local_variable(
        &mut self,
        symbols: &mut SymbolTable,
        variable: &LocalVariable<'_>,
    ) {
        let LocalVariable {
            name,
            descriptor,
            signature,
            start,
            end,
            index,
        } = *variable;
        let start_offset = self.labels[start].bytecode_offset;
        let length = self.labels[end].bytecode_offset - start_offset;
        // A variable whose scope is empty has no entry, as kotlinc writes none.
        if length == 0 {
            return;
        }
        if let Some(signature) = signature {
            let name_index = symbols.add_constant_utf8(name);
            let signature_index = symbols.add_constant_utf8(signature);
            self.local_variable_types
                .put_short(start_offset)
                .put_short(length)
                .put_short(name_index)
                .put_short(signature_index)
                .put_short(index);
            self.local_variable_type_count += 1;
        }
        let name_index = symbols.add_constant_utf8(name);
        let descriptor_index = symbols.add_constant_utf8(descriptor);
        self.note_index(index);
        self.local_variables
            .put_short(start_offset)
            .put_short(length)
            .put_short(name_index)
            .put_short(descriptor_index)
            .put_short(index);
        self.local_variable_count += 1;
        let first = descriptor.as_bytes()[0];
        let current_max = index + if first == b'J' || first == b'D' { 2 } else { 1 };
        self.max_locals = self.max_locals.max(current_max);
    }

    pub fn visit_line_number(&mut self, line: u32, start: usize) {
        self.line_number_count += 1;
        self.line_numbers
            .put_short(self.labels[start].bytecode_offset)
            .put_short(line as i32);
    }

    /// `visitMaxs`: the flow graph is complete; the frames and the maximum stack are computed.
    /// An inconsistency of the code (a stack depth that differs between paths, a bad slot, a
    /// jump the writer cannot encode) is an error naming the method and the row (row 15r44c7c).
    /// The code needs more slots than the JVM holds (`max_locals` is a `u2`, JVMS 4.11; row 15r44c7e1).
    pub fn visit_slot_overflow(&mut self) {
        self.slot_overflow = true;
    }

    pub fn visit_maxs(&mut self, symbols: &mut SymbolTable) -> Result<(), String> {
        if self.slot_overflow {
            return Err(format!(
                "cannot write method {}.{}{}: needs more than 65535 local variable slots (JVMS 4.11, row 15r44c7e1)",
                symbols.class_name(),
                self.name,
                self.descriptor
            ));
        }
        let result = match self.error.take() {
            Some(reason) => Err(reason),
            None => self.compute_all_frames(symbols),
        };
        result.map_err(|reason| {
            format!(
                "cannot write method {}.{}{}: {reason} (row 15r44c7c)",
                symbols.class_name(),
                self.name,
                self.descriptor
            )
        })?;
        self.check_limits().map_err(|reason| {
            format!(
                "cannot write method {}.{}{}: {reason}",
                symbols.class_name(),
                self.name,
                self.descriptor
            )
        })
    }

    /// The sizes that the method's class file fields hold (row 15r44c7d): the code is at most
    /// 65535 bytes, every table has a `u2` count, the max stack and locals are `u2`, and at most
    /// 255 parameters carry annotations (`u1`). Checked once the code is complete, so the writers
    /// after it need no check of their own.
    fn check_limits(&self) -> Result<(), String> {
        if let Some(reason) = &self.limit_error {
            return Err(reason.clone());
        }
        let within = |what: &str, value: usize| -> Result<(), String> {
            if value > 65535 {
                Err(format!(
                    "{what} is {value}, the limit is 65535 (row 15r44c7d)"
                ))
            } else {
                Ok(())
            }
        };
        within("the code length in bytes", self.code.len())?;
        // A line entry at or past the end of the code is a `ClassFormatError: Invalid pc in LineNumberTable` at load
        // (JVMS 4.7.12: `start_pc` < `code_length`). kotlinc never writes one, so the method is refused, not written
        // (row 15h246b3a: an expression body ending in an inline `Nothing` call once wrote its line past the `return`).
        for entry in self.line_numbers.data.as_chunks::<4>().0 {
            let pc = usize::from(u16::from_be_bytes([entry[0], entry[1]]));
            if pc >= self.code.len() {
                return Err(format!(
                    "a line number entry at pc {pc} is past the code of {} bytes (row 15h246b3a)",
                    self.code.len()
                ));
            }
        }
        within("the number of exception handlers", self.handlers.len())?;
        within("the number of exceptions", self.exception_indexes.len())?;
        within(
            "the number of line number entries",
            self.line_number_count as usize,
        )?;
        within(
            "the number of local variable entries",
            self.local_variable_count as usize,
        )?;
        within(
            "the number of local variable type entries",
            self.local_variable_type_count as usize,
        )?;
        within(
            "the number of stack map frames",
            self.stack_map_count as usize,
        )?;
        within("the max stack", self.max_stack as usize)?;
        within("the max locals", self.max_locals as usize)?;
        for parameters in [
            &self.visible_parameter_annotations,
            &self.invisible_parameter_annotations,
        ] {
            if parameters.len() > 255 {
                return Err(format!(
                    "{} parameters carry annotations, the limit is 255 (row 15r44c7d)",
                    parameters.len()
                ));
            }
            for annotations in parameters {
                within(
                    "the number of annotations on a parameter",
                    annotations.len(),
                )?;
            }
        }
        Ok(())
    }

    fn compute_all_frames(&mut self, symbols: &mut SymbolTable) -> frame::FrameResult<()> {
        for index in 0..self.handlers.len() {
            let handler = self.handlers[index].clone();
            let catch_name = handler
                .catch_descriptor
                .clone()
                .unwrap_or_else(|| "java/lang/Throwable".to_owned());
            let catch_type = frame::abstract_from_internal_name(symbols, &catch_name);
            let handler_block = self.canonical(handler.handler);
            self.labels[handler_block].flags |= FLAG_JUMP_TARGET;
            let mut range = self.canonical(handler.start);
            let range_end = self.canonical(handler.end);
            while range != range_end {
                self.labels[range].outgoing_edges.push(Edge {
                    info: catch_type,
                    successor: handler_block,
                });
                range = self.labels[range]
                    .next_basic_block
                    .expect("a handler range ends at a block");
            }
        }
        let first = self.first_block;
        let first_frame = self.labels[first]
            .frame
            .expect("the first block has a frame");
        let (access, descriptor, max_locals) = (
            self.access,
            self.descriptor.clone(),
            self.max_locals as usize,
        );
        self.frames[first_frame].set_input_from_descriptor(
            symbols,
            access,
            &descriptor,
            max_locals,
        )?;
        self.accept_frame(symbols, first_frame)?;
        let mut list = first;
        self.labels[first].next_list_element = Some(EMPTY_LIST);
        let mut max_stack = 0;
        while list != EMPTY_LIST {
            let block = list;
            list = self.labels[block]
                .next_list_element
                .take()
                .expect("a block in the work list has a next element");
            self.labels[block].flags |= FLAG_REACHABLE;
            let block_frame = self.labels[block].frame.expect("a block has a frame");
            let block_stack = self.frames[block_frame].input_stack_size() as i32
                + self.labels[block].output_stack_max;
            max_stack = max_stack.max(block_stack);
            let edges: Vec<Edge> = self.labels[block]
                .outgoing_edges
                .iter()
                .rev()
                .copied()
                .collect();
            for edge in edges {
                let successor = self.canonical(edge.successor);
                let successor_frame = self.labels[successor]
                    .frame
                    .expect("a successor has a frame");
                let source = self.frames[block_frame].clone();
                let changed =
                    source.merge_into(symbols, &mut self.frames[successor_frame], edge.info)?;
                if changed && self.labels[successor].next_list_element.is_none() {
                    self.labels[successor].next_list_element = Some(list);
                    list = successor;
                }
            }
        }
        let mut block = Some(first);
        while let Some(current) = block {
            let flags = self.labels[current].flags;
            if flags & (FLAG_JUMP_TARGET | FLAG_REACHABLE) == (FLAG_JUMP_TARGET | FLAG_REACHABLE) {
                let frame_index = self.labels[current].frame.expect("a block has a frame");
                self.accept_frame(symbols, frame_index)?;
            }
            if flags & FLAG_REACHABLE == 0 {
                let next = self.labels[current].next_basic_block;
                let start = self.labels[current].bytecode_offset;
                let end =
                    next.map_or(self.code.len() as i32, |n| self.labels[n].bytecode_offset) - 1;
                if end >= start {
                    for byte in &mut self.code[start as usize..end as usize] {
                        *byte = op::NOP as u8;
                    }
                    self.code[end as usize] = op::ATHROW as u8;
                    let frame_index = self.visit_frame_start(start, 0, 1);
                    self.current_frame[frame_index] =
                        frame::abstract_from_internal_name(symbols, "java/lang/Throwable");
                    self.visit_frame_end(symbols);
                    let handlers = std::mem::take(&mut self.handlers);
                    self.handlers = self.remove_range(handlers, current, next);
                    max_stack = max_stack.max(1);
                }
            }
            block = self.labels[current].next_basic_block;
        }
        self.max_stack = max_stack;
        Ok(())
    }

    /// `Handler.removeRange`: drops the part of each handler that lies in a dead block.
    fn remove_range(
        &mut self,
        handlers: Vec<Handler>,
        start: usize,
        end: Option<usize>,
    ) -> Vec<Handler> {
        let Some((first, rest)) = handlers.split_first() else {
            return Vec::new();
        };
        let mut tail = self.remove_range(rest.to_vec(), start, end);
        let handler_start = self.labels[first.start].bytecode_offset;
        let handler_end = self.labels[first.end].bytecode_offset;
        let range_start = self.labels[start].bytecode_offset;
        let range_end = end.map_or(i32::MAX, |e| self.labels[e].bytecode_offset);
        let copy = |start_label: usize, end_label: usize| Handler {
            start: start_label,
            end: end_label,
            handler: first.handler,
            catch_type: first.catch_type,
            catch_descriptor: first.catch_descriptor.clone(),
        };
        if range_start >= handler_end || range_end <= handler_start {
            let mut out = vec![first.clone()];
            out.append(&mut tail);
            return out;
        }
        if range_start <= handler_start {
            if range_end >= handler_end {
                return tail;
            }
            let mut out = vec![copy(end.expect("a range end"), first.end)];
            out.append(&mut tail);
            return out;
        }
        if range_end >= handler_end {
            let mut out = vec![copy(first.start, start)];
            out.append(&mut tail);
            return out;
        }
        let mut after = vec![copy(end.expect("a range end"), first.end)];
        after.append(&mut tail);
        let mut out = vec![copy(first.start, start)];
        out.append(&mut after);
        out
    }

    /// `Frame.accept`: writes a frame of the table.
    fn accept_frame(
        &mut self,
        symbols: &mut SymbolTable,
        frame_index: usize,
    ) -> frame::FrameResult<()> {
        let (offset, locals, stack) = self.frames[frame_index].abstract_frame(&self.labels);
        // The types are checked before they are written, so that writing them cannot fail.
        for &abstract_type in locals.iter().chain(&stack) {
            frame::check_abstract_type(symbols, abstract_type)?;
        }
        let frame_start = self.visit_frame_start(offset, locals.len() as i32, stack.len() as i32);
        for (k, value) in locals.iter().enumerate() {
            self.current_frame[frame_start + k] = *value;
        }
        for (k, value) in stack.iter().enumerate() {
            self.current_frame[frame_start + locals.len() + k] = *value;
        }
        self.visit_frame_end(symbols);
        Ok(())
    }

    fn visit_frame_start(&mut self, offset: i32, locals: i32, stack: i32) -> usize {
        let length = 3 + locals as usize + stack as usize;
        self.current_frame = vec![0; length];
        self.current_frame[0] = offset;
        self.current_frame[1] = locals;
        self.current_frame[2] = stack;
        3
    }

    fn visit_frame_end(&mut self, symbols: &mut SymbolTable) {
        let current = std::mem::take(&mut self.current_frame);
        if let Some(previous) = self.previous_frame.take() {
            self.put_frame(symbols, &previous, &current);
            self.stack_map_count += 1;
        }
        self.previous_frame = Some(current);
    }

    /// `putFrame`: the frame's entry in `StackMapTable`, in the shortest form that fits.
    fn put_frame(&mut self, symbols: &mut SymbolTable, previous: &[i32], current: &[i32]) {
        let num_local = current[1];
        let num_stack = current[2];
        let offset_delta = if self.stack_map_count == 0 {
            current[0]
        } else {
            current[0] - previous[0] - 1
        };
        let previous_num_local = previous[1];
        let num_local_delta = num_local - previous_num_local;
        let mut kind = frame::FULL_FRAME;
        if num_stack == 0 {
            match num_local_delta {
                -3..=-1 => kind = frame::CHOP_FRAME,
                0 => {
                    kind = if offset_delta < 64 {
                        frame::SAME_FRAME
                    } else {
                        frame::SAME_FRAME_EXTENDED
                    }
                }
                1..=3 => kind = frame::APPEND_FRAME,
                _ => {}
            }
        } else if num_local_delta == 0 && num_stack == 1 {
            kind = if offset_delta < 63 {
                frame::SAME_LOCALS_1_STACK_ITEM_FRAME
            } else {
                frame::SAME_LOCALS_1_STACK_ITEM_FRAME_EXTENDED
            };
        }
        if kind != frame::FULL_FRAME {
            for k in 0..previous_num_local.min(num_local) as usize {
                if current[3 + k] != previous[3 + k] {
                    kind = frame::FULL_FRAME;
                    break;
                }
            }
        }
        let mut out = std::mem::take(&mut self.stack_map);
        let locals = &current[3..3 + num_local as usize];
        let stack = &current[3 + num_local as usize..3 + (num_local + num_stack) as usize];
        match kind {
            frame::SAME_FRAME => {
                out.put_byte(offset_delta);
            }
            frame::SAME_LOCALS_1_STACK_ITEM_FRAME => {
                out.put_byte(frame::SAME_LOCALS_1_STACK_ITEM_FRAME + offset_delta);
                put_types(symbols, stack, &mut out);
            }
            frame::SAME_LOCALS_1_STACK_ITEM_FRAME_EXTENDED => {
                out.put_byte(frame::SAME_LOCALS_1_STACK_ITEM_FRAME_EXTENDED)
                    .put_short(offset_delta);
                put_types(symbols, stack, &mut out);
            }
            frame::SAME_FRAME_EXTENDED => {
                out.put_byte(frame::SAME_FRAME_EXTENDED)
                    .put_short(offset_delta);
            }
            frame::CHOP_FRAME => {
                out.put_byte(frame::SAME_FRAME_EXTENDED + num_local_delta)
                    .put_short(offset_delta);
            }
            frame::APPEND_FRAME => {
                out.put_byte(frame::SAME_FRAME_EXTENDED + num_local_delta)
                    .put_short(offset_delta);
                let appended = &current[3 + previous_num_local as usize..3 + num_local as usize];
                put_types(symbols, appended, &mut out);
            }
            _ => {
                out.put_byte(frame::FULL_FRAME)
                    .put_short(offset_delta)
                    .put_short(num_local);
                put_types(symbols, locals, &mut out);
                out.put_short(num_stack);
                put_types(symbols, stack, &mut out);
            }
        }
        self.stack_map = out;
    }

    fn end_block_without_successor(&mut self) {
        let next = self.new_label();
        self.frames.push(Frame::new(next));
        let frame_index = self.frames.len() - 1;
        self.labels[next].frame = Some(frame_index);
        let mut code = std::mem::take(&mut self.code);
        let offset = code.len() as i32;
        let resolved = self.labels[next].resolve(&mut code, &mut self.stack_map.data, offset);
        self.code = code;
        if let Err(reason) = resolved {
            self.fail(reason);
        }
        let last = self.last_block.expect("a last block");
        self.labels[last].next_basic_block = Some(next);
        self.last_block = Some(next);
        self.current_block = None;
    }

    // ---- annotations and attributes ----

    pub fn add_annotation(
        &mut self,
        symbols: &mut SymbolTable,
        descriptor: &str,
        visible: bool,
        values: &[(&str, AnnotationValue)],
    ) {
        let encoded = annotation::encode_annotation(symbols, descriptor, values);
        if visible {
            self.visible_annotations.push(encoded);
        } else {
            self.invisible_annotations.push(encoded);
        }
    }

    /// Sets the parameter count that the parameter annotation tables list (`visitAnnotableParameterCount`).
    pub fn set_annotable_parameters(&mut self, count: usize) {
        self.annotable_parameters = Some(count);
    }

    pub fn add_parameter_annotation(
        &mut self,
        symbols: &mut SymbolTable,
        parameter: usize,
        descriptor: &str,
        visible: bool,
        values: &[(&str, AnnotationValue)],
    ) {
        let encoded = annotation::encode_annotation(symbols, descriptor, values);
        let count = self
            .annotable_parameters
            .unwrap_or_else(|| descriptor::argument_count(&self.descriptor))
            .max(parameter + 1);
        let table = if visible {
            &mut self.visible_parameter_annotations
        } else {
            &mut self.invisible_parameter_annotations
        };
        if table.len() < count {
            table.resize(count, Vec::new());
        }
        table[parameter].push(encoded);
    }

    /// The method's contribution to the size phase of the class file: the names of its attributes,
    /// in the order kotlinc's constant pool has them (`computeMethodInfoSize`).
    pub fn touch_names(&self, symbols: &mut SymbolTable) {
        if !self.code.is_empty() {
            symbols.add_constant_utf8("Code");
            if self.stack_map_count > 0 {
                symbols.add_constant_utf8("StackMapTable");
            }
            if self.line_number_count > 0 {
                symbols.add_constant_utf8("LineNumberTable");
            }
            if self.local_variable_count > 0 {
                symbols.add_constant_utf8("LocalVariableTable");
            }
            if self.local_variable_type_count > 0 {
                symbols.add_constant_utf8("LocalVariableTypeTable");
            }
        }
        if !self.exception_indexes.is_empty() {
            symbols.add_constant_utf8("Exceptions");
        }
        if self.signature_index != 0 {
            symbols.add_constant_utf8("Signature");
        }
        if self.access & op::ACC_DEPRECATED != 0 {
            symbols.add_constant_utf8("Deprecated");
        }
        if !self.visible_annotations.is_empty() {
            symbols.add_constant_utf8("RuntimeVisibleAnnotations");
        }
        if !self.invisible_annotations.is_empty() {
            symbols.add_constant_utf8("RuntimeInvisibleAnnotations");
        }
        if !self.visible_parameter_annotations.is_empty() {
            symbols.add_constant_utf8("RuntimeVisibleParameterAnnotations");
        }
        if !self.invisible_parameter_annotations.is_empty() {
            symbols.add_constant_utf8("RuntimeInvisibleParameterAnnotations");
        }
    }

    /// `putMethodInfo`: the method's `method_info` structure.
    pub fn put_method_info(&self, symbols: &mut SymbolTable, output: &mut ByteVector) {
        let use_synthetic = symbols.major_version() < 49;
        let mask = if use_synthetic { op::ACC_SYNTHETIC } else { 0 };
        output
            .put_short(self.access & !mask)
            .put_short(self.name_index)
            .put_short(self.descriptor_index);
        let mut attributes = 0;
        if !self.code.is_empty() {
            attributes += 1;
        }
        if !self.exception_indexes.is_empty() {
            attributes += 1;
        }
        if self.signature_index != 0 {
            attributes += 1;
        }
        if self.access & op::ACC_DEPRECATED != 0 {
            attributes += 1;
        }
        if !self.visible_annotations.is_empty() {
            attributes += 1;
        }
        if !self.invisible_annotations.is_empty() {
            attributes += 1;
        }
        if !self.visible_parameter_annotations.is_empty() {
            attributes += 1;
        }
        if !self.invisible_parameter_annotations.is_empty() {
            attributes += 1;
        }
        output.put_short(attributes);
        if !self.code.is_empty() {
            self.put_code(symbols, output);
        }
        if !self.exception_indexes.is_empty() {
            let name = symbols.add_constant_utf8("Exceptions");
            // `check_limits` keeps the count within `u2`.
            output
                .put_short(name)
                .put_int(2 + 2 * self.exception_indexes.len() as i32)
                .put_short(self.exception_indexes.len() as i32);
            for &index in &self.exception_indexes {
                output.put_short(index);
            }
        }
        if self.signature_index != 0 {
            let name = symbols.add_constant_utf8("Signature");
            output
                .put_short(name)
                .put_int(2)
                .put_short(self.signature_index);
        }
        if self.access & op::ACC_DEPRECATED != 0 {
            let name = symbols.add_constant_utf8("Deprecated");
            output.put_short(name).put_int(0);
        }
        if !self.visible_annotations.is_empty() {
            annotation::put_annotations(
                symbols,
                "RuntimeVisibleAnnotations",
                &self.visible_annotations,
                output,
            );
        }
        if !self.invisible_annotations.is_empty() {
            annotation::put_annotations(
                symbols,
                "RuntimeInvisibleAnnotations",
                &self.invisible_annotations,
                output,
            );
        }
        if !self.visible_parameter_annotations.is_empty() {
            put_parameter_annotations(
                symbols,
                "RuntimeVisibleParameterAnnotations",
                &self.visible_parameter_annotations,
                output,
            );
        }
        if !self.invisible_parameter_annotations.is_empty() {
            put_parameter_annotations(
                symbols,
                "RuntimeInvisibleParameterAnnotations",
                &self.invisible_parameter_annotations,
                output,
            );
        }
    }

    fn put_code(&self, symbols: &mut SymbolTable, output: &mut ByteVector) {
        let mut attributes = 0;
        if self.stack_map_count > 0 {
            attributes += 1;
        }
        if self.line_number_count > 0 {
            attributes += 1;
        }
        if self.local_variable_count > 0 {
            attributes += 1;
        }
        if self.local_variable_type_count > 0 {
            attributes += 1;
        }
        let name = symbols.add_constant_utf8("Code");
        let mut size = 10 + self.code.len() + 2 + 8 * self.handlers.len();
        if self.stack_map_count > 0 {
            size += 8 + self.stack_map.len();
        }
        if self.line_number_count > 0 {
            size += 8 + self.line_numbers.len();
        }
        if self.local_variable_count > 0 {
            size += 8 + self.local_variables.len();
        }
        if self.local_variable_type_count > 0 {
            size += 8 + self.local_variable_types.len();
        }
        output
            .put_short(name)
            .put_int(size as i32)
            .put_short(self.max_stack)
            .put_short(self.max_locals)
            .put_int(self.code.len() as i32)
            .put_bytes(&self.code);
        output.put_short(self.handlers.len() as i32);
        for handler in &self.handlers {
            output
                .put_short(self.labels[handler.start].bytecode_offset)
                .put_short(self.labels[handler.end].bytecode_offset)
                .put_short(self.labels[handler.handler].bytecode_offset)
                .put_short(handler.catch_type);
        }
        output.put_short(attributes);
        if self.stack_map_count > 0 {
            let name = symbols.add_constant_utf8("StackMapTable");
            output
                .put_short(name)
                .put_int(2 + self.stack_map.len() as i32)
                .put_short(self.stack_map_count)
                .put_bytes(&self.stack_map.data);
        }
        if self.line_number_count > 0 {
            let name = symbols.add_constant_utf8("LineNumberTable");
            output
                .put_short(name)
                .put_int(2 + self.line_numbers.len() as i32)
                .put_short(self.line_number_count)
                .put_bytes(&self.line_numbers.data);
        }
        if self.local_variable_count > 0 {
            let name = symbols.add_constant_utf8("LocalVariableTable");
            output
                .put_short(name)
                .put_int(2 + self.local_variables.len() as i32)
                .put_short(self.local_variable_count)
                .put_bytes(&self.local_variables.data);
        }
        if self.local_variable_type_count > 0 {
            let name = symbols.add_constant_utf8("LocalVariableTypeTable");
            output
                .put_short(name)
                .put_int(2 + self.local_variable_types.len() as i32)
                .put_short(self.local_variable_type_count)
                .put_bytes(&self.local_variable_types.data);
        }
    }
}

fn put_types(symbols: &mut SymbolTable, types: &[i32], out: &mut ByteVector) {
    for &abstract_type in types {
        frame::put_abstract_type(symbols, abstract_type, out);
    }
}

fn put_parameter_annotations(
    symbols: &mut SymbolTable,
    attribute: &str,
    parameters: &[Vec<ByteVector>],
    output: &mut ByteVector,
) {
    let name = symbols.add_constant_utf8(attribute);
    let length: usize = 1 + parameters
        .iter()
        .map(|annotations| 2 + annotations.iter().map(ByteVector::len).sum::<usize>())
        .sum::<usize>();
    output
        .put_short(name)
        .put_int(length as i32)
        .put_byte(parameters.len() as i32);
    for annotations in parameters {
        output.put_short(annotations.len() as i32);
        for annotation in annotations {
            output.put_bytes(&annotation.data);
        }
    }
}
