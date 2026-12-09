//! kotlinc's redundant null check elimination for a local that only ever holds a boxed primitive: the
//! box call's result is not null, so an `ifnull` or `ifnonnull` on a load of that local is decided. The
//! load goes with the test (kotlinc pops it, and its pop-backward pass removes the load), and an
//! `ifnull` that would not jump is removed, an `ifnonnull` that always jumps becomes a `goto`. The code
//! the decided test skipped or kept is left to the dead-code pass.
//!
//! A slot counts as a box only when every `astore` of it in the method is a box call (`Integer.valueOf(I)`
//! and the other wrappers' `valueOf` of their primitive), and it is not a parameter: then every value the
//! slot holds is not null (the verifier rules out a read before a store).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt:transformTrivialChecks
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/NullabilityInterpreter.kt:naryOperation
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/BoxingInterpreter.kt:isPrimitiveBoxing

use std::collections::{HashMap, HashSet};

use kt_asm::opcodes as op;
use kt_asm::tree::Insn;

/// The wrapper classes of the primitives, and the primitive of each one's `valueOf`.
const WRAPPERS: [(&str, &str); 8] = [
    ("java/lang/Integer", "I"),
    ("java/lang/Long", "J"),
    ("java/lang/Double", "D"),
    ("java/lang/Float", "F"),
    ("java/lang/Boolean", "Z"),
    ("java/lang/Character", "C"),
    ("java/lang/Byte", "B"),
    ("java/lang/Short", "S"),
];

/// A `valueOf` of a wrapper class on its own primitive: `Integer.valueOf(I)Ljava/lang/Integer;`.
pub(crate) fn is_box_call(insn: &Insn) -> bool {
    let Insn::Method(op::INVOKESTATIC, owner, name, descriptor, false) = insn else {
        return false;
    };
    name == "valueOf"
        && WRAPPERS.iter().any(|(wrapper, primitive)| {
            owner == wrapper && *descriptor == format!("({primitive})L{wrapper};")
        })
}

/// The instruction before `index` that is not a label.
fn previous_real(insns: &[Insn], index: usize) -> Option<&Insn> {
    insns[..index]
        .iter()
        .rev()
        .find(|insn| !matches!(insn, Insn::Label(_)))
}

pub(crate) fn remove_box_null_tests(insns: Vec<Insn>, parameter_end: u16) -> Vec<Insn> {
    // The reference-typed compound forms (`astore_n`) are not in the tree: a method with them is left alone.
    if insns.iter().any(|insn| matches!(insn, Insn::Op(75..=78))) {
        return insns;
    }
    // A slot holds a box while all of its stores are box calls.
    let mut all_boxes: HashMap<i32, bool> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Var(op::ASTORE, slot) = insn {
            let boxed = previous_real(&insns, index).is_some_and(is_box_call);
            let entry = all_boxes.entry(*slot).or_insert(true);
            *entry &= boxed;
        }
    }
    let boxed_slots: HashSet<i32> = all_boxes
        .into_iter()
        .filter(|(slot, boxed)| *boxed && *slot >= i32::from(parameter_end))
        .map(|(slot, _)| slot)
        .collect();
    if boxed_slots.is_empty() {
        return insns;
    }
    let mut removed: HashSet<usize> = HashSet::new();
    let mut replaced: HashMap<usize, Insn> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        let Insn::Var(op::ALOAD, slot) = insn else {
            continue;
        };
        if !boxed_slots.contains(slot) {
            continue;
        }
        // The test is the next instruction, as kotlinc's `popReferenceValueBefore` leaves it.
        let Some(Insn::Jump(opcode, target)) = insns.get(index + 1) else {
            continue;
        };
        match *opcode {
            op::IFNULL => {
                removed.extend([index, index + 1]);
            }
            op::IFNONNULL => {
                removed.insert(index);
                replaced.insert(index + 1, Insn::Jump(op::GOTO, *target));
            }
            _ => {}
        }
    }
    if removed.is_empty() {
        return insns;
    }
    let mut out = Vec::with_capacity(insns.len());
    for (index, insn) in insns.into_iter().enumerate() {
        if removed.contains(&index) {
            continue;
        }
        match replaced.remove(&index) {
            Some(replacement) => out.push(replacement),
            None => out.push(insn),
        }
    }
    out
}
