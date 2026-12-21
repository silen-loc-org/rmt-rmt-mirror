//! kotlinc's redundant-cast elimination over a finished method: a `checkcast C` whose operand is known
//! to be `C` (or `null`) is removed. The operand types come from a forward data-flow over the
//! method, as ASM's `Analyzer` with kotlinc's `OptimizationBasicInterpreter`: reference values keep
//! their exact type, a merge of two different non-array references is `java/lang/Object`, and the
//! exception edges are pruned (`FastAnalyzer`'s `pruneExceptionEdges`: a handler is entered only from
//! a store or `iinc` of its try block, and from the try block's first instruction).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantCheckCastElimination.kt:RedundantCheckCastEliminationMethodTransformer.transform
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/OptimizationBasicInterpreter.java:merge
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/FastAnalyzer.kt:analyzeInstruction

use std::collections::{HashMap, HashSet};

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{Insn, LocalVariableNode, TryCatchNode};

use crate::box_null_tests::is_box_call;

const OBJECT: &str = "Ljava/lang/Object;";

/// A value of the operand stack or a local. `Null` is kotlinc's `NULL_VALUE`, `Uninit` its
/// `UNINITIALIZED_VALUE`, and `Ty` a value of a type by descriptor (a primitive by its letter).
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Uninit,
    Null,
    Ty(String),
    /// A reference that is not null (kotlinc's `NotNullBasicValue`), only in the nullability analysis:
    /// a `new`, a box, a `ldc` of a reference, an array made by `newarray`. A merge with a value that
    /// may be null, or of another class, is a plain `Ty`.
    NotNull(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Frame {
    locals: Vec<Value>,
    stack: Vec<Value>,
}

/// The analysis gave up (an instruction it does not model, or a stack that does not match): the
/// method keeps its casts.
struct Unsupported;

fn is_int_like(descriptor: &str) -> bool {
    matches!(descriptor, "I" | "Z" | "B" | "C" | "S")
}

fn is_reference(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Ty(descriptor) | Value::NotNull(descriptor) => {
            descriptor.starts_with('L') || descriptor.starts_with('[')
        }
        Value::Uninit => false,
    }
}

/// Two wide values (`J`, `D`) take two slots.
fn is_wide(value: &Value) -> bool {
    matches!(value, Value::Ty(descriptor) if descriptor == "J" || descriptor == "D")
}

/// `OptimizationBasicInterpreter.mergeReferenceTypes`: the common array dimensions, then `Object`.
fn merge_reference_types(a: &str, b: &str) -> String {
    let (mut a, mut b) = (a, b);
    let mut dimensions = 0;
    while a.starts_with('[') && b.starts_with('[') {
        a = &a[1..];
        b = &b[1..];
        dimensions += 1;
    }
    if dimensions == 0 {
        return OBJECT.to_owned();
    }
    let primitive = |descriptor: &str| !descriptor.starts_with('L') && !descriptor.starts_with('[');
    if primitive(a) || primitive(b) {
        dimensions -= 1;
    }
    format!("{}{OBJECT}", "[".repeat(dimensions))
}

/// `OptimizationBasicInterpreter.merge`.
fn merge_value(v: &Value, w: &Value) -> Value {
    if v == w {
        return v.clone();
    }
    if *v == Value::Uninit || *w == Value::Uninit {
        return Value::Uninit;
    }
    // kotlinc's `NullabilityInterpreter.merge`: two not-null values stay not null when their types
    // agree, and `Object` otherwise; any other merge with a not-null value is a nullable `Ty`.
    if matches!(v, Value::NotNull(_)) || matches!(w, Value::NotNull(_)) {
        if let (Value::NotNull(a), Value::NotNull(b)) = (v, w) {
            return if a == b {
                v.clone()
            } else {
                Value::NotNull(OBJECT.to_owned())
            };
        }
        let nullable = |value: &Value| match value {
            Value::NotNull(descriptor) => Value::Ty(descriptor.clone()),
            other => other.clone(),
        };
        return merge_value(&nullable(v), &nullable(w));
    }
    if is_reference(v) && is_reference(w) {
        return match (v, w) {
            (Value::Null, _) => w.clone(),
            (_, Value::Null) => v.clone(),
            (Value::Ty(a), Value::Ty(b)) => Value::Ty(merge_reference_types(a, b)),
            _ => Value::Uninit,
        };
    }
    match (v, w) {
        (Value::Ty(a), Value::Ty(b)) if is_int_like(a) && is_int_like(b) => {
            Value::Ty("I".to_owned())
        }
        _ => Value::Uninit,
    }
}

/// The class type of an internal name or an array descriptor.
fn object_descriptor(class: &str) -> String {
    if class.starts_with('[') {
        class.to_owned()
    } else {
        format!("L{class};")
    }
}

/// The argument count and the return descriptor of a method descriptor.
fn method_shape(descriptor: &str) -> Option<(usize, &str)> {
    let rest = descriptor.strip_prefix('(')?;
    let close = rest.find(')')?;
    let (params, ret) = (&rest[..close], &rest[close + 1..]);
    let bytes = params.as_bytes();
    let mut count = 0;
    let mut at = 0;
    while at < bytes.len() {
        while bytes[at] == b'[' {
            at += 1;
        }
        at = if bytes[at] == b'L' {
            at + params[at..].find(';')? + 1
        } else {
            at + 1
        };
        count += 1;
    }
    Some((count, ret))
}

/// The return of a method descriptor, `None` for `V`.
fn pushed(descriptor: &str) -> Option<Value> {
    (descriptor != "V").then(|| Value::Ty(descriptor.to_owned()))
}

struct Analysis<'a> {
    insns: &'a [Insn],
    /// The nullability analysis (`NullabilityInterpreter`): `new`, boxes and `ldc` are not null, and a
    /// `checkcast` keeps its operand's value. Off, the analysis is the cast one, with no `NotNull`.
    nullability: bool,
    label_pos: HashMap<usize, usize>,
    /// The type of each `aload` that only an exception edge reaches, from the local's declared type.
    aload_types: HashMap<usize, String>,
    /// For each instruction, the handlers whose exception edge it takes (after pruning).
    handler_edges: Vec<Vec<usize>>,
}

impl Analysis<'_> {
    fn pos(&self, label: usize) -> Result<usize, Unsupported> {
        self.label_pos.get(&label).copied().ok_or(Unsupported)
    }

    /// The normal control-flow successors of an instruction.
    fn successors(&self, index: usize) -> Result<Vec<usize>, Unsupported> {
        let next = index + 1;
        Ok(match &self.insns[index] {
            Insn::Op(opcode) => match *opcode {
                op::IRETURN..=op::RETURN | op::ATHROW => vec![],
                op::JSR | op::RET => return Err(Unsupported),
                _ => vec![next],
            },
            Insn::Jump(op::GOTO, label) => vec![self.pos(*label)?],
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

/// The frame of an instruction's entry merged with an incoming one; `true` when it changed.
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
                let merged = merge_value(slot, value);
                changed |= merged != *slot;
                *slot = merged;
            }
            for (slot, value) in old.stack.iter_mut().zip(&incoming.stack) {
                let merged = merge_value(slot, value);
                changed |= merged != *slot;
                *slot = merged;
            }
            Ok(changed)
        }
    }
}

fn pop(stack: &mut Vec<Value>) -> Result<Value, Unsupported> {
    stack.pop().ok_or(Unsupported)
}

fn push(stack: &mut Vec<Value>, descriptor: &str) {
    stack.push(Value::Ty(descriptor.to_owned()));
}

/// A reference made by an instruction that the nullability analysis knows is not null.
fn fresh(analysis: &Analysis<'_>, descriptor: &str) -> Value {
    if analysis.nullability {
        Value::NotNull(descriptor.to_owned())
    } else {
        Value::Ty(descriptor.to_owned())
    }
}

/// The `aaload` of an array: its element type, or `null` for a value that is not an array.
fn element_of(array: &Value) -> Value {
    match array {
        Value::Ty(descriptor) | Value::NotNull(descriptor) if descriptor.starts_with('[') => {
            Value::Ty(descriptor[1..].to_owned())
        }
        _ => Value::Null,
    }
}

/// Runs one instruction on the frame; returns the frame it leaves, with the instruction's
/// control-flow successors computed by the caller.
fn execute(analysis: &Analysis<'_>, index: usize, frame: &mut Frame) -> Result<(), Unsupported> {
    let Frame { locals, stack } = frame;
    match &analysis.insns[index] {
        Insn::Label(_) => {}
        Insn::Op(opcode) => match *opcode {
            // An optional `nop` (`code::OPTIONAL_NOP`) is a `nop` to the data-flow.
            op::NOP | crate::code::OPTIONAL_NOP => {}
            op::ACONST_NULL => stack.push(Value::Null),
            // A statically true `instanceof` (`code::INSTANCEOF_TRUE`) is an `int`, as kotlinc's `instanceof` is.
            op::ICONST_M1..=op::ICONST_5 | crate::code::INSTANCEOF_TRUE => push(stack, "I"),
            op::LCONST_0 | op::LCONST_1 => push(stack, "J"),
            op::FCONST_0..=op::FCONST_2 => push(stack, "F"),
            op::DCONST_0 | op::DCONST_1 => push(stack, "D"),
            op::IALOAD | op::BALOAD | op::CALOAD | op::SALOAD => {
                pop(stack)?;
                pop(stack)?;
                push(stack, "I");
            }
            op::LALOAD | op::FALOAD | op::DALOAD => {
                pop(stack)?;
                pop(stack)?;
                push(
                    stack,
                    match *opcode {
                        op::LALOAD => "J",
                        op::FALOAD => "F",
                        _ => "D",
                    },
                );
            }
            op::AALOAD => {
                pop(stack)?;
                let array = pop(stack)?;
                stack.push(element_of(&array));
            }
            op::IASTORE..=op::SASTORE => {
                for _ in 0..3 {
                    pop(stack)?;
                }
            }
            op::POP => {
                pop(stack)?;
            }
            op::POP2 => {
                if !is_wide(&pop(stack)?) {
                    pop(stack)?;
                }
            }
            op::DUP => {
                let v1 = pop(stack)?;
                stack.extend([v1.clone(), v1]);
            }
            op::DUP_X1 => {
                let v1 = pop(stack)?;
                let v2 = pop(stack)?;
                stack.extend([v1.clone(), v2, v1]);
            }
            op::DUP_X2 => {
                let v1 = pop(stack)?;
                let v2 = pop(stack)?;
                if is_wide(&v2) {
                    stack.extend([v1.clone(), v2, v1]);
                } else {
                    let v3 = pop(stack)?;
                    stack.extend([v1.clone(), v3, v2, v1]);
                }
            }
            op::DUP2 => {
                let v1 = pop(stack)?;
                if is_wide(&v1) {
                    stack.extend([v1.clone(), v1]);
                } else {
                    let v2 = pop(stack)?;
                    stack.extend([v2.clone(), v1.clone(), v2, v1]);
                }
            }
            op::DUP2_X1 => {
                let v1 = pop(stack)?;
                if is_wide(&v1) {
                    let v2 = pop(stack)?;
                    stack.extend([v1.clone(), v2, v1]);
                } else {
                    let v2 = pop(stack)?;
                    let v3 = pop(stack)?;
                    stack.extend([v2.clone(), v1.clone(), v3, v2, v1]);
                }
            }
            op::DUP2_X2 => {
                let v1 = pop(stack)?;
                if is_wide(&v1) {
                    let v2 = pop(stack)?;
                    if is_wide(&v2) {
                        stack.extend([v1.clone(), v2, v1]);
                    } else {
                        let v3 = pop(stack)?;
                        stack.extend([v1.clone(), v3, v2, v1]);
                    }
                } else {
                    let v2 = pop(stack)?;
                    let v3 = pop(stack)?;
                    if is_wide(&v3) {
                        stack.extend([v2.clone(), v1.clone(), v3, v2, v1]);
                    } else {
                        let v4 = pop(stack)?;
                        stack.extend([v2.clone(), v1.clone(), v4, v3, v2, v1]);
                    }
                }
            }
            op::SWAP => {
                let v1 = pop(stack)?;
                let v2 = pop(stack)?;
                stack.extend([v1, v2]);
            }
            op::IADD..=op::DREM => {
                pop(stack)?;
                pop(stack)?;
                push(
                    stack,
                    ["I", "J", "F", "D"][((*opcode - op::IADD) % 4) as usize],
                );
            }
            op::INEG..=op::DNEG => {
                pop(stack)?;
                push(
                    stack,
                    ["I", "J", "F", "D"][((*opcode - op::INEG) % 4) as usize],
                );
            }
            op::ISHL..=op::LXOR => {
                pop(stack)?;
                pop(stack)?;
                push(
                    stack,
                    if (*opcode - op::ISHL) % 2 == 0 {
                        "I"
                    } else {
                        "J"
                    },
                );
            }
            op::I2L..=op::I2S => {
                pop(stack)?;
                push(
                    stack,
                    match *opcode {
                        op::I2L | op::F2L | op::D2L => "J",
                        op::I2F | op::L2F | op::D2F => "F",
                        op::I2D | op::L2D | op::F2D => "D",
                        _ => "I",
                    },
                );
            }
            op::LCMP..=op::DCMPG => {
                pop(stack)?;
                pop(stack)?;
                push(stack, "I");
            }
            op::IRETURN..=op::ARETURN | op::ATHROW | op::MONITORENTER | op::MONITOREXIT => {
                pop(stack)?;
            }
            op::RETURN => {}
            op::ARRAYLENGTH | op::INSTANCEOF => {
                pop(stack)?;
                push(stack, "I");
            }
            _ => return Err(Unsupported),
        },
        Insn::Var(opcode, slot) => {
            let slot = *slot as usize;
            match *opcode {
                op::ILOAD | op::LLOAD | op::FLOAD | op::DLOAD => {
                    stack.push(locals.get(slot).cloned().ok_or(Unsupported)?);
                }
                op::ALOAD => {
                    let value = match analysis.aload_types.get(&index) {
                        Some(descriptor) => Value::Ty(descriptor.clone()),
                        None => locals.get(slot).cloned().ok_or(Unsupported)?,
                    };
                    stack.push(value);
                }
                op::ISTORE..=op::ASTORE => {
                    let value = pop(stack)?;
                    if slot > 0 && locals.get(slot - 1).is_some_and(is_wide) {
                        locals[slot - 1] = Value::Uninit;
                    }
                    let wide = is_wide(&value);
                    if locals.len() < slot + 1 + usize::from(wide) {
                        return Err(Unsupported);
                    }
                    locals[slot] = value;
                    if wide {
                        locals[slot + 1] = Value::Uninit;
                    }
                }
                _ => return Err(Unsupported),
            }
        }
        Insn::Iinc(slot, _) => {
            *locals.get_mut(*slot as usize).ok_or(Unsupported)? = Value::Ty("I".to_owned());
        }
        Insn::Type(opcode, class) => match *opcode {
            op::NEW => stack.push(fresh(analysis, &object_descriptor(class))),
            op::ANEWARRAY => {
                pop(stack)?;
                stack.push(fresh(analysis, &format!("[{}", object_descriptor(class))));
            }
            op::CHECKCAST => {
                let value = pop(stack)?;
                stack.push(if value == Value::Null {
                    Value::Null
                } else if analysis.nullability {
                    value
                } else {
                    Value::Ty(object_descriptor(class))
                });
            }
            op::INSTANCEOF => {
                pop(stack)?;
                push(stack, "I");
            }
            _ => return Err(Unsupported),
        },
        Insn::IntOp(opcode, operand) => match *opcode {
            op::BIPUSH | op::SIPUSH => push(stack, "I"),
            op::NEWARRAY => {
                pop(stack)?;
                let element = match *operand {
                    op::T_BOOLEAN => "Z",
                    op::T_CHAR => "C",
                    op::T_FLOAT => "F",
                    op::T_DOUBLE => "D",
                    op::T_BYTE => "B",
                    op::T_SHORT => "S",
                    op::T_INT => "I",
                    op::T_LONG => "J",
                    _ => return Err(Unsupported),
                };
                stack.push(fresh(analysis, &format!("[{element}")));
            }
            _ => return Err(Unsupported),
        },
        Insn::Ldc(constant) => match constant {
            Constant::Int(_) => push(stack, "I"),
            Constant::Float(_) => push(stack, "F"),
            Constant::Long(_) => push(stack, "J"),
            Constant::Double(_) => push(stack, "D"),
            Constant::String(_) => stack.push(fresh(analysis, "Ljava/lang/String;")),
            Constant::Class(_) => stack.push(fresh(analysis, "Ljava/lang/Class;")),
            Constant::MethodType(_) => {
                stack.push(fresh(analysis, "Ljava/lang/invoke/MethodType;"));
            }
            Constant::Handle(_) => stack.push(fresh(analysis, "Ljava/lang/invoke/MethodHandle;")),
        },
        Insn::Field(opcode, owner, name, descriptor) => match *opcode {
            // kotlinc's `isUnitInstance`: `Unit.INSTANCE` is not null.
            op::GETSTATIC
                if analysis.nullability && owner == "kotlin/Unit" && name == "INSTANCE" =>
            {
                stack.push(Value::NotNull(descriptor.clone()));
            }
            op::GETSTATIC => push(stack, descriptor),
            op::PUTSTATIC => {
                pop(stack)?;
            }
            op::GETFIELD => {
                pop(stack)?;
                push(stack, descriptor);
            }
            op::PUTFIELD => {
                pop(stack)?;
                pop(stack)?;
            }
            _ => return Err(Unsupported),
        },
        Insn::Method(opcode, _, _, descriptor, _) => {
            let (count, ret) = method_shape(descriptor).ok_or(Unsupported)?;
            for _ in 0..count {
                pop(stack)?;
            }
            if *opcode != op::INVOKESTATIC {
                pop(stack)?;
            }
            // kotlinc's `isBoxing`: a box is not null.
            if analysis.nullability && is_box_call(&analysis.insns[index]) {
                stack.push(Value::NotNull(ret.to_owned()));
            } else if let Some(value) = pushed(ret) {
                stack.push(value);
            }
        }
        Insn::InvokeDynamic(_, descriptor, _, _) => {
            let (count, ret) = method_shape(descriptor).ok_or(Unsupported)?;
            for _ in 0..count {
                pop(stack)?;
            }
            if let Some(value) = pushed(ret) {
                stack.push(value);
            }
        }
        Insn::MultiANewArray(descriptor, dimensions) => {
            for _ in 0..*dimensions {
                pop(stack)?;
            }
            push(stack, descriptor);
        }
        Insn::Jump(..) | Insn::TableSwitch { .. } | Insn::LookupSwitch { .. } => {
            // The operand of the branch: `ifnull` and the `if` family pop one value, `if_icmp` and
            // `if_acmp` two, `goto` none; the switches pop the key.
            let pops = match &analysis.insns[index] {
                Insn::Jump(op::GOTO, _) => 0,
                Insn::Jump(opcode, _) if (op::IF_ICMPEQ..=op::IF_ACMPNE).contains(opcode) => 2,
                Insn::Jump(..) => 1,
                _ => 1,
            };
            for _ in 0..pops {
                pop(stack)?;
            }
        }
    }
    Ok(())
}

/// Removes the `checkcast`s that kotlinc's redundant-cast elimination removes: those whose operand is
/// `null` or already of the cast's class, as found by the data-flow of the method. A method with a
/// reified marker keeps them all (kotlinc does not run the elimination there; the caller checks it).
///
/// `locals` are the method's `LocalVariableTable` entries, whose parameters give the entry frame
/// (`parameter_end` slots); a parameter without an entry is unknown.
pub(crate) fn remove_redundant_checkcasts(
    insns: Vec<Insn>,
    locals: &[LocalVariableNode],
    handlers: &[TryCatchNode],
    lines: &[(usize, u32)],
    parameter_end: u16,
) -> Vec<Insn> {
    let Some(removed) = redundant_checkcasts(&insns, locals, handlers, lines, parameter_end) else {
        return insns;
    };
    if removed.is_empty() {
        return insns;
    }
    insns
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !removed.contains(index))
        .map(|(_, insn)| insn)
        .collect()
}

fn redundant_checkcasts(
    insns: &[Insn],
    locals: &[LocalVariableNode],
    handlers: &[TryCatchNode],
    lines: &[(usize, u32)],
    parameter_end: u16,
) -> Option<HashSet<usize>> {
    if !insns
        .iter()
        .any(|insn| matches!(insn, Insn::Type(op::CHECKCAST, _)))
    {
        return Some(HashSet::new());
    }
    let frames = data_flow(insns, locals, handlers, lines, parameter_end, false)?;
    // A `checkcast` whose operand is `null` or of the cast's own class goes; multi-dimensional
    // array casts stay (kotlinc keeps them, as dex does not read them).
    let mut removed = HashSet::new();
    for (index, insn) in insns.iter().enumerate() {
        let Insn::Type(op::CHECKCAST, class) = insn else {
            continue;
        };
        let Some(frame) = &frames[index] else {
            continue;
        };
        let Some(top) = frame.stack.last() else {
            continue;
        };
        let target = object_descriptor(class);
        if target.starts_with("[[") {
            continue;
        }
        if *top == Value::Null || *top == Value::Ty(target) {
            removed.insert(index);
        }
    }
    Some(removed)
}

/// The frame before each instruction (`None` when no path reaches it), from the forward data-flow of
/// the method. `nullability` runs kotlinc's `NullabilityInterpreter` instead of the cast one.
fn data_flow(
    insns: &[Insn],
    locals: &[LocalVariableNode],
    handlers: &[TryCatchNode],
    lines: &[(usize, u32)],
    parameter_end: u16,
    nullability: bool,
) -> Option<Vec<Option<Frame>>> {
    let label_pos: HashMap<usize, usize> = insns
        .iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Label(label) => Some((*label, index)),
            _ => None,
        })
        .collect();
    let mut analysis = Analysis {
        insns,
        nullability,
        label_pos,
        aload_types: HashMap::new(),
        handler_edges: vec![Vec::new(); insns.len()],
    };
    let n = insns.len();
    let slots = insns
        .iter()
        .filter_map(|insn| match insn {
            Insn::Var(opcode, slot) => Some(
                *slot as usize
                    + if matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE) {
                        2
                    } else {
                        1
                    },
            ),
            Insn::Iinc(slot, _) => Some(*slot as usize + 1),
            _ => None,
        })
        .chain(locals.iter().map(|local| local.index as usize + 2))
        .max()
        .unwrap_or(0)
        .max(usize::from(parameter_end))
        + 2;

    // The `aload`s that only an exception edge reaches take their local's declared type.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantCheckCastElimination.kt:getTypeAdjustmentForALoadInstructions
    let mut reachable = vec![false; n];
    let mut stack = vec![0usize];
    while let Some(index) = stack.pop() {
        if index >= n || reachable[index] {
            continue;
        }
        reachable[index] = true;
        stack.extend(analysis.successors(index).ok()?);
    }
    for local in locals {
        let (Ok(start), Ok(end)) = (analysis.pos(local.start), analysis.pos(local.end)) else {
            continue;
        };
        for (index, insn) in insns.iter().enumerate().take(end.min(n)).skip(start) {
            if let Insn::Var(op::ALOAD, slot) = insn
                && *slot == local.index
                && !reachable[index]
            {
                analysis.aload_types.insert(index, local.descriptor.clone());
            }
        }
    }

    // The exception edges: a store or `iinc` of a try block, and the instruction after its start
    // label when that is an instruction (a line or a label after it takes the edge away).
    let mut is_try_start = vec![false; n];
    for (handler_number, handler) in handlers.iter().enumerate() {
        let start = analysis.pos(handler.start).ok()?;
        let end = analysis.pos(handler.end).ok()?;
        let Insn::Label(start_label) = insns[start] else {
            return None;
        };
        // A `nop` that starts the try block, after its line labels, takes the edge too (derived from kotlinc output,
        // probe `h` of row 15u41d: a `checkcast` of a catch variable is kept after the `try`).
        let first = (start + 1..n).find(|&i| !matches!(insns[i], Insn::Label(_)));
        if let Some(first) = first
            && first < end.min(n)
            && matches!(insns[first], Insn::Op(op::NOP))
        {
            is_try_start[first] = true;
        } else if let Some(next) = insns.get(start + 1)
            && !matches!(next, Insn::Label(_))
            && !lines.iter().any(|(label, _)| *label == start_label)
        {
            is_try_start[start + 1] = true;
        }
        for (index, insn) in insns.iter().enumerate().take(end.min(n)).skip(start) {
            if !matches!(insn, Insn::Label(_)) {
                analysis.handler_edges[index].push(handler_number);
            }
        }
    }

    // Forward data-flow from the method's entry, parameters from the `LocalVariableTable`. The
    // `this` of an instance method reads as `Object`: kotlinc keeps a `checkcast` of a value that
    // is `this` (derived from kotlinc output: `with(this) { .. }` in `A.s()` keeps `aload_0;
    // checkcast A`, fixture `withthis15g6hv`).
    let mut initial = vec![Value::Uninit; slots];
    for local in locals {
        if local.index >= 0 && (local.index as usize) < usize::from(parameter_end) {
            initial[local.index as usize] = Value::Ty(if local.name == "this" {
                OBJECT.to_owned()
            } else {
                local.descriptor.clone()
            });
        }
    }
    // In the nullability analysis a parameter that `Intrinsics.checkNotNullParameter` checked first (`aload_0;
    // ldc name; invokestatic`, the method's start) is not null, so a `checkcast` of it and an `instanceof` of its
    // class fold (derived from kotlinc output: `countNulls(items: Collection<*>)` inlines `items.count { }`, whose
    // `this is Collection` is `iconst_1`, probe `d11`).
    if nullability {
        for window in insns.windows(3) {
            if let [
                Insn::Var(op::ALOAD, slot),
                Insn::Ldc(_),
                Insn::Method(op::INVOKESTATIC, owner, name, _, _),
            ] = window
                && owner == "kotlin/jvm/internal/Intrinsics"
                && name == "checkNotNullParameter"
                && let Ok(slot) = usize::try_from(*slot)
                && let Some(Value::Ty(descriptor)) = initial.get(slot).cloned()
                // An array parameter too (probe 15u48caba: `rows: Array<IntArray>`, `aload_0; checkcast Object[]; pop; iconst_1`).
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/NullabilityInterpreter.kt:unaryOperation
                && (descriptor.starts_with('L') || descriptor.starts_with('['))
            {
                initial[slot] = Value::NotNull(descriptor);
            }
        }
    }
    let mut frames: Vec<Option<Frame>> = vec![None; n];
    if n == 0 {
        return Some(Vec::new());
    }
    frames[0] = Some(Frame {
        locals: initial,
        stack: Vec::new(),
    });
    let mut queued = vec![false; n];
    let mut queue = vec![0usize];
    queued[0] = true;
    while let Some(index) = queue.pop() {
        queued[index] = false;
        let before = frames[index].clone()?;
        let mut current = before.clone();
        // With the exception edges pruned, only a store, an `iinc` or the first instruction of a try
        // block takes its handler's edge.
        let takes_edge = matches!(insns[index], Insn::Var(opcode, _) if (op::ISTORE..=op::ASTORE).contains(&opcode))
            || matches!(insns[index], Insn::Iinc(..))
            || is_try_start[index];
        for &handler_number in analysis.handler_edges[index].iter().filter(|_| takes_edge) {
            let handler = &handlers[handler_number];
            let exception = match &handler.catch_type {
                Some(class) => object_descriptor(class),
                None => "Ljava/lang/Throwable;".to_owned(),
            };
            let target = analysis.pos(handler.handler).ok()?;
            let incoming = Frame {
                locals: before.locals.clone(),
                stack: vec![Value::Ty(exception)],
            };
            if merge_into(&mut frames, target, incoming).ok()? && !queued[target] {
                queued[target] = true;
                queue.push(target);
            }
        }
        execute(&analysis, index, &mut current).ok()?;
        let successors = analysis.successors(index).ok()?;
        for successor in successors {
            if successor >= n {
                continue;
            }
            if merge_into(&mut frames, successor, current.clone()).ok()? && !queued[successor] {
                queued[successor] = true;
                queue.push(successor);
            }
        }
    }
    Some(frames)
}

/// kotlinc's `RedundantNullCheckMethodTransformer.transformInstanceOf` for a value that is not null:
/// `instanceof C` on a not-null value of exact type `C` is `iconst_1`, and on a null value `iconst_0`;
/// `ifnull` / `ifnonnull` on a value that is null or not null is decided (`transformTrivialNullJump`). The value's instruction goes with
/// the test when it is an `aload`, a `dup` or `aconst_null` (`popReferenceValueBefore`); otherwise a `pop`
/// takes it. The analysis is `data_flow` in nullability mode; a method it does not model keeps its bytes.
/// A method with a reified marker is not passed here (the caller checks it).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt:transformInstanceOf
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt:popReferenceValueBefore
pub(crate) fn remove_not_null_instanceofs(
    insns: Vec<Insn>,
    locals: &[LocalVariableNode],
    handlers: &[TryCatchNode],
    lines: &[(usize, u32)],
    parameter_end: u16,
) -> Vec<Insn> {
    if !insns.iter().any(|insn| {
        matches!(
            insn,
            Insn::Type(op::INSTANCEOF, _) | Insn::Jump(op::IFNULL | op::IFNONNULL, _)
        )
    }) {
        return insns;
    }
    let Some(frames) = data_flow(&insns, locals, handlers, lines, parameter_end, true) else {
        return insns;
    };
    let mut folds: HashSet<usize> = HashSet::new();
    // `instanceof` of a value that is null is `iconst_0` (`transformTrivialInstanceOf(insn, false)`, derived from
    // kotlinc output, probe nul15u48c: `null.isOf<String>()` is `iconst_0; istore_0`).
    let mut null_folds: HashSet<usize> = HashSet::new();
    for (index, insn) in insns.iter().enumerate() {
        let Insn::Type(op::INSTANCEOF, class) = insn else {
            continue;
        };
        let Some(frame) = &frames[index] else {
            continue;
        };
        match frame.stack.last() {
            Some(Value::NotNull(descriptor)) if *descriptor == object_descriptor(class) => {
                folds.insert(index);
            }
            Some(Value::Null) => {
                null_folds.insert(index);
            }
            _ => {}
        }
    }
    // `ifnull` / `ifnonnull` of a value that is null or not null is decided (`transformTrivialNullJump`): the
    // value is popped, and the jump becomes a `goto` or goes. The value is `true` when the jump is taken.
    // Derived from kotlinc output, probe nul15u48c: `var v: Int? = null; v == null` is `iconst_1`.
    // Kotlin-derived: kotlinc keeps a null test inside a loop, whatever the frame says (probe `loop` of row
    // 15u37i4a: `aload_1; ifnonnull` and `aload_1; dup; ifnull` in a `for` body stay). A loop is a backward jump,
    // from `index` to a label at or before it.
    let mut label_at: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            label_at.insert(*label, index);
        }
    }
    let mut in_loop = vec![false; insns.len()];
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Jump(_, target) = insn
            && let Some(&head) = label_at.get(target)
            && head <= index
        {
            in_loop[head..=index]
                .iter_mut()
                .for_each(|inside| *inside = true);
        }
    }
    let mut decisions: HashMap<usize, bool> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        let Insn::Jump(opcode, _) = insn else {
            continue;
        };
        if *opcode != op::IFNULL && *opcode != op::IFNONNULL {
            continue;
        }
        let Some(frame) = &frames[index] else {
            continue;
        };
        if in_loop[index] {
            continue;
        }
        // Only a test of a local read right before it (`aload; ifnull`), or of a `dup` of one (`aload; dup; ifnull`):
        // a null test of a `dup` of a captured read stays (sweep capval15u40o1, now stopped by the loop test).
        let loads_local = index > 0
            && match insns[index - 1] {
                Insn::Var(op::ALOAD, _) => true,
                Insn::Op(op::DUP) => {
                    index > 1 && matches!(insns[index - 2], Insn::Var(op::ALOAD, _))
                }
                _ => false,
            };
        let taken = match frame.stack.last() {
            Some(Value::Null) if loads_local => *opcode == op::IFNULL,
            // A not-null value's test is not decided here yet: the safe-call patterns after this pass need it
            // (sweep safechain15s4 changes its temporaries if it goes).
            _ => continue,
        };
        decisions.insert(index, taken);
    }
    if folds.is_empty() && null_folds.is_empty() && decisions.is_empty() {
        return insns;
    }
    // A label that no jump, switch or handler reaches is not a join of paths: the instruction before it is the
    // operand's producer (`aload_0; L; instanceof Integer`, a line label of the `when` branch).
    let mut join_labels: HashSet<usize> = HashSet::new();
    for insn in &insns {
        match insn {
            Insn::Jump(_, target) => {
                join_labels.insert(*target);
            }
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                join_labels.insert(*default);
                join_labels.extend(labels.iter().copied());
            }
            _ => {}
        }
    }
    for handler in handlers {
        join_labels.extend([handler.start, handler.end, handler.handler]);
    }
    // The instruction before a folded `instanceof` that pushes its operand: removed, or a `pop` in its place.
    let mut dropped: HashSet<usize> = HashSet::new();
    let mut popped: HashSet<usize> = HashSet::new();
    for &index in folds.iter().chain(&null_folds).chain(decisions.keys()) {
        let producer = (0..index)
            .rev()
            .find(|at| !matches!(insns[*at], Insn::Label(label) if !join_labels.contains(&label)));
        match producer {
            Some(at)
                if matches!(
                    insns[at],
                    Insn::Var(op::ALOAD, _) | Insn::Op(op::DUP | op::ACONST_NULL)
                ) =>
            {
                dropped.insert(at);
            }
            _ => {
                popped.insert(index);
            }
        }
    }
    let mut out = Vec::with_capacity(insns.len() + popped.len());
    for (index, insn) in insns.into_iter().enumerate() {
        if dropped.contains(&index) {
            // The load becomes an optional `nop` that keeps the check's line, as kotlinc's `nop` at the folded
            // `is Int` does (derived from kotlinc output, fixture whenint15u43i2: `bipush 12; istore_0; nop; iload_0`).
            out.push(Insn::Op(crate::code::OPTIONAL_NOP));
            continue;
        }
        if popped.contains(&index) {
            out.push(Insn::Op(op::POP));
        }
        if let Some(&taken) = decisions.get(&index) {
            if let Insn::Jump(_, target) = insn
                && taken
            {
                out.push(Insn::Jump(op::GOTO, target));
            }
            continue;
        }
        out.push(if folds.contains(&index) {
            Insn::Op(op::ICONST_1)
        } else if null_folds.contains(&index) {
            Insn::Op(op::ICONST_0)
        } else {
            insn
        });
    }
    out
}
