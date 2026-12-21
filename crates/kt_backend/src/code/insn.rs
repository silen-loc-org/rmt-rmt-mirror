use super::*;

impl BodyLines {
    pub fn new(counter: Rc<std::cell::Cell<u32>>, source: u32, call_line: u32) -> Self {
        BodyLines {
            counter,
            source,
            call_line,
            map: HashMap::new(),
            runs: Vec::new(),
            last: None,
            committed: Vec::new(),
            visited: Vec::new(),
        }
    }

    /// The ranges that the file's earlier expansions committed: a line that the first or the last
    /// range of the same source made at the same call line covers keeps its virtual line, as
    /// kotlinc's `FileMapping` reuses a range (`4#2:24` for two calls of `make` on one line).
    // Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/codegen/inline/SMAP.kt:mapNewLineNumber
    ///
    /// The ranges committed since the outermost expansion began (`since`) are the lines kotlinc's
    /// copier of that expansion has visited already (`SourceMapCopier.visitedLines`): a nested
    /// expansion that maps the same lines again reuses them (the dead `else` of a folded `$default`).
    pub fn with_committed(mut self, ranges: Vec<crate::module::InlineRange>, since: usize) -> Self {
        self.visited = ranges
            .iter()
            .skip(since)
            .filter(|range| range.file == self.source)
            .copied()
            .collect();
        self.committed = ranges
            .into_iter()
            .filter(|range| range.file == self.source)
            .collect();
        self
    }

    /// A committed range (the last one only while this expansion has no run of its own, or one this
    /// outermost expansion visited) that covers `line` at the same call line.
    pub(super) fn committed_virt(&self, line: u32) -> Option<u32> {
        let last = self
            .runs
            .is_empty()
            .then(|| self.committed.last())
            .flatten();
        [last, self.committed.first()]
            .into_iter()
            .flatten()
            .chain(&self.visited)
            .find(|range| {
                range.call_line == self.call_line
                    && line >= range.first
                    && line < range.first + range.count
            })
            .map(|range| range.virt + (line - range.first))
    }

    /// The last committed range of the source, when it is the last one allocated (ends at `next`), has this
    /// call line, and `line` is at most 10 lines past its end: the range grows over the lines in between.
    // Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/codegen/inline/SMAP.kt:mapNewLineNumber
    pub(super) fn extendable(&self, line: u32, next: u32) -> Option<crate::module::InlineRange> {
        let last = *self.committed.last()?;
        (last.call_line == self.call_line
            && last.virt + last.count == next
            && line >= last.first
            && line - last.first < last.count + 10)
            .then_some(last)
    }

    /// Whether a source line of the body has its virtual line already.
    pub(super) fn is_mapped(&self, line: u32) -> bool {
        self.map.contains_key(&line)
    }

    /// Undoes the mapping of the last line mapped, when it is `virt` and nothing was mapped since: the
    /// line entry it was for is replaced before any instruction, so the line never reaches kotlinc's
    /// bytecode, whose source map copier maps only the lines it visits (derived from kotlinc output:
    /// `= wrap(\n if (..) ..` maps the `if` line first).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SourceMapper.kt:mapLineNumber
    pub(super) fn unmap(&mut self, virt: u32) {
        if let Some((line, mapped, runs, before, after)) = self.last.take()
            && mapped == virt
            && self.counter.get() == after
        {
            self.map.remove(&line);
            self.runs = runs;
            self.counter.set(before);
        }
    }

    /// The virtual line of a source line of the body: the line's own, or the next free one.
    pub(super) fn map_line(&mut self, line: u32) -> u32 {
        if let Some(&virt) = self.map.get(&line) {
            return virt;
        }
        let next = self.counter.get();
        let saved = self.runs.clone();
        let committed = self.committed_virt(line);
        let extend = if self.runs.is_empty() {
            self.extendable(line, next)
        } else {
            None
        };
        // A later line of the body extends the run that is the last one allocated, over the lines in between
        // (which have no code), as kotlinc's ranges do.
        let virt = match self.runs.last_mut() {
            Some(run) if run.virt + run.count == next && line >= run.first + run.count => {
                run.count = line - run.first + 1;
                run.virt + (line - run.first)
            }
            _ if let Some(virt) = committed => {
                self.map.insert(line, virt);
                self.last = None;
                return virt;
            }
            _ if let Some(range) = extend => {
                // The file's last range, from an earlier expansion, grows: this body's run starts at its
                // first line, and `commit_runs` extends the range instead of adding one.
                self.runs.push(LineRun {
                    source: self.source,
                    first: range.first,
                    count: line - range.first + 1,
                    virt: range.virt,
                });
                range.virt + (line - range.first)
            }
            _ => {
                self.runs.push(LineRun {
                    source: self.source,
                    first: line,
                    count: 1,
                    virt: next,
                });
                next
            }
        };
        let end = self.runs.last().map_or(next, |run| run.virt + run.count);
        self.counter.set(end.max(next + 1));
        self.map.insert(line, virt);
        self.last = Some((line, virt, saved, next, self.counter.get()));
        virt
    }

    pub(crate) fn into_runs(self) -> Vec<LineRun> {
        self.runs
    }
}

/// The identity of the method that a code is lowered into, for `note_orphan_print` and `inplace_blocked`.
pub(super) fn method_key(code: &Code<'_>) -> String {
    format!(
        "{}.{}{}",
        code.owner, code.function_name, code.function_descriptor
    )
}

/// Starts a module's passes without the in-place state of an earlier module.
pub fn reset_inplace_state() {
    ORPHAN_PRINT_METHODS.with(|set| set.borrow_mut().clear());
    INPLACE_METHODS.with(|set| set.borrow_mut().clear());
    INPLACE_BLOCKED.with(|set| set.borrow_mut().clear());
}

/// Records a `print`/`println` of a local (or a parameter) in the method. kotlinc's `print` is an inline
/// function whose body starts with `getstatic System.out`, so its arguments are never kept in place, and
/// a local argument is read from its slot with no code: the argument's end marker is still written, with
/// no start marker before it. The in-place pass of kotlinc's `InplaceArgumentsMethodTransformer.parseMethodOrNull`
/// rejects such a method, so none of its inline calls is kept in place.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InplaceArgumentsMethodTransformer.kt:parseMethodOrNull
// Derived from kotlinc output: `m["b"] = 2` on a `MutableMap` is stored in temporaries in a method with
// `println(m)` (sweep `s04`, probes `q1`, `r4`, `t3`, `t4`, `t5`), and in place in one without it (probes `q3`, `r2`,
// `r5`); a `println` in a lambda or an inline lambda of the method does not count (probes `v1`, `v3`).
pub(crate) fn note_orphan_print(code: &Code<'_>) {
    let key = method_key(code);
    ORPHAN_PRINT_METHODS.with(|set| set.borrow_mut().insert(key));
}

/// Records an inline call kept in place in the method (`library::expand_call`).
pub(crate) fn note_inplace_used(code: &Code<'_>) {
    let key = method_key(code);
    INPLACE_METHODS.with(|set| set.borrow_mut().insert(key));
}

/// Whether the inline calls of the method are stored, not kept in place, because a `print` of a local was
/// blocked in an earlier pass (`block_inplace`).
pub(crate) fn inplace_blocked(code: &Code<'_>) -> bool {
    let key = method_key(code);
    INPLACE_BLOCKED.with(|set| set.borrow().contains(&key))
}

/// The methods that had both a `print` of a local and an inline call kept in place in the pass just run.
pub fn inplace_conflicts() -> HashSet<String> {
    let orphans = ORPHAN_PRINT_METHODS.with(|set| set.borrow().clone());
    let inplace = INPLACE_METHODS.with(|set| set.borrow().clone());
    orphans.intersection(&inplace).cloned().collect()
}

/// Makes the methods of `conflicts` store their inline calls' arguments, and clears the record of the pass.
pub fn block_inplace(conflicts: HashSet<String>) {
    INPLACE_BLOCKED.with(|set| set.borrow_mut().extend(conflicts));
    ORPHAN_PRINT_METHODS.with(|set| set.borrow_mut().clear());
    INPLACE_METHODS.with(|set| set.borrow_mut().clear());
}

impl<'a> Code<'a> {
    /// The inline function whose expansion the code is in first, with its class and descriptor: kotlinc
    /// inlines the bytecode of that function, so a class that its body refers to is copied under its name.
    /// Whether the outermost expansion passes a defaulted argument.
    pub fn outermost_defaulted(&self) -> bool {
        match self.frames.get(1) {
            Some(frame) => frame.callee_defaulted,
            None => self.callee_defaulted,
        }
    }

    pub fn outermost_callee(&self) -> (String, String, String) {
        match self.frames.get(1) {
            Some(frame) => (
                frame.callee.clone(),
                frame.callee_owner.clone(),
                frame.callee_descriptor.clone(),
            ),
            None => (
                self.callee.clone(),
                self.callee_owner.clone(),
                self.callee_descriptor.clone(),
            ),
        }
    }
}

impl<'a> Code<'a> {
    /// Next lambda ordinal for the current method (shared across overloads of the same name via
    /// `Module::next_lambda`, or local to this lambda body when nested inside a lambda).
    pub fn next_lambda_index(&mut self, facades: &Module<'_>) -> u32 {
        if self.is_lambda {
            let index = self.lambda_count;
            self.lambda_count += 1;
            index
        } else if self.anonymous_class {
            facades.next_lambda(&self.owner, "")
        } else {
            facades.next_lambda(&self.owner, &self.function_name)
        }
    }

    pub fn new_label(&mut self) -> usize {
        self.label_count += 1;
        self.label_count - 1
    }

    pub fn mark(&mut self, label: usize) {
        self.insns.push(Insn::Label(label));
    }

    /// A label at the current position.
    pub fn here(&mut self) -> usize {
        let label = self.new_label();
        self.mark(label);
        label
    }

    /// A label at the current position, before a `pop` that ends the code: the value of a branch block's last
    /// statement is discarded by that `pop`, and the block's locals end before it. Derived from kotlinc output
    /// (probe `p4` of row 15u45c: `if (c) { var v = 0L; out.add(v) }`, the `LocalVariableTable` length of `v`
    /// stops at the `pop` of `add`'s Boolean).
    pub fn here_before_discard(&mut self) -> usize {
        let label = self.new_label();
        match self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        {
            Some(at) if matches!(self.insns[at], Insn::Op(op::POP | op::POP2)) => {
                self.insns.insert(at, Insn::Label(label));
            }
            _ => self.mark(label),
        }
        label
    }

    /// Starts a line: a label at the current position, with the line number. Returns the label.
    pub fn line(&mut self, line: u32) -> usize {
        let label = self.here();
        // A pending entry at this position that a new line of the body replaces gives its virtual
        // line back.
        if self.line_map.is_none()
            && let Some(&(prev_label, prev_line)) = self.lines.last()
            && self.pinned_line != Some(self.lines.len() - 1)
            && self
                .body_lines
                .as_ref()
                .is_some_and(|body| !body.is_mapped(line))
            && self
                .insns
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(found) if *found == prev_label))
            && !self.lines[..self.lines.len() - 1]
                .iter()
                .any(|&(_, other)| other == prev_line)
            && let Some(body) = self.body_lines.as_mut()
        {
            body.unmap(prev_line);
        }
        let mapped = self.map_line(line);
        self.line_at(label, mapped);
        label
    }

    /// The virtual line of a line of the inline function being expanded; other lines are unchanged.
    pub fn map_line(&mut self, line: u32) -> u32 {
        if let Some((first, virt)) = self.line_map {
            return virt + line.saturating_sub(first);
        }
        match self.body_lines.as_mut() {
            Some(body) => body.map_line(line),
            None => line,
        }
    }

    /// Exchanges the locals and the line mapping of the code with those of the caller, while the
    /// code of the caller is lowered in the middle of an expansion (a lambda's body).
    pub fn swap_with_caller(&mut self) {
        let Some(frame) = self.frames.last_mut() else {
            self.swap_names_with_caller();
            return;
        };
        std::mem::swap(&mut self.slots, &mut frame.slots);
        std::mem::swap(&mut self.names, &mut frame.names);
        // A captured `var` of the caller that the inlined lambda reads is a `Ref` cell in the caller's frame, and
        // its type is the caller's (row 15u35h2, `inlinecap15u35h`: `counter += 4` in the lambda of `withLog`).
        std::mem::swap(&mut self.shared_locals, &mut frame.shared_locals);
        std::mem::swap(&mut self.types, &mut frame.types);
        std::mem::swap(&mut self.line_map, &mut frame.line_map);
        std::mem::swap(&mut self.body_lines, &mut frame.body_lines);
        std::mem::swap(&mut self.params, &mut frame.params);
    }

    /// Exchanges the names with the caller's names of a lambda body of a call-site copy, which has no frame:
    /// its own names keep their ids, and the caller's names are in `caller_names`.
    pub(super) fn swap_names_with_caller(&mut self) {
        if let Some(names) = self.caller_names.as_mut() {
            std::mem::swap(&mut self.names, names);
        }
    }

    /// A line entry written even when it repeats the line before it: the implicit return of a lambda
    /// has one of its own.
    /// Boxes the wide result of an inlined lambda on the stack (`Long.valueOf`). The box goes before the
    /// line the lambda's end wrote (its label is among the labels at the end), so that line follows the
    /// box, at the store (kotlinc's `astore`); the scopes that end there end before the box.
    pub(crate) fn box_wide_result(&mut self, primitive: &str) {
        // The lambda's return may be boxed already (a nullable expected type, `boxes` in `expand`).
        let already_boxed = self
            .insns
            .iter()
            .rev()
            .find(|insn| !matches!(insn, Insn::Label(_)));
        if matches!(already_boxed, Some(Insn::Method(op::INVOKESTATIC, owner, name, _, _)) if owner == "java/lang/Long" && name == "valueOf")
        {
            return;
        }
        let boxed = crate::lambda::boxed(primitive);
        let insn = Insn::Method(
            op::INVOKESTATIC,
            boxed[1..boxed.len() - 1].to_owned(),
            "valueOf".to_owned(),
            format!("({primitive}){boxed}"),
            false,
        );
        let line = self.lines.last().map(|&(label, _)| label);
        let at = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Label(found) if Some(*found) == line))
            .filter(|&at| {
                self.insns[at..]
                    .iter()
                    .all(|insn| matches!(insn, Insn::Label(_)))
            })
            .unwrap_or(self.insns.len());
        self.insns.insert(at, insn);
    }

    /// Drops every line entry of the method: an object's `<clinit>` that builds `$$delegatedProperties` has
    /// none (derived from kotlinc output, fixture `delegprop15r44a1a5`).
    pub fn drop_all_lines(&mut self) {
        self.lines.clear();
    }

    pub fn line_forced(&mut self, line: u32) {
        let label = self.here();
        self.lines.push((label, line));
        self.line_reset_at = None;
    }

    /// The `nop` that ends an inlined body on `line`. When the last line entry is on the same line and only
    /// `nop`s follow it, kotlinc writes no second entry: the `nop` is optional, and the line-range cleanup
    /// drops it. Derived from kotlinc output: probe `myinl15r35aq12b2` (`fun p1(n: Int): Int { myInl { }; return 9 }`
    /// with a one-line `inline fun myInl(f: () -> Unit) { f() }` has two `nop`s, not three).
    pub fn line_end_nop(&mut self, line: u32) {
        let last = self.lines.last().copied();
        let entry = last.and_then(|(label, entry_line)| {
            self.insns
                .iter()
                .rposition(|insn| matches!(insn, Insn::Label(at) if *at == label))
                .map(|index| (index, entry_line))
        });
        let merged = entry.is_some_and(|(index, entry_line)| {
            entry_line == line
                && self.insns[index + 1..]
                    .iter()
                    .all(|insn| matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP)))
        });
        if merged {
            self.optional_nop_op();
        } else {
            self.line_forced(line);
            self.op(op::NOP);
        }
    }

    /// A line at the current position that replaces the line entry the expansion wrote at the same
    /// position: kotlinc keeps one entry per position (`p5` in `allnop15s8a`).
    pub fn line_replace_here(&mut self, line: u32) {
        // The entry's label is at the same position when only labels follow it.
        let same_position = self.lines.last().is_some_and(|&(at, _)| {
            self.insns
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(label) if *label == at))
        });
        if same_position {
            self.lines.pop();
        }
        self.line_forced(line);
    }

    /// `line_mark_again`, for a reset that an entry dropped after it did not cancel: the reset is
    /// still the last one when its position is at or after the entries (`finally_copy`, derived from
    /// kotlinc output: `try { s.toInt() } finally { println(..) }` writes the copy's line again).
    pub fn line_mark_reset_or_new(&mut self, line: u32) {
        let mapped = self.map_line(line);
        let reset = self.line_reset_at.is_some_and(|at| at >= self.lines.len());
        if reset || self.lines.last().is_none_or(|&(_, last)| last != mapped) {
            self.line_again(line);
        }
    }

    /// A line entry as kotlinc's `markLineNumber` writes it: not when the line is the last one's,
    /// unless an inline expansion has reset the last line since that entry.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
    pub fn line_mark_again(&mut self, line: u32) {
        let mapped = self.map_line(line);
        let reset = self.line_reset_at == Some(self.lines.len());
        if reset || self.lines.last().is_none_or(|&(_, last)| last != mapped) {
            self.line_again(line);
        }
    }

    /// A line that starts at an existing label, such as the increment of a loop. A line that is the
    /// same as the one before it is not written again, as kotlinc does.
    /// A line entry at the current position even when the line is the last one, as kotlinc writes
    /// the return of an inline expansion on the call's line again.
    /// Drops the line entry of an `@InlineOnly` receiver's expansion end when it repeats the line before it
    /// (kotlinc does not write it): the entry right before the last one, or the last one when it repeats
    /// the entry before it. The next `line_again` marks the boundary instead.
    pub fn drop_repeated_last_line(&mut self) {
        let n = self.lines.len();
        if n >= 3 && self.lines[n - 2].1 == self.lines[n - 3].1 {
            self.lines.remove(n - 2);
        } else if n >= 2 && self.lines[n - 1].1 == self.lines[n - 2].1 {
            self.lines.pop();
        }
    }

    pub fn line_again(&mut self, line: u32) {
        let label = self.here();
        let mapped = self.map_line(line);
        self.lines.push((label, mapped));
        // An entry written after a reset is the mark that the reset asked for: no reset is pending any more.
        self.line_reset_at = None;
    }

    /// A line entry whose label no instruction visits, so that its offset is 0 (ASM writes an unvisited label's
    /// offset as 0). kotlinc writes this for the call's line at the handler of a `try` whose body ends with a
    /// `Nothing` call: the code after the `KotlinNothingValueException` is dead (derived from kotlinc output,
    /// `runCatching<Nothing> { fail(..) }`, `line 4: 0` in the `main` line table).
    pub(crate) fn line_unvisited(&mut self, line: u32) {
        let label = self.new_label();
        let mapped = self.map_line(line);
        self.lines.push((label, mapped));
    }

    /// `line_unvisited` whose entry the dead-code cleanup keeps: its label is never placed, so the cleanup would
    /// otherwise drop it as a label outside the code. Derived from kotlinc output, sweep `s15u22d`
    /// (`runCatching { error("no") }`: `line 2: 0` after the lambda's `line 2: 11`, before the call's `line 2: 34`).
    pub(crate) fn line_unvisited_kept(&mut self, line: u32) {
        self.line_unvisited(line);
        if let Some(&(label, _)) = self.lines.last() {
            self.unvisited_lines.insert(label);
        }
    }

    /// Marks the last line entry as the end of an `@InlineOnly` call (see `inline_end_lines`).
    pub fn keep_inline_end_line(&mut self) {
        if let Some(&(label, _)) = self.lines.last() {
            self.inline_end_lines.insert(label);
        }
    }

    /// Keeps the last line entry when the cleanup would drop it as a repeat of the entry before it
    /// (`drop_duplicate_lines`).
    pub fn keep_last_line(&mut self) {
        if let Some(&(label, _)) = self.lines.last() {
            self.kept_line_labels.insert(label);
        }
    }

    /// A line entry at an expansion's end that repeats the line of the entry before it, with only
    /// labels and `nop`s between, one of them an optional `nop`: the entry before it is the lambda's
    /// end line, which kotlinc does not write here. It is replaced, so the cleanup drops the `nop`
    /// (derived from kotlinc output: `g(value.takeIf(predicate), check())`, `tri15g6hi`).
    pub fn line_again_after_nop(&mut self, line: u32) {
        let mapped = self.map_line(line);
        if let Some(&(previous, previous_line)) = self.lines.last()
            && previous_line == mapped
            && self.pinned_line != Some(self.lines.len() - 1)
            && let Some(start) = self
                .insns
                .iter()
                .position(|insn| matches!(insn, Insn::Label(found) if *found == previous))
            && self.insns[start + 1..]
                .iter()
                .all(|insn| matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP)))
            && self.insns[start + 1..]
                .iter()
                .any(|insn| matches!(insn, Insn::Op(OPTIONAL_NOP)))
        {
            self.lines.pop();
        }
        self.line_again(line);
    }

    /// The return of an inline call that is the value of a lambda: kotlinc writes that line at the
    /// return alone, so the entry the expansion wrote at its end (for the same line) is replaced.
    /// The number of line entries so far.
    /// Drops the line entries written since `before` that only repeat the line of the entry before
    /// them.
    pub fn drop_repeated_line(&mut self, before: usize) {
        if before == 0 || before > self.lines.len() {
            return;
        }
        let previous = self.lines[before - 1].1;
        if self.lines[before..]
            .iter()
            .all(|(_, line)| *line == previous)
        {
            self.lines.truncate(before);
        }
    }

    /// A mark of `line` as kotlinc's `markLineNumber` does it: written when it differs from the last
    /// line, or when an inline expansion has ended since the last entry (kotlinc resets its last line
    /// after inlining).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
    pub fn line_mark(&mut self, line: u32) {
        let reset = self.line_reset_at == Some(self.lines.len());
        if reset || self.lines.last().is_none_or(|&(_, last)| last != line) {
            self.line_forced(line);
        }
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// The jump of a `&&` or `||` left operand that ended an inline expansion writes the line mark that the
    /// reset asked for, so the reset is used up: the right operand's constant is not marked again
    /// (`it.isEmpty() || it.length == 1` in one line has `line 2` once before its `ifne`s and `iconst_1`
    /// unmarked; derived from kotlinc output, fixture `orconst15u49aabbaaaaa`).
    pub fn consume_line_reset(&mut self) {
        if self.line_reset_at == Some(self.lines.len()) {
            self.line_reset_at = None;
        }
    }

    /// The line of a `return`. kotlinc's `markLineNumber` writes it again when the last inline
    /// expansion reset its last line and no entry was written since, even when the line is the same:
    /// `fun f(c: Char): Int = c.code` (`Char.code` is `@InlineOnly`) has `line 1: 0` and `line 1: 1`.
    /// Other expansions do not force it here (their returns are handled by `line_again` and the
    /// expansion's own marks; forcing them all breaks `cmp15g7d` and five more fixtures).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
    pub fn line_return(&mut self, line: u32) {
        if self.char_code_reset_at == Some(self.lines.len()) {
            let label = self.here();
            let mapped = self.map_line(line);
            self.lines.push((label, mapped));
        } else {
            self.line(line);
        }
    }

    /// Whether the last line entry is written with no instruction after it (a join's mark, before the value is boxed).
    pub fn line_marked_at_end(&self) -> bool {
        let Some(&(label, _)) = self.lines.last() else {
            return false;
        };
        self.insns
            .iter()
            .position(|insn| matches!(insn, Insn::Label(found) if *found == label))
            .is_some_and(|start| {
                self.insns[start + 1..]
                    .iter()
                    .all(|insn| matches!(insn, Insn::Label(_)))
            })
    }

    pub fn line_at_return(&mut self, line: u32) {
        let mapped = self.map_line(line);
        if self.lines.last().is_some_and(|(_, last)| *last == mapped) {
            self.lines.pop();
        }
        self.line_again(line);
    }

    /// Moves the line entries at instruction index `from` past the instructions `from..to` written since, so
    /// a line that starts at a hoist (a field read into a local) starts at the hoist's end instead.
    pub fn move_lines_past(&mut self, from: usize, to: usize) {
        if to == from || to > self.insns.len() {
            return;
        }
        let labels: Vec<usize> = self.insns[..from]
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .filter_map(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect();
        if !self.lines.iter().any(|(label, _)| labels.contains(label)) {
            return;
        }
        let end = self.new_label();
        self.insns.insert(to, Insn::Label(end));
        for entry in self.lines.iter_mut() {
            if labels.contains(&entry.0) {
                entry.0 = end;
            }
        }
    }

    /// Drops the line entry of `line` that is at the end of the code, so the next instruction gets the line
    /// instead (a value that is stored first, as kotlinc does).
    pub fn drop_line_at_end(&mut self, line: u32) {
        let Some(&(label, entry)) = self.lines.last() else {
            return;
        };
        if entry != line || self.inline_end_lines.contains(&label) {
            return;
        }
        // The label of the entry is followed by labels only: no instruction is after it.
        let at_end = self
            .insns
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .any(|insn| matches!(insn, Insn::Label(found) if *found == label));
        if at_end {
            self.lines.pop();
        }
    }

    /// Drops the line entry of `line` that the expansion wrote at the end of the code, when only an optional
    /// `nop` (one kotlinc's cleanup may drop) follows the entry's label; see `drop_line_at_end`.
    pub fn drop_line_at_end_past_optional_nop(&mut self, line: u32) {
        let Some(&(label, entry)) = self.lines.last() else {
            return;
        };
        if entry != line {
            return;
        }
        let at_end = self
            .insns
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_) | Insn::Op(OPTIONAL_NOP)))
            .any(|insn| matches!(insn, Insn::Label(found) if *found == label));
        if at_end {
            self.lines.pop();
        }
    }

    /// The instructions written so far.
    pub(crate) fn insns(&self) -> &[Insn] {
        &self.insns
    }

    /// Replaces the instructions from `from` on with what `rewrite` returns for them; `None` keeps them.
    pub(crate) fn rewrite_insns_from(
        &mut self,
        from: usize,
        rewrite: impl FnOnce(&[Insn]) -> Option<Vec<Insn>>,
    ) {
        if let Some(insns) = rewrite(&self.insns[from..]) {
            self.insns.truncate(from);
            self.insns.extend(insns);
        }
    }

    /// Moves the instruction indices that `finish` reads after the instructions from `from..` were rewritten:
    /// instruction `from + i` became `counts[i]` instructions (0 removed, 1 kept, 2 split in two). An index past
    /// the rewritten run moves by the difference in its length.
    pub(crate) fn shift_sites_after_rewrite(&mut self, from: usize, counts: &[usize]) {
        let mut first_new = Vec::with_capacity(counts.len() + 1);
        let mut total = 0usize;
        for count in counts {
            first_new.push(total);
            total += count;
        }
        let delta = total as isize - counts.len() as isize;
        let shift = |index: usize| {
            if index < from {
                index
            } else if index - from < counts.len() {
                from + first_new[index - from]
            } else {
                (index as isize + delta) as usize
            }
        };
        for site in self
            .spill_sites
            .iter_mut()
            .chain(self.late_sites.iter_mut())
            .chain(self.inner_spills.iter_mut())
        {
            site.0 = shift(site.0);
        }
        self.expansion_end_nop = self.expansion_end_nop.map(shift);
        self.trailing_inline_only_nop = self.trailing_inline_only_nop.map(shift);
    }

    /// Moves the instruction indices that `finish` reads (spill and late sites, the trailing nops) after
    /// instructions were removed from `from..` (`removed[i]` is for instruction `from + i`): an index
    /// past a removed instruction moves down by the number removed before it.
    pub(crate) fn shift_sites_after_removal(&mut self, from: usize, removed: &[bool]) {
        let mut kept_before = Vec::with_capacity(removed.len() + 1);
        let mut kept = 0usize;
        for gone in removed {
            kept_before.push(kept);
            if !gone {
                kept += 1;
            }
        }
        let gone_total = removed.len() - kept;
        let shift = |index: usize| {
            if index < from {
                index
            } else if index - from < removed.len() {
                from + kept_before[index - from]
            } else {
                index - gone_total
            }
        };
        for site in self
            .spill_sites
            .iter_mut()
            .chain(self.late_sites.iter_mut())
            .chain(self.inner_spills.iter_mut())
        {
            site.0 = shift(site.0);
        }
        self.expansion_end_nop = self.expansion_end_nop.map(shift);
        self.trailing_inline_only_nop = self.trailing_inline_only_nop.map(shift);
    }

    /// Replaces the instruction at `index` (an emitted instruction, not a label).
    pub(crate) fn replace_insn(&mut self, index: usize, insn: Insn) {
        self.insns[index] = insn;
    }

    /// Removes the last instruction.
    pub(crate) fn pop_insn(&mut self) -> Option<Insn> {
        self.insns.pop()
    }

    /// Whether the last line entry is at the end of the code: no instruction follows its label.
    /// Whether a jump other than the last `ifnonnull` (an elvis's own) targets a label that is not
    /// placed yet: the code is inside a branch of an `if` or a `when`.
    pub fn inside_open_branch(&self) -> bool {
        let placed: HashSet<usize> = self
            .insns
            .iter()
            .filter_map(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect();
        let own = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Jump(op::IFNONNULL, _)));
        self.insns.iter().enumerate().any(|(index, insn)| {
            Some(index) != own
                && match insn {
                    Insn::Jump(_, target) => !placed.contains(target),
                    Insn::TableSwitch {
                        default, labels, ..
                    }
                    | Insn::LookupSwitch {
                        default, labels, ..
                    } => {
                        !placed.contains(default)
                            || labels.iter().any(|label| !placed.contains(label))
                    }
                    _ => false,
                }
        })
    }

    pub fn line_is_at_end(&self) -> bool {
        let Some(&(label, _)) = self.lines.last() else {
            return false;
        };
        self.insns
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .any(|insn| matches!(insn, Insn::Label(found) if *found == label))
    }

    /// Drops the last line entry when it is `line`, so the caller can write it again before the store of
    /// the value that the entry's label precedes (a plain local's load, with its box).
    pub fn take_line_before_value(&mut self, line: u32) -> Option<u32> {
        let &(label, entry) = self.lines.last()?;
        if entry != line || self.inline_end_lines.contains(&label) {
            return None;
        }
        self.lines.pop();
        Some(line)
    }

    /// Whether the last line entry repeats the line of the entry before it.
    pub fn end_line_repeats(&self) -> bool {
        let count = self.lines.len();
        count >= 2 && self.lines[count - 1].1 == self.lines[count - 2].1
    }

    /// Whether the last two line entries repeat one line at the same pc (only labels between them), which kotlinc never
    /// writes: the second is dropped by the caller.
    pub fn same_pc_line_repeat(&self) -> bool {
        let count = self.lines.len();
        if count < 2 || self.lines[count - 1].1 != self.lines[count - 2].1 {
            return false;
        }
        let position = |label: usize| {
            self.insns
                .iter()
                .position(|insn| matches!(insn, Insn::Label(found) if *found == label))
        };
        let (Some(first), Some(second)) = (
            position(self.lines[count - 2].0),
            position(self.lines[count - 1].0),
        ) else {
            return false;
        };
        let (from, to) = (first.min(second), first.max(second));
        self.insns[from..to]
            .iter()
            .all(|insn| matches!(insn, Insn::Label(_)))
    }

    /// Removes the line entry of `line` that is at the end of the code, and reports whether it did.
    pub fn take_line_at_end(&mut self, line: u32) -> bool {
        let before = self.lines.len();
        let mapped = self.map_line(line);
        self.drop_line_at_end(mapped);
        self.lines.len() < before
    }

    pub fn line_at(&mut self, label: usize, line: u32) {
        // Drop any pending line entry at the exact same instruction position (no instructions
        // emitted since it) when the new line differs from it, matching kotlinc's LineNumberTable
        // (0 same-PC entries) while preserving `line_again`/`line_forced` entries for the same line.
        if let Some(&(prev_label, prev_line)) = self.lines.last()
            && prev_line != line
            && self.pinned_line != Some(self.lines.len() - 1)
            && self
                .insns
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(found) if *found == prev_label))
        {
            self.lines.pop();
        }
        if self.lines.last().is_none_or(|&(_, last)| last != line) {
            self.lines.push((label, line));
        }
    }

    /// The line entry of the `else` branch of a `when` with one case: written at its own offset even when the line
    /// is the last one's (`when (x) { 1 -> println("one") else -> println("other") }` on one line has
    /// `line 12: 0` and `line 12: 17`; derived from kotlinc 2.4.21 output, fixture `wholine15u41k1bbd`). An entry at
    /// the same offset is replaced.
    pub fn line_branch(&mut self, line: u32) {
        let mapped = self.map_line(line);
        let label = self.here();
        let same_position = self.lines.last().is_some_and(|&(at, _)| {
            self.insns
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(found) if *found == at))
        });
        if same_position {
            self.lines.pop();
        }
        self.lines.push((label, mapped));
    }

    /// A line entry at the current place unless the line is the last one's; an entry of another
    /// line at the same offset is kept.
    pub fn line_keeping(&mut self, line: u32) {
        let label = self.here();
        let mapped = self.map_line(line);
        if self.lines.last().is_none_or(|&(_, last)| last != mapped) {
            self.lines.push((label, mapped));
        }
    }

    /// A line entry at the current place, even when the line is the last one's.
    /// Whether the last instruction is a `nop` (an expansion's end).
    /// Whether the last line entry is followed only by labels and one `checkcast` (the result cast
    /// of an inline call whose line was written again after its expansion).
    pub fn line_is_before_end_cast(&self) -> bool {
        let Some(&(label, _)) = self.lines.last() else {
            return false;
        };
        let mut rev = self.insns.iter().rev();
        let mut seen_cast = false;
        for insn in rev.by_ref() {
            match insn {
                Insn::Label(found) if *found == label => return seen_cast,
                Insn::Label(_) => {}
                Insn::Type(op::CHECKCAST, _) if !seen_cast => seen_cast = true,
                _ => return false,
            }
        }
        false
    }

    /// Whether the code after the expansion's end `nop` is only labels, `nop`s and a `goto` to a label
    /// that follows it (`Qa`: the expansion's `goto end` jumps past the `nop`, the cleanup of the jump
    /// removes it, as kotlinc has it). Such a `nop` is the last instruction of the expansion.
    pub(super) fn only_nops_after(&self, nop: Option<usize>) -> bool {
        let Some(index) = nop else { return false };
        if !self
            .insns
            .get(index)
            .is_some_and(|insn| matches!(insn, Insn::Op(op::NOP | OPTIONAL_NOP)))
        {
            return false;
        }
        let tail = &self.insns[index + 1..];
        tail.iter().enumerate().all(|(at, insn)| match insn {
            Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP) => true,
            Insn::Jump(op::GOTO, target) => tail[at + 1..]
                .iter()
                .any(|later| matches!(later, Insn::Label(label) if label == target)),
            _ => false,
        })
    }

    pub fn ends_with_nop(&self) -> bool {
        matches!(
            self.insns
                .iter()
                .rev()
                .find(|insn| !matches!(insn, Insn::Label(_))),
            Some(Insn::Op(op::NOP | OPTIONAL_NOP))
        )
    }

    /// Drops the `nop` at the end of the code when the last line entry starts at it, so the next line
    /// replaces that entry. Reports whether it did.
    pub fn drop_line_start_nop(&mut self) -> bool {
        let Some(last) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        let Some(&(label, _)) = self.lines.last() else {
            return false;
        };
        let starts_here = matches!(self.insns[last], Insn::Op(op::NOP | OPTIONAL_NOP))
            && self.insns[..last]
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(found) if *found == label));
        if starts_here {
            self.insns[last] = Insn::Label(self.new_label());
        }
        starts_here
    }

    /// Drops the `nop` that ends the last `@InlineOnly` expansion (its optional end `nop`, or the `nop`
    /// of its value) when nothing but labels follows it; its line entry stays, for the next instruction.
    pub fn drop_expansion_end_nop(&mut self) {
        for nop in [self.expansion_end_nop, self.trailing_inline_only_nop]
            .into_iter()
            .flatten()
        {
            if matches!(self.insns.get(nop), Some(Insn::Op(op::NOP | OPTIONAL_NOP)))
                && self.insns[nop + 1..]
                    .iter()
                    .all(|insn| matches!(insn, Insn::Label(_)))
            {
                let label = self.new_label();
                self.insns[nop] = Insn::Label(label);
                self.expansion_end_nop = None;
                self.trailing_inline_only_nop = None;
                // The line stays on the next instruction (the cast), not after it.
                self.line_after_expansion = false;
                return;
            }
        }
    }

    /// Whether the code ends with the null branch of an elvis over a local (`aload; dup; ifnonnull L;
    /// pop`).
    pub fn at_local_elvis_null_branch(&self) -> bool {
        let mut real = self
            .insns
            .iter()
            .rev()
            .filter(|insn| !matches!(insn, Insn::Label(_)));
        matches!(
            (real.next(), real.next(), real.next(), real.next()),
            (
                Some(Insn::Op(op::POP)),
                Some(Insn::Jump(op::IFNONNULL, _)),
                Some(Insn::Op(op::DUP)),
                Some(Insn::Var(op::ALOAD, _))
            )
        )
    }

    /// Whether the code ends with the null branch of an elvis over any value (`dup; ifnonnull L; pop`).
    pub fn at_elvis_null_branch(&self) -> bool {
        let mut real = self
            .insns
            .iter()
            .rev()
            .filter(|insn| !matches!(insn, Insn::Label(_)));
        matches!(
            (real.next(), real.next(), real.next()),
            (
                Some(Insn::Op(op::POP)),
                Some(Insn::Jump(op::IFNONNULL, _)),
                Some(Insn::Op(op::DUP))
            )
        )
    }

    /// A line entry at the method's first label (offset 0), in table order after the entries so far.
    pub fn line_at_method_start(&mut self, line: u32) {
        if let Some(Insn::Label(first)) = self.insns.first() {
            let first = *first;
            self.lines.push((first, line));
        }
    }

    /// Drops a `getstatic Unit.INSTANCE` that is the last instruction; whether there was one.
    /// kotlinc's pop-backward propagation for a discarded safe call of `Unit` value
    /// (`getstatic Unit.INSTANCE; goto end; null: pop; aconst_null; end: pop`): the `Unit` push goes,
    /// the null path's `aconst_null` becomes a `nop`, and the value's `pop` goes.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/PopBackwardPropagationTransformer.kt:transform
    pub fn drop_safe_unit_value(&mut self) -> bool {
        let real: Vec<usize> = self
            .insns
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, insn)| !matches!(insn, Insn::Label(_)))
            .take(4)
            .map(|(index, _)| index)
            .collect();
        let [null_value, pop, jump, unit] = real[..] else {
            return false;
        };
        let (Insn::Jump(op::GOTO, end), Insn::Op(op::POP), Insn::Op(op::ACONST_NULL)) =
            (&self.insns[jump], &self.insns[pop], &self.insns[null_value])
        else {
            return false;
        };
        let end = *end;
        if !matches!(&self.insns[unit], Insn::Field(op::GETSTATIC, owner, name, _) if owner == "kotlin/Unit" && name == "INSTANCE")
            || !self.insns[null_value + 1..]
                .iter()
                .any(|insn| matches!(insn, Insn::Label(label) if *label == end))
        {
            return false;
        }
        self.insns[null_value] = Insn::Op(op::NOP);
        self.insns.remove(unit);
        true
    }

    /// Takes the labels at the end of the code off, to be written back with `restore_end_labels`, so that
    /// an instruction written between them and the end is before them.
    pub fn take_end_labels(&mut self) -> Vec<Insn> {
        let mut labels = Vec::new();
        while let Some(Insn::Label(label)) = self.insns.last() {
            labels.push(Insn::Label(*label));
            self.insns.pop();
        }
        labels.reverse();
        labels
    }

    /// Takes the last line entry off when its label is one of `labels` (a line that starts at the end, which
    /// the instructions written next come before).
    pub fn take_line_at_labels(&mut self, labels: &[Insn]) -> Option<(usize, u32)> {
        let &(label, _) = self.lines.last()?;
        if labels
            .iter()
            .any(|insn| matches!(insn, Insn::Label(l) if *l == label))
        {
            self.lines.pop()
        } else {
            None
        }
    }

    pub fn restore_line_entry(&mut self, entry: Option<(usize, u32)>) {
        if let Some(entry) = entry {
            self.lines.push(entry);
        }
    }

    pub fn restore_end_labels(&mut self, labels: Vec<Insn>) {
        self.insns.extend(labels);
    }

    /// Replaces the one-word pure push (a constant or a load, `pure_push`) that ends the code with a `nop`: the
    /// pop-backward propagation of a discarded value, where the push and its pop become `nop`s and one stays.
    /// Whether there was one.
    pub fn nop_last_pure_constant(&mut self) -> bool {
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        if pure_push(&self.insns[at]) {
            self.insns[at] = Insn::Op(op::NOP);
            return true;
        }
        false
    }

    pub fn drop_last_unit_push(&mut self) -> bool {
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        if matches!(&self.insns[at], Insn::Field(op::GETSTATIC, owner, name, _) if owner == "kotlin/Unit" && name == "INSTANCE")
        {
            self.insns.remove(at);
            return true;
        }
        false
    }

    /// The line of the last line entry.
    /// Drops the last line entry, wherever it is.
    pub fn pop_line(&mut self) {
        self.lines.pop();
    }

    /// The line entries written so far, which an inline lambda's mapper rewrites when its body ends
    /// (`Module::end_lambda_scope`).
    pub(crate) fn line_entries_mut(&mut self) -> &mut [(usize, u32)] {
        &mut self.lines
    }

    /// Whether the last instruction (a boxing's `valueOf`) is after a branch join: a jump targets a label right
    /// before it.
    fn box_at_join(&self) -> bool {
        let labels: Vec<usize> = self
            .insns
            .iter()
            .rev()
            .skip(1)
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .filter_map(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect();
        self.insns
            .iter()
            .any(|insn| matches!(insn, Insn::Jump(_, target) if labels.contains(target)))
    }

    /// The label of the last line entry, if any.
    pub(crate) fn last_line_label(&self) -> Option<usize> {
        self.lines.last().map(|&(label, _)| label)
    }

    /// Moves the last line entry past the instruction just written (a value's `valueOf` in `box_value`).
    /// `expansion_before` is the last entry's label before an expansion that armed the move. When the expansion wrote
    /// no entry of its own and the boxing is at a branch join (a jump targets the labels before the `valueOf`), the
    /// entry stays where it is: the `if`'s line at its test stays (derived from kotlinc output, probe `p3`:
    /// `runCatching { if (c) 1 else error("no") }`, `line 1: 7` at the `if` test, the `valueOf` has none).
    pub(crate) fn move_line_after_box(&mut self, expansion_before: Option<usize>) {
        if self.lines.is_empty() {
            return;
        }
        if expansion_before.is_some()
            && self.last_line_label() == expansion_before
            && self.box_at_join()
        {
            return;
        }
        // The line entry of a lambda's return `nop` (the `$i$a$` scope of the lambda ends after it) stays on the
        // `nop`, which the cleanup keeps only on its line; the value's `valueOf` gets its own mark after it.
        // Derived from kotlinc output: `runCatching { "x".toInt() }` (`main`, fixture `runcatchnop15u22e`) has
        // `line 2` at the `nop` between `parseInt` and `valueOf`, and again at the `constructor-impl` after it.
        if let Some(&(at, line)) = self.lines.last()
            && let Some(start) = self
                .insns
                .iter()
                .position(|insn| matches!(insn, Insn::Label(found) if *found == at))
            && let Some(valueof) = self.insns.len().checked_sub(1)
            && valueof > start
            && self.insns[start + 1..valueof]
                .iter()
                .all(|insn| matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP)))
            && self.insns[start + 1..valueof]
                .iter()
                .any(|insn| matches!(insn, Insn::Op(OPTIONAL_NOP)))
            // The `nop` ends the scope of a lambda's locals, its `$i$a$` entry ends after it (its scope's label is
            // right after the `nop`, before the `valueOf`); the cleanup keeps the `nop` only on its line.
            && self.closed.iter().any(|node| {
                self.insns[start + 1..valueof]
                    .iter()
                    .any(|insn| matches!(insn, Insn::Label(end) if *end == node.end))
            })
        {
            let label = self.here();
            self.lines.push((label, line));
            return;
        }
        let label = self.here();
        if let Some(last) = self.lines.last_mut() {
            last.0 = label;
        }
    }

    /// Moves the method's first line entry (the expression body's return line, at offset 0) to the
    /// current position, writing `line` there, when only plain local loads were emitted since it and
    /// the entry is on `line`. kotlinc marks an `@InlineOnly` call's line before the first argument
    /// that is not a plain parameter load: `fun f(x: Int): Int = maxOf(x, 0)` has `line 1: 1` at
    /// `iconst_0` (pc 1) and no entry at pc 0. Returns whether it moved.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
    pub fn line_before_non_load(&mut self, line: u32) -> bool {
        self.move_line_before_loads(line, false)
    }

    /// `line_before_non_load` for an in-place argument: the body's `new; dup` and its parameter checks
    /// may come before the entry (`String(this, Charsets.UTF_8)`: `line 1: 11` at the `getstatic`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
    pub fn line_before_in_place_argument(&mut self, line: u32) -> bool {
        self.move_line_before_loads(line, true)
    }

    pub(super) fn move_line_before_loads(&mut self, line: u32, in_place: bool) -> bool {
        // A value of an enclosing operation is already on the stack (`a - minOf(b, 0)`: the `a` load
        // comes first). kotlinc keeps the statement's entry at the statement start then, and writes the
        // call's line only after the expansion (derived from kotlinc output: `return a - minOf(b, 0)` has
        // `line 2: 0` and `line 2: 6`, `return minOf(b, 0)` has `line 2: 1`, probes p1 of 15u41a1).
        if !self.operands.is_empty() || self.left_pushed {
            return false;
        }
        let mapped = self.map_line(line);
        let Some(&(label, last)) = self.lines.last() else {
            return false;
        };
        if last != mapped {
            return false;
        }
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Label(found) if *found == label))
        else {
            return false;
        };
        let only_loads = self.insns[at + 1..].iter().all(|insn| {
            matches!(insn, Insn::Label(_))
                || (in_place && matches!(insn, Insn::Type(op::NEW, _) | Insn::Op(op::DUP)))
                || matches!(insn, Insn::Var(op, _) if matches!(*op, op::ILOAD | op::LLOAD | op::FLOAD | op::DLOAD | op::ALOAD))
        });
        // Only the method's first entry: the expression body's return line at offset 0.
        let at_start = self.insns[..at].iter().all(|insn| match insn {
            Insn::Label(_) => true,
            // A parameter check before it (`this`'s `checkNotNullParameter`) is not a statement.
            Insn::Var(op::ALOAD, _) | Insn::Ldc(_) => in_place,
            Insn::Method(op::INVOKESTATIC, owner, name, _, _) => {
                in_place
                    && owner == "kotlin/jvm/internal/Intrinsics"
                    && name == "checkNotNullParameter"
            }
            _ => false,
        });
        if !only_loads || !at_start || self.insns.len() == at + 1 {
            return false;
        }
        // Written again even when the entry before it has the same line.
        self.lines.pop();
        let label = self.here();
        self.lines.push((label, mapped));
        true
    }

    pub fn last_line(&self) -> Option<u32> {
        self.lines.last().map(|&(_, line)| line)
    }

    pub fn raw_line(&mut self, line: u32) {
        let label = self.here();
        self.lines.push((label, line));
    }

    /// A line entry for a statement that follows a `Unit` statement, even on the same line.
    pub(super) fn statement_line(&mut self, line: u32) {
        let mapped = self.map_line(line);
        self.line_mark(mapped);
    }

    pub fn op(&mut self, opcode: i32) {
        self.trailing_inline_only_nop = None;
        self.line_after_expansion = false;
        if opcode != op::DUP {
            self.write_carried_line();
        }
        self.insns.push(Insn::Op(opcode));
    }

    /// Writes the carried line entry (`carried_line`) at the current position.
    pub(super) fn write_carried_line(&mut self) {
        if let Some((line, count)) = self.carried_line.take()
            && count == self.lines.len()
        {
            let label = self.here();
            self.lines.push((label, line));
        }
    }

    /// Takes the line entry at the end of the code off, to be written at the next expression's
    /// instruction (`carried_line`); whether there was one.
    pub fn carry_line_at_end(&mut self) -> bool {
        if !self.line_is_at_end() {
            return false;
        }
        let Some((_, line)) = self.lines.pop() else {
            return false;
        };
        self.carried_line = Some((line, self.lines.len()));
        true
    }

    pub fn insn(&mut self, insn: Insn) {
        if let Some((label, line)) = self.pending_invoke_line
            && matches!(insn, Insn::Method(..))
        {
            self.pending_invoke_line = None;
            // The entry the array would start is replaced by the entry at the call.
            if let Some(index) = self.lines.iter().position(|(found, _)| *found == label)
                && self.pinned_line != Some(index)
            {
                self.lines.remove(index);
            }
            self.line(line);
        }
        // kotlinc compiles a source inline function in its own class's codegen and copies its
        // bytecode, so the caller lists no `InnerClasses` entry for a class that only the body names
        // (`LensGet$Companion` in `ZipkinTraces`), as for a library body.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrSourceCompilerForInline.kt:compileInlineFunction
        if self.body_lines.is_some() {
            self.inlined_names.extend(
                crate::referenced_names(&insn)
                    .into_iter()
                    .filter(|name| name.contains('$')),
            );
        }
        // The entry of a spilled receiver's coercion moves to the `new` of the next inline call, when that
        // is the next instruction after the store; any other instruction keeps the entry where it is.
        if let Some((line, count)) = self.line_after_spill.take()
            && !matches!(insn, Insn::Label(_))
            && matches!(insn, Insn::Type(op::NEW, ref class) if class.contains("$$inlined$"))
            && self.lines.len() == count
            && self.lines.last().is_some_and(|&(_, last)| last == line)
        {
            self.lines.pop();
            self.raw_line(line);
        }
        if matches!(insn, Insn::Var(op::ASTORE, _))
            && self.line_after_expansion
            && self.line_is_at_end()
        {
            self.line_after_spill = Some((
                self.lines.last().map_or(0, |entry| entry.1),
                self.lines.len(),
            ));
        }
        if let Some(line) = self.trailing_unit_line.take()
            && matches!(insn, Insn::Jump(op::GOTO, _))
        {
            self.raw_line(line);
        }
        if let Insn::Method(op::INVOKESTATIC | op::INVOKEVIRTUAL, owner, name, _, _) = &insn
            && ((owner == "kotlin/jvm/internal/Intrinsics"
                && name == "checkNotNullExpressionValue")
                || (owner == "java/lang/Object"
                    && matches!(name.as_str(), "toString" | "hashCode" | "equals")))
        {
            self.type_op_line = self.last_line();
        }
        if !matches!(
            insn,
            Insn::Label(_) | Insn::Type(op::NEW, _) | Insn::Op(op::DUP)
        ) && !matches!(
            insn,
            Insn::Var(
                op::ASTORE | op::ISTORE | op::LSTORE | op::FSTORE | op::DSTORE,
                _
            )
        ) {
            self.write_carried_line();
        }
        // A `Character` box's `Comparable` cast (a `compareBy<Char>` selector's boxed result) has no line entry
        // of its own: the entry the box's `valueOf` left is dropped, and the lambda's return marks the `nop` after
        // the cast instead (derived from kotlinc output, fixture `cmpchar15u43p1`: `line 326` at the `nop` only).
        // Limited to `Character`: the `Int` and `Long` comparators are identical without it.
        if matches!(&insn, Insn::Type(op::CHECKCAST, class) if class == "java/lang/Comparable")
            && self.line_is_at_end()
            && matches!(
                self.insns.iter().rev().find(|i| !matches!(i, Insn::Label(_))),
                Some(Insn::Method(op::INVOKESTATIC, owner, name, desc, _))
                    if name == "valueOf" && owner == "java/lang/Character" && desc == "(C)Ljava/lang/Character;"
            )
        {
            self.lines.pop();
        }
        // kotlinc writes the line after an inline call when the next expression or the call
        // instruction marks it, after the value's coercion (derived from kotlinc output:
        // `xs.map { .. } + ys.map { .. }` has the line at `ys`'s load, after `checkcast`).
        // The `Comparable` cast of a `compareBy` selector's value is the library body's own cast after
        // the selector's `invoke`, and kotlinc writes the line before it (derived from kotlinc output:
        // `counts.sortedBy { it.name!!.lowercase() }`, sweep `c08`: `line 101: 22` at the `checkcast`).
        if std::mem::take(&mut self.line_after_expansion)
            && matches!(insn, Insn::Type(op::CHECKCAST, _))
            && !matches!(&insn, Insn::Type(op::CHECKCAST, class) if class == "java/lang/Comparable")
            && self.line_is_at_end()
            && let Some((_, line)) = self.lines.pop()
        {
            self.insns.push(insn);
            let label = self.here();
            self.lines.push((label, line));
            self.line_after_expansion = true;
            return;
        }
        // A call after an inline expansion (its end `nop` or an `@InlineOnly` trailing `nop`) marks its line again (kotlinc's last line is unknown
        // after an expansion), so that a `nop` before it keeps its own line.
        // A constant too (`i.let { 1L } * 5L`: the `ldc2_w` after the end `nop` has the line again; derived from kotlinc output, probe `Qg`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
        if matches!(
            insn,
            Insn::Method(..)
                | Insn::Field(op::PUTSTATIC, ..)
                | Insn::Ldc(..)
                | Insn::Var(op::ILOAD, _)
        ) && let last_real = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            && (last_real.is_some() && last_real == self.expansion_end_nop
                || last_real.is_some() && last_real == self.trailing_inline_only_nop
                || self.only_nops_after(self.expansion_end_nop))
            && let Some(&(_, line)) = self.lines.last()
        {
            let label = self.here();
            self.lines.push((label, line));
        }
        // A `goto` marks no line: the line an expansion wrote right before it (a `when` branch's
        // value) is kotlinc's next mark, which comes after the jump.
        if matches!(insn, Insn::Jump(op::GOTO, _))
            && self.line_after_expansion
            && let Some(last) = self.last_line()
        {
            self.drop_line_at_end(last);
        }
        if let Some(nop_idx) = self.trailing_inline_only_nop.take()
            && matches!(insn, Insn::Jump(op::GOTO, _))
            && matches!(self.insns.get(nop_idx), Some(Insn::Op(op::NOP)))
            && self.insns[nop_idx + 1..]
                .iter()
                .all(|i| matches!(i, Insn::Label(_)))
            // A line at the `goto` (an elvis's test after the call) keeps the `nop` before it.
            && !self.lines.last().is_some_and(|(label, _)| {
                self.insns[nop_idx + 1..]
                    .iter()
                    .any(|i| matches!(i, Insn::Label(found) if found == label))
            })
        {
            self.insns.remove(nop_idx);
        }
        self.insns.push(insn);
    }

    /// Whether the most recently emitted non-label instruction is `pop` or `pop2`.
    pub fn last_real_is_pop(&self) -> bool {
        self.insns
            .iter()
            .rev()
            .find(|insn| !matches!(insn, Insn::Label(_)))
            .is_some_and(|insn| matches!(insn, Insn::Op(op::POP | op::POP2)))
    }

    /// Whether at least one real instruction has been emitted since the most recent line entry.
    /// Whether the value on top of the stack is an object just made (`new C; dup; ..; invokespecial
    /// C.<init>`, then only `nop`s), which is never null.
    pub fn top_is_new_object(&self) -> bool {
        matches!(
            self.insns
                .iter()
                .rev()
                .find(|insn| !matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP))),
            Some(Insn::Method(op::INVOKESPECIAL, _, name, _, _)) if name == "<init>"
        )
    }

    /// Whether the value that ends the code so far is the load of a local that kotlinc's bytecode
    /// nullability analysis knows is not null: a parameter checked by `checkNotNullParameter`, a
    /// value tested by `dup; ifnull` before it is stored, or a copy of either. Only locals stored
    /// once are followed.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
    // (derived from kotlinc output: `o?.let { t } ?: ""` jumps over the elvis's test, `o?.let {
    // foo(t) } ?: ""` keeps it)
    pub fn top_is_non_null_local(&self) -> bool {
        let real = |insn: &Insn| !matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP));
        let Some(mut end) = self.insns.iter().rposition(real) else {
            return false;
        };
        for _ in 0..8 {
            // A `checkcast` passes the value on unchanged: `(x as String?)` of a known non-null `x` is
            // not null (derived from kotlinc output, `(x as String?) ?: error("c")` with `x: Any`
            // parameter folds to `aload; checkcast`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/NullabilityInterpreter.kt:unaryOperation
            if let Insn::Type(op::CHECKCAST, _) = self.insns[end] {
                let Some(before) = self.insns[..end].iter().rposition(real) else {
                    return false;
                };
                end = before;
            }
            let Insn::Var(op::ALOAD, slot) = self.insns[end] else {
                return false;
            };
            let stores: Vec<usize> = self.insns[..end]
                .iter()
                .enumerate()
                .filter(|(_, insn)| matches!(insn, Insn::Var(op::ASTORE, s) if *s == slot))
                .map(|(at, _)| at)
                .collect();
            match stores.as_slice() {
                [] => {
                    return self.insns[..end].windows(3).any(|w| {
                        matches!(&w[0], Insn::Var(op::ALOAD, s) if *s == slot)
                            && matches!(&w[2], Insn::Method(op::INVOKESTATIC, owner, name, ..)
                                if owner == "kotlin/jvm/internal/Intrinsics"
                                    && name == "checkNotNullParameter")
                    });
                }
                [store] => {
                    let Some(before) = self.insns[..*store].iter().rposition(real) else {
                        return false;
                    };
                    match &self.insns[before] {
                        // A value stored after its own `dup; ifnull` is known not null only in the
                        // method's own code: inside an inlined lambda's body (`m.let { raw?.let { r -> r }
                        // ?: path }`) kotlinc keeps the elvis's `dup; ifnonnull` (derived from kotlinc
                        // output, `flatspill15s7c` and the `w4`..`w14` probes of round 15s7c-5).
                        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt:injectAssumptionsForNullCheck
                        Insn::Jump(op::IFNULL, _) => {
                            return self.lambda_scope.is_empty()
                                && before > 0
                                && matches!(self.insns[before - 1], Insn::Op(op::DUP));
                        }
                        Insn::Var(op::ALOAD, _) => end = before,
                        // A new object stored once (an inlined `map`'s destination, `new ArrayList; ..; <init>;
                        // checkcast Collection; astore`) is never null, as a constructor's value is (derived from
                        // kotlinc output, probe `pick` of row 15u37e3: `checkcast List; nop; goto end`, no test).
                        Insn::Method(op::INVOKESPECIAL, _, name, _, _) if name == "<init>" => {
                            return true;
                        }
                        Insn::Type(op::CHECKCAST, _) => {
                            let Some(made) = self.insns[..before].iter().rposition(real) else {
                                return false;
                            };
                            return matches!(&self.insns[made],
                                Insn::Method(op::INVOKESPECIAL, _, name, _, _) if name == "<init>");
                        }
                        _ => return false,
                    }
                }
                _ => return false,
            }
        }
        false
    }

    pub fn has_insn_since_last_line(&self) -> bool {
        let Some(&(last_label, _)) = self.lines.last() else {
            return true;
        };
        !self
            .insns
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .any(|insn| matches!(insn, Insn::Label(found) if *found == last_label))
    }

    /// Removes the plain local load (`iload`, `aload`, `lload`, ...) that ends the code so far, if there is one,
    /// and says whether it did. An unused `_` lambda parameter is not loaded at all by kotlinc.
    pub fn drop_last_plain_load(&mut self) -> bool {
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        if matches!(
            self.insns[at],
            Insn::Var(op::ILOAD | op::LLOAD | op::FLOAD | op::DLOAD | op::ALOAD, _)
        ) {
            self.insns.remove(at);
            return true;
        }
        false
    }

    /// Removes the boxing that ends the code so far, `Integer.valueOf` then the `checkcast Number; intValue`
    /// that unboxes it again (a primitive argument the lambda ignores), and says whether it did.
    pub fn drop_unused_box(&mut self) -> bool {
        let n = self.insns.len();
        if n < 3 {
            return false;
        }
        let boxed = matches!(
            (&self.insns[n - 3], &self.insns[n - 2], &self.insns[n - 1]),
            (
                Insn::Method(op::INVOKESTATIC, _, valueof, _, _),
                Insn::Type(op::CHECKCAST, _),
                Insn::Method(op::INVOKEVIRTUAL, _, unbox, _, _),
            ) if valueof == "valueOf" && unbox.ends_with("Value")
        );
        if boxed {
            self.insns.truncate(n - 3);
        }
        boxed
    }

    /// Removes the load of `slot` that ends the code so far, if there is one, and says whether it did.
    pub fn drop_last_load(&mut self, slot: u16) -> bool {
        if matches!(self.insns.last(), Some(Insn::Var(op::ALOAD, last)) if *last == i32::from(slot))
        {
            self.insns.pop();
            return true;
        }
        false
    }

    /// Removes the cast that ends the code so far, if there is one, and says whether it did.
    /// Drops the cast of an erased call result (`invoke` of a function value, `Object` returned)
    /// whose value is discarded: kotlinc casts a call's value only where it is used.
    /// Whether a cast was dropped.
    pub fn drop_discarded_result_cast(&mut self) -> bool {
        let mut real = self
            .insns
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, insn)| !matches!(insn, Insn::Label(_)));
        let (Some((_, Insn::Type(op::CHECKCAST, _))), Some((_, Insn::Method(_, _, _, called, _)))) =
            (real.next(), real.next())
        else {
            return false;
        };
        called.ends_with(")Ljava/lang/Object;") && self.drop_checkcast()
    }

    /// Removes a trailing unboxing (`checkcast Number; invokevirtual Number.intValue()`), leaving
    /// the boxed value; whether there was one.
    pub fn drop_unbox(&mut self) -> bool {
        let n = self.insns.len();
        if n >= 2
            && let (
                Insn::Type(op::CHECKCAST, cast),
                Insn::Method(op::INVOKEVIRTUAL, owner, name, ..),
            ) = (&self.insns[n - 2], &self.insns[n - 1])
            && cast == owner
            && name.ends_with("Value")
        {
            self.insns.truncate(n - 2);
            return true;
        }
        false
    }

    /// Removes the unboxing that ends a discarded `!!` of a primitive read as its `Object` (`dup; checkNotNull;
    /// checkcast Number; intValue`), leaving `dup; checkNotNull` for the `pop`; whether there was one. Derived
    /// from kotlinc output (probe `all` of row 15r44g1a: `n!!;` is `getfield; dup; checkNotNull; pop`).
    pub fn drop_checked_unbox(&mut self) -> bool {
        let n = self.insns.len();
        let unboxes = matches!(self.insns.last(), Some(Insn::Method(op::INVOKEVIRTUAL, _, name, _, _)) if name.ends_with("Value"));
        if !unboxes || n < 3 {
            return false;
        }
        // The `checkcast` of the unboxing is optional: an `Integer` already on the stack needs none.
        let at = if matches!(self.insns[n - 2], Insn::Type(op::CHECKCAST, _)) {
            n - 2
        } else {
            n - 1
        };
        let checked = at >= 2
            && matches!(self.insns[at - 2], Insn::Op(op::DUP))
            && matches!(&self.insns[at - 1], Insn::Method(op::INVOKESTATIC, owner, name, _, _)
                if owner == "kotlin/jvm/internal/Intrinsics" && name == "checkNotNull");
        if checked {
            self.insns.truncate(at);
        }
        checked
    }

    /// Removes a trailing unboxing of a call that already returns its wrapper (`invokevirtual
    /// Countdown.next()Ljava/lang/Integer;; invokevirtual java/lang/Integer.intValue()I`), leaving the boxed
    /// value; whether there was one. Derived from kotlinc output (fixture `discard15u35d2ea`): a discarded
    /// call's value is popped as it is returned, with no unboxing.
    pub fn drop_wrapper_unbox(&mut self) -> bool {
        let mut real = self
            .insns
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, insn)| !matches!(insn, Insn::Label(_)));
        let (
            Some((index, Insn::Method(op::INVOKEVIRTUAL, owner, name, _, _))),
            Some((_, Insn::Method(_, _, _, called, _))),
        ) = (real.next(), real.next())
        else {
            return false;
        };
        if name.ends_with("Value") && called.ends_with(&format!(")L{owner};")) {
            self.insns.remove(index);
            return true;
        }
        false
    }

    /// A `nop` that ends a discarded inline lambda's expansion: the variables of the expansion that end at the
    /// current position stay in scope over it (derived from kotlinc output, `showDiscard` and `twice` of fixture
    /// `discardlet15u43j1`: the table's length covers the `nop`).
    pub fn scoped_nop(&mut self) {
        let ending = self.trailing_labels();
        self.scoped_nop_over(&ending);
    }

    /// The labels at the end of the code, after its last instruction.
    pub fn trailing_labels(&self) -> Vec<usize> {
        self.insns
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .filter_map(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect()
    }

    /// `scoped_nop` for the scopes that end at `ending`, the labels that were at the end before the value's `pop`.
    pub fn scoped_nop_over(&mut self, ending: &[usize]) {
        self.op(op::NOP);
        let after = self.here();
        for node in self
            .closed
            .iter_mut()
            .filter(|node| ending.contains(&node.end))
        {
            node.end = after;
        }
    }

    /// Removes the `nop`s at the end of the code (labels aside); whether there was one.
    pub fn strip_trailing_nop(&mut self) -> bool {
        let mut removed = false;
        while let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            && matches!(self.insns[at], Insn::Op(op::NOP | OPTIONAL_NOP))
        {
            self.insns.remove(at);
            removed = true;
        }
        removed
    }

    /// Removes a trailing boxing (`invokestatic Integer.valueOf(I)`, labels and optional `nop`s after it
    /// aside), leaving the primitive; the primitive's descriptor, if there was one.
    pub fn drop_box(&mut self) -> Option<String> {
        let at = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_) | Insn::Op(OPTIONAL_NOP)))?;
        let Insn::Method(op::INVOKESTATIC, owner, name, desc, _) = &self.insns[at] else {
            return None;
        };
        let primitive = match owner.as_str() {
            "java/lang/Integer" => "I",
            "java/lang/Long" => "J",
            "java/lang/Double" => "D",
            "java/lang/Float" => "F",
            "java/lang/Short" => "S",
            "java/lang/Byte" => "B",
            "java/lang/Character" => "C",
            "java/lang/Boolean" => "Z",
            _ => return None,
        };
        if name != "valueOf" || *desc != format!("({primitive})L{owner};") {
            return None;
        }
        self.insns.remove(at);
        Some(primitive.to_owned())
    }

    pub fn drop_checkcast(&mut self) -> bool {
        // The cast is the last instruction, with only labels after it.
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        if matches!(self.insns[at], Insn::Type(op::CHECKCAST, _)) {
            self.insns.remove(at);
            return true;
        }
        false
    }

    pub fn set_names(&mut self, locals: &[kt_front::fir::Local]) {
        self.var_locals = locals
            .iter()
            .enumerate()
            .filter(|(_, local)| matches!(local.kind, kt_front::fir::LocalKind::Var))
            .map(|(index, _)| index as LocalId)
            .collect();
        self.names = locals
            .iter()
            .enumerate()
            .map(|(index, local)| (index as LocalId, local.name.clone()))
            .collect();
        self.types = locals
            .iter()
            .enumerate()
            .map(|(index, local)| (index as LocalId, local.ty.clone()))
            .collect();
        self.shared_locals = locals
            .iter()
            .enumerate()
            .filter(|(_, local)| local.shared)
            .map(|(index, _)| index as LocalId)
            .collect();
        self.val_locals = locals
            .iter()
            .enumerate()
            .filter(|(_, local)| matches!(local.kind, kt_front::fir::LocalKind::Val))
            .map(|(index, _)| index as LocalId)
            .collect();
        self.lateinit_locals = locals
            .iter()
            .enumerate()
            .filter(|(_, local)| local.lateinit)
            .map(|(index, _)| index as LocalId)
            .collect();
        self.defaulted_locals = locals
            .iter()
            .enumerate()
            // Every primitive or reference `var` takes kotlinc's zero-initialized slot (rows 15r44c1, 15u14b1,
            // 15r44c3a: `Float`, `Boolean`, `Byte`, `Short` and `Char` measured with probes `c3f`, `c3b`, `c3B`, `c3s`, `c3c`).
            .filter(|(_, local)| {
                local.inline_referenced
                    && !local.shared
                    && matches!(local.kind, kt_front::fir::LocalKind::Var)
                    && descriptor(&local.ty).is_ok_and(|d| {
                        matches!(d.as_str(), "I" | "J" | "D" | "F" | "Z" | "B" | "S" | "C")
                            || d.starts_with('L')
                            || d.starts_with('[')
                    })
            })
            .map(|(index, _)| index as LocalId)
            .collect();
    }

    /// The receiver of an instance method: slot 0, from the start of the method. The class of the
    /// method is then the class whose fields it reads directly.
    pub fn this_local(&mut self, class: &str, start: usize) {
        self.parameters.push(LocalVariableNode {
            name: "this".to_owned(),
            descriptor: format!("L{class};"),
            signature: None,
            start,
            end: usize::MAX,
            index: 0,
        });
        self.next_slot = 1;
        self.parameter_end = self.parameter_end.max(1);
        self.this_class = Some(class.to_owned());
        self.this_slot = Some(0);
    }

    /// A parameter that the table does not list (a value a copy's constructor takes after the library's
    /// parameters): its slot is the next free one.
    pub fn unlisted_parameter(&mut self, descriptor: &str) -> u16 {
        let slot = self.skip_holes();
        self.advance(width(descriptor).into());
        self.parameter_end = self.parameter_end.max(self.next_slot);
        slot
    }

    /// A parameter that no body refers to by its id (a constructor parameter): its slot is the next
    /// free one, and it is listed in the table.
    pub fn anonymous_parameter(&mut self, name: &str, descriptor: &str, start: usize) -> u16 {
        let slot = self.skip_holes();
        self.parameters.push(LocalVariableNode {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        });
        self.advance(width(descriptor).into());
        self.parameter_end = self.parameter_end.max(self.next_slot);
        slot
    }

    /// Ends the parameters of a synthetic method whose slots are temporaries (a `$default` method
    /// or constructor): its unused slots, such as the marker, stay, as JVM parameters do.
    pub fn end_parameters(&mut self) {
        self.parameter_end = self.parameter_end.max(self.next_slot);
    }

    /// Declares a parameter in the next free slot, from the start of the method.
    pub fn parameter(&mut self, id: LocalId, descriptor: &str, start: usize) {
        self.declare(id, descriptor, start, true);
    }

    /// Allocates a parameter slot without adding a `LocalVariableTable` entry (for unused `_`
    /// lambda parameters).
    pub fn unnamed_parameter(&mut self, id: LocalId, descriptor: &str) {
        let slot = self.skip_holes();
        self.slots.insert(id, (slot, descriptor.to_owned()));
        self.advance(width(descriptor).into());
        self.parameter_end = self.parameter_end.max(self.next_slot);
    }

    /// Declares a local whose value is in its slot, from `start` (after its store). Returns the slot.
    pub fn declare(&mut self, id: LocalId, descriptor: &str, start: usize, parameter: bool) -> u16 {
        let slot = self.skip_holes();
        if parameter {
            self.parameter_locals.insert(id);
        }
        self.slots.insert(id, (slot, descriptor.to_owned()));
        let node = LocalVariableNode {
            name: match self.names.get(&id).map(String::as_str) {
                // An unused local is named `<unused var>` in the table, as kotlinc names it.
                Some("_") => "<unused var>".to_owned(),
                Some(name) => name.to_owned(),
                None => "<local>".to_owned(),
            },
            // A `Unit` local whose initializer pushed nothing is the `Unit` object (`val r = run { Unit }`).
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
        if parameter {
            let end = self.slot_end(slot, width(descriptor));
            self.parameter_end = self.parameter_end.max(end);
            // A destructured lambda parameter (`<destruct>`) is not in the table.
            if node.name.starts_with('<') && node.name != "<unused var>" {
                self.advance(width(descriptor).into());
                return slot;
            }
            self.parameters.push(node);
        } else if !node.name.starts_with('<') || node.name == "<unused var>" {
            // A temporary (`<tmp>`) has no entry in the table.
            self.open.push(node);
        }
        self.advance(width(descriptor).into());
        slot
    }

    /// The slot and descriptor of a local that has been declared.
    /// A local that is not declared is an error (row 15r44c7f), not a panic: the lowering reads a
    /// slot only for a local it has declared, but a lowering bug must not crash the compiler.
    pub fn slot_of(&self, id: LocalId) -> Result<(u16, String), String> {
        self.slots
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("local {id:?} is read before it is declared (row 15r44c7f)"))
    }

    /// Makes a temporary read a slot that already holds its value (a `when` over a local).
    pub fn alias(&mut self, id: LocalId, slot: u16, descriptor: &str) {
        self.slots.insert(id, (slot, descriptor.to_owned()));
    }

    /// The slot that the next local or temporary gets.
    pub fn next_slot(&self) -> u16 {
        let mut slot = self.next_slot;
        while self.reserved.contains(&slot) || self.holes.contains(&slot) {
            slot += 1;
        }
        slot
    }

    /// Opens a scope: its locals end where it is closed, and its slots are freed then.
    pub fn open_scope(&self) -> Scope {
        Scope {
            open: self.open.len(),
            slot: self.next_slot,
        }
    }

    /// Reserves the slots of a value that an inlined lambda spilled (the receiver under a `map` lambda
    /// inside a `let`). It stays occupied after the lambda and its expansion end: the locals that come
    /// later take the free slots below it, and skip it (`temporary`). Derived from kotlinc output
    /// (`letmarker15g6dw`: slot 12 kept, the next lambda's marker is 13).
    pub fn reserve_spilled(&mut self, slot: u16, width: u16) {
        self.reserved.extend(slot..slot + width);
    }

    /// Advances the first free slot past the reserved ones, and returns it.
    pub fn skip_holes(&mut self) -> u16 {
        while self.reserved.contains(&self.next_slot) || self.holes.contains(&self.next_slot) {
            self.advance(1);
        }
        self.next_slot
    }

    /// Advances the first free slot by `by` slots. The JVM holds at most 65535 slots in a method
    /// (`max_locals` is a `u2`, JVMS 4.11). Past that the slot stays at 65535 and `slot_overflow` is
    /// set (row 15r44c7e1), so no slot wraps.
    pub(super) fn advance(&mut self, by: u32) {
        let end = u32::from(self.next_slot).saturating_add(by);
        if end > MAX_SLOTS {
            self.slot_overflow = true;
            self.next_slot = MAX_SLOTS as u16;
        } else {
            self.next_slot = end as u16;
        }
    }

    /// The slot after `width` slots from `slot`, latching `slot_overflow` past 65535 (row 15r44c7e1).
    pub(super) fn slot_end(&mut self, slot: u16, width: u16) -> u16 {
        let end = u32::from(slot) + u32::from(width);
        if end > MAX_SLOTS {
            self.slot_overflow = true;
            MAX_SLOTS as u16
        } else {
            end as u16
        }
    }

    /// Keeps the slot of a local occupied after the slots of its value's temporaries are freed: the
    /// temporaries below it (the `vararg` array of a `split("/", limit = 2)` local initializer) are
    /// freed, and the local's slot is skipped by the locals that follow until its scope ends.
    /// Derived from kotlinc output (`InspectionKt`: `parts` is slot 12, the array slot 11 is reused).
    pub fn hole_local(&mut self, slot: u16) {
        self.holes.push(slot);
    }

    /// Closes a scope at `label`: its variables end there, and its slots are free again.
    pub fn close_scope(&mut self, scope: Scope, label: usize) {
        for mut node in self.open.split_off(scope.open) {
            node.end = label;
            // Compared widened: a wrapping cast of `node.index` could drop a hole of another slot (row 15r44c7e2a).
            self.holes.retain(|slot| i32::from(*slot) != node.index);
            self.closed.push(node);
        }
        self.closed_batches.push(self.closed.len());
        self.next_slot = scope.slot;
    }

    /// Closes a scope whose variables that `read` does not name end at `unread`, the others at `label`.
    pub fn close_scope_split(&mut self, scope: Scope, unread: usize, label: usize, read: &[i32]) {
        for mut node in self.open.split_off(scope.open) {
            node.end = if read.contains(&node.index) {
                label
            } else {
                unread
            };
            // Compared widened: a wrapping cast of `node.index` could drop a hole of another slot (row 15r44c7e2a).
            self.holes.retain(|slot| i32::from(*slot) != node.index);
            self.closed.push(node);
        }
        self.closed_batches.push(self.closed.len());
        self.next_slot = scope.slot;
    }

    /// Closes the scope of an inlined lambda: its parameters (the variables that start at
    /// `parameters`) are listed after its other locals, as the table of the lambda's own method
    /// lists them.
    /// The number of closed local variable entries so far.
    pub fn closed_count(&self) -> usize {
        self.closed.len()
    }

    /// A `nop` written after the locals that an expansion closed at its end: kotlinc's table keeps those
    /// locals' scopes over it (`$i$f$sortBy` of a `sortBy { }` statement ends after the `nop`), so the
    /// entries of `closed[from..]` that end at the current position end after the `nop`
    /// (derived from kotlinc output, probe `p1`).
    pub fn nop_keeping_scopes(&mut self, from: usize) {
        let ends: Vec<usize> = self
            .insns
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .filter_map(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect();
        self.op(op::NOP);
        let after = self.here();
        for node in self.closed.iter_mut().skip(from) {
            if ends.contains(&node.end) {
                node.end = after;
            }
        }
    }

    pub fn close_lambda_scope(&mut self, scope: Scope, label: usize, parameters: usize) {
        let mut nodes = self.open.split_off(scope.open);
        let (mut params, others): (Vec<_>, Vec<_>) =
            nodes.drain(..).partition(|node| node.start == parameters);
        let mut ordered = others;
        ordered.append(&mut params);
        for mut node in ordered {
            node.end = label;
            // Compared widened: a wrapping cast of `node.index` could drop a hole of another slot (row 15r44c7e2a).
            self.holes.retain(|slot| i32::from(*slot) != node.index);
            self.closed.push(node);
        }
        self.next_slot = scope.slot;
    }

    /// Whether the last `checkcast` casts a value that a branch merged with a `null` (the `null` of an
    /// inline call with jumps, as `pick` returns it): kotlinc writes no line before that cast.
    pub fn cast_of_null_merge(&self) -> bool {
        let Some(cast) = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Type(op::CHECKCAST, _)))
        else {
            return false;
        };
        self.insns[..cast]
            .iter()
            .rev()
            .find(|insn| !matches!(insn, Insn::Label(_)))
            .is_some_and(|insn| matches!(insn, Insn::Op(op::ACONST_NULL)))
    }

    /// Drops the lines written at the labels just before the last `checkcast`.
    pub fn drop_lines_before_last_cast(&mut self) {
        let Some(cast) = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Type(op::CHECKCAST, _)))
        else {
            return;
        };
        let labels: Vec<usize> = self.insns[..cast]
            .iter()
            .rev()
            .map_while(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect();
        self.lines.retain(|(label, _)| !labels.contains(label));
    }

    /// Moves the end of the variables that end at the labels just before instruction `nop` to `label`.
    pub fn extend_scope_ends_to(&mut self, nop: usize, label: usize) {
        let mut ends = Vec::new();
        let mut at = nop;
        while at > 0 {
            match self.insns[at - 1] {
                Insn::Label(found) => ends.push(found),
                _ => break,
            }
            at -= 1;
        }
        for node in self.closed.iter_mut() {
            if ends.contains(&node.end) {
                node.end = label;
            }
        }
    }

    /// Sets the first free slot (an inlined lambda's frame that starts below the body's
    /// reserved locals).
    pub fn set_next_slot(&mut self, slot: u16) {
        self.next_slot = slot;
    }

    pub fn save_slots(&self) -> u16 {
        self.next_slot()
    }

    pub fn free_temporaries(&mut self, saved: u16) {
        self.next_slot = saved;
    }

    /// The code of a lambda's method: the same owner and local names, and no slots or lambdas yet.
    /// The `this` of the enclosing class is read through `this_slot`, which the lambda sets when it
    /// captures `this`.
    /// The base of the marker of the next inline lambda: the enclosing inline lambda's marker, or the
    /// method (`MainKt$f`), followed by the local that the value initializes, if any.
    pub fn marker_base(&self) -> String {
        let outer = match self.marker_scope.last() {
            Some(scope) => scope.clone(),
            None if !self.frames.is_empty() => format!(
                "{}${}",
                self.callee_owner.rsplit('/').next().unwrap_or_default(),
                self.callee
            ),
            None => {
                let name = if self.is_lambda {
                    // The class name kotlinc invents for the lambda, when kt_front numbered it.
                    self.invented
                        .clone()
                        .unwrap_or_else(|| lambda_class_name(&self.function_name))
                } else {
                    self.accessor_marker
                        .clone()
                        .unwrap_or_else(|| self.function_name.clone())
                };
                // A constructor (its superclass call, an `init` block) names its local classes in
                // the class's own scope (`FormField$1`, not `FormField$_init_$1`).
                // (derived from kotlinc output: `FormField$1$1`, `C$1` in an `init` block)
                let name = name
                    .strip_prefix("_init_")
                    .map_or(name.as_str(), |rest| rest.trim_start_matches('$'));
                // A companion's initializers name their markers after the companion
                // (`WithCompanion$Companion$c1$1`), see `naming_owner`.
                let owner = self
                    .naming_owner
                    .as_ref()
                    .unwrap_or(&self.owner)
                    .rsplit('/')
                    .next()
                    .unwrap_or_default();
                if name.is_empty() {
                    owner.to_owned()
                } else {
                    format!("{owner}${name}")
                }
            }
        };
        match &self.marker_local {
            Some(local) => format!("{outer}${local}"),
            None => outer,
        }
    }

    /// The suffix of the next marker of the base, and its number. The method's own markers without a
    /// local are numbered together with its lambdas; the others are numbered within their base.
    /// The marker of an inline lambda whose number the front end gave (`local_number`, counted per
    /// enclosing name, so that overloads of one name share it, as kotlinc's
    /// `InventNamesForLocalClasses` counts); other lambdas are numbered here.
    pub fn next_marker_for(&mut self, local_number: u32) -> (String, u32) {
        if local_number != 0
            && self.marker_scope.is_empty()
            && self.marker_local.is_none()
            && self.frames.is_empty()
            && !self.is_lambda
        {
            let base = self.marker_base();
            self.method_markers = self.method_markers.max(local_number);
            return (format!("{base}${local_number}"), local_number);
        }
        self.next_marker()
    }

    pub fn next_marker(&mut self) -> (String, u32) {
        let pending = self.pending_marker();
        self.number_marker(&pending)
    }
}
