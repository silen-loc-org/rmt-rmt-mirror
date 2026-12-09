//! A suspend lambda: the class of `sequence { .. }`, a `RestrictedSuspendLambda` state machine (rows
//! 15u35f2a, 15u35f2a2, 15u35f2b, 15u35f2d). Three bodies are built (`Shape`): a straight list of
//! `yield(<constant of Int, Long or String>)` calls (`Shape::Yields`), a counter loop
//! `var i = c; while (true) { yield(i); i++ }` over `Int` with `i` spilled to `I$0` (`Shape::Counter`), and
//! a `for (x in list) yield(x * c)` over a captured `List<Int>`, with the list in the field `$list`
//! (`Shape::Iterate`). Every other suspend lambda is refused naming its row (`lambda.rs:lambda_with`).
//!
//! The class, its methods, the state labels and the line numbers are derived from kotlinc 2.4.21 output
//! (fixtures `seqyield15u35f2`, `seqconst15u35f2a`, `seqstr15u35f2a2`, `seqlong15u35f2a2`,
//! `seqexpr15u35f2a2`, `seqspill15u35f2b`, `seqcapture15u35f2d`). Upstream, at 9180ce6a7a7d3627f88b424717583f28ddca052d,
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
use kt_front::fir::{Argument, Capture, Constant as FirConstant, Expr, Lambda, LocalId, Statement};
use kt_front::symbols::Owner;
use kt_front::types::{Type, TypeArg};
use kt_metadata::METADATA_VERSION;
use std::collections::HashMap;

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
const LONG: &str = "kotlin/Long";
const STRING: &str = "kotlin/String";
const UNIT_DESC: &str = "Lkotlin/Unit;";
const LIST_DESC: &str = "Ljava/util/List;";
const YIELD_DESC: &str = "(Ljava/lang/Object;Lkotlin/coroutines/Continuation;)Ljava/lang/Object;";
/// The extra flags of a synthetic class's `kotlin.Metadata` (`reference.rs:SYNTHETIC_EXTRA_FLAGS`).
const SUSPEND_EXTRA_FLAGS: i32 = 1328;
/// The message of the `IllegalStateException` of the state machine's default branch.
const RESUME_BEFORE_INVOKE: &str = "call to 'resume' before 'invoke' with coroutine";

/// The element type `T` of the `SequenceScope<T>` of a `sequence { }`: the built ones are `Int`, `Long`
/// and `String`.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Element {
    Int,
    Long,
    String,
}

impl Element {
    /// The internal name of the element class (`kotlin/Int`), as the metadata names it.
    fn internal(self) -> &'static str {
        match self {
            Element::Int => INT,
            Element::Long => LONG,
            Element::String => STRING,
        }
    }

    /// The boxed class of the element (`java/lang/Integer`), as the signatures write the type argument.
    fn boxed(self) -> &'static str {
        match self {
            Element::Int => "java/lang/Integer",
            Element::Long => "java/lang/Long",
            Element::String => "java/lang/String",
        }
    }
}

/// The value of one `yield` call: a constant of the element type.
pub(crate) enum YieldValue {
    Int(i32),
    Long(i64),
    String(String),
}

/// The yields of a suspend lambda: the line and the value of each, and the line of its end.
pub(crate) struct Yields {
    /// The line of the lambda (`sequence {`), which the state machine's own code is on.
    pub line: u32,
    /// The element type of the `sequence { }`.
    pub element: Element,
    pub lines: Vec<u32>,
    pub values: Vec<YieldValue>,
    pub end_line: u32,
}

/// The shape of a suspend lambda that is the body of `sequence { .. }`, which the state machine of its
/// row builds: a straight list of yields of constants (row 15u35f2a), or a counter loop (row 15u35f2b).
pub(crate) enum Shape {
    Yields(Yields),
    Counter(Counter),
    Iterate(Iterate),
}

impl Shape {
    /// The element type of the `sequence { }`.
    fn element(&self) -> Element {
        match self {
            Shape::Yields(yields) => yields.element,
            Shape::Counter(_) | Shape::Iterate(_) => Element::Int,
        }
    }

    /// The captured value that the state machine's class keeps in a field (`$list`), if any.
    fn captured(&self) -> Option<&Iterate> {
        match self {
            Shape::Iterate(iterate) => Some(iterate),
            _ => None,
        }
    }
}

/// `for (x in list) yield(x * c)` over a captured `List<Int>` (`list` is a captured parameter, a `final` field
/// `$list`), the state machine's loop over an iterator (row 15u35f2d). Derived from kotlinc 2.4.21 output
/// (fixture `seqcapture15u35f2d`): the iterator is local 3, `x` local 4, the marker local 5; the spilled
/// variables at the point are the scope (`L$0`), the iterator (`L$1`) and `x` (`I$0`, live only in its
/// `LocalVariableTable` range), and the resume label reloads `I$0` and `L$1`.
pub(crate) struct Iterate {
    /// The line of the lambda (`sequence {`).
    pub line: u32,
    /// The line of the lambda's end (`}`), where the loop's exit is.
    pub end_line: u32,
    /// The line of `for`, which the yield and the loop's back edge are on.
    pub for_line: u32,
    /// The name of the loop variable.
    pub name: String,
    /// The constant `c` of `x * c`.
    pub times: i32,
    /// The captured `List<Int>`: its name (`list`, the field `$list`) and local id.
    pub captured: String,
    pub captured_id: LocalId,
}

/// `var i = <Int constant>; while (true) { yield(i); i++ }`: a loop that suspends with the local `i` live
/// across the suspension point, so `i` is spilled to the field `I$0` (kotlinc 2.4.21 output, fixture
/// `seqspill15u35f2b`).
pub(crate) struct Counter {
    /// The line of the lambda (`sequence {`).
    pub line: u32,
    /// The line of `var i = ..`, which the store of `init` is on.
    pub var_line: u32,
    /// The line of `while (true)`, which the loop head is on.
    pub loop_line: u32,
    /// The line of `yield(i)`, the suspension point.
    pub yield_line: u32,
    /// The line of `i++`, the statement after the suspension point.
    pub inc_line: u32,
    /// The name of `i`.
    pub name: String,
    /// The value `i` starts from.
    pub init: i32,
}

/// The element type of `sequence { .. }` (its receiver is `SequenceScope<T>`, `T` non-null `Int`, `Long`
/// or `String`), when the lambda is a suspend lambda of that shape. `None` otherwise.
fn sequence_element(lambda: &Lambda<'_>) -> Option<Element> {
    // A suspend function type is `Function2<receiver, Continuation<R>, Any?>` in the metadata; its
    // continuation is the lambda's one parameter, which the body does not use.
    let suspend_arity = matches!(&lambda.ty, Type::Class { meta, args, .. } if meta.is_suspend() && args.len() == 3);
    if !suspend_arity
        || lambda.parameters.len() != 1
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
    let name = argument.internal_name();
    if name == INT {
        Some(Element::Int)
    } else if name == LONG {
        Some(Element::Long)
    } else if name == STRING {
        Some(Element::String)
    } else {
        None
    }
}

/// The state machine shape of a suspend lambda that is the body of `sequence { .. }`: a counter loop
/// (`counter_loop`) or a straight list of yields of constants (`straight_yields`). `None` for any
/// other suspend lambda.
pub(crate) fn sequence_shape(
    lambda: &Lambda<'_>,
    names: &HashMap<LocalId, String>,
) -> Option<Shape> {
    let element = sequence_element(lambda)?;
    let Expr::Block {
        statements,
        end_line,
        ..
    } = lambda.body.as_ref()
    else {
        return None;
    };
    if let Some(counter) = counter_loop(lambda, element, statements, names) {
        return Some(Shape::Counter(counter));
    }
    if let Some(iterate) = iterate_loop(lambda, element, statements, *end_line, names) {
        return Some(Shape::Iterate(iterate));
    }
    straight_yields(lambda, element, statements, *end_line).map(Shape::Yields)
}

/// `for (x in list) yield(x * c)` over a captured `List<Int>` (row 15u35f2d): the one captured value is
/// the `List` (`lambda.captures`), local, not a shared `var`.
fn iterate_loop(
    lambda: &Lambda<'_>,
    element: Element,
    statements: &[Statement<'_>],
    end_line: u32,
    names: &HashMap<LocalId, String>,
) -> Option<Iterate> {
    if element != Element::Int {
        return None;
    }
    let [
        Capture::Local {
            id: captured_id,
            name: captured,
            ty,
            shared: false,
        },
    ] = lambda.captures.as_slice()
    else {
        return None;
    };
    // The captured `List<Int>`, non-null.
    let Type::Class {
        id,
        args,
        nullable: false,
        ..
    } = ty
    else {
        return None;
    };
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
    if id.internal_name() != "kotlin/collections/List" || argument.internal_name() != INT {
        return None;
    }
    let [
        Statement::For {
            variable,
            destructured,
            discard: false,
            iterable: Expr::GetLocal { id: iterated, .. },
            body,
            line: for_line,
            ..
        },
    ] = statements
    else {
        return None;
    };
    if !destructured.is_empty() || iterated != captured_id {
        return None;
    }
    // The body is `yield(x * c)`, alone or as the only statement of a block.
    let call = match body {
        Expr::Block { statements, .. } => match statements.as_slice() {
            [Statement::Expr(call)] => call,
            _ => return None,
        },
        call => call,
    };
    let Expr::Call { function, args, .. } = call else {
        return None;
    };
    let is_yield = function.name == "yield"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == SCOPE);
    if !is_yield {
        return None;
    }
    let [
        Argument::Value(Expr::Call {
            function: times,
            dispatch: Some(receiver),
            args: times_args,
            ..
        }),
    ] = args.as_slice()
    else {
        return None;
    };
    let [
        Argument::Value(Expr::Const {
            value: FirConstant::Int(factor),
            ..
        }),
    ] = times_args.as_slice()
    else {
        return None;
    };
    let is_times = times.name == "times"
        && matches!(&times.owner, Owner::Class(class) if class.internal_name() == INT);
    let Expr::GetLocal { id: read, .. } = receiver.as_ref() else {
        return None;
    };
    if !is_times || read != variable {
        return None;
    }
    Some(Iterate {
        line: lambda.line,
        end_line,
        for_line: *for_line,
        name: names.get(variable)?.clone(),
        times: *factor,
        captured: captured.clone(),
        captured_id: *captured_id,
    })
}

/// `var i = <Int constant>; while (true) { yield(i); i++ }` over `Int` (row 15u35f2b).
fn counter_loop(
    lambda: &Lambda<'_>,
    element: Element,
    statements: &[Statement<'_>],
    names: &HashMap<LocalId, String>,
) -> Option<Counter> {
    if element != Element::Int || !lambda.captures.is_empty() {
        return None;
    }
    let [
        Statement::Local {
            id,
            value: Some(init),
            line: var_line,
        },
        Statement::While {
            condition,
            body,
            line: loop_line,
            ..
        },
    ] = statements
    else {
        return None;
    };
    if !matches!(
        condition,
        Expr::Const {
            value: FirConstant::Boolean(true),
            ..
        }
    ) {
        return None;
    }
    let init = match crate::code::const_property_value_in(init, &|_| None)? {
        kt_asm::symbols::Constant::Int(value) => value,
        _ => return None,
    };
    let Expr::Block {
        statements: body, ..
    } = body
    else {
        return None;
    };
    let [
        Statement::Expr(Expr::Call {
            function,
            args,
            line: yield_line,
            ..
        }),
        Statement::Expr(Expr::IncDec {
            target,
            prefix: false,
            ty,
            line: inc_line,
            ..
        }),
    ] = body.as_slice()
    else {
        return None;
    };
    let is_yield = function.name == "yield"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == SCOPE);
    let reads_local =
        |expr: &Expr<'_>| matches!(expr, Expr::GetLocal { id: read, .. } if read == id);
    let [Argument::Value(yielded)] = args.as_slice() else {
        return None;
    };
    let is_int = matches!(ty, Type::Class { id, .. } if id.internal_name() == INT);
    if !is_yield || !reads_local(yielded) || !reads_local(target) || !is_int {
        return None;
    }
    Some(Counter {
        line: lambda.line,
        var_line: *var_line,
        loop_line: *loop_line,
        yield_line: *yield_line,
        inc_line: *inc_line,
        name: names.get(id)?.clone(),
        init,
    })
}

/// The yields of a suspend lambda whose body is a straight list of `yield(<constant of the element type>)`
/// calls (row 15u35f2a, 15u35f2a2).
fn straight_yields(
    lambda: &Lambda<'_>,
    element: Element,
    statements: &[Statement<'_>],
    end_line: u32,
) -> Option<Yields> {
    if !lambda.captures.is_empty() {
        return None;
    }
    let mut yields = Yields {
        line: lambda.line,
        element,
        lines: Vec::new(),
        values: Vec::new(),
        end_line,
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
        let [Argument::Value(value)] = args.as_slice() else {
            return None;
        };
        if !is_yield {
            return None;
        }
        // A constant of the element type, folded as kotlinc folds it (`yield(1 + 2)` is `3`,
        // `yield("y" + "z")` is `"yz"`).
        let value = match element {
            Element::String => {
                YieldValue::String(crate::code::constant_string_text(value, &|_| None)?)
            }
            _ => match (
                element,
                crate::code::const_property_value_in(value, &|_| None)?,
            ) {
                (Element::Int, kt_asm::symbols::Constant::Int(value)) => YieldValue::Int(value),
                (Element::Long, kt_asm::symbols::Constant::Long(value)) => YieldValue::Long(value),
                _ => return None,
            },
        };
        yields.lines.push(*line);
        yields.values.push(value);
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

    /// A `long` constant: `lconst_0`, `lconst_1`, else `ldc2_w`.
    fn long(&mut self, value: i64) {
        match value {
            0 => self.op(op::LCONST_0),
            1 => self.op(op::LCONST_1),
            _ => self.insns.push(Insn::Ldc(Constant::Long(value))),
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

/// The constructor `<init>(Continuation)`: `super(2, completion)`. A state machine with a captured `List`
/// (`Shape::Iterate`) takes it first, and stores it in `$list` before the super call.
fn constructor(class: &str, captured: Option<&Iterate>) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    if let Some(iterate) = captured {
        b.var(op::ALOAD, 0);
        b.var(op::ALOAD, 1);
        b.field(
            op::PUTFIELD,
            class,
            &format!("${}", iterate.captured),
            LIST_DESC,
        );
    }
    b.var(op::ALOAD, 0);
    b.int(2);
    let completion = if captured.is_some() { 2 } else { 1 };
    b.var(op::ALOAD, completion);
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
    match captured {
        Some(iterate) => {
            b.local(&format!("${}", iterate.captured), LIST_DESC, 1, start, end);
            b.local("$completion", CONT_DESC, 2, start, end);
            method_node(
                0,
                "<init>",
                "(Ljava/util/List;Lkotlin/coroutines/Continuation;)V",
                Some(format!(
                    "(Ljava/util/List<Ljava/lang/Integer;>;Lkotlin/coroutines/Continuation<-L{class};>;)V"
                )),
                b.finish(),
            )
        }
        None => {
            b.local("$completion", CONT_DESC, 1, start, end);
            method_node(
                0,
                "<init>",
                "(Lkotlin/coroutines/Continuation;)V",
                Some(format!("(Lkotlin/coroutines/Continuation<-L{class};>;)V")),
                b.finish(),
            )
        }
    }
}

/// `invokeSuspend(Object)`: the state machine. Its state `k` (`label == k`) resumes after the `k`-th
/// suspension point; the state after the last one returns `Unit`.
///
/// Layout, as kotlinc emits it: the scope is read from `L$0` into local 2, `COROUTINE_SUSPENDED` into
/// local 3, then the `tableswitch` on `label`. Each state starts with `throwOnFailure(result)`; a state
/// after a suspension point loads `result` again and pops it at the point's resume label. A suspension
/// point stores the scope in `L$0` (nulled when the scope is not used after it), sets `label`, calls
/// `yield`, and returns `COROUTINE_SUSPENDED` when the call suspends.
fn invoke_suspend_yields(class: &str, yields: &Yields) -> MethodNode {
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
        // The value is pushed as its element type, and boxed as `Boxing` boxes it (`boxInt`, `boxLong`);
        // a `String` is already a reference.
        match &yields.values[index] {
            YieldValue::Int(value) => {
                b.int(*value);
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/coroutines/jvm/internal/Boxing",
                    "boxInt",
                    "(I)Ljava/lang/Integer;",
                );
            }
            YieldValue::Long(value) => {
                b.long(*value);
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/coroutines/jvm/internal/Boxing",
                    "boxLong",
                    "(J)Ljava/lang/Long;",
                );
            }
            YieldValue::String(value) => b.insns.push(Insn::Ldc(Constant::String(value.clone()))),
        }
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

/// `invokeSuspend(Object)` of a counter loop (`Shape::Counter`): `i` is the field `I$0` across the suspension
/// point, and the scope is `L$0` (never nulled, the loop uses it again). Derived from kotlinc 2.4.21 output
/// (fixture `seqspill15u35f2b`): the scope is local 2, `i` local 3 (declared before the marker), the marker
/// `COROUTINE_SUSPENDED` local 4; the loop head is a `nop` on the `while` line, which the back edge jumps to;
/// the resume label restores `i` (`getfield I$0`, `istore 3`) before `throwOnFailure`, and `i`'s
/// `LocalVariableTable` entry is split at the resume label.
/// Upstream: `CoroutineTransformerMethodVisitor.kt` (`generateSpillAndUnspill`, the spill of `I$0` and the
/// reload at the resume label; `fieldNameForVar`, the name `<descriptor letter>$<index>`) at
/// 9180ce6a7a7d3627f88b424717583f28ddca052d.
fn invoke_suspend_counter(class: &str, counter: &Counter) -> MethodNode {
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
    b.line(body, counter.line);
    b.var(op::ASTORE, 4);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "label", "I");
    let first = b.label();
    let resume = b.label();
    let default = b.label();
    b.insns.push(Insn::TableSwitch {
        min: 0,
        max: 1,
        default,
        labels: vec![first, resume],
    });
    // State 0: `var i = init`, then the loop.
    b.mark(first);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    let var_label = b.label();
    b.mark(var_label);
    b.line(var_label, counter.var_line);
    b.int(counter.init);
    b.var(op::ISTORE, 3);
    let head = b.label();
    b.mark(head);
    b.line(head, counter.loop_line);
    b.op(op::NOP);
    let point = b.label();
    b.mark(point);
    b.line(point, counter.yield_line);
    // The suspension point: the scope and `i` (boxed) are the arguments; `i` and the scope are spilled first.
    b.var(op::ALOAD, 2);
    b.var(op::ILOAD, 3);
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
    b.field(op::PUTFIELD, class, "L$0", OBJECT_DESC);
    b.var(op::ALOAD, 0);
    b.var(op::ILOAD, 3);
    b.field(op::PUTFIELD, class, "I$0", "I");
    b.var(op::ALOAD, 0);
    b.int(1);
    b.field(op::PUTFIELD, class, "label", "I");
    b.method(op::INVOKEVIRTUAL, SCOPE, "yield", YIELD_DESC);
    b.op(op::DUP);
    b.var(op::ALOAD, 4);
    let pop = b.label();
    b.jump(op::IF_ACMPNE, pop);
    let ret = b.label();
    b.mark(ret);
    b.line(ret, counter.line);
    b.var(op::ALOAD, 4);
    b.op(op::ARETURN);
    // State 1: `i` is reloaded from `I$0`, then the result is checked and popped at the resume label.
    b.mark(resume);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "I$0", "I");
    b.var(op::ISTORE, 3);
    let restored = b.label();
    b.mark(restored);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    b.var(op::ALOAD, 1);
    b.mark(pop);
    b.line(pop, counter.inc_line);
    b.op(op::POP);
    b.insns.push(Insn::Iinc(3, 1));
    b.jump(op::GOTO, head);
    b.mark(default);
    b.line(default, counter.line);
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
    b.local(&counter.name, "I", 3, head, resume);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("$result", OBJECT_DESC, 1, start, end);
    // `i`'s range after the reload ends where the state machine's default branch starts.
    b.local(&counter.name, "I", 3, restored, default);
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

/// `invokeSuspend(Object)` of the shape `shape`.
fn invoke_suspend(class: &str, shape: &Shape) -> MethodNode {
    match shape {
        Shape::Yields(yields) => invoke_suspend_yields(class, yields),
        Shape::Counter(counter) => invoke_suspend_counter(class, counter),
        Shape::Iterate(iterate) => invoke_suspend_iterate(class, iterate),
    }
}

/// `invokeSuspend(Object)` of a `for` loop over a captured list (`Shape::Iterate`), see `Iterate`.
/// Upstream: `CoroutineTransformerMethodVisitor.kt` (`spillVariables`, `calculateVariablesToSpill`: a
/// variable is spilled when it is alive or visible to the debugger at the point, and the `DebugMetadata`
/// names only the visible ones) at 9180ce6a7a7d3627f88b424717583f28ddca052d.
fn invoke_suspend_iterate(class: &str, loop_: &Iterate) -> MethodNode {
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
    b.line(body, loop_.line);
    b.var(op::ASTORE, 5);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "label", "I");
    let first = b.label();
    let resume = b.label();
    let default = b.label();
    b.insns.push(Insn::TableSwitch {
        min: 0,
        max: 1,
        default,
        labels: vec![first, resume],
    });
    // State 0: the iterator of the captured list, then the loop.
    b.mark(first);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    let for_label = b.label();
    b.mark(for_label);
    b.line(for_label, loop_.for_line);
    b.var(op::ALOAD, 0);
    b.field(
        op::GETFIELD,
        class,
        format!("${}", loop_.captured).as_str(),
        "Ljava/util/List;",
    );
    b.insns.push(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/List".to_owned(),
        "iterator".to_owned(),
        "()Ljava/util/Iterator;".to_owned(),
        true,
    ));
    b.var(op::ASTORE, 3);
    let head = b.label();
    b.mark(head);
    b.var(op::ALOAD, 3);
    b.insns.push(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Iterator".to_owned(),
        "hasNext".to_owned(),
        "()Z".to_owned(),
        true,
    ));
    let exit = b.label();
    b.jump(op::IFEQ, exit);
    b.var(op::ALOAD, 3);
    b.insns.push(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Iterator".to_owned(),
        "next".to_owned(),
        "()Ljava/lang/Object;".to_owned(),
        true,
    ));
    b.type_insn(op::CHECKCAST, "java/lang/Number");
    b.method(op::INVOKEVIRTUAL, "java/lang/Number", "intValue", "()I");
    b.var(op::ISTORE, 4);
    let x_stored = b.label();
    b.mark(x_stored);
    // The suspension point: the scope, then `x * c` (boxed), then the spills: the scope and the iterator
    // (references), `x` (primitive), and the label.
    b.var(op::ALOAD, 2);
    b.var(op::ILOAD, 4);
    b.int(loop_.times);
    b.op(op::IMUL);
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
    b.field(op::PUTFIELD, class, "L$0", OBJECT_DESC);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 3);
    b.field(op::PUTFIELD, class, "L$1", OBJECT_DESC);
    b.var(op::ALOAD, 0);
    b.var(op::ILOAD, 4);
    b.field(op::PUTFIELD, class, "I$0", "I");
    b.var(op::ALOAD, 0);
    b.int(1);
    b.field(op::PUTFIELD, class, "label", "I");
    b.method(op::INVOKEVIRTUAL, SCOPE, "yield", YIELD_DESC);
    b.op(op::DUP);
    b.var(op::ALOAD, 5);
    let pop = b.label();
    b.jump(op::IF_ACMPNE, pop);
    let ret = b.label();
    b.mark(ret);
    b.line(ret, loop_.line);
    b.var(op::ALOAD, 5);
    b.op(op::ARETURN);
    // State 1: `x` and the iterator are reloaded (`I$0` first), then the result is popped and the loop goes on.
    b.mark(resume);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "I$0", "I");
    b.var(op::ISTORE, 4);
    let restored = b.label();
    b.mark(restored);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "L$1", OBJECT_DESC);
    b.type_insn(op::CHECKCAST, "java/util/Iterator");
    b.var(op::ASTORE, 3);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    b.var(op::ALOAD, 1);
    b.mark(pop);
    b.line(pop, loop_.for_line);
    b.op(op::POP);
    // `x`'s second range ends where the back edge starts.
    let back = b.label();
    b.mark(back);
    b.jump(op::GOTO, head);
    b.mark(exit);
    b.line(exit, loop_.end_line);
    b.field(op::GETSTATIC, "kotlin/Unit", "INSTANCE", UNIT_DESC);
    b.op(op::ARETURN);
    b.mark(default);
    b.line(default, loop_.line);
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
    b.local(&loop_.name, "I", 4, x_stored, resume);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("$result", OBJECT_DESC, 1, start, end);
    b.local(&loop_.name, "I", 4, restored, back);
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

/// `create(Object, Continuation)`: a new instance whose `L$0` is the receiver `value`; a captured list is
/// read from the field of this instance (`$list`).
fn create(class: &str, captured: Option<&Iterate>) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.type_insn(op::NEW, class);
    b.op(op::DUP);
    if let Some(iterate) = captured {
        b.var(op::ALOAD, 0);
        b.field(
            op::GETFIELD,
            class,
            &format!("${}", iterate.captured),
            LIST_DESC,
        );
    }
    b.var(op::ALOAD, 2);
    b.method(
        op::INVOKESPECIAL,
        class,
        "<init>",
        if captured.is_some() {
            "(Ljava/util/List;Lkotlin/coroutines/Continuation;)V"
        } else {
            "(Lkotlin/coroutines/Continuation;)V"
        },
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
fn invoke(class: &str, element: Element) -> MethodNode {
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
        Some(format!(
            "(Lkotlin/sequences/SequenceScope<-L{};>;Lkotlin/coroutines/Continuation<-Lkotlin/Unit;>;)Ljava/lang/Object;",
            element.boxed()
        )),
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
/// `CoroutineTransformerMethodVisitor.kt:writeDebugMetadata`, `coroutineCodegenUtil.kt` for the type): the suspension points' lines, the lines
/// after them, and for each spilled variable at each point its point index, field and name. The
/// straight yields spill `$this$sequence` (`L$0`) at every point; the counter loop spills the scope and
/// `i` (`I$0`) at its one point (fixture `seqspill15u35f2b`: `s=["L$0","I$0"]`, `n=["$this$sequence","i"]`).
fn debug_metadata(class: &str, source_file: &str, shape: &Shape) -> AnnotationNode {
    let (lines, next_lines, points, fields, names) = match shape {
        Shape::Yields(yields) => {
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
            (
                yields.lines.clone(),
                next_lines,
                (0..count as u32).collect(),
                vec!["L$0".to_owned(); count],
                vec!["$this$sequence".to_owned(); count],
            )
        }
        Shape::Counter(counter) => (
            vec![counter.yield_line],
            vec![counter.inc_line],
            vec![0, 0],
            vec!["L$0".to_owned(), "I$0".to_owned()],
            vec!["$this$sequence".to_owned(), counter.name.clone()],
        ),
        // The point's next line is the lambda's end: the loop goes back to `for` (fixture `seqcapture15u35f2d`).
        Shape::Iterate(iterate) => (
            vec![iterate.for_line],
            vec![iterate.end_line],
            vec![0, 0],
            vec!["L$0".to_owned(), "I$0".to_owned()],
            vec!["$this$sequence".to_owned(), iterate.name.clone()],
        ),
    };
    AnnotationNode {
        descriptor: "Lkotlin/coroutines/jvm/internal/DebugMetadata;".to_owned(),
        values: vec![
            (
                "f".to_owned(),
                AnnotationValue::String(source_file.to_owned()),
            ),
            ("l".to_owned(), int_array(&lines)),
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
fn metadata(element: Element) -> AnnotationNode {
    let (d1, d2) = kt_metadata::encode_suspend_lambda(element.internal());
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
fn state_machine_class(name: &str, code: &Code<'_>, source_file: &str, shape: &Shape) -> ClassNode {
    let boxed = shape.element().boxed();
    let class_signature = format!(
        "L{RESTRICTED};L{FUNCTION2}<Lkotlin/sequences/SequenceScope<-L{boxed};>;Lkotlin/coroutines/Continuation<-Lkotlin/Unit;>;Ljava/lang/Object;>;"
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
        visible_annotations: vec![
            debug_metadata(name, source_file, shape),
            metadata(shape.element()),
        ],
        invisible_annotations: Vec::new(),
        fields: {
            // The spilled `int` field comes first, then `label`, then the `Object` fields (fixture `seqspill15u35f2b`).
            let mut fields = Vec::new();
            // The iterator (`L$1`) and `x` (`I$0`) of a `for` loop; `I$0` alone for a counter loop.
            if matches!(shape, Shape::Iterate(_)) {
                fields.push(FieldNode {
                    access: 0,
                    name: "L$1".to_owned(),
                    descriptor: OBJECT_DESC.to_owned(),
                    signature: None,
                    constant: None,
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                });
            }
            if matches!(shape, Shape::Counter(_) | Shape::Iterate(_)) {
                fields.push(FieldNode {
                    access: 0,
                    name: "I$0".to_owned(),
                    descriptor: "I".to_owned(),
                    signature: None,
                    constant: None,
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                });
            }
            fields.push(FieldNode {
                access: 0,
                name: "label".to_owned(),
                descriptor: "I".to_owned(),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            });
            fields.push(FieldNode {
                access: op::ACC_PRIVATE | op::ACC_SYNTHETIC,
                name: "L$0".to_owned(),
                descriptor: OBJECT_DESC.to_owned(),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            });
            // The captured `List` of a `for` loop is `final` and synthetic, with its generic signature.
            if let Some(iterate) = shape.captured() {
                fields.push(FieldNode {
                    access: op::ACC_FINAL | op::ACC_SYNTHETIC,
                    name: format!("${}", iterate.captured),
                    descriptor: LIST_DESC.to_owned(),
                    signature: Some("Ljava/util/List<Ljava/lang/Integer;>;".to_owned()),
                    constant: None,
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                });
            }
            fields
        },
        methods: vec![
            constructor(name, shape.captured()),
            invoke_suspend(name, shape),
            create(name, shape.captured()),
            invoke(name, shape.element()),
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
    shape: &Shape,
) -> Result<String, String> {
    let name = format!("{}${}${number}", code.owner, code.function_name);
    let source_file = facades.file_name(code.file);
    let class = state_machine_class(&name, code, &source_file, shape);
    facades.add_synthetic(class);
    code.insn(Insn::Type(op::NEW, name.clone()));
    code.op(op::DUP);
    // The captured `List` is the first constructor argument (`$list`), loaded as any captured value.
    let descriptor = match shape.captured() {
        Some(iterate) => {
            crate::code::load_capture(code, iterate.captured_id)?;
            "(Ljava/util/List;Lkotlin/coroutines/Continuation;)V"
        }
        None => "(Lkotlin/coroutines/Continuation;)V",
    };
    code.op(op::ACONST_NULL);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        name.clone(),
        "<init>".to_owned(),
        descriptor.to_owned(),
        false,
    ));
    code.insn(Insn::Type(op::CHECKCAST, FUNCTION2.to_owned()));
    Ok(format!("L{FUNCTION2};"))
}
