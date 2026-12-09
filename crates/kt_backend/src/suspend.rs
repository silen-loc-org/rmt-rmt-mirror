//! A suspend lambda: the class of `sequence { yield(..); .. }` over `Int`, a `RestrictedSuspendLambda`
//! state machine (row 15u35f2a). Only a body that is a straight list of `yield(<Int constant>)` calls is
//! built; every other suspend lambda is refused naming its row (`lambda.rs:lambda_with`).
//!
//! The class, its methods, the state labels and the line numbers are derived from kotlinc 2.4.21 output
//! (fixtures `seqyield15u35f2`, `seqconst15u35f2a`). Upstream, at 9180ce6a7a7d3627f88b424717583f28ddca052d,
//! compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt:
//! `generateStateMachinesTableswitch` (the `tableswitch` on `label`), `generateSpillAndUnspill` (the
//! `L$0` spill and reload), `writeDebugMetadata` (the `DebugMetadata` annotation, version 2).

use kt_asm::annotation::AnnotationValue;
use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{
    AnnotationNode, ClassNode, CodeNode, FieldNode, InnerClassNode, Insn, LocalVariableNode,
    MethodNode,
};
use kt_front::fir::{Argument, Constant as FirConstant, Expr, Lambda, Statement};
use kt_front::symbols::Owner;
use kt_front::types::{Type, TypeArg};
use kt_metadata::METADATA_VERSION;

use crate::code::Code;
use crate::facade::JAVA_8_MAJOR_VERSION;
use crate::module::Module;

const SCOPE: &str = "kotlin/sequences/SequenceScope";
const CONTINUATION: &str = "kotlin/coroutines/Continuation";
const CONT_DESC: &str = "Lkotlin/coroutines/Continuation;";
const OBJECT_DESC: &str = "Ljava/lang/Object;";
const RESTRICTED: &str = "kotlin/coroutines/jvm/internal/RestrictedSuspendLambda";
const FUNCTION2: &str = "kotlin/jvm/functions/Function2";
const INT: &str = "kotlin/Int";
const UNIT_DESC: &str = "Lkotlin/Unit;";
const YIELD_DESC: &str = "(Ljava/lang/Object;Lkotlin/coroutines/Continuation;)Ljava/lang/Object;";
/// The extra flags of a synthetic class's `kotlin.Metadata` (`reference.rs:SYNTHETIC_EXTRA_FLAGS`).
const SUSPEND_EXTRA_FLAGS: i32 = 1328;
/// The message of the `IllegalStateException` of the state machine's default branch.
const RESUME_BEFORE_INVOKE: &str = "call to 'resume' before 'invoke' with coroutine";

/// The `yield` calls of a suspend lambda: the line and the value of each, and the line of its end.
pub(crate) struct Yields {
    /// The line of the lambda (`sequence {`), which the state machine's own code is on.
    pub line: u32,
    pub lines: Vec<u32>,
    pub values: Vec<i32>,
    pub end_line: u32,
}

/// The yields of a suspend lambda that is the body of `sequence { .. }` over `Int`, when its body is a
/// straight list of `yield(<Int constant>)` calls. `None` for any other suspend lambda.
pub(crate) fn sequence_yields(lambda: &Lambda<'_>) -> Option<Yields> {
    // A suspend function type is `Function2<receiver, Continuation<R>, Any?>` in the metadata; its
    // continuation is the lambda's one parameter, which the body does not use.
    let suspend_arity = matches!(&lambda.ty, Type::Class { meta, args, .. } if meta.is_suspend() && args.len() == 3);
    if !suspend_arity
        || lambda.parameters.len() != 1
        || !lambda.captures.is_empty()
        || lambda.receiver_name.as_deref() != Some("sequence")
    {
        return None;
    }
    let Some(Type::Class { id, args, .. }) = &lambda.receiver else {
        return None;
    };
    if id.internal_name() != SCOPE {
        return None;
    }
    let [
        TypeArg::Type(
            _,
            Type::Class {
                id: argument,
                nullable: false,
                ..
            },
        ),
    ] = args.as_slice()
    else {
        return None;
    };
    if argument.internal_name() != INT {
        return None;
    }
    let Expr::Block {
        statements,
        end_line,
        ..
    } = lambda.body.as_ref()
    else {
        return None;
    };
    let mut yields = Yields {
        line: lambda.line,
        lines: Vec::new(),
        values: Vec::new(),
        end_line: *end_line,
    };
    for statement in statements {
        let Statement::Expr(Expr::Call {
            function,
            args,
            line,
            ..
        }) = statement
        else {
            return None;
        };
        let is_yield = function.name == "yield"
            && matches!(&function.owner, Owner::Class(id) if id.internal_name() == SCOPE);
        let [
            Argument::Value(Expr::Const {
                value: FirConstant::Int(value),
                ..
            }),
        ] = args.as_slice()
        else {
            return None;
        };
        if !is_yield {
            return None;
        }
        yields.lines.push(*line);
        yields.values.push(*value);
    }
    (!yields.values.is_empty()).then_some(yields)
}

/// The labels, instructions and line numbers of one method's code.
#[derive(Default)]
struct Body {
    label_count: usize,
    insns: Vec<Insn>,
    lines: Vec<(usize, u32)>,
    locals: Vec<LocalVariableNode>,
}

impl Body {
    fn label(&mut self) -> usize {
        self.label_count += 1;
        self.label_count - 1
    }

    fn mark(&mut self, label: usize) {
        self.insns.push(Insn::Label(label));
    }

    /// The line number that starts at `label`.
    fn line(&mut self, label: usize, line: u32) {
        self.lines.push((label, line));
    }

    fn op(&mut self, opcode: i32) {
        self.insns.push(Insn::Op(opcode));
    }

    fn var(&mut self, opcode: i32, slot: i32) {
        self.insns.push(Insn::Var(opcode, slot));
    }

    fn type_insn(&mut self, opcode: i32, class: &str) {
        self.insns.push(Insn::Type(opcode, class.to_owned()));
    }

    fn field(&mut self, opcode: i32, owner: &str, name: &str, descriptor: &str) {
        self.insns.push(Insn::Field(
            opcode,
            owner.to_owned(),
            name.to_owned(),
            descriptor.to_owned(),
        ));
    }

    fn method(&mut self, opcode: i32, owner: &str, name: &str, descriptor: &str) {
        self.insns.push(Insn::Method(
            opcode,
            owner.to_owned(),
            name.to_owned(),
            descriptor.to_owned(),
            false,
        ));
    }

    fn jump(&mut self, opcode: i32, label: usize) {
        self.insns.push(Insn::Jump(opcode, label));
    }

    /// An `int` constant, as kotlinc pushes it: `iconst`, `bipush`, `sipush`, then `ldc`.
    fn int(&mut self, value: i32) {
        match value {
            -1..=5 => self.op(op::ICONST_0 + value),
            -128..=127 => self.insns.push(Insn::IntOp(op::BIPUSH, value)),
            -32768..=32767 => self.insns.push(Insn::IntOp(op::SIPUSH, value)),
            _ => self.insns.push(Insn::Ldc(Constant::Int(value))),
        }
    }

    fn local(&mut self, name: &str, descriptor: &str, slot: i32, start: usize, end: usize) {
        self.locals.push(LocalVariableNode {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end,
            index: slot,
        });
    }

    fn finish(self) -> CodeNode {
        CodeNode {
            label_count: self.label_count,
            insns: self.insns,
            handlers: Vec::new(),
            lines: self.lines,
            locals: self.locals,
            inline_refs: Vec::new(),
        }
    }
}

fn method_node(
    access: i32,
    name: &str,
    descriptor: &str,
    signature: Option<String>,
    code: CodeNode,
) -> MethodNode {
    MethodNode {
        access,
        name: name.to_owned(),
        descriptor: descriptor.to_owned(),
        signature,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        invisible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        code: Some(code),
    }
}

/// The constructor `<init>(Continuation)`: `super(2, completion)`.
fn constructor(class: &str) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.var(op::ALOAD, 0);
    b.int(2);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESPECIAL,
        RESTRICTED,
        "<init>",
        "(ILkotlin/coroutines/Continuation;)V",
    );
    b.op(op::RETURN);
    let end = b.label();
    b.mark(end);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("$completion", CONT_DESC, 1, start, end);
    method_node(
        0,
        "<init>",
        "(Lkotlin/coroutines/Continuation;)V",
        Some(format!("(Lkotlin/coroutines/Continuation<-L{class};>;)V")),
        b.finish(),
    )
}

/// `invokeSuspend(Object)`: the state machine. Its state `k` (`label == k`) resumes after the `k`-th
/// suspension point; the state after the last one returns `Unit`.
///
/// Layout, as kotlinc emits it: the scope is read from `L$0` into local 2, `COROUTINE_SUSPENDED` into
/// local 3, then the `tableswitch` on `label`. Each state starts with `throwOnFailure(result)`; a state
/// after a suspension point loads `result` again and pops it at the point's resume label. A suspension
/// point stores the scope in `L$0` (nulled when the scope is not used after it), sets `label`, calls
/// `yield`, and returns `COROUTINE_SUSPENDED` when the call suspends.
fn invoke_suspend(class: &str, yields: &Yields) -> MethodNode {
    let count = yields.values.len();
    let stmt_line = |index: usize| {
        if index < count {
            yields.lines[index]
        } else {
            yields.end_line
        }
    };
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "L$0", OBJECT_DESC);
    b.type_insn(op::CHECKCAST, SCOPE);
    b.var(op::ASTORE, 2);
    b.method(
        op::INVOKESTATIC,
        "kotlin/coroutines/intrinsics/IntrinsicsKt",
        "getCOROUTINE_SUSPENDED",
        "()Ljava/lang/Object;",
    );
    let body = b.label();
    b.mark(body);
    // The state machine's own lines are the lambda's line (`line 1`).
    b.line(body, yields.line);
    b.var(op::ASTORE, 3);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "label", "I");
    let states: Vec<usize> = (0..=count).map(|_| b.label()).collect();
    let default = b.label();
    b.insns.push(Insn::TableSwitch {
        min: 0,
        max: count as i32,
        default,
        labels: states.clone(),
    });
    let pops: Vec<usize> = (0..count).map(|_| b.label()).collect();
    for index in 0..=count {
        b.mark(states[index]);
        b.var(op::ALOAD, 1);
        b.method(
            op::INVOKESTATIC,
            "kotlin/ResultKt",
            "throwOnFailure",
            "(Ljava/lang/Object;)V",
        );
        if index == 0 {
            let first = b.label();
            b.mark(first);
            b.line(first, stmt_line(0));
        } else {
            b.var(op::ALOAD, 1);
            b.mark(pops[index - 1]);
            b.line(pops[index - 1], stmt_line(index));
            b.op(op::POP);
        }
        if index == count {
            b.field(op::GETSTATIC, "kotlin/Unit", "INSTANCE", UNIT_DESC);
            b.op(op::ARETURN);
            continue;
        }
        // The suspension point `index`: the scope is the receiver, then the value, then the continuation.
        b.var(op::ALOAD, 2);
        b.int(yields.values[index]);
        b.method(
            op::INVOKESTATIC,
            "kotlin/coroutines/jvm/internal/Boxing",
            "boxInt",
            "(I)Ljava/lang/Integer;",
        );
        b.var(op::ALOAD, 0);
        b.type_insn(op::CHECKCAST, CONTINUATION);
        b.var(op::ALOAD, 0);
        b.var(op::ALOAD, 2);
        // The scope is not used after the last suspension point, so its spilled copy is nulled.
        if index + 1 == count {
            b.method(
                op::INVOKESTATIC,
                "kotlin/coroutines/jvm/internal/SpillingKt",
                "nullOutSpilledVariable",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
            );
        }
        b.field(op::PUTFIELD, class, "L$0", OBJECT_DESC);
        b.var(op::ALOAD, 0);
        b.int(index as i32 + 1);
        b.field(op::PUTFIELD, class, "label", "I");
        b.method(op::INVOKEVIRTUAL, SCOPE, "yield", YIELD_DESC);
        b.op(op::DUP);
        b.var(op::ALOAD, 3);
        b.jump(op::IF_ACMPNE, pops[index]);
        let ret = b.label();
        b.mark(ret);
        b.line(ret, yields.line);
        b.var(op::ALOAD, 3);
        b.op(op::ARETURN);
    }
    b.mark(default);
    b.line(default, yields.line);
    b.type_insn(op::NEW, "java/lang/IllegalStateException");
    b.op(op::DUP);
    b.insns
        .push(Insn::Ldc(Constant::String(RESUME_BEFORE_INVOKE.to_owned())));
    b.method(
        op::INVOKESPECIAL,
        "java/lang/IllegalStateException",
        "<init>",
        "(Ljava/lang/String;)V",
    );
    b.op(op::ATHROW);
    let end = b.label();
    b.mark(end);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("$result", OBJECT_DESC, 1, start, end);
    b.local(
        "$this$sequence",
        "Lkotlin/sequences/SequenceScope;",
        2,
        body,
        end,
    );
    method_node(
        op::ACC_PUBLIC | op::ACC_FINAL,
        "invokeSuspend",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        None,
        b.finish(),
    )
}

/// `create(Object, Continuation)`: a new instance whose `L$0` is the receiver `value`.
fn create(class: &str) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.type_insn(op::NEW, class);
    b.op(op::DUP);
    b.var(op::ALOAD, 2);
    b.method(
        op::INVOKESPECIAL,
        class,
        "<init>",
        "(Lkotlin/coroutines/Continuation;)V",
    );
    b.var(op::ASTORE, 3);
    b.var(op::ALOAD, 3);
    b.var(op::ALOAD, 1);
    b.field(op::PUTFIELD, class, "L$0", OBJECT_DESC);
    b.var(op::ALOAD, 3);
    b.type_insn(op::CHECKCAST, CONTINUATION);
    b.op(op::ARETURN);
    let end = b.label();
    b.mark(end);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("value", OBJECT_DESC, 1, start, end);
    b.local("$completion", CONT_DESC, 2, start, end);
    method_node(
        op::ACC_PUBLIC | op::ACC_FINAL,
        "create",
        "(Ljava/lang/Object;Lkotlin/coroutines/Continuation;)Lkotlin/coroutines/Continuation;",
        Some("(Ljava/lang/Object;Lkotlin/coroutines/Continuation<*>;)Lkotlin/coroutines/Continuation<Lkotlin/Unit;>;".to_owned()),
        b.finish(),
    )
}

/// `invoke(SequenceScope, Continuation)`: `create(p1, p2).invokeSuspend(Unit)`.
fn invoke(class: &str) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 1);
    b.var(op::ALOAD, 2);
    b.method(
        op::INVOKEVIRTUAL,
        class,
        "create",
        "(Ljava/lang/Object;Lkotlin/coroutines/Continuation;)Lkotlin/coroutines/Continuation;",
    );
    b.type_insn(op::CHECKCAST, class);
    b.field(op::GETSTATIC, "kotlin/Unit", "INSTANCE", UNIT_DESC);
    b.method(
        op::INVOKEVIRTUAL,
        class,
        "invokeSuspend",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
    );
    b.op(op::ARETURN);
    let end = b.label();
    b.mark(end);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("p1", "Lkotlin/sequences/SequenceScope;", 1, start, end);
    b.local("p2", CONT_DESC, 2, start, end);
    method_node(
        op::ACC_PUBLIC | op::ACC_FINAL,
        "invoke",
        "(Lkotlin/sequences/SequenceScope;Lkotlin/coroutines/Continuation;)Ljava/lang/Object;",
        Some("(Lkotlin/sequences/SequenceScope<-Ljava/lang/Integer;>;Lkotlin/coroutines/Continuation<-Lkotlin/Unit;>;)Ljava/lang/Object;".to_owned()),
        b.finish(),
    )
}

/// The bridge `invoke(Object, Object)` of `FunctionN`, which casts its parameters to `invoke`'s.
fn bridge(class: &str) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 1);
    b.type_insn(op::CHECKCAST, SCOPE);
    b.var(op::ALOAD, 2);
    b.type_insn(op::CHECKCAST, CONTINUATION);
    b.method(
        op::INVOKEVIRTUAL,
        class,
        "invoke",
        "(Lkotlin/sequences/SequenceScope;Lkotlin/coroutines/Continuation;)Ljava/lang/Object;",
    );
    b.op(op::ARETURN);
    let end = b.label();
    b.mark(end);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("p1", OBJECT_DESC, 1, start, end);
    b.local("p2", OBJECT_DESC, 2, start, end);
    method_node(
        op::ACC_PUBLIC | op::ACC_BRIDGE | op::ACC_SYNTHETIC,
        "invoke",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        None,
        b.finish(),
    )
}

fn string_array(values: Vec<String>) -> AnnotationValue {
    AnnotationValue::Array(values.into_iter().map(AnnotationValue::String).collect())
}

fn int_array(values: &[u32]) -> AnnotationValue {
    AnnotationValue::Array(
        values
            .iter()
            .map(|value| AnnotationValue::Int(*value as i32))
            .collect(),
    )
}

/// `@DebugMetadata` of the state machine (`kotlin/coroutines/jvm/internal/DebugMetadata`, version 2;
/// `CoroutineTransformerMethodVisitor.kt:writeDebugMetadata`): the
/// suspension points' lines, the lines after them, and for each spilled variable (here `$this$sequence`
/// at every point) its point index, field and name.
fn debug_metadata(class: &str, source_file: &str, yields: &Yields) -> AnnotationNode {
    let count = yields.values.len();
    let next_lines: Vec<u32> = (0..count)
        .map(|index| {
            yields
                .lines
                .get(index + 1)
                .copied()
                .unwrap_or(yields.end_line)
        })
        .collect();
    let points: Vec<u32> = (0..count as u32).collect();
    let fields = vec!["L$0".to_owned(); count];
    let names = vec!["$this$sequence".to_owned(); count];
    AnnotationNode {
        descriptor: "Lkotlin/coroutines/jvm/internal/DebugMetadata;".to_owned(),
        values: vec![
            (
                "f".to_owned(),
                AnnotationValue::String(source_file.to_owned()),
            ),
            ("l".to_owned(), int_array(&yields.lines)),
            ("nl".to_owned(), int_array(&next_lines)),
            ("i".to_owned(), int_array(&points)),
            ("s".to_owned(), string_array(fields)),
            ("n".to_owned(), string_array(names)),
            (
                "m".to_owned(),
                AnnotationValue::String("invokeSuspend".to_owned()),
            ),
            ("c".to_owned(), AnnotationValue::String(class.to_owned())),
            ("v".to_owned(), AnnotationValue::Int(2)),
        ],
    }
}

/// The `kotlin.Metadata` of the synthetic class: kind 3, with the data of its `Function` message.
fn metadata() -> AnnotationNode {
    let (d1, d2) = kt_metadata::encode_suspend_lambda(INT);
    AnnotationNode {
        descriptor: "Lkotlin/Metadata;".to_owned(),
        values: vec![
            (
                "mv".to_owned(),
                AnnotationValue::Array(
                    METADATA_VERSION
                        .iter()
                        .map(|version| AnnotationValue::Int(*version))
                        .collect(),
                ),
            ),
            ("k".to_owned(), AnnotationValue::Int(3)),
            ("xi".to_owned(), AnnotationValue::Int(SUSPEND_EXTRA_FLAGS)),
            ("d1".to_owned(), string_array(d1)),
            ("d2".to_owned(), string_array(d2)),
        ],
    }
}

/// The class of the suspend lambda `name` (`MainKt$gen$1`), whose enclosing method is the function
/// `code` is in, and whose yields are `yields`.
fn state_machine_class(
    name: &str,
    code: &Code<'_>,
    source_file: &str,
    yields: &Yields,
) -> ClassNode {
    let class_signature = format!(
        "L{RESTRICTED};L{FUNCTION2}<Lkotlin/sequences/SequenceScope<-Ljava/lang/Integer;>;Lkotlin/coroutines/Continuation<-Lkotlin/Unit;>;Ljava/lang/Object;>;"
    );
    ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_FINAL | op::ACC_SUPER,
        name: name.to_owned(),
        signature: Some(class_signature),
        super_name: Some(RESTRICTED.to_owned()),
        interfaces: vec![FUNCTION2.to_owned()],
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: Some((
            code.owner.clone(),
            Some((code.function_name.clone(), code.function_descriptor.clone())),
        )),
        header_outer: None,
        copy_order: false,
        inner_classes: vec![InnerClassNode {
            name: name.to_owned(),
            outer: None,
            inner: None,
            access: op::ACC_STATIC | op::ACC_FINAL,
        }],
        visible_annotations: vec![debug_metadata(name, source_file, yields), metadata()],
        invisible_annotations: Vec::new(),
        fields: vec![
            FieldNode {
                access: 0,
                name: "label".to_owned(),
                descriptor: "I".to_owned(),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            },
            FieldNode {
                access: op::ACC_PRIVATE | op::ACC_SYNTHETIC,
                name: "L$0".to_owned(),
                descriptor: OBJECT_DESC.to_owned(),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            },
        ],
        methods: vec![
            constructor(name),
            invoke_suspend(name, yields),
            create(name),
            invoke(name),
            bridge(name),
        ],
    }
}

/// Lowers the suspend lambda of `sequence { yield(..) }` (`yields`, from `sequence_yields`) to its state
/// machine class, registered with the module, and emits its value: `new C(null)`, cast to `Function2`
/// (`MainKt$gen$1`, `gen`, derived from kotlinc output).
pub(crate) fn sequence_lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    number: u32,
    yields: &Yields,
) -> Result<String, String> {
    let name = format!("{}${}${number}", code.owner, code.function_name);
    let source_file = facades.file_name(code.file);
    let class = state_machine_class(&name, code, &source_file, yields);
    facades.add_synthetic(class);
    code.insn(Insn::Type(op::NEW, name.clone()));
    code.op(op::DUP);
    code.op(op::ACONST_NULL);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        name.clone(),
        "<init>".to_owned(),
        "(Lkotlin/coroutines/Continuation;)V".to_owned(),
        false,
    ));
    code.insn(Insn::Type(op::CHECKCAST, FUNCTION2.to_owned()));
    Ok(format!("L{FUNCTION2};"))
}
