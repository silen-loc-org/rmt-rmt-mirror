//! The tree model: a class as nodes (`ClassNode`, `FieldNode`, `MethodNode`) whose code is a list of
//! instructions over label ids. Code generation and the bytecode passes work on this model, and
//! `ClassNode::to_bytes` replays it into the `ClassWriter`, which then computes frames and maxs.
//!
//! ASM: org/objectweb/asm/tree/ClassNode.java, MethodNode.java and the instruction nodes (ASM 9.6),
//! reduced to what the writer needs. The replay order is the order in which kotlinc visits a class;
//! the constant pool follows it.

use std::collections::{HashMap, HashSet};

use crate::annotation::AnnotationValue;
use crate::class::ClassWriter;
use crate::method::{LocalVariable, MethodWriter};
use crate::symbols::{Constant, Handle};

/// One annotation: its descriptor and its element values.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationNode {
    pub descriptor: String,
    pub values: Vec<(String, AnnotationValue)>,
}

/// An entry of `InnerClasses`.
#[derive(Debug, Clone, PartialEq)]
pub struct InnerClassNode {
    pub name: String,
    pub outer: Option<String>,
    pub inner: Option<String>,
    pub access: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldNode {
    pub access: i32,
    pub name: String,
    pub descriptor: String,
    pub signature: Option<String>,
    pub constant: Option<Constant>,
    pub visible_annotations: Vec<AnnotationNode>,
    pub invisible_annotations: Vec<AnnotationNode>,
}

/// One instruction. Operands that name a label hold the label's id in the method's code.
#[derive(Debug, Clone, PartialEq)]
pub enum Insn {
    /// The position of a label; the instructions after it start at that label.
    Label(usize),
    /// An instruction without operand.
    Op(i32),
    /// An instruction with an int operand: `bipush`, `sipush`, `newarray`.
    IntOp(i32, i32),
    /// A local variable instruction: its opcode and slot (`ret` is not used).
    Var(i32, i32),
    /// `iinc`: slot and increment.
    Iinc(i32, i32),
    /// `new`, `anewarray`, `checkcast`, `instanceof`: the class or array descriptor.
    Type(i32, String),
    /// A field instruction: opcode, owner, name, descriptor.
    Field(i32, String, String, String),
    /// A method instruction: opcode, owner, name, descriptor, whether the owner is an interface.
    Method(i32, String, String, String, bool),
    InvokeDynamic(String, String, Handle, Vec<Constant>),
    /// A jump: opcode and target label.
    Jump(i32, usize),
    Ldc(Constant),
    TableSwitch {
        min: i32,
        max: i32,
        default: usize,
        labels: Vec<usize>,
    },
    LookupSwitch {
        default: usize,
        keys: Vec<i32>,
        labels: Vec<usize>,
    },
    MultiANewArray(String, i32),
}

/// An exception handler over a range of labels.
#[derive(Debug, Clone, PartialEq)]
pub struct TryCatchNode {
    pub start: usize,
    pub end: usize,
    pub handler: usize,
    pub catch_type: Option<String>,
}

/// A local variable's scope and slot.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalVariableNode {
    pub name: String,
    pub descriptor: String,
    pub signature: Option<String>,
    pub start: usize,
    pub end: usize,
    pub index: i32,
}

/// The code of a method: labels `0..label_count`, the instructions, and the debug tables.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CodeNode {
    pub label_count: usize,
    pub insns: Vec<Insn>,
    pub handlers: Vec<TryCatchNode>,
    /// The line number that starts at a label.
    pub lines: Vec<(usize, u32)>,
    pub locals: Vec<LocalVariableNode>,
    /// Classes that the method's code references without an instruction, which the class file still lists
    /// as referenced (`InnerClasses`): the `Ref` cell of a `var` that an inlined lambda touches (row 15r44c1).
    pub inline_refs: Vec<String>,
    /// The method needs more than 65535 local slots (row 15r44c7e1): the code is empty and the class writer
    /// reports it.
    pub slot_overflow: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MethodNode {
    pub access: i32,
    pub name: String,
    pub descriptor: String,
    pub signature: Option<String>,
    pub exceptions: Vec<String>,
    pub visible_annotations: Vec<AnnotationNode>,
    pub invisible_annotations: Vec<AnnotationNode>,
    pub visible_parameter_annotations: Vec<Vec<AnnotationNode>>,
    pub invisible_parameter_annotations: Vec<Vec<AnnotationNode>>,
    /// The parameter count that the parameter annotation tables list, when it is not the descriptor's
    /// count: an inner class's constructor lists its Kotlin parameters, not the outer instance
    /// (`visitAnnotableParameterCount`). `None` lists the descriptor's count.
    pub annotable_parameters: Option<usize>,
    pub code: Option<CodeNode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassNode {
    pub version: i32,
    pub access: i32,
    pub name: String,
    pub signature: Option<String>,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    pub source_file: Option<String>,
    pub source_debug: Option<String>,
    /// The enclosing class and, for a local or anonymous class, its enclosing method.
    pub outer: Option<(String, Option<(String, String)>)>,
    /// An enclosing class that the class file names before its methods, and then replaces with `outer`.
    /// A copy of a library class keeps the entries of the library's enclosing class in its constant pool.
    pub header_outer: Option<(String, Option<(String, String)>)>,
    /// Whether the class is a copy of a reference class in an inlined body, whose members and enclosing
    /// class the class file writes in another order: fields, methods, inner classes, annotations, the
    /// enclosing method, then the source.
    pub copy_order: bool,
    pub inner_classes: Vec<InnerClassNode>,
    pub visible_annotations: Vec<AnnotationNode>,
    pub invisible_annotations: Vec<AnnotationNode>,
    pub fields: Vec<FieldNode>,
    pub methods: Vec<MethodNode>,
}

const METADATA: &str = "Lkotlin/Metadata;";
const DEBUG_METADATA: &str = "Lkotlin/coroutines/jvm/internal/DebugMetadata;";
const SMAP: &str = "Lkotlin/jvm/internal/SourceDebugExtension;";

impl ClassNode {
    /// Replays the class into a `ClassWriter` and returns the class file.
    ///
    /// The order of the visits is kotlinc's: methods, then fields, then the class annotations in
    /// three groups (other annotations, `kotlin.Metadata`, and the source debug annotation after the
    /// source file), with the enclosing class and the inner classes between them.
    ///
    /// Fails when a method's code is inconsistent (row 15r44c7c): the error names the method.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut writer = ClassWriter::new();
        let interfaces: Vec<&str> = self.interfaces.iter().map(String::as_str).collect();
        writer.visit(
            self.version,
            self.access,
            &self.name,
            self.signature.as_deref(),
            self.super_name.as_deref(),
            &interfaces,
        );
        if self.copy_order {
            self.visit_header(&mut writer);
            self.visit_fields(&mut writer);
            self.visit_methods(&mut writer)?;
            self.visit_inner(&mut writer);
            self.visit_annotations(&mut writer);
            self.visit_outer(&mut writer);
            self.visit_source(&mut writer);
        } else {
            self.visit_header(&mut writer);
            self.visit_methods(&mut writer)?;
            self.visit_fields(&mut writer);
            self.visit_annotations(&mut writer);
            self.visit_outer(&mut writer);
            self.visit_inner(&mut writer);
            self.visit_source(&mut writer);
        }
        writer.to_bytes()
    }
}

impl ClassNode {
    fn visit_header(&self, writer: &mut ClassWriter) {
        if let Some((owner, method)) = &self.header_outer {
            let method = method
                .as_ref()
                .map(|(name, descriptor)| (name.as_str(), descriptor.as_str()));
            writer.visit_outer_class(owner, method);
        }
    }

    fn visit_methods(&self, writer: &mut ClassWriter) -> Result<(), String> {
        for method in &self.methods {
            // kotlinc writes a suspend lambda's `DebugMetadata` (a class annotation) while it visits
            // `invokeSuspend`, after the method's name and descriptor and before its code, so the
            // annotation's constants come there (derived from kotlinc output, fixture `seqyield15u35f2`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt
            if method.name == "invokeSuspend"
                && let Some(debug) = self
                    .visible_annotations
                    .iter()
                    .find(|annotation| annotation.descriptor == DEBUG_METADATA)
            {
                writer.symbols.add_constant_utf8(&method.name);
                writer.symbols.add_constant_utf8(&method.descriptor);
                // The spilled fields other than the scope's `L$0` (`I$0`, `L$1`) are made (name, then descriptor)
                // before the annotation, as `L$0` and the captured fields are not (derived from kotlinc output,
                // fixtures `seqspill15u35f2b`, `seqcapture15u35f2d`: `L$1`, `I$0` come before `DebugMetadata`).
                for field in self.fields.iter().filter(|field| {
                    field.name.starts_with("I$")
                        || (field.name.starts_with("L$") && field.name != "L$0")
                }) {
                    writer.symbols.add_constant_utf8(&field.name);
                    writer.symbols.add_constant_utf8(&field.descriptor);
                }
                crate::annotation::encode_annotation(
                    &mut writer.symbols,
                    &debug.descriptor,
                    &borrow(&debug.values),
                );
            }
            method.accept(writer)?;
        }
        Ok(())
    }

    fn visit_fields(&self, writer: &mut ClassWriter) {
        let mut constructor_named = false;
        for field in &self.fields {
            // A regenerated copy's captured fields are made after its constructor is started, so the
            // constructor's name and descriptor come before them in the pool.
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:generateConstructorAndFields
            if self.copy_order
                && !constructor_named
                && field.access & crate::opcodes::ACC_SYNTHETIC != 0
                && let Some(init) = self.methods.iter().find(|method| method.name == "<init>")
            {
                writer.symbols.add_constant_utf8(&init.name);
                writer.symbols.add_constant_utf8(&init.descriptor);
                constructor_named = true;
            }
            let index = writer.add_field(
                field.access,
                &field.name,
                &field.descriptor,
                field.signature.as_deref(),
                field.constant.as_ref(),
            );
            for annotation in &field.visible_annotations {
                writer.add_field_annotation(
                    index,
                    &annotation.descriptor,
                    true,
                    &borrow(&annotation.values),
                );
            }
            for annotation in &field.invisible_annotations {
                writer.add_field_annotation(
                    index,
                    &annotation.descriptor,
                    false,
                    &borrow(&annotation.values),
                );
            }
        }
    }

    fn visit_annotations(&self, writer: &mut ClassWriter) {
        let is_other = |annotation: &&AnnotationNode| {
            annotation.descriptor != METADATA && annotation.descriptor != SMAP
        };
        // The invisible annotations are visited first: `@DslMarker annotation class Mark` creates
        // `kotlin/DslMarker` in the pool before the synthetic `Retention` (probe `pd1`). The attributes
        // are still written visible first, by the writer.
        for annotation in self.invisible_annotations.iter().filter(is_other) {
            writer.add_annotation(&annotation.descriptor, false, &borrow(&annotation.values));
        }
        for annotation in self.visible_annotations.iter().filter(is_other) {
            writer.add_annotation(&annotation.descriptor, true, &borrow(&annotation.values));
        }
        for annotation in self
            .visible_annotations
            .iter()
            .filter(|a| a.descriptor == METADATA)
        {
            writer.add_annotation(&annotation.descriptor, true, &borrow(&annotation.values));
        }
    }

    fn visit_outer(&self, writer: &mut ClassWriter) {
        if let Some((owner, method)) = &self.outer {
            let method = method
                .as_ref()
                .map(|(name, descriptor)| (name.as_str(), descriptor.as_str()));
            writer.visit_outer_class(owner, method);
        }
    }

    fn visit_inner(&self, writer: &mut ClassWriter) {
        for inner in &self.inner_classes {
            writer.visit_inner_class(
                &inner.name,
                inner.outer.as_deref(),
                inner.inner.as_deref(),
                inner.access,
            );
        }
    }

    fn visit_source(&self, writer: &mut ClassWriter) {
        if let Some(file) = &self.source_file {
            writer.visit_source(file);
        }
        for annotation in self
            .invisible_annotations
            .iter()
            .filter(|a| a.descriptor == SMAP)
        {
            writer.add_annotation(&annotation.descriptor, false, &borrow(&annotation.values));
        }
        if let Some(debug) = &self.source_debug {
            writer.visit_source_debug(debug);
        }
    }
}

impl MethodNode {
    /// Visits the method: its annotations, then its code, and adds it to the class.
    fn accept(&self, writer: &mut ClassWriter) -> Result<(), String> {
        let exceptions: Vec<&str> = self.exceptions.iter().map(String::as_str).collect();
        let mut method = MethodWriter::new(
            &mut writer.symbols,
            self.access,
            &self.name,
            &self.descriptor,
            self.signature.as_deref(),
            &exceptions,
        );
        if let Some(count) = self.annotable_parameters {
            method.set_annotable_parameters(count);
        }
        for annotation in &self.visible_annotations {
            method.add_annotation(
                &mut writer.symbols,
                &annotation.descriptor,
                true,
                &borrow(&annotation.values),
            );
        }
        for annotation in &self.invisible_annotations {
            method.add_annotation(
                &mut writer.symbols,
                &annotation.descriptor,
                false,
                &borrow(&annotation.values),
            );
        }
        for (parameter, annotations) in self.visible_parameter_annotations.iter().enumerate() {
            for annotation in annotations {
                method.add_parameter_annotation(
                    &mut writer.symbols,
                    parameter,
                    &annotation.descriptor,
                    true,
                    &borrow(&annotation.values),
                );
            }
        }
        for (parameter, annotations) in self.invisible_parameter_annotations.iter().enumerate() {
            for annotation in annotations {
                method.add_parameter_annotation(
                    &mut writer.symbols,
                    parameter,
                    &annotation.descriptor,
                    false,
                    &borrow(&annotation.values),
                );
            }
        }
        if let Some(code) = &self.code {
            code.accept(writer, &mut method)?;
        }
        writer.add_method(method);
        Ok(())
    }
}

impl CodeNode {
    /// The jump targets that kotlinc's optimizer redirects: a branch to a label that is followed
    /// (through other labels and `nop`s, but no line number) by a `goto` jumps to that `goto`'s
    /// target instead, following chains of them.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantGotoMethodTransformer.kt:transform
    fn redirected_jumps(&self) -> HashMap<usize, usize> {
        let line_labels: HashSet<usize> = self.lines.iter().map(|(label, _)| *label).collect();
        let mut current: HashSet<usize> = HashSet::new();
        let mut replace: HashMap<usize, usize> = HashMap::new();
        let mut pending: Option<usize> = None;
        for insn in self.insns.iter().rev() {
            match insn {
                Insn::Label(label) => {
                    // A line number follows its label, so it is seen first going backwards.
                    if line_labels.contains(label) {
                        current.clear();
                        pending = None;
                    }
                    current.insert(*label);
                    if let Some(target) = pending {
                        replace.insert(*label, target);
                    }
                }
                Insn::Jump(opcode, target) if *opcode == crate::opcodes::GOTO => {
                    pending = Some(*target);
                    if !current.contains(target) {
                        current.clear();
                    }
                }
                Insn::Op(opcode) if *opcode == crate::opcodes::NOP => {}
                _ => {
                    current.clear();
                    pending = None;
                }
            }
        }
        let mut redirected = HashMap::new();
        for insn in &self.insns {
            let Insn::Jump(_, target) = insn else {
                continue;
            };
            let mut last = *target;
            let mut visited = vec![last];
            let mut cycle = false;
            while let Some(next) = replace.get(&last) {
                if visited.contains(next) {
                    cycle = true;
                    break;
                }
                visited.push(*next);
                last = *next;
            }
            if !cycle && last != *target {
                redirected.insert(*target, last);
            }
        }
        redirected
    }

    fn accept(&self, writer: &mut ClassWriter, method: &mut MethodWriter) -> Result<(), String> {
        if self.slot_overflow {
            method.visit_slot_overflow();
        }
        let redirected = self.redirected_jumps();
        let labels: Vec<usize> = (0..self.label_count).map(|_| method.new_label()).collect();
        for handler in &self.handlers {
            method.visit_try_catch_block(
                &mut writer.symbols,
                labels[handler.start],
                labels[handler.end],
                labels[handler.handler],
                handler.catch_type.as_deref(),
            );
        }
        for insn in &self.insns {
            let symbols = &mut writer.symbols;
            match insn {
                Insn::Label(label) => method.visit_label(labels[*label]),
                Insn::Op(opcode) => method.visit_insn(symbols, *opcode),
                Insn::IntOp(opcode, operand) => method.visit_int_insn(symbols, *opcode, *operand),
                Insn::Var(opcode, var) => method.visit_var_insn(symbols, *opcode, *var),
                Insn::Iinc(var, increment) => method.visit_iinc_insn(symbols, *var, *increment),
                Insn::Type(opcode, class) => method.visit_type_insn(symbols, *opcode, class),
                Insn::Field(opcode, owner, name, descriptor) => {
                    method.visit_field_insn(symbols, *opcode, owner, name, descriptor)
                }
                Insn::Method(opcode, owner, name, descriptor, is_interface) => method
                    .visit_method_insn(symbols, *opcode, owner, name, descriptor, *is_interface),
                Insn::InvokeDynamic(name, descriptor, bootstrap, arguments) => method
                    .visit_invoke_dynamic_insn(symbols, name, descriptor, bootstrap, arguments),
                Insn::Jump(opcode, label) => {
                    let label = redirected.get(label).unwrap_or(label);
                    method.visit_jump_insn(symbols, *opcode, labels[*label])
                }
                Insn::Ldc(constant) => method.visit_ldc_insn(symbols, constant),
                Insn::TableSwitch {
                    min,
                    max,
                    default,
                    labels: targets,
                } => {
                    let targets: Vec<usize> = targets.iter().map(|t| labels[*t]).collect();
                    method.visit_table_switch_insn(symbols, *min, *max, labels[*default], &targets)
                }
                Insn::LookupSwitch {
                    default,
                    keys,
                    labels: targets,
                } => {
                    let targets: Vec<usize> = targets.iter().map(|t| labels[*t]).collect();
                    method.visit_lookup_switch_insn(symbols, labels[*default], keys, &targets)
                }
                Insn::MultiANewArray(descriptor, dimensions) => {
                    method.visit_multi_anewarray_insn(symbols, descriptor, *dimensions)
                }
            }
        }
        for (label, line) in &self.lines {
            method.visit_line_number(*line, labels[*label]);
        }
        for local in &self.locals {
            method.visit_local_variable(
                &mut writer.symbols,
                &LocalVariable {
                    name: &local.name,
                    descriptor: &local.descriptor,
                    signature: local.signature.as_deref(),
                    start: labels[local.start],
                    end: labels[local.end],
                    index: local.index,
                },
            );
        }
        method.visit_maxs(&mut writer.symbols)
    }
}

fn borrow(values: &[(String, AnnotationValue)]) -> Vec<(&str, AnnotationValue)> {
    values
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect()
}
