//! kotlinc's constant condition elimination over a finished method. A forward data-flow over the
//! method, as ASM's `FastAnalyzer` with kotlinc's `ConstantPropagationInterpreter`: an `int` value is
//! a known constant when it is an `iconst`, `bipush`, `sipush` or `ldc` of an `int`, a load of a local
//! that holds one, or a copy of one (`dup`, `swap`, a store). Any other value is unknown; a merge of
//! two different values is unknown. Exception edges come from every instruction of a try block, with
//! the locals before it. A jump whose operands are known is decided: the operands go, and the jump
//! becomes a `goto` or goes. A `Jump` against the constant `0` on the right becomes the one-operand
//! `if`. Instructions no path reaches go. The pass repeats until nothing changes.
//!
//! Only operands that are pushed by the instruction right before the jump (or before the second
//! operand) are rewritten. kotlinc pops the value and its pop-backward pass turns the push into a
//! `nop`; here the push becomes an optional `nop` (`OPTIONAL_NOP`), which the line-table cleanup keeps
//! only where a line range would otherwise have no instruction. The other cases are left as they are
//! (row 15u14a6a3).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/ConstantConditionEliminationMethodTransformer.kt:transform
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/ConstantConditionEliminationMethodTransformer.kt:collectRewriteActions
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/ConstantConditionEliminationMethodTransformer.kt:ConstantPropagationInterpreter
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/FastAnalyzer.kt:analyzeInstruction

use std::collections::{HashMap, HashSet};

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{Insn, TryCatchNode};

use crate::code::{INSTANCEOF_TRUE, OPTIONAL_NOP};

/// A value of the operand stack. `value` is the int constant it holds; `pusher` is the instruction
/// that pushed it, when that is a constant or a local load (the only pushes a rewrite removes).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    value: Option<i32>,
    pusher: Option<usize>,
    wide: bool,
}

impl Slot {
    fn unknown(wide: bool) -> Self {
        Slot {
            value: None,
            pusher: None,
            wide,
        }
    }

    /// A copy of a value (`dup` and its forms): it has no push of its own to remove.
    fn copy(self) -> Self {
        Slot {
            pusher: None,
            ..self
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Frame {
    locals: Vec<Option<i32>>,
    stack: Vec<Slot>,
}

/// The analysis gave up (an instruction it does not model, or a stack that does not match): the
/// method keeps its code.
struct Unsupported;

/// What a rewrite does to one instruction.
enum Edit {
    Remove,
    Replace(Insn),
}

/// The label positions and jump targets of the method.
struct Layout {
    label_pos: HashMap<usize, usize>,
    targets: HashSet<usize>,
}

impl Layout {
    fn pos(&self, label: usize) -> Result<usize, Unsupported> {
        self.label_pos.get(&label).copied().ok_or(Unsupported)
    }

    /// The normal control-flow successors of an instruction.
    fn successors(&self, insns: &[Insn], index: usize) -> Result<Vec<usize>, Unsupported> {
        let next = index + 1;
        Ok(match &insns[index] {
            Insn::Op(opcode) => match *opcode {
                op::IRETURN..=op::RETURN | op::ATHROW => vec![],
                op::JSR | op::RET | op::WIDE | op::JSR_W => return Err(Unsupported),
                _ => vec![next],
            },
            Insn::Jump(op::GOTO | op::GOTO_W, label) => vec![self.pos(*label)?],
            Insn::Jump(_, label) => vec![next, self.pos(*label)?],
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                let mut targets = vec![self.pos(*default)?];
                for label in labels {
                    targets.push(self.pos(*label)?);
                }
                targets
            }
            _ => vec![next],
        })
    }
}

/// `(parameter count, return descriptor)` of a method descriptor.
fn method_shape(descriptor: &str) -> Result<(usize, &str), Unsupported> {
    let rest = descriptor.strip_prefix('(').ok_or(Unsupported)?;
    let close = rest.find(')').ok_or(Unsupported)?;
    let (params, ret) = (&rest[..close], &rest[close + 1..]);
    let bytes = params.as_bytes();
    let mut count = 0;
    let mut at = 0;
    while at < bytes.len() {
        while bytes.get(at) == Some(&b'[') {
            at += 1;
        }
        at = if bytes.get(at) == Some(&b'L') {
            at + params[at..].find(';').ok_or(Unsupported)? + 1
        } else {
            at + 1
        };
        count += 1;
    }
    Ok((count, ret))
}

/// Whether a value of this descriptor takes two stack slots (`J`, `D`).
fn is_wide_descriptor(descriptor: &str) -> bool {
    descriptor == "J" || descriptor == "D"
}

/// Merges an incoming frame into an instruction's frame; `true` when that changed it.
fn merge_into(
    frames: &mut [Option<Frame>],
    dest: usize,
    incoming: Frame,
) -> Result<bool, Unsupported> {
    match &mut frames[dest] {
        None => {
            frames[dest] = Some(incoming);
            Ok(true)
        }
        Some(old) => {
            if old.stack.len() != incoming.stack.len() || old.locals.len() != incoming.locals.len()
            {
                return Err(Unsupported);
            }
            let mut changed = false;
            for (slot, value) in old.locals.iter_mut().zip(&incoming.locals) {
                let merged = if slot == value { *slot } else { None };
                changed |= merged != *slot;
                *slot = merged;
            }
            for (slot, value) in old.stack.iter_mut().zip(&incoming.stack) {
                if slot.wide != value.wide {
                    return Err(Unsupported);
                }
                let merged = Slot {
                    value: if slot.value == value.value {
                        slot.value
                    } else {
                        None
                    },
                    pusher: if slot.pusher == value.pusher {
                        slot.pusher
                    } else {
                        None
                    },
                    wide: slot.wide,
                };
                changed |= merged != *slot;
                *slot = merged;
            }
            Ok(changed)
        }
    }
}

fn pop(stack: &mut Vec<Slot>) -> Result<Slot, Unsupported> {
    stack.pop().ok_or(Unsupported)
}

fn pop_n(stack: &mut Vec<Slot>, count: usize) -> Result<(), Unsupported> {
    for _ in 0..count {
        pop(stack)?;
    }
    Ok(())
}

/// Pushes an `int` constant that the instruction at `index` pushes.
fn push_const(stack: &mut Vec<Slot>, index: usize, value: i32) {
    stack.push(Slot {
        value: Some(value),
        pusher: Some(index),
        wide: false,
    });
}

/// Pushes a value of unknown constness.
fn push_unknown(stack: &mut Vec<Slot>, wide: bool) {
    stack.push(Slot::unknown(wide));
}

fn local(locals: &[Option<i32>], slot: usize) -> Result<Option<i32>, Unsupported> {
    locals.get(slot).copied().ok_or(Unsupported)
}

fn set_local(
    locals: &mut [Option<i32>],
    slot: usize,
    value: Option<i32>,
    wide: bool,
) -> Result<(), Unsupported> {
    if locals.len() < slot + 1 + usize::from(wide) {
        return Err(Unsupported);
    }
    locals[slot] = value;
    if wide {
        locals[slot + 1] = None;
    }
    Ok(())
}

/// Runs one instruction on a frame.
fn execute(insns: &[Insn], index: usize, frame: &mut Frame) -> Result<(), Unsupported> {
    let Frame { locals, stack } = frame;
    match &insns[index] {
        Insn::Label(_) => {}
        Insn::Op(opcode) => match *opcode {
            op::NOP | OPTIONAL_NOP => {}
            // A statically true `instanceof` is an unknown `int` here (kotlinc's boxing pass writes it later).
            INSTANCEOF_TRUE => push_unknown(stack, false),
            op::ACONST_NULL => push_unknown(stack, false),
            op::ICONST_M1..=op::ICONST_5 => push_const(stack, index, opcode - op::ICONST_0),
            op::LCONST_0 | op::LCONST_1 | op::DCONST_0 | op::DCONST_1 => push_unknown(stack, true),
            op::FCONST_0..=op::FCONST_2 => push_unknown(stack, false),
            // `iload_n` 26..=29, `lload_n` 30..=33, `fload_n` 34..=37, `dload_n` 38..=41, `aload_n` 42..=45.
            26..=45 => {
                let (slot, int, wide) = match *opcode {
                    26..=29 => (opcode - 26, true, false),
                    30..=33 => (opcode - 30, false, true),
                    34..=37 => (opcode - 34, false, false),
                    38..=41 => (opcode - 38, false, true),
                    _ => (opcode - 42, false, false),
                };
                load(locals, stack, index, slot as usize, int, wide)?;
            }
            op::IALOAD..=op::SALOAD => {
                pop_n(stack, 2)?;
                push_unknown(stack, matches!(*opcode, op::LALOAD | op::DALOAD));
            }
            // `istore_n` 59..=62, `lstore_n` 63..=66, `fstore_n` 67..=70, `dstore_n` 71..=74, `astore_n` 75..=78.
            59..=78 => {
                let (slot, wide) = match *opcode {
                    59..=62 => (opcode - 59, false),
                    63..=66 => (opcode - 63, true),
                    67..=70 => (opcode - 67, false),
                    71..=74 => (opcode - 71, true),
                    _ => (opcode - 75, false),
                };
                store_at(locals, stack, slot as usize, wide)?;
            }
            op::IASTORE..=op::SASTORE => pop_n(stack, 3)?,
            op::POP => {
                pop(stack)?;
            }
            op::POP2 => {
                if !pop(stack)?.wide {
                    pop(stack)?;
                }
            }
            op::DUP => {
                let v1 = pop(stack)?;
                stack.extend([v1.copy(), v1.copy()]);
            }
            op::DUP_X1 => {
                let v1 = pop(stack)?;
                let v2 = pop(stack)?;
                stack.extend([v1.copy(), v2, v1.copy()]);
            }
            op::DUP_X2 => {
                let v1 = pop(stack)?;
                let v2 = pop(stack)?;
                if v2.wide {
                    stack.extend([v1.copy(), v2, v1.copy()]);
                } else {
                    let v3 = pop(stack)?;
                    stack.extend([v1.copy(), v3, v2, v1.copy()]);
                }
            }
            op::DUP2 => {
                let v1 = pop(stack)?;
                if v1.wide {
                    stack.extend([v1.copy(), v1.copy()]);
                } else {
                    let v2 = pop(stack)?;
                    stack.extend([v2.copy(), v1.copy(), v2.copy(), v1.copy()]);
                }
            }
            op::DUP2_X1 => {
                let v1 = pop(stack)?;
                if v1.wide {
                    let v2 = pop(stack)?;
                    stack.extend([v1.copy(), v2, v1.copy()]);
                } else {
                    let v2 = pop(stack)?;
                    let v3 = pop(stack)?;
                    stack.extend([v2.copy(), v1.copy(), v3, v2.copy(), v1.copy()]);
                }
            }
            op::DUP2_X2 => {
                let v1 = pop(stack)?;
                if v1.wide {
                    let v2 = pop(stack)?;
                    if v2.wide {
                        stack.extend([v1.copy(), v2, v1.copy()]);
                    } else {
                        let v3 = pop(stack)?;
                        stack.extend([v1.copy(), v3, v2, v1.copy()]);
                    }
                } else {
                    let v2 = pop(stack)?;
                    let v3 = pop(stack)?;
                    if v3.wide {
                        stack.extend([v2.copy(), v1.copy(), v3, v2.copy(), v1.copy()]);
                    } else {
                        let v4 = pop(stack)?;
                        stack.extend([v2.copy(), v1.copy(), v4, v3, v2.copy(), v1.copy()]);
                    }
                }
            }
            op::SWAP => {
                let v1 = pop(stack)?;
                let v2 = pop(stack)?;
                stack.extend([v1, v2]);
            }
            // `iadd` .. `drem`, and `ineg` .. `dneg`, `ishl` .. `lxor`: the long and double forms are odd.
            op::IADD..=op::DREM => {
                pop_n(stack, 2)?;
                push_unknown(stack, opcode % 2 == 1);
            }
            op::INEG..=op::DNEG => {
                pop_n(stack, 1)?;
                push_unknown(stack, opcode % 2 == 1);
            }
            op::ISHL..=op::LXOR => {
                pop_n(stack, 2)?;
                push_unknown(stack, opcode % 2 == 1);
            }
            op::I2L..=op::I2S => {
                pop_n(stack, 1)?;
                let wide = matches!(
                    *opcode,
                    op::I2L | op::I2D | op::L2D | op::F2L | op::F2D | op::D2L
                );
                push_unknown(stack, wide);
            }
            op::LCMP..=op::DCMPG => {
                pop_n(stack, 2)?;
                push_unknown(stack, false);
            }
            op::IRETURN..=op::ARETURN | op::ATHROW | op::MONITORENTER | op::MONITOREXIT => {
                pop_n(stack, 1)?;
            }
            op::RETURN => {}
            op::ARRAYLENGTH => {
                pop_n(stack, 1)?;
                push_unknown(stack, false);
            }
            _ => return Err(Unsupported),
        },
        Insn::Var(opcode, slot) => {
            let slot = usize::try_from(*slot).map_err(|_| Unsupported)?;
            match *opcode {
                op::ILOAD => load(locals, stack, index, slot, true, false)?,
                op::LLOAD => load(locals, stack, index, slot, false, true)?,
                op::FLOAD | op::ALOAD => load(locals, stack, index, slot, false, false)?,
                op::DLOAD => load(locals, stack, index, slot, false, true)?,
                op::ISTORE..=op::ASTORE => {
                    store_at(
                        locals,
                        stack,
                        slot,
                        matches!(*opcode, op::LSTORE | op::DSTORE),
                    )?;
                }
                _ => return Err(Unsupported),
            }
        }
        Insn::Iinc(slot, _) => {
            let slot = usize::try_from(*slot).map_err(|_| Unsupported)?;
            set_local(locals, slot, None, false)?;
        }
        Insn::Type(opcode, _) => match *opcode {
            op::NEW => push_unknown(stack, false),
            op::ANEWARRAY | op::CHECKCAST | op::INSTANCEOF => {
                pop_n(stack, 1)?;
                push_unknown(stack, false);
            }
            _ => return Err(Unsupported),
        },
        Insn::IntOp(opcode, value) => match *opcode {
            op::BIPUSH | op::SIPUSH => push_const(stack, index, *value),
            op::NEWARRAY => {
                pop_n(stack, 1)?;
                push_unknown(stack, false);
            }
            _ => return Err(Unsupported),
        },
        Insn::Ldc(constant) => match constant {
            Constant::Int(value) => push_const(stack, index, *value),
            Constant::Long(_) | Constant::Double(_) => push_unknown(stack, true),
            Constant::Float(_)
            | Constant::String(_)
            | Constant::Class(_)
            | Constant::MethodType(_)
            | Constant::Handle(_) => push_unknown(stack, false),
        },
        Insn::Field(opcode, _, _, descriptor) => match *opcode {
            op::GETSTATIC => push_unknown(stack, is_wide_descriptor(descriptor)),
            op::PUTSTATIC => pop_n(stack, 1)?,
            op::GETFIELD => {
                pop_n(stack, 1)?;
                push_unknown(stack, is_wide_descriptor(descriptor));
            }
            op::PUTFIELD => pop_n(stack, 2)?,
            _ => return Err(Unsupported),
        },
        Insn::Method(opcode, _, _, descriptor, _) => {
            let (count, ret) = method_shape(descriptor)?;
            pop_n(stack, count)?;
            if *opcode != op::INVOKESTATIC {
                pop_n(stack, 1)?;
            }
            if ret != "V" {
                push_unknown(stack, is_wide_descriptor(ret));
            }
        }
        Insn::InvokeDynamic(_, descriptor, _, _) => {
            let (count, ret) = method_shape(descriptor)?;
            pop_n(stack, count)?;
            if ret != "V" {
                push_unknown(stack, is_wide_descriptor(ret));
            }
        }
        Insn::MultiANewArray(_, dimensions) => {
            pop_n(
                stack,
                usize::try_from(*dimensions).map_err(|_| Unsupported)?,
            )?;
            push_unknown(stack, false);
        }
        Insn::Jump(opcode, _) => pop_n(
            stack,
            match *opcode {
                op::GOTO | op::GOTO_W => 0,
                op::IF_ICMPEQ..=op::IF_ACMPNE => 2,
                _ => 1,
            },
        )?,
        Insn::TableSwitch { .. } | Insn::LookupSwitch { .. } => pop_n(stack, 1)?,
    }
    Ok(())
}

/// `iload`, `lload`, `fload`, `dload`, `aload` of a slot: an `int` load copies the local's constant.
fn load(
    locals: &[Option<i32>],
    stack: &mut Vec<Slot>,
    index: usize,
    slot: usize,
    int: bool,
    wide: bool,
) -> Result<(), Unsupported> {
    if int {
        let value = local(locals, slot)?;
        stack.push(Slot {
            value,
            pusher: value.map(|_| index),
            wide: false,
        });
    } else {
        local(locals, slot)?;
        push_unknown(stack, wide);
    }
    Ok(())
}

/// `istore`, `lstore`, `fstore`, `dstore`, `astore` of a slot: the local takes the popped value.
fn store_at(
    locals: &mut [Option<i32>],
    stack: &mut Vec<Slot>,
    slot: usize,
    wide: bool,
) -> Result<(), Unsupported> {
    let value = pop(stack)?;
    if wide != value.wide {
        return Err(Unsupported);
    }
    set_local(locals, slot, value.value, wide)
}

/// The per-instruction data the driver needs.
struct Analysis<'a> {
    insns: &'a [Insn],
    layout: Layout,
    /// For each instruction, the handlers whose exception edge it takes: every non-label
    /// instruction of the try block.
    handler_edges: Vec<Vec<usize>>,
    handlers: &'a [TryCatchNode],
}

/// The frame of each instruction before it runs (`None` when no path reaches it).
fn analyze(analysis: &Analysis<'_>) -> Result<Vec<Option<Frame>>, Unsupported> {
    let insns = analysis.insns;
    let n = insns.len();
    let mut frames: Vec<Option<Frame>> = vec![None; n];
    if n == 0 {
        return Ok(frames);
    }
    let locals_len = insns
        .iter()
        .filter_map(|insn| match insn {
            Insn::Var(_, slot) => usize::try_from(*slot).ok().map(|slot| slot + 2),
            Insn::Iinc(slot, _) => usize::try_from(*slot).ok().map(|slot| slot + 1),
            _ => None,
        })
        .max()
        .unwrap_or(0)
        .max(4)
        + 4;
    frames[0] = Some(Frame {
        locals: vec![None; locals_len],
        stack: Vec::new(),
    });
    let mut queued = vec![false; n];
    let mut queue = vec![0usize];
    queued[0] = true;
    while let Some(index) = queue.pop() {
        queued[index] = false;
        let before = frames[index].clone().ok_or(Unsupported)?;
        for &handler_number in &analysis.handler_edges[index] {
            let handler = &analysis.handlers[handler_number];
            let target = analysis.layout.pos(handler.handler)?;
            let incoming = Frame {
                locals: before.locals.clone(),
                stack: vec![Slot::unknown(false)],
            };
            if merge_into(&mut frames, target, incoming)? && !queued[target] {
                queued[target] = true;
                queue.push(target);
            }
        }
        let mut current = before;
        execute(insns, index, &mut current)?;
        for successor in analysis.layout.successors(insns, index)? {
            if successor >= n {
                continue;
            }
            if merge_into(&mut frames, successor, current.clone())? && !queued[successor] {
                queued[successor] = true;
                queue.push(successor);
            }
        }
    }
    Ok(frames)
}

/// Whether `insns[push]` is the instruction right before `insns[at]`, once the code no path reaches is
/// gone (kotlinc removes it in the same round): only `nop`s, labels that no jump reaches, and `goto`s
/// to the label right after them lie between (kotlinc's `RedundantGotoMethodTransformer` removes those
/// `goto`s, and its `PopBackwardPropagation` moves the `pop` over the labels).
fn adjacent(
    insns: &[Insn],
    frames: &[Option<Frame>],
    targets: &HashSet<usize>,
    push: usize,
    at: usize,
) -> bool {
    if push >= at {
        return false;
    }
    let mut fallen: HashSet<usize> = HashSet::new();
    for (k, insn) in insns.iter().enumerate().take(at).skip(push + 1) {
        if frames[k].is_none() {
            continue;
        }
        match insn {
            Insn::Label(label) => {
                if targets.contains(label) && !fallen.contains(label) {
                    return false;
                }
            }
            Insn::Op(op::NOP | OPTIONAL_NOP) => {}
            Insn::Jump(op::GOTO, target) if goes_to_next(insns, frames, k, *target) => {
                fallen.insert(*target);
            }
            _ => return false,
        }
    }
    true
}

/// Whether the `goto` at `from` jumps to the label `target` that follows it, with only labels, `nop`s
/// and unreached code between.
fn goes_to_next(insns: &[Insn], frames: &[Option<Frame>], from: usize, target: usize) -> bool {
    for (index, insn) in insns.iter().enumerate().skip(from + 1) {
        if frames[index].is_none() {
            continue;
        }
        match insn {
            Insn::Label(label) if *label == target => return true,
            Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP) => {}
            _ => return false,
        }
    }
    false
}

fn int_jump(opcode: i32) -> bool {
    (op::IFEQ..=op::IFLE).contains(&opcode) || (op::IF_ICMPEQ..=op::IF_ICMPLE).contains(&opcode)
}

fn one_operand_holds(opcode: i32, a: i32) -> bool {
    match opcode {
        op::IFEQ => a == 0,
        op::IFNE => a != 0,
        op::IFLT => a < 0,
        op::IFGE => a >= 0,
        op::IFGT => a > 0,
        _ => a <= 0,
    }
}

fn two_operands_hold(opcode: i32, a: i32, b: i32) -> bool {
    match opcode {
        op::IF_ICMPEQ => a == b,
        op::IF_ICMPNE => a != b,
        op::IF_ICMPLT => a < b,
        op::IF_ICMPGE => a >= b,
        op::IF_ICMPGT => a > b,
        _ => a <= b,
    }
}

/// The rewrites of one analysis, keyed by instruction index. `None` when nothing changes.
fn collect_edits(
    insns: &[Insn],
    frames: &[Option<Frame>],
    layout: &Layout,
) -> HashMap<usize, Edit> {
    let mut edits: HashMap<usize, Edit> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        let (Insn::Jump(opcode, label), Some(frame)) = (insn, &frames[index]) else {
            continue;
        };
        let opcode = *opcode;
        if !int_jump(opcode) {
            continue;
        }
        let target_label = *label;
        let stack = &frame.stack;
        if (op::IFEQ..=op::IFLE).contains(&opcode) {
            let Some(top) = stack.last() else { continue };
            let (Some(a), Some(push)) = (top.value, top.pusher) else {
                continue;
            };
            if !adjacent(insns, frames, &layout.targets, push, index) {
                continue;
            }
            edits.insert(push, Edit::Replace(Insn::Op(OPTIONAL_NOP)));
            edits.insert(
                index,
                if one_operand_holds(opcode, a) {
                    Edit::Replace(Insn::Jump(op::GOTO, target_label))
                } else {
                    Edit::Remove
                },
            );
            continue;
        }
        if stack.len() < 2 {
            continue;
        }
        let (first, second) = (stack[stack.len() - 2], stack[stack.len() - 1]);
        if let (Some(a), Some(b)) = (first.value, second.value) {
            let (Some(p1), Some(p2)) = (first.pusher, second.pusher) else {
                continue;
            };
            if !adjacent(insns, frames, &layout.targets, p2, index)
                || !adjacent(insns, frames, &layout.targets, p1, p2)
            {
                continue;
            }
            edits.insert(p1, Edit::Replace(Insn::Op(OPTIONAL_NOP)));
            edits.insert(p2, Edit::Replace(Insn::Op(OPTIONAL_NOP)));
            edits.insert(
                index,
                if two_operands_hold(opcode, a, b) {
                    Edit::Replace(Insn::Jump(op::GOTO, target_label))
                } else {
                    Edit::Remove
                },
            );
        } else if second.value == Some(0) {
            // `x op 0`: the zero goes, and the jump compares with zero (`if_icmpeq` is `ifeq`).
            let Some(push) = second.pusher else { continue };
            if !adjacent(insns, frames, &layout.targets, push, index) {
                continue;
            }
            edits.insert(push, Edit::Replace(Insn::Op(OPTIONAL_NOP)));
            edits.insert(
                index,
                Edit::Replace(Insn::Jump(
                    opcode - (op::IF_ICMPEQ - op::IFEQ),
                    target_label,
                )),
            );
        }
    }
    edits
}

/// Applies the rewrites of one analysis: removed instructions go, replaced jumps change.
fn apply(insns: Vec<Insn>, mut edits: HashMap<usize, Edit>) -> Vec<Insn> {
    let mut out = Vec::with_capacity(insns.len());
    for (index, insn) in insns.into_iter().enumerate() {
        match edits.remove(&index) {
            None => out.push(insn),
            Some(Edit::Remove) => {}
            Some(Edit::Replace(replacement)) => out.push(replacement),
        }
    }
    out
}

/// kotlinc's `ConstantConditionEliminationMethodTransformer`: repeats the analysis and the rewrites
/// while they change anything. A method without an `int` jump or an `int` constant is left alone
/// (kotlinc's `hasOptimizableConditions`), and so is a method the analysis does not model.
pub(crate) fn fold_constant_conditions(insns: Vec<Insn>, handlers: &[TryCatchNode]) -> Vec<Insn> {
    if !has_optimizable_conditions(&insns) {
        return insns;
    }
    let mut insns = insns;
    loop {
        let Some(next) = fold_once(&insns, handlers) else {
            return insns;
        };
        match next {
            Some(rewritten) => insns = rewritten,
            None => return insns,
        }
    }
}

/// Writes the statically true `instanceof`s (`INSTANCEOF_TRUE`) as `iconst_1`. kotlinc's boxing pass does
/// this after the constant condition pass, so they are never folded (`if_eq` on them stays).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:adaptInstruction
pub(crate) fn write_instanceof_true(insns: Vec<Insn>) -> Vec<Insn> {
    insns
        .into_iter()
        .map(|insn| match insn {
            Insn::Op(INSTANCEOF_TRUE) => Insn::Op(op::ICONST_1),
            other => other,
        })
        .collect()
}

/// kotlinc's `hasOptimizableConditions`: the method has an `int` jump and an `int` constant. The pass
/// runs only then, and so do the rewrites that depend on it.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/ConstantConditionEliminationMethodTransformer.kt:hasOptimizableConditions
pub(crate) fn has_optimizable_conditions(insns: &[Insn]) -> bool {
    let has_jump = insns
        .iter()
        .any(|insn| matches!(insn, Insn::Jump(opcode, _) if int_jump(*opcode)));
    let has_const = insns.iter().any(|insn| match insn {
        Insn::Op(opcode) => (op::ICONST_M1..=op::ICONST_5).contains(opcode),
        Insn::IntOp(op::BIPUSH | op::SIPUSH, _) => true,
        Insn::Ldc(Constant::Int(_)) => true,
        _ => false,
    });
    has_jump && has_const
}

/// One round: `None` when the analysis gave up, `Some(None)` when nothing changes, `Some(Some(_))`
/// with the rewritten code.
fn fold_once(insns: &[Insn], handlers: &[TryCatchNode]) -> Option<Option<Vec<Insn>>> {
    let label_pos: HashMap<usize, usize> = insns
        .iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Label(label) => Some((*label, index)),
            _ => None,
        })
        .collect();
    let mut targets: HashSet<usize> = handlers.iter().map(|handler| handler.handler).collect();
    for insn in insns {
        match insn {
            Insn::Jump(_, label) => {
                targets.insert(*label);
            }
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                targets.insert(*default);
                targets.extend(labels.iter().copied());
            }
            _ => {}
        }
    }
    let layout = Layout { label_pos, targets };
    let mut handler_edges: Vec<Vec<usize>> = vec![Vec::new(); insns.len()];
    for (handler_number, handler) in handlers.iter().enumerate() {
        let start = layout.pos(handler.start).ok()?;
        let end = layout.pos(handler.end).ok()?;
        for (index, insn) in insns.iter().enumerate().take(end).skip(start) {
            if !matches!(insn, Insn::Label(_)) {
                handler_edges[index].push(handler_number);
            }
        }
    }
    let analysis = Analysis {
        insns,
        layout,
        handler_edges,
        handlers,
    };
    let frames = analyze(&analysis).ok()?;
    let edits = collect_edits(insns, &frames, &analysis.layout);
    if edits.is_empty() {
        return Some(None);
    }
    Some(Some(apply(insns.to_vec(), edits)))
}
