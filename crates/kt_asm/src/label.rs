//! Labels: bytecode positions that instructions jump to, and the basic blocks of the flow graph.
//!
//! ASM: org/objectweb/asm/Label.java and Edge.java (ASM 9.6). Labels live in a table owned by the
//! method writer and are referred to by index; the sentinel `EMPTY_LIST` ends the work lists.

pub const FLAG_JUMP_TARGET: i32 = 2;
pub const FLAG_RESOLVED: i32 = 4;
pub const FLAG_REACHABLE: i32 = 8;

/// `Edge.JUMP`: a normal edge; any other value is the abstract type of an exception handler.
pub const EDGE_JUMP: i32 = 0;

/// The end of a work list (`Label.EMPTY_LIST`).
pub const EMPTY_LIST: usize = usize::MAX;

const FORWARD_REFERENCE_TYPE_SHORT: i32 = 0x1000_0000;
const FORWARD_REFERENCE_TYPE_WIDE: i32 = 0x2000_0000;
const FORWARD_REFERENCE_TYPE_STACK_MAP: i32 = 0x3000_0000;
const FORWARD_REFERENCE_TYPE_MASK: i32 = 0xF000_0000u32 as i32;
const FORWARD_REFERENCE_HANDLE_MASK: i32 = 0x0FFF_FFFF;

/// An edge of the flow graph: its info (`EDGE_JUMP` or an exception's type) and the successor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    pub info: i32,
    pub successor: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Label {
    pub flags: i32,
    /// The line numbers that start at this label: the first, then the others.
    pub line_numbers: Vec<u32>,
    pub bytecode_offset: i32,
    /// Pairs of (instruction offset, reference type and handle), as ASM stores them.
    pub forward_references: Vec<i32>,
    pub output_stack_max: i32,
    /// The index of the frame of the basic block this label starts (shared by merged labels).
    pub frame: Option<usize>,
    pub next_basic_block: Option<usize>,
    /// Successors, in the order they were added (ASM keeps them newest first).
    pub outgoing_edges: Vec<Edge>,
    /// The next label of a work list; `Some(EMPTY_LIST)` ends it.
    pub next_list_element: Option<usize>,
}

impl Label {
    pub fn is_resolved(&self) -> bool {
        self.flags & FLAG_RESOLVED != 0
    }

    /// `addForwardReference`.
    pub fn add_forward_reference(&mut self, source: i32, reference_type: i32, handle: i32) {
        self.forward_references.push(source);
        self.forward_references.push(reference_type | handle);
    }

    /// `put(code, sourceInsnBytecodeOffset, wideReference)`: writes a jump offset, or a placeholder
    /// that `resolve` patches once the label's offset is known.
    pub fn put(&mut self, code: &mut Vec<u8>, source: i32, wide: bool) {
        if !self.is_resolved() {
            let handle = code.len() as i32;
            if wide {
                self.add_forward_reference(source, FORWARD_REFERENCE_TYPE_WIDE, handle);
                code.extend_from_slice(&(-1i32).to_be_bytes());
            } else {
                self.add_forward_reference(source, FORWARD_REFERENCE_TYPE_SHORT, handle);
                code.extend_from_slice(&(-1i16).to_be_bytes());
            }
        } else if wide {
            let offset = self.bytecode_offset - source;
            code.extend_from_slice(&offset.to_be_bytes());
        } else {
            let offset = (self.bytecode_offset - source) as i16;
            code.extend_from_slice(&offset.to_be_bytes());
        }
    }

    /// `put(stackMapTableEntries)`: the offset of an uninitialized type in a frame.
    pub fn put_stack_map(&mut self, entries: &mut Vec<u8>) {
        if !self.is_resolved() {
            let handle = entries.len() as i32;
            self.add_forward_reference(0, FORWARD_REFERENCE_TYPE_STACK_MAP, handle);
        }
        entries.extend_from_slice(&(self.bytecode_offset as i16).to_be_bytes());
    }

    /// `resolve`: sets the offset and patches the references made before it.
    pub fn resolve(
        &mut self,
        code: &mut [u8],
        stack_map: &mut [u8],
        offset: i32,
    ) -> Result<(), String> {
        self.flags |= FLAG_RESOLVED;
        self.bytecode_offset = offset;
        let mut i = 0;
        while i < self.forward_references.len() {
            let source = self.forward_references[i];
            let reference = self.forward_references[i + 1];
            i += 2;
            let relative = offset - source;
            let mut handle = (reference & FORWARD_REFERENCE_HANDLE_MASK) as usize;
            if reference & FORWARD_REFERENCE_TYPE_MASK == FORWARD_REFERENCE_TYPE_SHORT {
                if relative < i32::from(i16::MIN) || relative > i32::from(i16::MAX) {
                    // ASM's ASM_GOTO_W style opcodes are only needed for jumps beyond 32 KiB.
                    let opcode = code.get(source as usize).copied().unwrap_or(0);
                    return Err(format!(
                        "jump of {relative} bytes at {source}: long jumps are not supported yet (opcode {opcode})"
                    ));
                }
                code[handle] = (relative >> 8) as u8;
                handle += 1;
                code[handle] = relative as u8;
            } else if reference & FORWARD_REFERENCE_TYPE_MASK == FORWARD_REFERENCE_TYPE_WIDE {
                for (k, byte) in relative.to_be_bytes().iter().enumerate() {
                    code[handle + k] = *byte;
                }
            } else {
                stack_map[handle] = (offset >> 8) as u8;
                handle += 1;
                stack_map[handle] = offset as u8;
            }
        }
        Ok(())
    }
}
