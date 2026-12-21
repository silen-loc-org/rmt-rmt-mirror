use super::*;

impl<'a> Code<'a> {
    /// The base and depth of the marker of an inline lambda that is inlined now. `number_marker`
    /// numbers it later, when the lambda is called in the body.
    pub fn pending_marker(&self) -> PendingMarker {
        PendingMarker {
            base: self.marker_base(),
            top: self.marker_scope.is_empty()
                && self.marker_local.is_none()
                && self.frames.is_empty(),
            depth: self.frames.len(),
        }
    }

    /// The number of a marker, taken when its lambda is called. kotlinc numbers the markers in the
    /// order the lambdas are called in the body: `preferred`'s `forEach` marker `$1`, then `match`
    /// `$2` and `by` `$3` (derived from kotlinc output: `accepting15s8b`).
    pub fn number_marker(&mut self, pending: &PendingMarker) -> (String, u32) {
        if pending.top {
            // The method's counter and the counter of its base are one: a `forEach` marker opened in the
            // body of an inline function named as the method takes the number before its lambda's.
            let base_count = self
                .marker_counts
                .get(&pending.base)
                .or_else(|| self.top_marker_counts.get(&pending.base))
                .copied()
                .unwrap_or(0);
            self.method_markers = self.method_markers.max(base_count) + 1;
            self.marker_counts
                .insert(pending.base.clone(), self.method_markers);
            self.top_marker_counts
                .insert(pending.base.clone(), self.method_markers);
            return (
                format!("{}${}", pending.base, self.method_markers),
                self.method_markers,
            );
        }
        // In an expansion of an inline function, the markers are numbered within its base, with a `$iv` per depth.
        let ivs = "$iv".repeat(pending.depth);
        let count = self.marker_counts.entry(pending.base.clone()).or_insert(0);
        *count += 1;
        (format!("{}${count}{ivs}", pending.base), *count)
    }

    pub fn lambda_child(&self, name: &str) -> Code<'a> {
        Code {
            owner: self.owner.clone(),
            function_name: name.to_owned(),
            class_scope: Some(
                self.class_scope
                    .clone()
                    .unwrap_or_else(|| self.function_name.clone()),
            ),
            scope_enclosing: Some(self.scope_enclosing.clone().unwrap_or_else(|| {
                Some((
                    self.enclosing_method
                        .clone()
                        .unwrap_or_else(|| self.function_name.clone()),
                    self.function_descriptor.clone(),
                ))
            })),
            is_lambda: true,
            lambda_owner: self.lambda_owner.clone(),
            types: self.types.clone(),
            shared_locals: self.shared_locals.clone(),
            lateinit_locals: self.lateinit_locals.clone(),
            names: self.names.clone(),
            this_class: self.this_class.clone(),
            outer_field: self.outer_field.clone(),
            outer_chain: self.outer_chain.clone(),
            receiver_name: self.receiver_name.clone(),
            reified: self.reified.clone(),
            // The classes made in a lambda's body (a callable reference's class) are in the scope of
            // the enclosing function's type parameters, which their `Signature`s name.
            type_names: self.type_names.clone(),
            file: self.file,
            ..Code::default()
        }
    }

    /// Declares a captured local as a parameter of a lambda: its table name is the captured
    /// value's (`$name`), and it is in the next free slot from `start`.
    pub fn captured_parameter(
        &mut self,
        id: LocalId,
        name: String,
        descriptor: &str,
        start: usize,
    ) -> u16 {
        let slot = self.skip_holes();
        self.captured_parameters.insert(id);
        self.slots.insert(id, (slot, descriptor.to_owned()));
        self.parameters.push(LocalVariableNode {
            name,
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        });
        self.advance(width(descriptor).into());
        slot
    }

    /// Names a slot that was allocated with `temporary`: a local variable of the table, from `start`
    /// to the end of the method.
    pub fn name_local(&mut self, name: &str, descriptor: &str, slot: u16, start: usize) {
        self.open.push(LocalVariableNode {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        });
    }

    /// Reserves `count` slots after the slots in use, and returns the first of them.
    pub fn reserve(&mut self, count: u32) -> u32 {
        let base = u32::from(self.skip_holes());
        self.advance(count);
        base
    }

    /// Reserves the one gap slot of an inlined `let`-like receiver, and records it for `drop_unused_gaps`.
    pub fn reserve_gap(&mut self) -> u32 {
        let slot = self.reserve(1);
        self.unused_gaps.push(slot as u16);
        slot
    }

    /// Whether an instruction or a table entry of the method uses `gap` (a wide one covers `gap + 1` too).
    pub(super) fn gap_used(&self, gap: u16) -> bool {
        let gap = i32::from(gap);
        let spilled: HashSet<usize> = self
            .spill_sites
            .iter()
            .chain(&self.late_sites)
            .map(|(index, _)| *index)
            .collect();
        let insn_uses = self.insns.iter().enumerate().any(|(index, insn)| {
            if spilled.contains(&index) {
                return false;
            }
            match insn {
                Insn::Var(opcode, slot) => {
                    let size = if matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE)
                    {
                        2
                    } else {
                        1
                    };
                    (*slot..*slot + size).contains(&gap)
                }
                Insn::Iinc(slot, _) => *slot == gap,
                _ => false,
            }
        });
        let table_uses = self
            .closed
            .iter()
            .chain(&self.open)
            .chain(&self.parameters)
            .chain(self.library_open.iter().map(|(_, node)| node))
            .any(|node| {
                let size = if matches!(node.descriptor.as_str(), "J" | "D") {
                    2
                } else {
                    1
                };
                (node.index..node.index + size).contains(&gap)
            });
        insn_uses || table_uses
    }

    /// Drops each reserved gap slot that nothing uses, as kotlinc's `removeUnusedLocalVariables` does for a method
    /// with an inlined call whose arguments are in place (`InplaceArgumentsMethodTransformer`, the first normalization
    /// pass): every slot above it moves down by one, in the instructions, the table and the recorded slots.
    /// Derived from kotlinc output (fixtures `a03`, `a07`, `b38`, `c29`: `it` of an inlined `let` one slot lower when
    /// no later local or temporary takes the gap).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InplaceArgumentsMethodTransformer.kt:transform
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    pub(super) fn drop_unused_gaps(&mut self) {
        let mut gaps: Vec<u16> = std::mem::take(&mut self.unused_gaps)
            .into_iter()
            .filter(|gap| *gap >= self.parameter_end)
            .collect();
        gaps.sort_unstable();
        gaps.dedup();
        for gap in gaps.into_iter().rev() {
            if self.gap_used(gap) {
                continue;
            }
            let gap = i32::from(gap);
            let shift = |slot: i32| {
                if slot > gap && !is_captured_wide_slot(slot) {
                    slot - 1
                } else {
                    slot
                }
            };
            let shift16 = |slot: u16| u16::try_from(shift(i32::from(slot))).unwrap_or(slot);
            for insn in &mut self.insns {
                if let Insn::Var(_, slot) | Insn::Iinc(slot, _) = insn {
                    *slot = shift(*slot);
                }
            }
            for node in self
                .closed
                .iter_mut()
                .chain(self.open.iter_mut())
                .chain(self.parameters.iter_mut())
                .chain(self.library_open.iter_mut().map(|(_, node)| node))
            {
                node.index = shift(node.index);
            }
            self.local_gaps = std::mem::take(&mut self.local_gaps)
                .into_iter()
                .map(|((slot, start), parts)| ((shift(slot), start), parts))
                .collect();
            for slot in self
                .wide_boxes
                .iter_mut()
                .chain(self.captured_wide.iter_mut())
            {
                *slot = shift16(*slot);
            }
            self.marker_max = shift16(self.marker_max);
            for region in &mut self.renumber_regions {
                region.2 = shift16(region.2);
            }
        }
    }

    /// The slots at or after `base` that a local keeps over a freed temporary below it
    /// (`hole_local`), in order: an inline call's frame from `base` skips them.
    pub fn holes_from(&self, base: u32) -> Vec<u16> {
        let mut holes: Vec<u16> = self
            .holes
            .iter()
            .copied()
            .filter(|slot| u32::from(*slot) >= base)
            .collect();
        holes.sort_unstable();
        holes
    }

    /// Advances the first free slot past `count` more slots of a frame that skips `holes`.
    pub fn reserve_more(&mut self, count: usize) {
        // A count past `u32` latches the overflow in `advance` (row 15r44c7e2a).
        self.advance(u32::try_from(count).unwrap_or(u32::MAX));
    }

    /// Adds a local variable whose range has ended, to the table in the order of its ending.
    pub fn push_closed(&mut self, node: LocalVariableNode) {
        self.closed.push(node);
    }

    /// Declares a local that is in `slot`, from `start` (after its store), with the name of the
    /// local.
    pub fn declare_at(&mut self, id: LocalId, descriptor: &str, slot: u16, start: usize) {
        self.slots.insert(id, (slot, descriptor.to_owned()));
        let name = self
            .names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| "<local>".to_owned());
        // A temporary (`<destruct>`, a destructured parameter) has no name in the table.
        if name.starts_with('<') {
            return;
        }
        let node = LocalVariableNode {
            name,
            descriptor: if descriptor == "V" {
                UNIT_OBJECT.to_owned()
            } else {
                descriptor.to_owned()
            },
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        };
        self.open.push(node);
    }

    /// Allocates a temporary of the given descriptor; it is freed by the enclosing scope.
    pub fn temporary(&mut self, descriptor: &str) -> u16 {
        let slot = self.skip_holes();
        self.advance(width(descriptor).into());
        let end = self.slot_end(slot, width(descriptor));
        self.frame_high = self.frame_high.max(end.saturating_sub(1));
        slot
    }

    /// The placeholder slot of a wide `var` that an inlined lambda writes (`captured_wide`): `finish` gives it the
    /// slot after the method's `maxLocals`, so it takes no slot of the scope now.
    /// A wide captured `var` past `CAPTURED_WIDE_LIMIT` is an error: the placeholders are recognized
    /// by `is_captured_wide_slot`, a range of that many slots (row 15r44c7e2a). No placeholder wraps.
    pub fn captured_wide_slot(&mut self) -> Result<u16, String> {
        let slot = u16::try_from(self.captured_wide.len())
            .ok()
            .filter(|index| usize::from(*index) < CAPTURED_WIDE_LIMIT)
            .and_then(|index| CAPTURED_WIDE_BASE.checked_add(index))
            .ok_or_else(|| {
                format!(
                    "more than {CAPTURED_WIDE_LIMIT} wide `var`s captured by inlined lambdas in one method are not lowered (rmt limit, row 15r44c7e2a)"
                )
            })?;
        self.captured_wide.push(slot);
        Ok(slot)
    }

    /// The slot of an inline marker: a temporary that does not count in `frame_high`.
    pub fn marker_temporary(&mut self) -> u16 {
        let slot = self.skip_holes();
        self.advance(1);
        slot
    }

    /// The slot of an inline call's result temporary in an inlined lambda: the highest slot of a value
    /// used so far in the method, when that is above the first free slot. Derived from kotlinc output
    /// (`spillslot15s2`/`spillgrow15s2a`: `map` result in slot 20 after `mapTo`'s spill in slot 20, where
    /// the lambda's parameter in slot 19 is free; `ServerFilters$Cors`: result 22 after the spill in 22).
    pub fn result_temporary(&mut self, descriptor: &str) -> u16 {
        let slot = self.skip_holes().max(self.frame_high);
        let size = width(descriptor);
        self.next_slot = self.slot_end(slot, size);
        self.frame_high = self.frame_high.max(self.next_slot.saturating_sub(1));
        slot
    }

    /// The slot of a local that takes a lambda's value in an inlined body: the slot above the highest one used so
    /// far, the lambda's marker included (derived from kotlinc output, `guard`: `$i$a` is slot 2, `r$iv` slot 3).
    pub fn lambda_value_local(&mut self, descriptor: &str) -> u16 {
        let slot = self
            .skip_holes()
            .max(self.frame_high + 1)
            .max(self.marker_max + 1);
        let size = width(descriptor);
        self.next_slot = self.slot_end(slot, size);
        self.frame_high = self.frame_high.max(self.next_slot.saturating_sub(1));
        slot
    }

    /// The slot of a value spilled under an inlined lambda: a slot that an earlier lambda's spill keeps
    /// (`reserve_spilled`) is taken again, which other temporaries skip (derived from kotlinc output:
    /// `run { map { }.map { } }` spills both maps' destinations in slot 11, while `filterNot`'s
    /// marker after a `map` skips the kept slot, `letmarker15g6dw`).
    /// Moves the first free slot past `slot`, a marker slot that is stored after the values spilled before it.
    pub fn pass_slot(&mut self, slot: u16) {
        if self.next_slot <= slot {
            self.next_slot = slot + 1;
        }
    }

    pub fn spill_temporary(&mut self, descriptor: &str) -> u16 {
        let slot = self.next_slot;
        let width = width(descriptor);
        if (slot..slot + width)
            .all(|taken| self.reserved.contains(&taken) && !self.holes.contains(&taken))
        {
            self.advance(width.into());
            return slot;
        }
        self.temporary(descriptor)
    }

    pub fn set_loop(&mut self, key: u32, continue_label: usize, break_label: usize) {
        self.loops.insert(key, (continue_label, break_label));
        self.loop_depth.insert(key, self.try_frames.len());
        self.loop_jump_base.insert(key, self.jump_stack.len());
    }

    /// Hides the line entry that was written last from the table, after the passes that use it.
    pub(crate) fn hide_last_line(&mut self) {
        if let Some(&(label, _)) = self.lines.last() {
            self.hidden_lines.push(label);
        }
    }

    /// How many inlined bodies (inline function expansions, inlined lambdas, library bodies) the code is in.
    pub(crate) fn inline_depth(&self) -> usize {
        self.frames.len() + self.inline_lambda_depth + self.library_depth
    }

    /// Whether a `try` with a `finally` is open above the `depth` of `try_frames`.
    pub(crate) fn finally_above(&self, depth: usize) -> bool {
        self.try_frames[depth.min(self.try_frames.len())..]
            .iter()
            .any(|frame| frame.finally.is_some() || frame.library_finally.is_some())
    }

    /// Opens the `try` of a library body (`use`) around an inlined lambda, whose `finally` is the body's own bytecode
    /// (`library_finally`). Returns its id; `pop_library_try` closes it (row 15h243b1).
    pub(crate) fn push_library_try(&mut self, finally: Result<Vec<Insn>, String>) -> u32 {
        self.try_seq += 1;
        let id = self.try_seq;
        self.try_frames.push(TryFrame {
            id,
            finally: None,
            library_finally: Some(finally),
            open_base: self.open.len(),
        });
        self.try_gaps.insert(id, Vec::new());
        id
    }

    /// Closes the library `try` of `id` and returns the gaps of its handlers: the labels of each `finally` copy a
    /// return out of the lambda made (`unwind_finally`).
    pub(crate) fn pop_library_try(&mut self, id: u32) -> Vec<(usize, usize)> {
        if let Some(at) = self.try_frames.iter().rposition(|frame| frame.id == id) {
            self.try_frames.truncate(at);
        }
        self.try_gaps.remove(&id).unwrap_or_default()
    }

    /// The `try_frames` depth of a loop, for a jump to it.
    pub(crate) fn loop_depth_of(&self, key: u32) -> usize {
        self.loop_depth.get(&key).copied().unwrap_or(0)
    }

    /// Splits the local variables in scope above the `try` of `base` (the open locals when it began) around
    /// a copy of its `finally` block, which runs from `start` to `restart`.
    /// Opens a local of an inlined library body at its start: it is in scope from there, with the `try`s begun so far.
    pub(crate) fn open_library_local(&mut self, node: LocalVariableNode) {
        self.library_open.push((self.try_seq, node));
    }

    /// Closes the local of an inlined library body with this slot and start.
    pub(crate) fn close_library_local(&mut self, index: i32, start: usize) {
        if let Some(at) = self
            .library_open
            .iter()
            .position(|(_, node)| node.index == index && node.start == start)
        {
            self.library_open.remove(at);
        }
    }

    /// Splits the locals of the inlined library bodies that were declared after the `try` of `try_id` began
    /// around a copy of its `finally` block, as `split_locals_at_copy` does for the locals of `open`.
    pub(super) fn split_library_locals_at_copy(
        &mut self,
        try_id: u32,
        start: usize,
        restart: usize,
    ) {
        for (seq, node) in &self.library_open {
            if *seq >= try_id {
                self.local_gaps
                    .entry((node.index, node.start))
                    .or_default()
                    .push((start, restart));
            }
        }
    }

    pub(super) fn split_locals_at_copy(&mut self, base: usize, start: usize, restart: usize) {
        for node in &self.open[base.min(self.open.len())..] {
            let gaps = self.local_gaps.entry((node.index, node.start)).or_default();
            // Two `finally` blocks copied for one return (a `try` in a `try`) split the variables at the same gap.
            if !gaps.contains(&(start, restart)) {
                gaps.push((start, restart));
            }
        }
    }

    /// Keeps the `goto`s to `end` when the code from `from` tests a condition. kotlinc keeps the `goto` of a `return` that
    /// follows a test in an inline body that ends unreachable (`while (true) { if (i > n) return i }`), with the call's
    /// line after the end label; the `goto` of an unconditional `return` (`while (true) { return 1 }`) is removed.
    /// Derived from kotlinc output: probes `c`, `e` and `f` of row 15h251d (`countUp`, `cc`, `lp2`, `lp3` keep it;
    /// `loopy` does not).
    pub(crate) fn keep_gotos_if_branched(&mut self, from: usize, end: usize) {
        let branched = self.insns[from.min(self.insns.len())..]
            .iter()
            .any(|insn| matches!(insn, Insn::Jump(opcode, _) if *opcode != op::GOTO));
        if branched {
            self.kept_gotos.insert(end);
        }
    }

    /// Whether the code so far jumps to `label` (a `break` of a loop jumps to the loop's end label).
    pub(crate) fn jumps_to(&self, label: usize) -> bool {
        self.insns
            .iter()
            .any(|insn| matches!(insn, Insn::Jump(_, target) if *target == label))
    }

    pub fn loop_labels(&self, key: u32) -> Result<(usize, usize), String> {
        self.loops
            .get(&key)
            .copied()
            .ok_or_else(|| "a jump out of a loop is not lowered yet".to_owned())
    }

    /// The code, whose variables end at the label `end` (the end of the method) unless their scope
    /// closed before. The table lists the closed scopes first, then the open locals, then the
    /// parameters, as kotlinc writes it.
    /// Removes the `nop` that ends the code so far, if there is one, and says whether it did.
    pub fn drop_last_nop(&mut self) -> bool {
        // The labels after the `nop` (the end of its expansion) stay where they are.
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        if matches!(self.insns[at], Insn::Op(op::NOP)) {
            self.insns.remove(at);
            return true;
        }
        false
    }

    /// Removes the `nop` (or the optional `nop`) that ends the code so far, if there is one (labels after it
    /// stay), and says whether it did.
    pub fn drop_last_optional_nop(&mut self) -> bool {
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        if matches!(self.insns[at], Insn::Op(op::NOP | OPTIONAL_NOP)) {
            self.insns.remove(at);
            return true;
        }
        false
    }

    /// The number of instructions so far, which names the place of the next one.
    /// Whether an instruction from `start` on returns from the method (`areturn`, `ireturn`, `return`).
    pub fn returns_since(&self, start: usize) -> bool {
        self.insns[start.min(self.insns.len())..]
            .iter()
            .any(|insn| matches!(insn, Insn::Op(op::IRETURN..=op::RETURN)))
    }

    pub fn insn_count(&self) -> usize {
        self.insns.len()
    }

    /// Records that an inline lambda's marker is at a slot.
    pub fn note_marker(&mut self, slot: u16) {
        self.marker_max = self.marker_max.max(slot);
    }

    /// kotlinc's temporary-value elimination for the store at `store`: when the next instruction
    /// (after labels that no jump goes to, and `nop`s) loads the stored slot, and nothing reads the
    /// slot again before it is written, both go and the value stays on the stack.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:optimizeTemporaryVals
    pub fn eliminate_temporary(&mut self, store: usize, allow_swap: bool) -> bool {
        let Some(Insn::Var(store_opcode, slot)) = self.insns.get(store).cloned() else {
            return false;
        };
        if !(op::ISTORE..=op::ASTORE).contains(&store_opcode) {
            return false;
        }
        let load_opcode = store_opcode - (op::ISTORE - op::ILOAD);
        let targets: HashSet<usize> = self
            .insns
            .iter()
            .flat_map(|insn| match insn {
                Insn::Jump(_, label) => vec![*label],
                Insn::TableSwitch {
                    default, labels, ..
                }
                | Insn::LookupSwitch {
                    default, labels, ..
                } => std::iter::once(*default)
                    .chain(labels.iter().copied())
                    .collect(),
                _ => Vec::new(),
            })
            .chain(self.handlers.iter().map(|handler| handler.handler))
            .collect();
        // A line entry between the store and another load keeps the temporary from becoming a
        // `swap` (derived from kotlinc output: `?.let(lookup)` on a line of its own stores the
        // receiver, marks the line, then loads `lookup` and the receiver).
        let line_labels: HashSet<usize> = self.lines.iter().map(|&(label, _)| label).collect();
        let mut lined = false;
        let mut load = store + 1;
        while let Some(insn) = self.insns.get(load) {
            match insn {
                Insn::Label(label) if !targets.contains(label) => {
                    lined |= line_labels.contains(label);
                }
                Insn::Op(op::NOP | OPTIONAL_NOP) => {}
                _ => break,
            }
            load += 1;
        }
        // `astore t; aload x; aload t` is `aload x; swap`.
        let mut swap_after: Option<usize> = None;
        if allow_swap
            && !lined
            && store_opcode == op::ASTORE
            && matches!(self.insns.get(load), Some(Insn::Var(op::ALOAD, x)) if *x != slot)
            && matches!(self.insns.get(load + 1), Some(Insn::Var(op::ALOAD, s)) if *s == slot)
        {
            swap_after = Some(load);
            load += 1;
        }
        if !matches!(self.insns.get(load), Some(Insn::Var(opcode, s)) if *opcode == load_opcode && *s == slot)
        {
            return false;
        }
        for insn in &self.insns[load + 1..] {
            match insn {
                Insn::Var(opcode, s) if *s == slot => {
                    if (op::ILOAD..=op::ALOAD).contains(opcode) {
                        return false;
                    }
                    break;
                }
                Insn::Iinc(s, _) if *s == slot => return false,
                _ => {}
            }
        }
        if let Some(at) = swap_after {
            // The load of `t` becomes the `swap`.
            self.insns[load] = Insn::Op(op::SWAP);
            let _ = at;
            self.insns.remove(store);
            let shift = |index: usize| if index > store { index - 1 } else { index };
            for site in self
                .spill_sites
                .iter_mut()
                .chain(self.inner_spills.iter_mut())
            {
                site.0 = shift(site.0);
            }
            self.trailing_inline_only_nop = self.trailing_inline_only_nop.map(shift);
            return true;
        }
        self.insns.remove(load);
        self.insns.remove(store);
        let shift = |index: usize| {
            if index > load {
                index - 2
            } else if index > store {
                index - 1
            } else {
                index
            }
        };
        for site in self
            .spill_sites
            .iter_mut()
            .chain(self.inner_spills.iter_mut())
        {
            site.0 = shift(site.0);
        }
        self.trailing_inline_only_nop = self.trailing_inline_only_nop.map(shift);
        true
    }

    /// Whether the value on top of the stack is known not to be null on every path that reaches
    /// the end of the code, as kotlinc's nullability analysis knows it: a new object, a string
    /// constant, a local whose last store is one of those, or a local read where its `ifnonnull`
    /// test jumped (`getOrPut(k) { N() }`'s merged value). Straight-line paths only.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
    pub fn stack_top_not_null(&self) -> bool {
        let insns = &self.insns;
        let skippable =
            |insn: &Insn| matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP));
        let jumps_to = |label: usize| -> Vec<usize> {
            insns
                .iter()
                .enumerate()
                .filter(|(_, insn)| matches!(insn, Insn::Jump(_, target) if *target == label))
                .map(|(at, _)| at)
                .collect()
        };
        // The producers of the value at `end` (exclusive): the fallthrough one and those of the
        // `goto`s to the labels passed on the way back.
        fn producers(
            insns: &[Insn],
            end: usize,
            skippable: &dyn Fn(&Insn) -> bool,
            jumps_to: &dyn Fn(usize) -> Vec<usize>,
        ) -> Option<Vec<usize>> {
            let mut at = end;
            let mut found = Vec::new();
            while at > 0 {
                at -= 1;
                let insn = &insns[at];
                if let Insn::Label(label) = insn {
                    for jump in jumps_to(*label) {
                        if !matches!(insns[jump], Insn::Jump(op::GOTO, _)) {
                            return None;
                        }
                        let before = insns[..jump].iter().rposition(|insn| !skippable(insn))?;
                        found.push(before);
                    }
                    continue;
                }
                if skippable(insn) {
                    continue;
                }
                if matches!(insn, Insn::Jump(op::GOTO, _)) {
                    return Some(found);
                }
                found.push(at);
                return Some(found);
            }
            None
        }
        fn not_null(
            insns: &[Insn],
            at: usize,
            skippable: &dyn Fn(&Insn) -> bool,
            jumps_to: &dyn Fn(usize) -> Vec<usize>,
        ) -> bool {
            match &insns[at] {
                Insn::Ldc(kt_asm::symbols::Constant::String(_)) => true,
                Insn::Method(op::INVOKESPECIAL, _, name, _, _) if name == "<init>" => true,
                Insn::Var(op::ALOAD, slot) => {
                    // Reached only from `aload slot; ifnonnull` jumps (after an unconditional
                    // jump), or after the last store of a known value.
                    let start = insns[..at]
                        .iter()
                        .rposition(|insn| !matches!(insn, Insn::Label(_)));
                    let labels: Vec<usize> = insns[start.map_or(0, |s| s + 1)..at]
                        .iter()
                        .filter_map(|insn| match insn {
                            Insn::Label(label) => Some(*label),
                            _ => None,
                        })
                        .collect();
                    let entries: Vec<usize> = labels.iter().flat_map(|l| jumps_to(*l)).collect();
                    let unreachable_before = start.is_some_and(|s| {
                        matches!(
                            insns[s],
                            Insn::Jump(op::GOTO, _) | Insn::Op(op::ARETURN | op::ATHROW)
                        )
                    });
                    if unreachable_before && !entries.is_empty() {
                        return entries.iter().all(|jump| {
                            matches!(insns[*jump], Insn::Jump(op::IFNONNULL, _))
                                && insns[..*jump]
                                    .iter()
                                    .rposition(|insn| !skippable(insn))
                                    .is_some_and(|b| matches!(insns[b], Insn::Var(op::ALOAD, s) if s == *slot))
                        });
                    }
                    if !entries.is_empty() {
                        return false;
                    }
                    // The last store of the slot, on straight-line code.
                    let mut back = at;
                    while back > 0 {
                        back -= 1;
                        match &insns[back] {
                            Insn::Label(label) if !jumps_to(*label).is_empty() => return false,
                            Insn::Jump(..)
                            | Insn::TableSwitch { .. }
                            | Insn::LookupSwitch { .. } => {
                                return false;
                            }
                            Insn::Var(op::ASTORE, s) if s == slot => {
                                return insns[..back]
                                    .iter()
                                    .rposition(|insn| !skippable(insn))
                                    .is_some_and(|b| {
                                        !matches!(insns[b], Insn::Var(op::ALOAD, _))
                                            && not_null(insns, b, skippable, jumps_to)
                                    });
                            }
                            _ => {}
                        }
                    }
                    false
                }
                _ => false,
            }
        }
        match producers(insns, insns.len(), &skippable, &jumps_to) {
            Some(found) if !found.is_empty() => found
                .into_iter()
                .all(|at| not_null(insns, at, &skippable, &jumps_to)),
            _ => false,
        }
    }

    /// A `nop` that kotlinc writes before its cleanup (the end of an inlined lambda or of an inline
    /// body's `return`), which `finish` keeps only where the debugger needs it.
    /// Moves the line just written (its label, last) before the labels that precede it, right after
    /// the last instruction.
    pub fn move_line_before_labels(&mut self) {
        let Some(Insn::Label(label)) = self.insns.last().cloned() else {
            return;
        };
        let at = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            .map_or(0, |at| at + 1);
        self.insns.pop();
        self.insns.insert(at, Insn::Label(label));
    }

    pub fn optional_nop(&mut self) {
        self.insns.push(Insn::Op(OPTIONAL_NOP));
    }

    /// The `nop` of a lambda's `return` before a merged value's cast, marked with the call's `line`: kotlinc
    /// keeps it because a line starts at it (`line 4: 46` of `R.a`, probe `getorelse15u41k1b`). It goes after
    /// the labels that end the lambda's locals (they end before the `nop`) and before the other labels, so
    /// the join's jump goes past it (`nop; goto end` of `processReturns`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:processReturns
    pub fn optional_nop_before_labels_at(&mut self, line: u32) {
        let ends: Vec<usize> = self.closed.iter().map(|node| node.end).collect();
        let mut at = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            .map_or(0, |at| at + 1);
        let mut scan = at;
        while let Some(Insn::Label(found)) = self.insns.get(scan) {
            if ends.contains(found) {
                at = scan + 1;
            }
            scan += 1;
        }
        let label = self.new_label();
        self.insns.insert(at, Insn::Label(label));
        self.insns.insert(at + 1, Insn::Op(OPTIONAL_NOP));
        // The entry goes before the line entries of the labels after it (written earlier, at the body's end), as
        // kotlinc's table is in offset order: the `nop` is the line's start, and the labels after it start the next.
        let position = |found: usize| {
            self.insns
                .iter()
                .position(|insn| matches!(insn, Insn::Label(l) if *l == found))
        };
        let before = self.lines.len();
        let after = self
            .lines
            .iter()
            .position(|(other, _)| position(*other).is_some_and(|pos| pos > at));
        self.lines.push((label, line));
        if let Some(index) = after
            && index < before
        {
            let entry = self.lines.pop().expect("the pushed line entry");
            self.lines.insert(index, entry);
        }
        self.nop_initializer_line = true;
        self.nop_marked_label = Some(label);
        self.trailing_inline_only_nop = None;
    }

    /// The end of a lambda's scope that closes right after the `nop` of `optional_nop_before_labels_at`: the
    /// locals end before that `nop`, as kotlinc's do. Else here.
    pub fn scope_body_end(&mut self) -> usize {
        if let Some(label) = self.nop_marked_label.take()
            && let Some(pos) = self
                .insns
                .iter()
                .position(|insn| matches!(insn, Insn::Label(l) if *l == label))
        {
            let mut tail = self.insns[pos + 1..]
                .iter()
                .filter(|insn| !matches!(insn, Insn::Label(_)));
            if matches!(tail.next(), Some(Insn::Op(OPTIONAL_NOP))) && tail.next().is_none() {
                return label;
            }
        }
        self.here()
    }

    /// An optional `nop` that keeps the bookkeeping of `op(NOP)`: the last expansion's `nop` is no longer
    /// trailing, and the carried line is written, as `op` does.
    pub fn optional_nop_op(&mut self) {
        self.trailing_inline_only_nop = None;
        self.line_after_expansion = false;
        self.write_carried_line();
        self.insns.push(Insn::Op(OPTIONAL_NOP));
    }

    /// The `nop` that ends the last `@InlineOnly` expansion, when a discarded value is popped right
    /// after it (labels only between): it becomes optional, so the line-range cleanup keeps it only
    /// when it is the only instruction of its line (`with(StringBuilder()) { append("a") }; println(1)`,
    /// probe `a3i`). Derived from kotlinc output.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantNopsCleanupMethodTransformer.kt:transform
    pub fn optional_expansion_nop(&mut self) {
        if let Some(nop) = self.trailing_inline_only_nop
            && matches!(self.insns.get(nop), Some(Insn::Op(op::NOP)))
            && self.insns[nop + 1..]
                .iter()
                .all(|insn| matches!(insn, Insn::Label(_)))
        {
            self.insns[nop] = Insn::Op(OPTIONAL_NOP);
        }
    }

    pub fn finish(mut self, end: usize) -> CodeNode {
        // Past 65535 slots the slots are saturated, so the method is not laid out: the class writer refuses
        // it (row 15r44c7e1), and nothing below reads the wrapped numbering.
        if self.slot_overflow {
            return CodeNode {
                label_count: self.label_count,
                insns: Vec::new(),
                handlers: Vec::new(),
                lines: Vec::new(),
                locals: Vec::new(),
                inline_refs: Vec::new(),
                slot_overflow: true,
            };
        }
        self.drop_unused_gaps();
        let gaps = std::mem::take(&mut self.local_gaps);
        let mut locals = Vec::new();
        // The first part of each closed local is listed in the order of its ending; the parts after a copy's
        // gap follow them, in reverse order (kotlinc's `splitLocalVariableRangesByFinallyBlocks` tables).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:writeLocalVariablesInTable
        // (a scope writes each variable's parts together); the `$`-named locals keep the order of `fin15u22f1a` (row 15u45caa).
        let closed = std::mem::take(&mut self.closed);
        let batches = std::mem::take(&mut self.closed_batches);
        let mut contiguous = vec![false; closed.len()];
        let mut from = 0;
        for &to in &batches {
            let batch = &closed[from.min(closed.len())..to.min(closed.len())];
            let split = batch
                .iter()
                .filter(|node| gaps.contains_key(&(node.index, node.start)))
                .count();
            let user = batch.iter().all(|node| !node.name.contains('$'));
            // One split scope is written together too: `left` and `e` of `attempt` in the sweep `a06` (row 15u47caa,
            // derived from kotlinc output, fixture `lvtorder15u47caa`).
            if split >= 1 && user {
                for flag in &mut contiguous[from.min(closed.len())..to.min(closed.len())] {
                    *flag = true;
                }
            }
            from = to;
        }
        let mut tails = Vec::new();
        for (node, whole) in closed.into_iter().zip(contiguous) {
            if whole {
                locals.extend(split_local(node, &gaps));
            } else {
                let mut parts = split_local(node, &gaps).into_iter();
                locals.extend(parts.next());
                tails.push(parts.collect::<Vec<_>>());
            }
        }
        for group in tails.into_iter().rev() {
            locals.extend(group);
        }
        for mut node in std::mem::take(&mut self.open)
            .into_iter()
            .chain(std::mem::take(&mut self.parameters))
        {
            node.end = end;
            locals.extend(split_local(node, &gaps));
        }
        let inline_refs = self.inline_refs.clone();

        // The spilled values of the top-level inline calls take the slots after the highest marker of
        // the method, and after every other local, as kotlinc's `FixStackMethodTransformer` numbers
        // them from the method's `maxLocals`.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/FixStackMethodTransformer.kt:transform
        // The inlined lambda bodies are renumbered first, as kotlinc's inliner does when it copies
        // them (`LocalVariablesSorter`); the widened boxes shift every slot above them afterwards,
        // in the whole method (`RedundantBoxingMethodTransformer.buildVariablesRemapping`), so a body
        // before the box keeps the hole the shift makes.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:buildVariablesRemapping
        let spill_indices: std::collections::HashSet<usize> = self
            .spill_sites
            .iter()
            .chain(&self.late_sites)
            .map(|(index, _)| *index)
            .collect();
        let shift = wide_box_shift(&self.wide_boxes);
        // kotlinc's `maxLocals` counts the inlined frames as they were before the lambda bodies were
        // renumbered.
        let pre_max_locals = self
            .insns
            .iter()
            .enumerate()
            .filter(|(index, _)| !spill_indices.contains(index))
            .filter_map(|(_, insn)| match insn {
                Insn::Var(_, slot) | Insn::Iinc(slot, _) if is_captured_wide_slot(*slot) => None,
                Insn::Var(opcode, slot) => Some(
                    *slot as u16
                        + if matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE) {
                            2
                        } else {
                            1
                        },
                ),
                Insn::Iinc(slot, _) => Some(*slot as u16 + 1),
                _ => None,
            })
            .chain(
                locals
                    .iter()
                    .filter(|local| !is_captured_wide_slot(local.index))
                    .map(|local| {
                        local.index as u16
                            + if matches!(local.descriptor.as_str(), "J" | "D") {
                                2
                            } else {
                                1
                            }
                    }),
            )
            .max()
            .unwrap_or(0);

        let max_locals = self
            .insns
            .iter()
            .enumerate()
            .filter(|(index, _)| !spill_indices.contains(index))
            .filter_map(|(_, insn)| match insn {
                Insn::Var(_, slot) | Insn::Iinc(slot, _) if is_captured_wide_slot(*slot) => None,
                Insn::Var(opcode, slot) => Some(
                    shift(*slot) as u16
                        + if matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE) {
                            2
                        } else {
                            1
                        },
                ),
                Insn::Iinc(slot, _) => Some(shift(*slot) as u16 + 1),
                _ => None,
            })
            .chain(
                locals
                    .iter()
                    .filter(|local| !is_captured_wide_slot(local.index))
                    .map(|local| {
                        shift(local.index) as u16
                            + if matches!(local.descriptor.as_str(), "J" | "D") {
                                2
                            } else {
                                1
                            }
                    }),
            )
            .max()
            .unwrap_or(0);
        let line_labels: HashSet<usize> = self.lines.iter().map(|&(label, _)| label).collect();
        let (insns, locals, remap) = renumber_lambda_bodies(
            self.insns,
            locals,
            &self.renumber_regions,
            &line_labels,
            &spill_indices,
            &self.inner_spills,
            &self.wide_boxes,
        );
        let mut spill_sites = self.spill_sites;
        let mut late_sites = self.late_sites;
        for site in spill_sites.iter_mut().chain(late_sites.iter_mut()) {
            site.0 = remap.get(site.0).copied().unwrap_or(site.0);
        }
        // The spills are numbered before the boxes are unboxed: kotlinc's normalization passes (`FixStack`) run before
        // its optimization passes (`RedundantBoxingMethodTransformer`), so their base is the method's largest slot in
        // the numbering before the shift.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/OptimizationMethodVisitor.kt:performTransformations
        let pre_renumbered_max = insns
            .iter()
            .enumerate()
            .filter(|(index, _)| !spill_sites.iter().any(|(site, _)| site == index))
            .filter_map(|(_, insn)| match insn {
                Insn::Var(opcode, slot) if !is_captured_wide_slot(*slot) => {
                    Some(*slot as u16 + if wide_op(*opcode) { 2 } else { 1 })
                }
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let (mut insns, locals) = widen_wide_boxes(insns, locals, &shift);
        // The body's locals are numbered by now: the top-level spills start above them too.
        let spill_base = (self.marker_max + 1)
            .max(pre_max_locals)
            .max(pre_renumbered_max);
        let mut spill_end = spill_base;
        for (index, offset) in &spill_sites {
            if let Insn::Var(opcode, slot) = &mut insns[*index] {
                *slot = shift(i32::from(spill_base + offset));
                let wide = matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE);
                spill_end = spill_end.max(spill_base + offset + if wide { 2 } else { 1 });
            }
        }
        // The wide captured `var`s take the slots after `maxLocals`, in their declaration order. The spills are
        // numbered first (kotlinc's FixStack runs before the optimization passes), so a captured `var` of a `when`
        // branch goes after a value spilled under the branch (derived from kotlinc output, probe `p12` of row
        // 15h242c: `st` is spilled to slot 10 and the branch's `var r` is slot 11, `maxLocals` 13).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/CapturedVarsOptimizationMethodTransformer.kt:assignLocalVars
        let placed_base = if spill_sites.is_empty() {
            max_locals
        } else {
            max_locals.max(spill_end)
        };
        let Some((mut insns, locals)) =
            place_captured_wide(insns, locals, &self.captured_wide, placed_base)
        else {
            // The placed wide `var`s pass 65535 slots: the class writer refuses the method (row 15r44c7e2a).
            return CodeNode {
                label_count: self.label_count,
                insns: Vec::new(),
                handlers: Vec::new(),
                lines: Vec::new(),
                locals: Vec::new(),
                inline_refs: Vec::new(),
                slot_overflow: true,
            };
        };
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/UninitializedStoresProcessor.kt:run
        for (index, offset) in &late_sites {
            if let Insn::Var(_, slot) = &mut insns[*index] {
                *slot = shift(i32::from(spill_end + offset));
            }
        }
        // The spill sites are instruction indices, so the `nop`s go after they are rewritten.
        // kotlinc's redundant null check elimination runs first: a null test of a box is decided.
        let insns = crate::box_null_tests::remove_box_null_tests(insns, self.parameter_end);
        // kotlinc's nullability analysis (`NullabilityInterpreter`) decides an `instanceof` of a not-null
        // value of its own class; a method with a reified marker keeps them (as the casts do).
        let insns = if self.reified_marker {
            insns
        } else {
            crate::redundant_cast::remove_not_null_instanceofs(
                insns,
                &locals,
                &self.handlers,
                &self.lines,
                self.parameter_end,
            )
        };
        // kotlinc's constant condition elimination runs before its redundant boxing elimination: a boxed
        // literal is not a constant to it.
        let optimizable = crate::constant_condition::has_optimizable_conditions(&insns);
        let insns = crate::constant_condition::fold_constant_conditions(insns, &self.handlers);
        let insns = crate::constant_condition::write_instanceof_true(insns);
        let insns = remove_box_unbox(insns);
        let (insns, locals) = remove_boxed_locals(insns, locals, self.parameter_end);
        let insns = remove_null_casts(insns);
        let insns = simplify_known_safe_call_patterns(insns, &self.lines, &self.handlers, &locals);
        let insns = optimize_temporary_vals(insns, &locals, &self.handlers, self.parameter_end);
        let insns = remove_nops_before_goto(insns, &self.handlers);
        let (insns, lines) = eliminate_handler_result_temporaries(
            insns,
            &locals,
            &self.handlers,
            self.parameter_end,
            optimizable,
            self.lines,
        );
        let insns = remove_new_object_null_tests(insns, &locals);
        let (insns, locals) = remove_unused_local_variables(insns, locals, self.parameter_end);
        let lines = drop_loop_repeated_lines(&insns, lines);
        let (insns, lines, handlers) =
            eliminate_dead_code(insns, lines, self.handlers, &locals, &self.unvisited_lines);
        // The `break` of a `tailrec` body's loop is a `goto` that kotlinc keeps (`TailrecLowering`).
        let kept: HashSet<usize> = self
            .tailrec
            .as_ref()
            .map(|tail| tail.breaks.iter().copied().collect())
            .unwrap_or_default();
        let kept: HashSet<usize> = kept.union(&self.kept_gotos).copied().collect();
        let insns = remove_redundant_gotos(insns, &lines, &kept);
        let (insns, lines, handlers) =
            eliminate_dead_code(insns, lines, handlers, &locals, &self.unvisited_lines);
        // A temporary whose only store was dead code (the value of a `try` that ends in `throw`) is unused once the
        // dead code goes: the slots after it move down, as kotlinc's optimizer renumbers them (derived from kotlinc
        // output, probe `k`: `finally` rethrow temporary in slot 0).
        let (insns, locals) = remove_unused_local_variables(insns, locals, self.parameter_end);
        let lines = drop_duplicate_lines(&insns, lines, &self.kept_line_labels);
        let lines = drop_box_line_repeats(&insns, lines, &handlers);
        let insns = remove_redundant_nops(insns, &lines, &locals, &handlers);
        let referenced = label_references(&insns, &lines, &handlers, &locals);
        let insns = negate_jumps_over_gotos(insns, &referenced);
        // kotlinc's redundant-cast elimination runs last, and not in a method with a reified marker.
        let insns = if self.reified_marker {
            insns
        } else {
            crate::redundant_cast::remove_redundant_checkcasts(
                insns,
                &locals,
                &handlers,
                &lines,
                self.parameter_end,
            )
        };
        // A range with no instruction in it is not written: the class writer leaves out the exception
        // table entries of empty ranges, which a `finally` copy between two gaps leaves (`r4`).
        let handlers = drop_empty_handlers(&insns, handlers);
        // The lines hidden by `hide_last_line` take part in the passes above, as the `nop`s they keep depend on them,
        // and are not written.
        let lines = lines
            .into_iter()
            .filter(|(label, _)| !self.hidden_lines.contains(label))
            .collect();
        CodeNode {
            label_count: self.label_count,
            insns,
            handlers,
            lines,
            locals,
            inline_refs,
            slot_overflow: self.slot_overflow,
        }
    }

    pub fn push_int(&mut self, value: i32) {
        match value {
            -1..=5 => self.op(op::ICONST_0 + value),
            -128..=127 => self.insn(Insn::IntOp(op::BIPUSH, value)),
            -32768..=32767 => self.insn(Insn::IntOp(op::SIPUSH, value)),
            _ => self.insn(Insn::Ldc(Constant::Int(value))),
        }
    }

    pub fn load(&mut self, descriptor: &str, slot: u16) {
        self.insn(Insn::Var(load_opcode(descriptor), i32::from(slot)));
    }

    pub fn store(&mut self, descriptor: &str, slot: u16) {
        // A new value of the slot is not known to be checked.
        self.checked_platform_slots.remove(&i32::from(slot));
        self.insn(Insn::Var(store_opcode(descriptor), i32::from(slot)));
    }

    /// The return of a value of this descriptor (`RETURN` for `V`).
    pub fn return_value(&mut self, descriptor: &str) {
        // The value of an `@InlineOnly` call is returned without the `nop` that ends its expansion.
        if std::mem::take(&mut self.expansion_inline_only) {
            self.drop_last_nop();
        }
        self.op(match descriptor {
            "V" => op::RETURN,
            "J" => op::LRETURN,
            "F" => op::FRETURN,
            "D" => op::DRETURN,
            d if is_primitive_int(d) => op::IRETURN,
            _ => op::ARETURN,
        });
    }
}

/// Whether a `var` of `zero`'s kind that an inlined lambda writes, initialized with `value`, keeps one store: an `Int`,
/// `Long` or `Double` initialized with the constant zero (kotlinc writes the zero store and the initializer's identical
/// pair once; derived from kotlinc output: `var r = 0` in `repeat { r = r + 2 }` and `var x = 0` in `sumOf { x += it }`,
/// sweep `v28`; `var r = 0L`, probe `q5`; `var r = 0.0`, probe `d1`; `var s: String? = null`, probe `s1`).
pub(super) fn zero_store_once(zero: &str, value: &Expr<'_>) -> bool {
    match (zero, value) {
        (
            "I",
            Expr::Const {
                value: kt_front::fir::Constant::Int(0),
                ..
            },
        )
        | (
            "J",
            Expr::Const {
                value: kt_front::fir::Constant::Long(0),
                ..
            },
        ) => true,
        (
            "D",
            Expr::Const {
                value: kt_front::fir::Constant::Double(zero),
                ..
            },
        ) => *zero == 0.0 && zero.is_sign_positive(),
        (
            "F",
            Expr::Const {
                value: kt_front::fir::Constant::Float(zero),
                ..
            },
        ) => *zero == 0.0 && zero.is_sign_positive(),
        // `var b = false`, `var c = '\u0000'`, `var s: Short = 0` and `var b: Byte = 0` (row 15r44c3a, probes
        // `c3b`, `c3s`; the initializer is the default of the kind, as in `defineSharedValue`).
        (
            "Z",
            Expr::Const {
                value: kt_front::fir::Constant::Boolean(false),
                ..
            },
        )
        | (
            "C",
            Expr::Const {
                value: kt_front::fir::Constant::Char(0),
                ..
            },
        )
        | (
            "S",
            Expr::Const {
                value: kt_front::fir::Constant::Short(0) | kt_front::fir::Constant::Int(0),
                ..
            },
        )
        | (
            "B",
            Expr::Const {
                value: kt_front::fir::Constant::Byte(0) | kt_front::fir::Constant::Int(0),
                ..
            },
        ) => true,
        (
            d,
            Expr::Const {
                value: kt_front::fir::Constant::Null,
                ..
            },
        ) => d.starts_with('L') || d.starts_with('['),
        _ => false,
    }
}

/// Whether a slot is a placeholder of a wide captured `var`.
pub(crate) fn is_captured_wide_slot(slot: i32) -> bool {
    (i32::from(CAPTURED_WIDE_BASE)..i32::from(CAPTURED_WIDE_BASE) + 0x100).contains(&slot)
}

/// Gives each placeholder slot of a wide captured `var` its slot: after `max_locals`, one after another in
/// declaration order, each two slots wide.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/CapturedVarsOptimizationMethodTransformer.kt:assignLocalVars
///
/// `None` when the placed slots pass the JVM's 65535 slots (JVMS 4.11, row 15r44c7e2a); the caller
/// latches `slot_overflow`.
pub(super) fn place_captured_wide(
    insns: Vec<Insn>,
    locals: Vec<LocalVariableNode>,
    placeholders: &[u16],
    max_locals: u16,
) -> Option<(Vec<Insn>, Vec<LocalVariableNode>)> {
    if placeholders.is_empty() {
        return Some((insns, locals));
    }
    let mut placed: HashMap<i32, i32> = HashMap::new();
    // Widened: `max_locals + 2` in `u16` overflows at 65534 (row 15r44c7e2a).
    let mut next = u32::from(max_locals);
    for placeholder in placeholders {
        if next + 2 > MAX_SLOTS {
            return None;
        }
        placed.insert(i32::from(*placeholder), next as i32);
        next += 2;
    }
    let insns = insns
        .into_iter()
        .map(|insn| match insn {
            // A real slot that falls in the placeholder range is not a placeholder: it keeps its number.
            Insn::Var(opcode, slot) if is_captured_wide_slot(slot) => {
                Insn::Var(opcode, placed.get(&slot).copied().unwrap_or(slot))
            }
            other => other,
        })
        .collect();
    let locals = locals
        .into_iter()
        .map(|mut local| {
            if let Some(slot) = placed.get(&local.index) {
                local.index = *slot;
            }
            local
        })
        .collect();
    Some((insns, locals))
}

pub(super) fn wide_op(opcode: i32) -> bool {
    matches!(opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE)
}

pub(super) fn renumber_lambda_bodies(
    mut insns: Vec<Insn>,
    mut locals: Vec<LocalVariableNode>,
    regions: &[(usize, usize, u16)],
    line_labels: &HashSet<usize>,
    spilled: &HashSet<usize>,
    inner_spills: &[(usize, u16)],
    wide_boxes: &[u16],
) -> (Vec<Insn>, Vec<LocalVariableNode>, Vec<usize>) {
    let position = |insns: &[Insn], label: usize| {
        insns
            .iter()
            .position(|insn| matches!(insn, Insn::Label(l) if *l == label))
    };
    let wide = |opcode: i32| matches!(opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE);
    // The spills of a body are numbered before its locals are mapped: at the node's `maxLocals` (the
    // highest slot of the body's own locals, which the spills do not count) plus their offset.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/FixStackMethodTransformer.kt:transform
    let mut numbered: HashSet<usize> = HashSet::new();
    for &(start, end, base) in regions {
        let (Some(from), Some(to)) = (position(&insns, start), position(&insns, end)) else {
            continue;
        };
        let base = i32::from(base);
        let inner: HashMap<usize, u16> = inner_spills
            .iter()
            .filter(|(index, _)| (from..to).contains(index) && !numbered.contains(index))
            .copied()
            .collect();
        // The eager slots of the spills, kept when the body is not renumbered.
        let mut eager: Vec<(usize, i32)> = Vec::new();
        // Those of `expand`'s spills, whose slots the body's locals already skip (`Code::reserve`).
        let mut reserved_eager: Vec<(usize, i32)> = Vec::new();
        if !inner.is_empty() {
            let mut node_max = base;
            for (index, insn) in insns.iter().enumerate().take(to).skip(from) {
                if inner.contains_key(&index) {
                    continue;
                }
                if let Insn::Var(opcode, slot) = insn {
                    node_max = node_max.max(*slot + if wide(*opcode) { 2 } else { 1 });
                }
            }
            for (&index, &offset) in &inner {
                if let Insn::Var(_, slot) = &mut insns[index] {
                    if offset & EXPAND_SPILL == 0 {
                        eager.push((index, *slot));
                    } else {
                        reserved_eager.push((index, *slot));
                    }
                    *slot = node_max + i32::from(offset & !EXPAND_SPILL);
                }
                numbered.insert(index);
            }
        }
        // ASM's `LocalVariablesSorter.remap` keys a local by its index and its size, so a slot that
        // the body uses first for an `int` and later for a `long` gets two new slots.
        let mut mapping: HashMap<(i32, i32), i32> = HashMap::new();
        let mut next = base;
        for (index, insn) in insns.iter().enumerate().take(to).skip(from) {
            // A spilled value is numbered by `Code::finish`, not by the body's sorter.
            if spilled.contains(&index) {
                continue;
            }
            // A `Long` or `Double` result that kotlinc keeps boxed until the method is optimized
            // (`RedundantBoxingMethodTransformer`) is one slot wide when the sorter meets it: it takes
            // the slot of the lambda's parameter it is stored over (`usenested15s7`: the inner `use`'s
            // result over `it`).
            let (slot, size) = match insn {
                Insn::Var(opcode, slot)
                    if wide(*opcode)
                        && u16::try_from(*slot).is_ok_and(|slot| wide_boxes.contains(&slot)) =>
                {
                    (*slot, 1)
                }
                Insn::Var(opcode, slot) => (*slot, if wide(*opcode) { 2 } else { 1 }),
                Insn::Iinc(slot, _) => (*slot, 1),
                _ => continue,
            };
            // A wide captured `var`'s placeholder is the method's, not the body's: it is placed by `finish`.
            if slot >= base && !is_captured_wide_slot(slot) && !mapping.contains_key(&(slot, size))
            {
                mapping.insert((slot, size), next);
                next += size;
            }
        }
        if mapping.iter().all(|((old, _), new)| old == new) {
            continue;
        }
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/LocalVarRemapper.kt (derived from
        // kotlinc output, letcap15s7f). A mapped slot used before the body is the outer code's. After it, only
        // a read that no store in the body's end precedes reads a value from before the body: a store starts
        // a new local there, as a later named local does.
        let is_store = |opcode: i32| {
            matches!(
                opcode,
                op::ISTORE | op::LSTORE | op::FSTORE | op::ASTORE | op::DSTORE
            )
        };
        let used_outside = insns.iter().enumerate().any(|(index, insn)| {
            if (from..to).contains(&index) || spilled.contains(&index) {
                return false;
            }
            let (slot, read) = match insn {
                Insn::Var(opcode, slot) => (*slot, !is_store(*opcode)),
                Insn::Iinc(slot, _) => (*slot, true),
                _ => return false,
            };
            if !(mapping.contains_key(&(slot, 1)) || mapping.contains_key(&(slot, 2))) {
                return false;
            }
            index < from
                || (read
                    && !insns[to..index].iter().any(|other| {
                        matches!(other, Insn::Var(opcode, s) if *s == slot && is_store(*opcode))
                    }))
        });
        let label_inside = |insns: &[Insn], label: usize| {
            position(insns, label).is_some_and(|at| at >= from && at <= to)
        };
        let local_size = |local: &LocalVariableNode| {
            if matches!(local.descriptor.as_str(), "J" | "D") {
                2
            } else {
                1
            }
        };
        // An outer local counts only when it is live over the body (it starts before it and ends after its start).
        let local_outside = locals.iter().any(|local| {
            mapping.contains_key(&(local.index, local_size(local)))
                && !label_inside(&insns, local.start)
                && position(&insns, local.start).is_some_and(|at| at < from)
                && position(&insns, local.end).is_none_or(|at| at > from)
        });
        if used_outside || local_outside {
            for &(index, slot) in &reserved_eager {
                if let Insn::Var(_, at) = &mut insns[index] {
                    *at = slot;
                }
            }
            for &(index, slot) in &eager {
                if let Insn::Var(_, at) = &mut insns[index] {
                    *at = slot;
                }
                // The spill stays the inner body's: an outer body maps it as one of its locals.
            }
            // The body keeps its numbers: a spill then holds its slot from its store on, and the
            // locals stored after it at or above that slot move up by its width, as if it had been
            // reserved when it was made.
            let placed: HashSet<usize> = eager.iter().map(|&(index, _)| index).collect();
            let mut stores: Vec<(usize, i32, i32)> = eager
                .iter()
                .filter_map(|&(index, slot)| match insns[index] {
                    Insn::Var(opcode, _) if is_store(opcode) => {
                        Some((index, slot, if wide(opcode) { 2 } else { 1 }))
                    }
                    _ => None,
                })
                .collect();
            stores.sort();
            // A later spill in a slot already held takes it again (`Code::spill_temporary`).
            let mut held: HashSet<i32> = HashSet::new();
            stores.retain(|&(_, slot, _)| held.insert(slot));
            let mut shifts: HashMap<usize, i32> = HashMap::new();
            let mut local_shifts: HashMap<usize, i32> = HashMap::new();
            for &(store, slot, size) in &stores {
                for (index, insn) in insns.iter().enumerate().take(to).skip(store + 1) {
                    if placed.contains(&index) {
                        continue;
                    }
                    if let Insn::Var(_, at) | Insn::Iinc(at, _) = insn
                        && *at >= slot
                    {
                        *shifts.entry(index).or_default() += size;
                    }
                }
                for (at, local) in locals.iter().enumerate() {
                    if local.index >= slot
                        && position(&insns, local.start).is_some_and(|p| p > store && p < to)
                    {
                        *local_shifts.entry(at).or_default() += size;
                    }
                }
            }
            for (index, shift) in shifts {
                if let Insn::Var(_, at) | Insn::Iinc(at, _) = &mut insns[index] {
                    *at += shift;
                }
            }
            for (at, shift) in local_shifts {
                locals[at].index += shift;
            }
            continue;
        }
        for (index, insn) in insns.iter_mut().enumerate().take(to).skip(from) {
            if spilled.contains(&index) {
                continue;
            }
            match insn {
                Insn::Var(opcode, slot) => {
                    let boxed = u16::try_from(*slot).is_ok_and(|slot| wide_boxes.contains(&slot));
                    let size = if wide(*opcode) && !boxed { 2 } else { 1 };
                    if let Some(new) = mapping.get(&(*slot, size)) {
                        *slot = *new;
                    }
                }
                Insn::Iinc(slot, _) => {
                    if let Some(new) = mapping.get(&(*slot, 1)) {
                        *slot = *new;
                    }
                }
                _ => {}
            }
        }
        for local in &mut locals {
            if let Some(new) = mapping.get(&(local.index, local_size(local)))
                && label_inside(&insns, local.start)
            {
                local.index = *new;
            }
        }
    }
    // The end labels mark nothing else: they go, so that the passes after see the body's value next
    // to what follows it.
    let ends: HashSet<usize> = regions
        .iter()
        .map(|&(_, end, _)| end)
        .filter(|end| {
            !line_labels.contains(end)
                && !locals
                    .iter()
                    .any(|local| local.start == *end || local.end == *end)
                && !insns
                    .iter()
                    .any(|insn| matches!(insn, Insn::Jump(_, target) if target == end))
        })
        .collect();
    // The old index of each kept instruction, for the spill sites recorded by index.
    let mut remap = Vec::with_capacity(insns.len());
    let mut kept = 0;
    for insn in &insns {
        remap.push(kept);
        if !matches!(insn, Insn::Label(label) if ends.contains(label)) {
            kept += 1;
        }
    }
    insns.retain(|insn| !matches!(insn, Insn::Label(label) if ends.contains(label)));
    (insns, locals, remap)
}

/// kotlinc's temporary elimination of a try expression's value after a body that ends in `athrow` (a `Nothing`
/// body, `runCatching<Nothing> { fail() }`): the handler falls through to the join and stores its value in a
/// temporary, `astore t; aload t`. The body's `goto` after its `athrow` is dead; kotlinc's constant condition pass
/// removes it when the method has optimizable conditions, so the join has no other predecessor and the temporary
/// goes. Without them the dead `goto` keeps the join a jump target and the temporary stays. Derived from kotlinc
/// output (probes `runcatch15u49dcaa` `p1` kept, `p2` and `p3` elided); the upstream rule is `isIntervening` in
/// `TemporaryVariablesEliminationTransformer.kt:optimizeTemporaryVals`.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:optimizeTemporaryVals
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/ConstantConditionEliminationMethodTransformer.kt:hasOptimizableConditions
pub(super) fn eliminate_handler_result_temporaries(
    insns: Vec<Insn>,
    locals: &[LocalVariableNode],
    handlers: &[TryCatchNode],
    parameter_end: u16,
    optimizable: bool,
    lines: Vec<(usize, u32)>,
) -> (Vec<Insn>, Vec<(usize, u32)>) {
    if !optimizable {
        return (insns, lines);
    }
    let mut targets: HashSet<usize> = HashSet::new();
    for insn in &insns {
        match insn {
            Insn::Jump(_, target) => {
                targets.insert(*target);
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
    for handler in handlers {
        targets.insert(handler.handler);
    }
    let label_at: HashMap<usize, usize> = insns
        .iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Label(label) => Some((*label, index)),
            _ => None,
        })
        .collect();
    let mut removed: HashSet<usize> = HashSet::new();
    for handler in handlers {
        let Some(&entry) = label_at.get(&handler.handler) else {
            continue;
        };
        // The body before the handler ends in `athrow`. A `nop` left by the finally body is skipped (kotlinc's
        // `RedundantNopsCleanup` removes it; derived from kotlinc output, probe finallyres15u49dbaba).
        let before = insns[..entry]
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_) | Insn::Op(op::NOP)));
        if !matches!(before.map(|at| &insns[at]), Some(Insn::Op(op::ATHROW))) {
            continue;
        }
        // The handler's code falls through (no jump, return or throw) up to the stores after its exception store.
        for store in entry + 1..insns.len() {
            match &insns[store] {
                Insn::Jump(..) | Insn::TableSwitch { .. } | Insn::LookupSwitch { .. } => break,
                Insn::Op(opcode)
                    if (op::IRETURN..=op::RETURN).contains(opcode) || *opcode == op::ATHROW =>
                {
                    break;
                }
                Insn::Label(label) if targets.contains(label) => break,
                Insn::Var(op::ASTORE, slot) => {
                    let slot = *slot;
                    if i32::from(parameter_end) > slot {
                        continue;
                    }
                    // The load of the stored value comes next, past labels that no jump goes to, and `nop`s.
                    let mut load = store + 1;
                    while let Some(insn) = insns.get(load) {
                        match insn {
                            Insn::Label(label) if !targets.contains(label) => {}
                            Insn::Op(op::NOP) => {}
                            _ => break,
                        }
                        load += 1;
                    }
                    if !matches!(insns.get(load), Some(Insn::Var(op::ALOAD, s)) if *s == slot) {
                        continue;
                    }
                    // The value is read once: the slot's next use after the load is a store, or none.
                    let next_use = insns[load + 1..].iter().find_map(|insn| match insn {
                        Insn::Var(opcode, s) if *s == slot => Some(Some(*opcode)),
                        Insn::Iinc(s, _) if *s == slot => Some(None),
                        _ => None,
                    });
                    if matches!(next_use, Some(Some(opcode)) if !(op::ISTORE..=op::ASTORE).contains(&opcode))
                        || matches!(next_use, Some(None))
                    {
                        continue;
                    }
                    // A named local of the slot whose range reaches the load keeps the temporary.
                    let kept = locals.iter().any(|local| {
                        local.index == slot
                            && label_at
                                .get(&local.start)
                                .zip(label_at.get(&local.end))
                                .is_some_and(|(&from, &to)| from <= load && store < to)
                    });
                    if !kept {
                        removed.insert(store);
                        removed.insert(load);
                    }
                }
                _ => {}
            }
        }
    }
    if removed.is_empty() {
        return (insns, lines);
    }
    // The line of the dead `goto` (the try body's end) has no instruction left: kotlinc's pass removes the `goto`
    // and its line node with it, so the entry goes (derived from kotlinc output, probe `p2`: no `line 4: 0` after `line 4: 7`).
    let present: HashSet<usize> = insns
        .iter()
        .filter_map(|insn| match insn {
            Insn::Label(label) => Some(*label),
            _ => None,
        })
        .collect();
    let lines = lines
        .into_iter()
        .filter(|(label, _)| present.contains(label))
        .collect();
    let insns = insns
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !removed.contains(index))
        .map(|(_, insn)| insn)
        .collect();
    (insns, lines)
}

/// The slots that no instruction and no table entry uses are left out, and the slots above them
/// move down (a temporary whose store and load were folded leaves its slot unused). The parameters'
/// slots are always used.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
/// kotlinc's removal of a temporary stored and loaded once with nothing in between but line numbers,
/// `nop`s and labels that no jump reaches (`astore t; aload t` of a safe call's receiver after the
/// safe-call simplification): the value stays on the stack. Only a safe call's reference receiver
/// with no local variable entry is handled.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:optimizeTemporaryVals
pub(super) fn optimize_temporary_vals(
    insns: Vec<Insn>,
    locals: &[LocalVariableNode],
    handlers: &[TryCatchNode],
    parameter_end: u16,
) -> Vec<Insn> {
    let mut targets: HashSet<usize> = HashSet::new();
    for insn in &insns {
        match insn {
            Insn::Jump(_, target) => {
                targets.insert(*target);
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
    for handler in handlers {
        targets.insert(handler.handler);
    }
    let mut uses: HashMap<i32, Vec<usize>> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        match insn {
            Insn::Var(opcode, slot) => {
                uses.entry(*slot).or_default().push(index);
                if matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE) {
                    uses.entry(*slot + 1).or_default().push(index);
                }
            }
            Insn::Iinc(slot, _) => uses.entry(*slot).or_default().push(index),
            _ => {}
        }
    }
    // The instruction index of each label, to tell whether a local's range covers a store.
    let label_at: HashMap<usize, usize> = insns
        .iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Label(label) => Some((*label, index)),
            _ => None,
        })
        .collect();
    let mut removed: HashSet<usize> = HashSet::new();
    for (slot, at) in &uses {
        if *slot < i32::from(parameter_end) {
            continue;
        }
        // kotlinc removes a temporary per variable, not per slot: a slot that an ended expansion's local
        // used earlier does not keep this temporary (derived from kotlinc output: `pairs.maxByOrNull { }?.first`
        // after an inlined `forEach`, probes `u13`, `u2`).
        for (position, &store) in at.iter().enumerate() {
            if !matches!(insns[store], Insn::Var(op::ASTORE, _)) {
                continue;
            }
            // The next use of the slot is the load of the same value.
            let Some(&load) = at.get(position + 1) else {
                continue;
            };
            if !matches!(insns[load], Insn::Var(op::ALOAD, _)) {
                continue;
            }
            // The value is read once: the slot's next use after the load is a store of any kind (or none), so no other
            // read of the value follows (`at` holds the slot's uses in order). An `istore` that reuses the slot
            // (`val same = ..` after the statement) does not keep the temporary (derived from kotlinc output,
            // fixture `safelet15u44a1aaca`, `c29` line 71).
            if at.get(position + 2).is_some_and(|&after| {
                !matches!(insns[after], Insn::Var(opcode, _) if (op::ISTORE..=op::ASTORE).contains(&opcode))
            }) {
                continue;
            }
            // A named local of the slot whose range reaches the load keeps the temporary (`val headerAge = ..`
            // stored, then read: its store is the `astore`, which its range starts after).
            if locals.iter().any(|local| {
                local.index == *slot
                    && label_at
                        .get(&local.start)
                        .zip(label_at.get(&local.end))
                        .is_some_and(|(&from, &to)| from <= load && store < to)
            }) {
                continue;
            }
            // Only a safe call's reference receiver, which the safe-call simplification left as `aload t; dup;
            // ifnull` (an inlined parameter's store, `astore t; aload t` of `by lazy`'s `getValue`, is
            // kept by kotlinc; derived from kotlinc output).
            if !matches!(insns.get(load + 1), Some(Insn::Op(op::DUP)))
                || !matches!(
                    insns.get(load + 2),
                    Some(Insn::Jump(op::IFNULL | op::IFNONNULL, _))
                )
            {
                continue;
            }
            let clear = insns[store + 1..load].iter().all(|insn| match insn {
                Insn::Label(label) => !targets.contains(label),
                Insn::Op(op::NOP) => true,
                _ => false,
            });
            if clear {
                removed.insert(store);
                removed.insert(load);
            }
        }
    }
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

/// kotlinc's removal of the null test of a value that is known not to be null: a temporary tested
/// with `astore t; aload t; ifnull L; aload t` whose value is a new object, built there or read from
/// a local whose last store is a new object (`filter`'s or `associate`'s `destination` as the value of
/// a safe-call link or an elvis's left side). The value stays on the stack; the line entries in
/// between stay at the same place. The null path is kept only when other jumps reach it.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
pub(super) fn remove_new_object_null_tests(
    insns: Vec<Insn>,
    locals: &[LocalVariableNode],
) -> Vec<Insn> {
    let skippable = skippable_before_new;
    let mut jumps: HashMap<usize, usize> = HashMap::new();
    for insn in &insns {
        match insn {
            Insn::Jump(_, label) => *jumps.entry(*label).or_default() += 1,
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                for label in std::iter::once(default).chain(labels.iter()) {
                    *jumps.entry(*label).or_default() += 1;
                }
            }
            _ => {}
        }
    }
    let next_real = |from: usize| -> Option<usize> {
        let mut at = from + 1;
        while let Some(insn) = insns.get(at) {
            match insn {
                Insn::Label(label) if jumps.contains_key(label) => return None,
                Insn::Label(_) => at += 1,
                _ => return Some(at),
            }
        }
        None
    };
    let label_at: HashMap<usize, usize> = insns
        .iter()
        .enumerate()
        .filter_map(|(at, insn)| match insn {
            Insn::Label(label) => Some((*label, at)),
            _ => None,
        })
        .collect();
    let mut removed: HashSet<usize> = HashSet::new();
    let known_new = |value: usize| pushes_new_object(&insns, value, 0);
    for (store, insn) in insns.iter().enumerate() {
        // A link of a chain folded into `dup`s: `dup; ifnull` of a new object goes.
        if let Insn::Op(op::DUP) = insn
            && let Some(test) = next_real(store)
            && let Insn::Jump(op::IFNULL, _) = &insns[test]
            && let Some(value) = insns[..store].iter().rposition(|insn| !skippable(insn))
            && known_new(value)
        {
            removed.extend([store, test]);
            continue;
        }
        // `dup; ifnonnull L; <throw a NullPointerException>; L:` of a new object: the test never throws, so the
        // test and its throw go (kotlinc's RedundantNullCheckMethodTransformer over `NotNullBasicValue`; derived
        // from kotlinc output, probe `p2`: `useC` and `useD` have no check).
        if let Insn::Op(op::DUP) = insn
            && let Some(test) = next_real(store)
            && let Insn::Jump(op::IFNONNULL, label) = &insns[test]
            && jumps.get(label) == Some(&1)
            && let Some(&end) = label_at.get(label)
            && end > test
            && let Some(value) = insns[..store].iter().rposition(|insn| !skippable(insn))
            && known_new(value)
            && matches!(
                &insns[test + 1..end],
                [
                    Insn::Type(op::NEW, class),
                    Insn::Op(op::DUP),
                    Insn::Ldc(_),
                    Insn::Method(op::INVOKESPECIAL, _, name, _, _),
                    Insn::Op(op::ATHROW),
                ] if class == "java/lang/NullPointerException" && name == "<init>"
            )
        {
            removed.extend([store, test]);
            removed.extend(test + 1..end);
            continue;
        }
        let Insn::Var(op::ASTORE, slot) = insn else {
            continue;
        };
        let Some(load) = next_real(store) else {
            continue;
        };
        let Some(test) = next_real(load) else {
            continue;
        };
        let Some(reload) = next_real(test) else {
            continue;
        };
        let (Insn::Var(op::ALOAD, a), Insn::Jump(op::IFNULL, null), Insn::Var(op::ALOAD, b)) =
            (&insns[load], &insns[test], &insns[reload])
        else {
            continue;
        };
        if a != slot || b != slot || jumps.get(null).copied().unwrap_or(0) < 2 {
            continue;
        }
        // A slot that a named local holds here is not a temporary (a temporary may reuse the slot
        // of a local whose scope has ended).
        if locals.iter().any(|local| {
            local.index == *slot
                && label_at
                    .get(&local.start)
                    .is_none_or(|&start| start <= reload)
                && label_at.get(&local.end).is_none_or(|&end| store < end)
        }) {
            continue;
        }
        // The temporary is read nowhere else before it is stored again.
        let read_later = insns[reload + 1..]
            .iter()
            .take_while(|insn| !matches!(insn, Insn::Var(op::ASTORE, s) if s == slot))
            .any(|insn| matches!(insn, Insn::Var(op::ALOAD, s) if s == slot));
        if read_later {
            continue;
        }
        let Some(value) = insns[..store].iter().rposition(|insn| !skippable(insn)) else {
            continue;
        };
        if known_new(value) {
            removed.extend([store, load, test, reload]);
        }
    }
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

/// The instructions a new object's producer may have between it and its `dup`, `astore` or `aload`: labels, `nop`s and
/// casts.
fn skippable_before_new(insn: &Insn) -> bool {
    matches!(
        insn,
        Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP) | Insn::Type(op::CHECKCAST, _)
    )
}

/// Whether `insn` is an `<init>` call (the end of a `new` expression).
fn is_init_call(insn: Option<&Insn>) -> bool {
    matches!(insn, Some(Insn::Method(op::INVOKESPECIAL, _, name, _, _)) if name == "<init>")
}

/// Whether the value that `insns[value]` pushes is a new object: an `<init>` call, or a load of a local whose last store
/// before it holds one, directly or through a copy of another such local (`aload_0; astore_1; aload_1`, the inlined
/// parameter of probe `p2`).
fn pushes_new_object(insns: &[Insn], value: usize, depth: usize) -> bool {
    match &insns[value] {
        insn @ Insn::Method(..) => is_init_call(Some(insn)),
        Insn::Var(op::ALOAD, local) if depth < 8 => insns[..value]
            .iter()
            .rposition(|insn| matches!(insn, Insn::Var(op::ASTORE, s) if s == local))
            .is_some_and(|local_store| {
                let Some(producer) = insns[..local_store]
                    .iter()
                    .rposition(|insn| !skippable_before_new(insn))
                else {
                    return false;
                };
                is_init_call(Some(&insns[producer]))
                    || (matches!(insns[producer], Insn::Var(op::ALOAD, _))
                        && pushes_new_object(insns, producer, depth + 1))
            }),
        _ => false,
    }
}

pub(super) fn remove_unused_local_variables(
    mut insns: Vec<Insn>,
    mut locals: Vec<LocalVariableNode>,
    parameter_end: u16,
) -> (Vec<Insn>, Vec<LocalVariableNode>) {
    let mut used = vec![true; usize::from(parameter_end)];
    let mut mark = |slot: usize, wide: bool| {
        let end = slot + 1 + usize::from(wide);
        if used.len() < end {
            used.resize(end, false);
        }
        used[slot] = true;
        if wide {
            used[slot + 1] = true;
        }
    };
    for insn in &insns {
        match insn {
            Insn::Var(opcode, slot) => mark(
                *slot as usize,
                matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE),
            ),
            Insn::Iinc(slot, _) => mark(*slot as usize, false),
            _ => {}
        }
    }
    for local in &locals {
        mark(
            local.index as usize,
            matches!(local.descriptor.as_str(), "J" | "D"),
        );
    }
    if used.iter().all(|used| *used) {
        return (insns, locals);
    }
    let mut remapping = Vec::with_capacity(used.len());
    let mut next = 0;
    for used in &used {
        remapping.push(next);
        if *used {
            next += 1;
        }
    }
    for insn in &mut insns {
        match insn {
            Insn::Var(_, slot) | Insn::Iinc(slot, _) if !is_captured_wide_slot(*slot) => {
                *slot = remapping[*slot as usize]
            }
            _ => {}
        }
    }
    for local in &mut locals {
        local.index = remapping[local.index as usize];
    }
    (insns, locals)
}
