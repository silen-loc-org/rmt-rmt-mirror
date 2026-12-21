//! The suspension transform of a suspend lambda's `invokeSuspend` (row 15u35f2h2): the body that `Code` lowers
//! (`suspend.rs:general_body`) becomes the state machine. Its suspension points are the calls of a suspend member,
//! whose descriptor ends `Lkotlin/coroutines/Continuation;)Ljava/lang/Object;`. Bodies with jumps (loops, `if`, `break`)
//! are transformed with the control flow's liveness and definite assignment (`flow`). Bodies with a handler, a switch
//! or an early return are refused.
//!
//! Per suspension point, as kotlinc writes it: the variables that are spilled (the scope in slot 2 always, any other
//! local that is defined before the point and visible or live after it) go to fields `L$n` (objects), `I$n`, `J$n`,
//! `F$n`, `D$n` (primitives), numbered per letter in slot order; a spilled object that is not read after the point is
//! nulled (`SpillingKt.nullOutSpilledVariable`); then `label = n + 1`; the call; `dup; aload marker; if_acmpne pop;
//! aload marker; areturn`; the resume state reloads the spilled variables in reverse slot order (the scope is not
//! reloaded: the prologue loads it), then `aload_1; throwOnFailure; aload_1`, then the body's `pop`. Derived from
//! kotlinc 2.4.21 output (fixtures `seqyield15u35f2`, `seqstr15u35f2a2`, `seqobj15u35f2b2`, `seqyieldall15u35f2e`);
//! upstream: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt
//! (`transformMethod`, `generateStateMachinesTableswitch`, `spillVariables`, `generateSpillAndUnspill`) at
//! 9180ce6a7a7d3627f88b424717583f28ddca052d.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{CodeNode, Insn, LocalVariableNode};

/// The slot of the scope (`this@sequence`), loaded from `L$0` by the prologue.
pub(crate) const SCOPE_SLOT: i32 = 2;
const SCOPE: &str = "kotlin/sequences/SequenceScope";
const OBJECT_DESC: &str = "Ljava/lang/Object;";
const RESUME_BEFORE_INVOKE: &str = "call to 'resume' before 'invoke' with coroutine";
/// The descriptor tail of a suspend member's call (`yield`, `yieldAll`), after the arguments.
const SUSPEND_TAIL: &str = "Lkotlin/coroutines/Continuation;)Ljava/lang/Object;";

/// A spilled variable at a suspension point: its point index, its field and its name (`LocalVariableTable`).
pub(crate) struct Spill {
    pub point: i64,
    pub field: String,
    pub name: String,
}

/// The state machine of a body: its `invokeSuspend` code, and the `DebugMetadata` tables of its points.
pub(crate) struct StateMachine {
    pub code: CodeNode,
    /// The line of each suspension point, and the line after it (`nl`, `-1` for the last one when it is the point's line).
    pub lines: Vec<i64>,
    pub next_lines: Vec<i64>,
    pub spills: Vec<Spill>,
    /// The spilled fields other than `L$0` (the scope's) and the `label`: their names, and their descriptors.
    pub fields: Vec<(String, String)>,
}

/// The type of a spilled slot: its load and store opcodes, its field letter and its field descriptor.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Kind {
    Object,
    Int,
    Long,
    Float,
    Double,
}

impl Kind {
    fn of_opcode(opcode: i32) -> Option<Kind> {
        match opcode {
            op::ALOAD | op::ASTORE => Some(Kind::Object),
            op::ILOAD | op::ISTORE => Some(Kind::Int),
            op::LLOAD | op::LSTORE => Some(Kind::Long),
            op::FLOAD | op::FSTORE => Some(Kind::Float),
            op::DLOAD | op::DSTORE => Some(Kind::Double),
            _ => None,
        }
    }

    fn load(self) -> i32 {
        match self {
            Kind::Object => op::ALOAD,
            Kind::Int => op::ILOAD,
            Kind::Long => op::LLOAD,
            Kind::Float => op::FLOAD,
            Kind::Double => op::DLOAD,
        }
    }

    fn store(self) -> i32 {
        match self {
            Kind::Object => op::ASTORE,
            Kind::Int => op::ISTORE,
            Kind::Long => op::LSTORE,
            Kind::Float => op::FSTORE,
            Kind::Double => op::DSTORE,
        }
    }

    /// The field's name letter, as kotlinc's `fieldNameForVar` writes it.
    fn letter(self) -> char {
        match self {
            Kind::Object => 'L',
            Kind::Int => 'I',
            Kind::Long => 'J',
            Kind::Float => 'F',
            Kind::Double => 'D',
        }
    }

    fn descriptor(self) -> &'static str {
        match self {
            Kind::Object => OBJECT_DESC,
            Kind::Int => "I",
            Kind::Long => "J",
            Kind::Float => "F",
            Kind::Double => "D",
        }
    }

    /// The slots a value of this kind takes.
    fn width(self) -> i32 {
        match self {
            Kind::Long | Kind::Double => 2,
            _ => 1,
        }
    }
}

/// A spilled slot at a point: its kind, its field name, and whether it is nulled there.
struct Slot {
    slot: i32,
    kind: Kind,
    field: String,
    nulled: bool,
    /// A dead object that is not visible either (an unnamed `for` iterator) is stored as a plain `null`, where a dead
    /// named one goes through `SpillingKt.nullOutSpilledVariable` (fixtures `seqgen15u35f2h10`, `seqobj15u35f2b2`).
    plain_null: bool,
    /// The `LocalVariableTable` record that holds the slot at the point (its index in the body's locals), if any.
    record: Option<usize>,
}

/// The kind of a `LocalVariableTable` descriptor, when it is a spilled kind.
fn kind_of_descriptor(descriptor: &str) -> Option<Kind> {
    match descriptor.chars().next()? {
        'L' | '[' => Some(Kind::Object),
        'I' | 'Z' | 'B' | 'C' | 'S' => Some(Kind::Int),
        'J' => Some(Kind::Long),
        'F' => Some(Kind::Float),
        'D' => Some(Kind::Double),
        _ => None,
    }
}

fn int_insn(value: i32) -> Insn {
    match value {
        -1..=5 => Insn::Op(op::ICONST_0 + value),
        -128..=127 => Insn::IntOp(op::BIPUSH, value),
        -32768..=32767 => Insn::IntOp(op::SIPUSH, value),
        _ => Insn::Ldc(Constant::Int(value)),
    }
}

fn method(opcode: i32, owner: &str, name: &str, descriptor: &str) -> Insn {
    Insn::Method(
        opcode,
        owner.to_owned(),
        name.to_owned(),
        descriptor.to_owned(),
        opcode == op::INVOKEINTERFACE,
    )
}

/// Whether `insn` is a suspension point: a call of a suspend member (its descriptor ends with the continuation).
fn is_point(insn: &Insn) -> bool {
    matches!(insn, Insn::Method(_, _, _, descriptor, _) if descriptor.ends_with(SUSPEND_TAIL))
}

/// The transform of the body `body` (`Code`'s `finish` of a suspend lambda's `invokeSuspend` body) into the state
/// machine of class `class`. `lambda_line` is the lambda's line (the state machine's own line). Errors name what the body
/// has that the transform does not build.
pub(crate) fn transform(
    class: &str,
    lambda_line: u32,
    body: CodeNode,
) -> Result<StateMachine, String> {
    if !body.handlers.is_empty() || body.slot_overflow {
        return Err("a suspend body with a handler is not lowered yet".to_owned());
    }
    if body
        .insns
        .iter()
        .any(|insn| matches!(insn, Insn::TableSwitch { .. } | Insn::LookupSwitch { .. }))
    {
        return Err("a suspend body with a switch is not lowered yet (row 15u35f2h2)".to_owned());
    }
    // `Code` ends a body that returns `void` with `return`: the state machine returns `Unit` instead.
    let returns = body
        .insns
        .iter()
        .filter(|insn| matches!(insn, Insn::Op(opcode) if *opcode == op::RETURN))
        .count();
    if returns > 1 {
        return Err("a suspend body with an early return is not lowered yet".to_owned());
    }
    let insns: Vec<Insn> = body
        .insns
        .iter()
        .filter(|insn| !matches!(insn, Insn::Op(opcode) if *opcode == op::RETURN))
        .cloned()
        .collect();
    let mut label_pos: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            label_pos.insert(*label, index);
        }
    }
    let pos = |label: usize| label_pos.get(&label).copied().unwrap_or(insns.len());
    let points: Vec<usize> = insns
        .iter()
        .enumerate()
        .filter(|(_, insn)| is_point(insn))
        .map(|(index, _)| index)
        .collect();
    if points.is_empty() {
        return Err("a suspend body with no suspension point".to_owned());
    }
    // The slots the body uses, with their kinds (by the first store; the scope is an object).
    let mut kinds: BTreeMap<i32, Kind> = BTreeMap::new();
    kinds.insert(SCOPE_SLOT, Kind::Object);
    let mut highest = SCOPE_SLOT;
    for insn in &insns {
        match insn {
            Insn::Var(opcode, slot) => {
                let Some(kind) = Kind::of_opcode(*opcode) else {
                    return Err(format!("a local instruction {opcode} is not lowered yet"));
                };
                highest = highest.max(*slot + kind.width() - 1);
                if *opcode == kind.store() {
                    kinds.entry(*slot).or_insert(kind);
                }
            }
            Insn::Iinc(slot, _) => highest = highest.max(*slot),
            _ => {}
        }
    }
    for local in &body.locals {
        highest = highest.max(local.index);
    }
    // The marker is the first slot after the body's locals (`COROUTINE_SUSPENDED`, kotlinc's `maxLocals`).
    let marker = highest + 1;
    let local_name = |slot: i32| -> Option<String> {
        body.locals
            .iter()
            .find(|local| local.index == slot)
            .map(|local| local.name.clone())
    };
    let scope_name = local_name(SCOPE_SLOT).unwrap_or_else(|| "$this$sequence".to_owned());

    // Which slots each point spills (in slot order), and whether each object is nulled there.
    let flow = flow(&insns, &label_pos)?;
    let defined_before = |slot: i32, at: usize| (flow.defined_in[at] & bit(slot)) != 0;
    let read_after = |slot: i32, at: usize| (flow.live_out[at] & bit(slot)) != 0;
    // The LocalVariableTable record that holds a slot at a point: the first one whose range covers it, as kotlinc's
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt:findLocalCorrespondingToSpillableVariable
    // (`start <= at < end`; the record's end is after the point's call). A slot reused for another variable (a `for`
    // loop's `Int` in the slot of an inlined `map`'s array) has one record per variable, so the record gives the kind
    // and the name of the variable at that point.
    let covering = |slot: i32, at: usize| -> Option<usize> {
        body.locals.iter().position(|local| {
            local.index == slot
                && pos_of(local.start, &label_pos) <= at
                && at < pos_of(local.end, &label_pos)
        })
    };
    // The slots with a name in the LocalVariableTable (an unnamed one is a temporary, such as a loop iterator).
    let kinds_named: HashMap<i32, ()> = body.locals.iter().map(|local| (local.index, ())).collect();
    // The slots that some suspension point reads after it.
    let live_somewhere: BTreeSet<i32> = points
        .iter()
        .flat_map(|&at| {
            kinds
                .keys()
                .copied()
                .filter(move |&slot| read_after(slot, at))
        })
        .collect();
    // The spilled slots of each point: the slot, its kind at the point, nulled, plain null, and its LocalVariableTable record.
    type PointSlot = (i32, Kind, bool, bool, Option<usize>);
    let mut point_slots: Vec<Vec<PointSlot>> = Vec::new();
    // A spilled variable is a slot and a kind: a slot reused for another kind has a field of each.
    let mut spilled: BTreeSet<(i32, Kind)> = BTreeSet::new();
    for &at in &points {
        let mut slots: Vec<PointSlot> = Vec::new();
        for (&slot, &stored) in &kinds {
            if !defined_before(slot, at) {
                continue;
            }
            let record = covering(slot, at);
            // The kind at this point is the record's (the variable that holds the slot here); a slot without a record
            // keeps the kind of its first store.
            let kind = record
                .and_then(|index| kind_of_descriptor(&body.locals[index].descriptor))
                .unwrap_or(stored);
            let live = read_after(slot, at);
            // A named variable is spilled when it is visible or live; an unnamed object (a `for` loop's iterator) when
            // it is live at some point, and then it is stored as `null` after the loop (kotlinc's `isNull` spill;
            // fixture `seqgen15u35f2h10`). A primitive is spilled when it is visible or live.
            let named = kinds_named.contains_key(&slot);
            let spilled_here = match kind {
                _ if slot == SCOPE_SLOT => true,
                Kind::Object => {
                    live || record.is_some() || (!named && live_somewhere.contains(&slot))
                }
                _ => live || record.is_some(),
            };
            if !spilled_here {
                continue;
            }
            spilled.insert((slot, kind));
            let nulled = kind == Kind::Object && !live;
            let plain_null = nulled && slot != SCOPE_SLOT && !kinds_named.contains_key(&slot);
            slots.push((slot, kind, nulled, plain_null, record));
        }
        // kotlinc spills the objects first (the scope among them, by slot), then the primitives, by slot; the reload
        // takes them in reverse (`spillVariables`, `generateSpillAndUnspill`; fixture `seqgen15u35f2h10`).
        slots.sort_by_key(|(slot, kind, _, _, _)| (*kind != Kind::Object, *slot));
        point_slots.push(slots);
    }
    // Field names: `<letter>$n`, numbered per letter in slot order over the whole method.
    let mut field_of: HashMap<(i32, Kind), String> = HashMap::new();
    let mut counts: BTreeMap<char, usize> = BTreeMap::new();
    for &(slot, kind) in &spilled {
        let count = counts.entry(kind.letter()).or_insert(0);
        field_of.insert((slot, kind), format!("{}${count}", kind.letter()));
        *count += 1;
    }
    let mut fields: Vec<(String, String)> = Vec::new();
    for &(slot, kind) in &spilled {
        if slot != SCOPE_SLOT {
            fields.push((
                field_of[&(slot, kind)].clone(),
                kind.descriptor().to_owned(),
            ));
        }
    }
    let point_slots: Vec<Vec<Slot>> = point_slots
        .into_iter()
        .map(|slots| {
            slots
                .into_iter()
                .map(|(slot, kind, nulled, plain_null, record)| Slot {
                    slot,
                    kind,
                    field: field_of[&(slot, kind)].clone(),
                    nulled,
                    plain_null,
                    record,
                })
                .collect()
        })
        .collect();

    let mut next_label = body.label_count;
    let mut fresh = || {
        next_label += 1;
        next_label - 1
    };
    let states: Vec<usize> = (0..=points.len()).map(|_| fresh()).collect();
    let default = fresh();
    let pops: Vec<usize> = (0..points.len()).map(|_| fresh()).collect();
    let start = fresh();
    let body_label = fresh();
    let end = fresh();

    // The line that is active at each position (the last line entry at or before it).
    // Each entry with its index in the body's line table, which a moved entry is identified by.
    let mut line_entries: Vec<(usize, u32, usize)> = body
        .lines
        .iter()
        .enumerate()
        .map(|(index, (label, line))| (pos(*label), *line, index))
        .collect();
    line_entries.sort_by_key(|(at, _, _)| *at);
    let line_at = |at: usize| {
        line_entries
            .iter()
            .rev()
            .find(|(entry, _, _)| *entry <= at)
            .map(|(_, line, _)| *line)
            .unwrap_or(lambda_line)
    };

    let mut out: Vec<Insn> = Vec::new();
    let mut out_lines: Vec<(usize, u32)> = Vec::new();
    // The body's line entries (by index) that move to a pop: the line of the statement after the point.
    let mut moved_lines: BTreeSet<usize> = BTreeSet::new();
    // `nl` of each point: the first line entry after its call, whatever comes between (`findSuspensionPointNextLineNumber`).
    let mut next_lines: Vec<i64> = Vec::new();
    let mut point_lines: Vec<u32> = Vec::new();

    // The prologue: the scope from `L$0`, `COROUTINE_SUSPENDED` in the marker, then the `tableswitch` on `label`.
    out.push(Insn::Label(start));
    out.push(Insn::Var(op::ALOAD, 0));
    out.push(Insn::Field(
        op::GETFIELD,
        class.to_owned(),
        "L$0".to_owned(),
        OBJECT_DESC.to_owned(),
    ));
    out.push(Insn::Type(op::CHECKCAST, SCOPE.to_owned()));
    out.push(Insn::Var(op::ASTORE, SCOPE_SLOT));
    out.push(method(
        op::INVOKESTATIC,
        "kotlin/coroutines/intrinsics/IntrinsicsKt",
        "getCOROUTINE_SUSPENDED",
        "()Ljava/lang/Object;",
    ));
    out.push(Insn::Label(body_label));
    out_lines.push((body_label, lambda_line));
    out.push(Insn::Var(op::ASTORE, marker));
    out.push(Insn::Var(op::ALOAD, 0));
    out.push(Insn::Field(
        op::GETFIELD,
        class.to_owned(),
        "label".to_owned(),
        "I".to_owned(),
    ));
    out.push(Insn::TableSwitch {
        min: 0,
        max: points.len() as i32,
        default,
        labels: states.clone(),
    });
    // The class each object slot is stored with: the `checkcast` before its store, or the result type of the call
    // before it (a `for` loop's iterator: `invokeinterface iterator()Ljava/util/Iterator;; astore 3`). Its reload
    // casts to that class.
    let mut stored_casts: HashMap<i32, String> = HashMap::new();
    for window in insns.windows(2) {
        match window {
            [
                Insn::Type(op::CHECKCAST, class),
                Insn::Var(op::ASTORE, slot),
            ] => {
                stored_casts.insert(*slot, class.clone());
            }
            // `x = new C()`: `<init>` of `C` stores a `C` (kotlinc reloads `checkcast C`, row 15h254e).
            [
                Insn::Method(_, owner, name, _, _),
                Insn::Var(op::ASTORE, slot),
            ] if name == "<init>" => {
                stored_casts.insert(*slot, owner.clone());
            }
            [
                Insn::Method(_, _, _, descriptor, _),
                Insn::Var(op::ASTORE, slot),
            ] => {
                let result = descriptor.rsplit(')').next().unwrap_or_default();
                if let Some(class) = result.strip_prefix('L').and_then(|d| d.strip_suffix(';'))
                    && class != "java/lang/Object"
                {
                    stored_casts.insert(*slot, class.to_owned());
                }
            }
            // `val s = this.$src` with a `String` field: the store takes the field's class (kotlinc `checkcast
            // java/lang/String` on the reload; without it the loop's frame merges `Object` and fails, row 15h254e).
            [
                Insn::Field(op::GETFIELD, _, _, descriptor),
                Insn::Var(op::ASTORE, slot),
            ] => {
                if let Some(class) = descriptor
                    .strip_prefix('L')
                    .and_then(|d| d.strip_suffix(';'))
                    && class != "java/lang/Object"
                {
                    stored_casts.insert(*slot, class.to_owned());
                }
            }
            _ => {}
        }
    }
    // State 0: `throwOnFailure(result)`, then the body up to the first point.
    out.push(Insn::Label(states[0]));
    out.push(Insn::Var(op::ALOAD, 1));
    out.push(method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    ));

    // The LocalVariableTable pieces of a reloaded slot: each restarts after its reload store, `(slot, state)`.
    let mut reload_starts: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut cursor = 0;
    for (k, &at) in points.iter().enumerate() {
        // The body up to the point's invoke; the point's spills and label come before the invoke.
        out.extend(insns[cursor..at].iter().cloned());
        let point_line = line_at(at);
        point_lines.push(point_line);
        if k >= 1 && point_line == point_lines[k - 1] {
            // A point on the line of the point before it gets a line entry of its own, where its spill starts.
            let spill = fresh();
            out.push(Insn::Label(spill));
            out_lines.push((spill, point_line));
        }
        for slot in &point_slots[k] {
            out.push(Insn::Var(op::ALOAD, 0));
            // A dead object that is not the scope is stored as `null`; the scope is passed through
            // `SpillingKt.nullOutSpilledVariable`.
            if slot.plain_null {
                out.push(Insn::Op(op::ACONST_NULL));
            } else {
                out.push(Insn::Var(slot.kind.load(), slot.slot));
            }
            if slot.nulled && !slot.plain_null {
                out.push(method(
                    op::INVOKESTATIC,
                    "kotlin/coroutines/jvm/internal/SpillingKt",
                    "nullOutSpilledVariable",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                ));
            }
            out.push(Insn::Field(
                op::PUTFIELD,
                class.to_owned(),
                slot.field.clone(),
                slot.kind.descriptor().to_owned(),
            ));
        }
        out.push(Insn::Var(op::ALOAD, 0));
        out.push(int_insn(k as i32 + 1));
        out.push(Insn::Field(
            op::PUTFIELD,
            class.to_owned(),
            "label".to_owned(),
            "I".to_owned(),
        ));
        // The suspension point itself, then the check of its result against the marker.
        out.push(insns[at].clone());
        out.push(Insn::Op(op::DUP));
        out.push(Insn::Var(op::ALOAD, marker));
        out.push(Insn::Jump(op::IF_ACMPNE, pops[k]));
        let ret = fresh();
        out.push(Insn::Label(ret));
        out_lines.push((ret, lambda_line));
        out.push(Insn::Var(op::ALOAD, marker));
        out.push(Insn::Op(op::ARETURN));
        // The resume state: the reloads (reverse slot order), then the result's check, then the body's `pop`.
        let resume_state = k + 1;
        out.push(Insn::Label(states[resume_state]));
        let mut reloaded: Vec<&Slot> = point_slots[k]
            .iter()
            .filter(|slot| slot.slot != SCOPE_SLOT && !slot.plain_null)
            .collect();
        reloaded.reverse();
        for slot in reloaded {
            out.push(Insn::Var(op::ALOAD, 0));
            out.push(Insn::Field(
                op::GETFIELD,
                class.to_owned(),
                slot.field.clone(),
                slot.kind.descriptor().to_owned(),
            ));
            if slot.kind == Kind::Object {
                // A local without a name (a `for` loop's iterator) is cast to the type its store takes.
                let desc = if body.locals.iter().any(|local| local.index == slot.slot) {
                    kind_descriptor(&body.locals, slot.slot)
                } else {
                    match stored_casts.get(&slot.slot) {
                        Some(class) => format!("L{class};"),
                        None => OBJECT_DESC.to_owned(),
                    }
                };
                if let Some(internal) = desc.strip_prefix('L').and_then(|d| d.strip_suffix(';'))
                    && internal != "java/lang/Object"
                {
                    out.push(Insn::Type(op::CHECKCAST, internal.to_owned()));
                }
            }
            out.push(Insn::Var(slot.kind.store(), slot.slot));
            let restored = fresh();
            out.push(Insn::Label(restored));
            // A reload of a slot with no record (a temporary) has no LocalVariableTable piece.
            if let Some(index) = slot.record {
                reload_starts.insert((index, resume_state), restored);
            }
        }
        out.push(Insn::Var(op::ALOAD, 1));
        out.push(method(
            op::INVOKESTATIC,
            "kotlin/ResultKt",
            "throwOnFailure",
            "(Ljava/lang/Object;)V",
        ));
        out.push(Insn::Var(op::ALOAD, 1));
        out.push(Insn::Label(pops[k]));
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt:transformCallAndReturnStateLabel
        // (`nextDefinitelyHitLineNumber`): the resume label takes the first line entry after the call that comes
        // before any branch or call, and that entry moves there; without one it is the call's own line.
        let stop = (at + 1..insns.len())
            .find(|&index| is_branch_or_call(&insns[index]))
            .unwrap_or(insns.len());
        let moved = line_entries
            .iter()
            .find(|(entry, _, _)| *entry > at && *entry <= stop)
            .copied();
        let pop_line = match moved {
            Some((_, line, index)) => {
                moved_lines.insert(index);
                line
            }
            None => line_at(at),
        };
        out_lines.push((pops[k], pop_line));
        // Without an entry, the next statement's line: a statement on the line of the one before it has no entry
        // (`line_mark_again`), so the next point's line stands in for it; the last point has none (-1).
        let next_line = match line_entries.iter().find(|(entry, _, _)| *entry > at) {
            Some((_, line, _)) => i64::from(*line),
            None => match points.get(k + 1) {
                Some(&next) => i64::from(line_at(next)),
                None => -1,
            },
        };
        next_lines.push(next_line);
        match insns.get(at + 1) {
            Some(Insn::Op(opcode)) if *opcode == op::POP => out.push(Insn::Op(op::POP)),
            _ => {
                return Err(
                    "a suspension point whose result is not discarded is not lowered yet"
                        .to_owned(),
                );
            }
        }
        cursor = at + 2;
    }
    // The body after the last point, then `Unit`.
    out.extend(insns[cursor..].iter().cloned());
    out.push(Insn::Field(
        op::GETSTATIC,
        "kotlin/Unit".to_owned(),
        "INSTANCE".to_owned(),
        "Lkotlin/Unit;".to_owned(),
    ));
    out.push(Insn::Op(op::ARETURN));
    out.push(Insn::Label(default));
    out_lines.push((default, lambda_line));
    out.push(Insn::Type(
        op::NEW,
        "java/lang/IllegalStateException".to_owned(),
    ));
    out.push(Insn::Op(op::DUP));
    out.push(Insn::Ldc(Constant::String(RESUME_BEFORE_INVOKE.to_owned())));
    out.push(method(
        op::INVOKESPECIAL,
        "java/lang/IllegalStateException",
        "<init>",
        "(Ljava/lang/String;)V",
    ));
    out.push(Insn::Op(op::ATHROW));
    out.push(Insn::Label(end));
    // kotlinc's dead code elimination runs on the state machine too: the `Unit` return after an endless loop is dead,
    // and its code goes (fixture `seqspill15u35f2b`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt:transformMethod
    let (out, out_lines, _) =
        crate::code::eliminate_dead_code(out, out_lines, Vec::new(), &body.locals, &HashSet::new());

    // The line table: the body's entries that did not move, then the state machine's, in code order.
    let mut out_pos: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in out.iter().enumerate() {
        if let Insn::Label(label) = insn {
            out_pos.insert(*label, index);
        }
    }
    let mut lines: Vec<(usize, u32)> = body
        .lines
        .iter()
        .enumerate()
        .filter(|(index, _)| !moved_lines.contains(index))
        .map(|(_, entry)| *entry)
        .collect();
    lines.extend(out_lines);
    lines.sort_by_key(|(label, _)| out_pos.get(label).copied().unwrap_or(usize::MAX));

    // LocalVariableTable: the body's own locals (a reloaded one split at its resumes), then `this`, `$result`, the
    // reload pieces, and the scope.
    let mut locals: Vec<LocalVariableNode> = Vec::new();
    // The reloaded pieces, with their state and slot: kotlinc lists the pieces of one resume state by slot.
    let mut tails: Vec<(usize, i32, LocalVariableNode)> = Vec::new();
    // The end of a reloaded local's last piece: where its scope ends in the body when a statement follows that end (a
    // loop variable's scope ends at the loop's exit, before the body's `return`), else the tail (`default`). Derived
    // from kotlinc output (fixtures seqgen15u35f2h1 and seqgen15u35f2h3).
    let last_end = |end: usize| {
        let at_end = body
            .insns
            .iter()
            .position(|insn| matches!(insn, Insn::Label(label) if *label == end));
        match at_end {
            Some(index)
                if body.insns[index + 1..]
                    .iter()
                    .any(|insn| !matches!(insn, Insn::Label(_))) =>
            {
                end
            }
            _ => default,
        }
    };
    for (index, local) in body.locals.iter().enumerate() {
        if local.index <= 1 || local.index == SCOPE_SLOT {
            continue;
        }
        let reloaded_states: Vec<usize> = (1..=points.len())
            .filter(|state| reload_starts.contains_key(&(index, *state)))
            .collect();
        if reloaded_states.is_empty() {
            locals.push(local.clone());
            continue;
        }
        locals.push(LocalVariableNode {
            name: local.name.clone(),
            descriptor: local.descriptor.clone(),
            signature: None,
            start: local.start,
            end: states[reloaded_states[0]],
            index: local.index,
        });
        for state in reloaded_states {
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt:splitLvtRecord
            // (the record of a spilled variable ends at its resume state; the piece after the reload keeps the old end).
            // A piece ends at the next resume state, or where the local's own scope ends when that comes first (a
            // loop variable is not live after the loop, so its piece ends at the loop's exit; kotlinc's
            // `LocalVariableTable` of fixture `seqcapture15u35f2d` and probe `ticker`).
            let next = states.get(state + 1).copied();
            let end = match next {
                Some(next)
                    if out_pos
                        .get(&local.end)
                        .is_some_and(|&at| at < out_pos[&next]) =>
                {
                    local.end
                }
                Some(next) => next,
                None => last_end(local.end),
            };
            // A piece whose scope ends before its reload is not written: its range is negative (a reload right after
            // the point's call, where the record ends before the resume's restore).
            let restart = reload_starts[&(index, state)];
            if out_pos
                .get(&end)
                .zip(out_pos.get(&restart))
                .is_some_and(|(end_at, start_at)| end_at <= start_at)
            {
                continue;
            }
            tails.push((
                state,
                local.index,
                LocalVariableNode {
                    name: local.name.clone(),
                    descriptor: local.descriptor.clone(),
                    signature: None,
                    start: reload_starts[&(index, state)],
                    end,
                    index: local.index,
                },
            ));
        }
    }
    locals.push(LocalVariableNode {
        name: "this".to_owned(),
        descriptor: format!("L{class};"),
        signature: None,
        start,
        end,
        index: 0,
    });
    locals.push(LocalVariableNode {
        name: "$result".to_owned(),
        descriptor: OBJECT_DESC.to_owned(),
        signature: None,
        start,
        end,
        index: 1,
    });
    tails.sort_by_key(|(state, slot, _)| (*state, *slot));
    locals.extend(tails.into_iter().map(|(_, _, node)| node));
    locals.push(LocalVariableNode {
        name: scope_name.clone(),
        descriptor: format!("L{SCOPE};"),
        signature: None,
        start: body_label,
        end,
        index: SCOPE_SLOT,
    });

    let mut spills = Vec::new();
    for (k, slots) in point_slots.iter().enumerate() {
        for slot in slots {
            // A spilled variable without a `LocalVariableTable` name is not in the metadata (kotlinc's
            // `calculateSpilledVariableAndField` returns null when `localVariableName` finds none).
            let name = if slot.slot == SCOPE_SLOT {
                scope_name.clone()
            } else {
                match slot.record {
                    Some(index) => body.locals[index].name.clone(),
                    None => match local_name(slot.slot) {
                        Some(name) => name,
                        None => continue,
                    },
                }
            };
            spills.push(Spill {
                point: k as i64,
                field: slot.field.clone(),
                name,
            });
        }
    }
    Ok(StateMachine {
        code: CodeNode {
            label_count: next_label,
            insns: out,
            handlers: Vec::new(),
            lines,
            locals,
            inline_refs: Vec::new(),
            slot_overflow: false,
        },
        lines: point_lines.iter().map(|line| i64::from(*line)).collect(),
        next_lines,
        spills,
        fields,
    })
}

/// The liveness and the definite assignment of the body's slots, per instruction (bit `s` is slot `s`, slots below 64).
/// `live_out[i]`: the slots read on some path after instruction `i` (a point's `live_out` is the one after it).
/// `defined_in[i]`: the slots assigned on every path to instruction `i` (the scope is assigned at the start).
struct Flow {
    live_out: Vec<u64>,
    defined_in: Vec<u64>,
}

fn bit(slot: i32) -> u64 {
    1u64 << slot
}

/// The control flow of `insns`: a jump goes to its label and, when conditional, on to the next instruction.
fn flow(insns: &[Insn], label_pos: &HashMap<usize, usize>) -> Result<Flow, String> {
    let n = insns.len();
    let target = |label: usize| label_pos.get(&label).copied().unwrap_or(n);
    let mut successors: Vec<Vec<usize>> = Vec::with_capacity(n);
    for (index, insn) in insns.iter().enumerate() {
        successors.push(match insn {
            Insn::Jump(op::GOTO, label) => vec![target(*label)],
            Insn::Jump(_, label) => vec![index + 1, target(*label)],
            Insn::Op(opcode) if matches!(*opcode, op::ARETURN | op::RETURN | op::ATHROW) => {
                Vec::new()
            }
            _ if index + 1 < n => vec![index + 1],
            _ => Vec::new(),
        });
    }
    let mut uses = vec![0u64; n];
    let mut defs = vec![0u64; n];
    for (index, insn) in insns.iter().enumerate() {
        let (opcode, slot) = match insn {
            Insn::Var(opcode, slot) => (*opcode, *slot),
            Insn::Iinc(slot, _) => (op::IINC, *slot),
            _ => continue,
        };
        if !(0..64).contains(&slot) {
            return Err("a suspend body with a local over slot 63 is not lowered yet".to_owned());
        }
        if opcode == op::IINC {
            uses[index] |= bit(slot);
            defs[index] |= bit(slot);
        } else if let Some(kind) = Kind::of_opcode(opcode) {
            if opcode == kind.load() {
                uses[index] |= bit(slot);
            } else {
                defs[index] |= bit(slot);
            }
        }
    }
    // Liveness, backwards to a fixpoint.
    let mut live_in = vec![0u64; n];
    let mut live_out = vec![0u64; n];
    let mut changed = true;
    while changed {
        changed = false;
        for index in (0..n).rev() {
            let out = successors[index].iter().fold(0u64, |acc, &next| {
                acc | live_in.get(next).copied().unwrap_or(0)
            });
            let inward = uses[index] | (out & !defs[index]);
            if out != live_out[index] || inward != live_in[index] {
                live_out[index] = out;
                live_in[index] = inward;
                changed = true;
            }
        }
    }
    // Definite assignment, forwards: the intersection over the predecessors of what they assign.
    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (index, next) in successors.iter().enumerate() {
        for &after in next {
            if after < n {
                predecessors[after].push(index);
            }
        }
    }
    let entry = bit(SCOPE_SLOT);
    let mut defined_in = vec![u64::MAX; n];
    let mut changed = true;
    while changed {
        changed = false;
        for index in 0..n {
            let inward = if index == 0 {
                entry
            } else {
                predecessors[index].iter().fold(u64::MAX, |acc, &before| {
                    acc & (defined_in[before] | defs[before])
                })
            };
            if inward != defined_in[index] {
                defined_in[index] = inward;
                changed = true;
            }
        }
    }
    Ok(Flow {
        live_out,
        defined_in,
    })
}

/// A branch or a call: a line entry after the call is taken only before one of these (`isBranchOrCall`).
fn is_branch_or_call(insn: &Insn) -> bool {
    matches!(
        insn,
        Insn::Jump(..)
            | Insn::Method(..)
            | Insn::InvokeDynamic(..)
            | Insn::TableSwitch { .. }
            | Insn::LookupSwitch { .. }
    )
}

fn pos_of(label: usize, label_pos: &HashMap<usize, usize>) -> usize {
    label_pos.get(&label).copied().unwrap_or(usize::MAX)
}

fn kind_descriptor(locals: &[LocalVariableNode], slot: i32) -> String {
    locals
        .iter()
        .find(|local| local.index == slot)
        .map(|local| local.descriptor.clone())
        .unwrap_or_else(|| OBJECT_DESC.to_owned())
}
