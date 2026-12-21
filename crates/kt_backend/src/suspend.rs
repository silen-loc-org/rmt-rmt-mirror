//! A suspend lambda: the class of `sequence { .. }` or `iterator { .. }`, a `RestrictedSuspendLambda` state machine
//! (rows 15u35f2a to 15u35f2h). Every suspend lambda whose element type is a non-null class and whose captures are
//! locals of their value or the enclosing `this` is `Shape::General` (rows 15u35f2h1 to 15u35f2h3): its body is lowered
//! by `Code` (`general_body`) and turned into the state machine by `suspend/transform.rs`. One template remains,
//! `Shape::Filter`: a loop whose `if` is an inlined `run` or `none` that reads a `var` boxed in a `Ref$IntRef` cell
//! (rows 15u35f2b3b and 15u35f2b3c). Every other suspend lambda is refused naming its row (`lambda.rs:lambda_with`,
//! `suspend.rs:open_row`).
//!
//! The class, its methods, the state labels and the line numbers are derived from kotlinc 2.4.21 output. Upstream, at
//! 9180ce6a7a7d3627f88b424717583f28ddca052d,
//! compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt:
//! `generateStateMachinesTableswitch` (the `tableswitch` on `label`), `generateSpillAndUnspill` (the
//! `L$n` spill and reload), `writeDebugMetadata` (the `DebugMetadata` annotation, version 2).

use kt_asm::annotation::AnnotationValue;
use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{
    AnnotationNode, ClassNode, CodeNode, FieldNode, InnerClassNode, Insn, LocalVariableNode,
    MethodNode,
};
use kt_front::fir::{
    Argument, Capture, Constant as FirConstant, EqualityOperator, Expr, Lambda, LocalId, Statement,
};
use kt_front::symbols::Owner;
use kt_front::types::{Type, TypeArg};
use kt_metadata::METADATA_VERSION;
use std::collections::HashMap;

use crate::code::Code;
use crate::facade::JAVA_8_MAJOR_VERSION;
use crate::module::Module;

mod transform;

const SCOPE: &str = "kotlin/sequences/SequenceScope";
const CONTINUATION: &str = "kotlin/coroutines/Continuation";
const CONT_DESC: &str = "Lkotlin/coroutines/Continuation;";
const OBJECT_DESC: &str = "Ljava/lang/Object;";
const RESTRICTED: &str = "kotlin/coroutines/jvm/internal/RestrictedSuspendLambda";
const FUNCTION2: &str = "kotlin/jvm/functions/Function2";
const INT: &str = "kotlin/Int";
const LONG: &str = "kotlin/Long";
const STRING: &str = "kotlin/String";
const DOUBLE: &str = "kotlin/Double";
const CHAR: &str = "kotlin/Char";
const BOOLEAN: &str = "kotlin/Boolean";
const UNIT_DESC: &str = "Lkotlin/Unit;";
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
    Double,
    Char,
    Boolean,
}

impl Element {
    /// The built element of an internal class name (`kotlin/Int`), if it is one of the templates' elements.
    fn of(internal: &str) -> Option<Element> {
        match internal {
            INT => Some(Element::Int),
            LONG => Some(Element::Long),
            STRING => Some(Element::String),
            DOUBLE => Some(Element::Double),
            CHAR => Some(Element::Char),
            BOOLEAN => Some(Element::Boolean),
            _ => None,
        }
    }

    /// The internal name of the element class (`kotlin/Int`), as the metadata names it.
    fn internal(self) -> &'static str {
        match self {
            Element::Int => INT,
            Element::Long => LONG,
            Element::String => STRING,
            Element::Double => DOUBLE,
            Element::Char => CHAR,
            Element::Boolean => BOOLEAN,
        }
    }

    /// The boxed class of the element (`java/lang/Integer`), as the signatures write the type argument.
    fn boxed(self) -> &'static str {
        match self {
            Element::Int => "java/lang/Integer",
            Element::Long => "java/lang/Long",
            Element::String => "java/lang/String",
            Element::Double => "java/lang/Double",
            Element::Char => "java/lang/Character",
            Element::Boolean => "java/lang/Boolean",
        }
    }
}

/// A suspend lambda that is the body of `sequence { .. }` or `iterator { .. }` whose statements are calls of the scope's
/// `yield` and `yieldAll` and `val` declarations, which `Code` lowers as the state machine's body (`general_lambda`,
/// row 15u35f2h1).
/// `captures` are the lambda's captures in their order (the constructor's parameters): a captured local (not a shared
/// cell) is a field `$name` read as `aload_0; getfield` in place (row 15u35f2h2), a captured `this` is the field
/// `this$0` (row 15u35f2h3).
pub(crate) struct General {
    /// The internal name of the element type `T` of the `SequenceScope<T>` (`kotlin/Int`, or a class).
    pub element: String,
    pub captures: Vec<GeneralCapture>,
}

/// A capture of a `General` lambda.
pub(crate) enum GeneralCapture {
    Local(LocalId, String, Type),
    This,
}

/// The body of a `General` lambda (row 15u35f2h1): any body whose captures are locals of their value (not shared
/// cells) or the `this` of the enclosing class. `Code` lowers its statements, and `suspend/transform.rs` makes each
/// suspension point (a call of a suspend member) a state; a body without one is refused there.
fn general_shape(lambda: &Lambda<'_>, element: String) -> Option<General> {
    let captures = lambda
        .captures
        .iter()
        .map(|capture| match capture {
            Capture::Local {
                id,
                name,
                ty,
                shared: false,
            } => Some(GeneralCapture::Local(*id, name.clone(), ty.clone())),
            Capture::This => Some(GeneralCapture::This),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(General { element, captures })
}

/// The shape of a suspend lambda that is the body of `sequence { .. }`: the general state machine (`General`, every
/// suspend lambda the transform builds), or the one template still kept, `Filter` (row 15u35f2b3b).
pub(crate) enum Shape {
    General(General),
    Filter(Filter),
}

impl Shape {
    /// The element type of the `sequence { }` of the template shape (`Int`).
    fn element(&self) -> Element {
        match self {
            Shape::General(_) => unreachable!("a general lambda's class is `general_class`'s"),
            Shape::Filter(_) => Element::Int,
        }
    }
}

/// `var n = <Int constant>; while (true) { if (COND) yield(n); n++ }` where the inline lambda of COND reads `n`, a
/// `var` that kotlinc boxes in `Ref$IntRef` in a suspend body (row 15u35f2b3b, `Cond::Run`; row 15u35f2b3c, `Cond::None`).
/// `n` is an `Object` local (the cell) spilled to `L$1`. Derived from kotlinc 2.4.21 output (fixtures
/// `seqref15u35f2b3b` and `seqprimes15u35f2b3`).
pub(crate) struct Filter {
    /// The line of the lambda (`sequence {`).
    pub line: u32,
    /// The line of `var n = ..`.
    pub var_line: u32,
    /// The line of `while (true)`.
    pub loop_line: u32,
    /// The line of `if (COND) yield(n)`, which the inlined call and the suspension point are on.
    pub if_line: u32,
    /// The line of `n++`, the statement after the suspension point.
    pub inc_line: u32,
    /// The name of `n`.
    pub name: String,
    /// The value `n` starts from.
    pub init: i32,
    /// The inlined call of the condition.
    pub cond: Cond,
}

/// The inlined call of a `Filter`'s condition: `run { n % k == 0 }` (`T.run`, `fake.kt`) or
/// `(from until n).none { n % it == 0 }` (`Iterable.none`, `_Collections.kt`).
#[derive(Clone, Copy)]
pub(crate) enum Cond {
    Run(i32),
    None(i32),
}

/// The element type of `sequence { .. }` (its receiver is `SequenceScope<T>`, `T` non-null `Int`, `Long`
/// or `String`), when the lambda is a suspend lambda of that shape. `None` otherwise.
fn sequence_argument(lambda: &Lambda<'_>) -> Option<String> {
    // A suspend function type is `Function2<receiver, Continuation<R>, Any?>` in the metadata; its
    // continuation is the lambda's one parameter, which the body does not use.
    let suspend_arity = matches!(&lambda.ty, Type::Class { meta, args, .. } if meta.is_suspend() && args.len() == 3);
    if !suspend_arity
        || lambda.parameters.len() != 1
        || !matches!(
            lambda.receiver_name.as_deref(),
            Some("sequence" | "iterator")
        )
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
    Some(argument.internal_name().to_owned())
}

/// The boxed class of an element type (`java/lang/Integer` for `kotlin/Int`; a class is its own).
fn boxed_name(internal: &str) -> String {
    match internal {
        INT => "java/lang/Integer".to_owned(),
        LONG => "java/lang/Long".to_owned(),
        STRING => "java/lang/String".to_owned(),
        DOUBLE => "java/lang/Double".to_owned(),
        CHAR => "java/lang/Character".to_owned(),
        BOOLEAN => "java/lang/Boolean".to_owned(),
        "kotlin/Float" => "java/lang/Float".to_owned(),
        "kotlin/Short" => "java/lang/Short".to_owned(),
        "kotlin/Byte" => "java/lang/Byte".to_owned(),
        other => other.to_owned(),
    }
}

/// The state machine shape of a suspend lambda that is the body of `sequence { .. }`: a counter loop
/// (`counter_loop`) or a straight list of yields of constants (`straight_yields`). `None` for any
/// other suspend lambda.
pub(crate) fn sequence_shape(
    lambda: &Lambda<'_>,
    names: &HashMap<LocalId, String>,
) -> Option<Shape> {
    let argument = sequence_argument(lambda)?;
    // The loop templates take `Int` elements of a block body; every other suspend lambda is the general path's.
    if let Some(element) = Element::of(&argument)
        && let Expr::Block { statements, .. } = lambda.body.as_ref()
    {
        // The loops name the scope `$this$sequence`, so they are built for `sequence` only (row 15u35f2f).
        let sequence = lambda.receiver_name.as_deref() == Some("sequence");
        if sequence && let Some(filter) = filter_loop(lambda, element, statements, names) {
            return Some(Shape::Filter(filter));
        }
    }
    general_shape(lambda, argument).map(Shape::General)
}

/// `var n = <Int constant>; while (true) { if (COND) yield(n); n++ }` (row 15u35f2b3b, 15u35f2b3c), where COND
/// is an inlined call whose lambda reads `n`: `Filter`. A `var` that such a lambda reads is a `Ref$IntRef` cell.
fn filter_loop(
    lambda: &Lambda<'_>,
    element: Element,
    statements: &[Statement<'_>],
    names: &HashMap<LocalId, String>,
) -> Option<Filter> {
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
        Statement::Expr(Expr::If {
            condition,
            then,
            otherwise: None,
            line: if_line,
            ..
        }),
        Statement::Expr(step),
    ] = body.as_slice()
    else {
        return None;
    };
    let cond = filter_cond(condition, id)?;
    let (step, inc_line) = counter_step(step, id)?;
    if step != 1 {
        return None;
    }
    let Expr::Call { function, args, .. } = then.as_ref() else {
        return None;
    };
    let is_yield = function.name == "yield"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == SCOPE);
    let [Argument::Value(Expr::GetLocal { id: read, .. })] = args.as_slice() else {
        return None;
    };
    if !is_yield || read != id {
        return None;
    }
    Some(Filter {
        line: lambda.line,
        var_line: *var_line,
        loop_line: *loop_line,
        if_line: *if_line,
        inc_line,
        name: names.get(id)?.clone(),
        init,
        cond,
    })
}

/// The inlined call of a `Filter`'s condition, whose lambda reads `n` (`id`): `run { n % k == 0 }` or
/// `(from until n).none { n % it == 0 }`. Derived from kotlinc 2.4.21 output (fixtures `seqref15u35f2b3b`, `seqprimes15u35f2b3`).
fn filter_cond(condition: &Expr<'_>, id: &LocalId) -> Option<Cond> {
    let Expr::Call {
        function,
        dispatch,
        extension,
        args,
        ..
    } = condition
    else {
        return None;
    };
    let [Argument::Value(Expr::Lambda(lambda))] = args.as_slice() else {
        return None;
    };
    let receiver = extension.as_deref().or(dispatch.as_deref());
    match function.name.as_str() {
        "run" if lambda.parameters.is_empty() && receiver.is_some() => {
            match remainder_of(&lambda.body, id)? {
                Divisor::Const(divisor) => Some(Cond::Run(divisor)),
                Divisor::Param(_) => None,
            }
        }
        "none" => {
            // The receiver is `from until n`: `from` is an `Int` constant, `n` the cell's read.
            let Expr::Call {
                function: until,
                dispatch: until_dispatch,
                extension: until_extension,
                args: until_args,
                ..
            } = receiver?
            else {
                return None;
            };
            let from = until_dispatch.as_deref().or(until_extension.as_deref());
            let Some(Expr::Const {
                value: FirConstant::Int(from),
                ..
            }) = from
            else {
                return None;
            };
            let [Argument::Value(Expr::GetLocal { id: to, .. })] = until_args.as_slice() else {
                return None;
            };
            let [parameter] = lambda.parameters.as_slice() else {
                return None;
            };
            if until.name != "until" || to != id {
                return None;
            }
            match remainder_of(&lambda.body, id)? {
                Divisor::Param(it) if it == *parameter => Some(Cond::None(*from)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The divisor of `n % d == 0` (`d` a constant, or the lambda's parameter `it`).
enum Divisor {
    Const(i32),
    Param(LocalId),
}

/// `n % d == 0` of the cell `n` (`id`), the body of a `run` or `none` lambda.
fn remainder_of(body: &Expr<'_>, id: &LocalId) -> Option<Divisor> {
    let Expr::Equality {
        operator: EqualityOperator::Equals,
        left,
        right,
        ..
    } = single_expr(body)?
    else {
        return None;
    };
    if !matches!(
        right.as_ref(),
        Expr::Const {
            value: FirConstant::Int(0),
            ..
        }
    ) {
        return None;
    }
    let Expr::Call {
        function,
        dispatch: Some(receiver),
        args,
        ..
    } = left.as_ref()
    else {
        return None;
    };
    let is_rem = function.name == "rem"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == INT);
    let reads = matches!(receiver.as_ref(), Expr::GetLocal { id: read, .. } if read == id);
    if !is_rem || !reads {
        return None;
    }
    match args.as_slice() {
        [
            Argument::Value(Expr::Const {
                value: FirConstant::Int(divisor),
                ..
            }),
        ] => Some(Divisor::Const(*divisor)),
        [Argument::Value(Expr::GetLocal { id: parameter, .. })] => Some(Divisor::Param(*parameter)),
        _ => None,
    }
}

/// The expression of a lambda body that is one expression (a block of one statement, or the expression itself).
fn single_expr<'e, 'a>(expr: &'e Expr<'a>) -> Option<&'e Expr<'a>> {
    match expr {
        Expr::Block { statements, .. } => match statements.as_slice() {
            [Statement::Expr(expr)] => Some(expr),
            _ => None,
        },
        expr => Some(expr),
    }
}

/// The step and the line of the statement after the suspension point of `counter_loop`: `i++` (postfix
/// `inc` of `Int`, step 1) or `i += c` (`i = i + c` of a local, `c` in `-128..=127`, an `iinc`).
fn counter_step(statement: &Expr<'_>, id: &LocalId) -> Option<(i32, u32)> {
    match statement {
        Expr::IncDec {
            target,
            function,
            prefix: false,
            ty,
            line,
            ..
        } => {
            let is_int = matches!(ty, Type::Class { id, .. } if id.internal_name() == INT);
            let reads = matches!(target.as_ref(), Expr::GetLocal { id: read, .. } if read == id);
            (is_int && reads && function.name == "inc").then_some((1, *line))
        }
        Expr::SetLocal {
            id: set,
            value,
            line,
        } => {
            let Expr::Call {
                function,
                dispatch: Some(receiver),
                args,
                ..
            } = value.as_ref()
            else {
                return None;
            };
            let [
                Argument::Value(Expr::Const {
                    value: FirConstant::Int(delta),
                    ..
                }),
            ] = args.as_slice()
            else {
                return None;
            };
            let is_plus = function.name == "plus"
                && matches!(&function.owner, Owner::Class(class) if class.internal_name() == INT);
            let reads = matches!(receiver.as_ref(), Expr::GetLocal { id: read, .. } if read == id);
            (is_plus && reads && set == id && (-128..=127).contains(delta))
                .then_some((*delta, *line))
        }
        _ => None,
    }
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
        // `invokeinterface` names an `InterfaceMethodref` (row 15u35f2b3b, `Iterator.hasNext`).
        self.insns.push(Insn::Method(
            opcode,
            owner.to_owned(),
            name.to_owned(),
            descriptor.to_owned(),
            opcode == op::INVOKEINTERFACE,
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
            slot_overflow: false,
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

/// `invokeSuspend(Object)` of the shape `shape`.
fn invoke_suspend(class: &str, shape: &Shape, inline: &[u32]) -> MethodNode {
    match shape {
        Shape::General(_) => {
            unreachable!("a general lambda's state machine is built by `general_lambda`")
        }
        Shape::Filter(filter) => invoke_suspend_filter(class, filter, inline),
    }
}

/// The virtual lines of a `Filter`'s inlined body, mapped into the class's own source map
/// (`Module::map_inline_line`): `_Collections.kt`'s lines 3076 to 3078 for `none` (inlined at the `if`'s line),
/// `fake.kt`'s line 1 for `run`, which has no call site.
fn inline_lines(facades: &Module<'_>, file: usize, filter: &Filter) -> Vec<u32> {
    match filter.cond {
        Cond::None(_) => {
            let source = facades.source_id(
                file,
                "_Collections.kt",
                "kotlin/collections/CollectionsKt___CollectionsKt",
            );
            [3076, 3077, 3078]
                .into_iter()
                .map(|input| facades.map_inline_line(file, source, input, filter.if_line, 0))
                .collect()
        }
        Cond::Run(_) => {
            let source = facades.source_id(file, "fake.kt", "kotlin/jvm/internal/FakeKt");
            vec![facades.map_inline_line(file, source, 1, 0, 0)]
        }
    }
}

/// `invokeSuspend(Object)` of a `Filter` (row 15u35f2b3b, 15u35f2b3c): `n` is the cell in local 3 (`Ref$IntRef`),
/// the inlined call's temporaries follow it (`run`: receiver 5 and marker 6; `none`: 4 to 9), the suspension
/// marker is the first free slot after them (7 or 10), and `n++` reuses local 4. `lines` are the virtual lines of
/// the inlined body (`inline_lines`). Derived from kotlinc 2.4.21 output (fixtures `seqref15u35f2b3b` and
/// `seqprimes15u35f2b3`); the spill and the resume are those of row 15u35f2b2.
fn invoke_suspend_filter(class: &str, filter: &Filter, lines: &[u32]) -> MethodNode {
    const CELL: &str = "kotlin/jvm/internal/Ref$IntRef";
    let cell_desc = format!("L{CELL};");
    let marker = match filter.cond {
        Cond::None(_) => 10,
        Cond::Run(_) => 7,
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
    b.line(body, filter.line);
    b.var(op::ASTORE, marker);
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
    // State 0: `var n = init` in a new cell, then the loop's head.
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
    b.line(var_label, filter.var_line);
    b.type_insn(op::NEW, CELL);
    b.op(op::DUP);
    b.method(op::INVOKESPECIAL, CELL, "<init>", "()V");
    b.var(op::ASTORE, 3);
    let init_end = b.label();
    b.mark(init_end);
    b.var(op::ALOAD, 3);
    b.int(filter.init);
    b.field(op::PUTFIELD, CELL, "element", "I");
    let head = b.label();
    b.mark(head);
    b.line(head, filter.loop_line);
    b.op(op::NOP);
    let cond_start = b.label();
    b.mark(cond_start);
    b.line(cond_start, filter.if_line);
    let if_label = b.label();
    // The inlined call's temporaries, in the order of their `LocalVariableTable` entries (inner first).
    let mut inlined: Vec<(String, String, i32, usize, usize)> = Vec::new();
    match filter.cond {
        Cond::None(from) => {
            // `(from until n).none { n % it == 0 }`: `Iterable.none` over an `IntRange`, with the `isEmpty` check
            // (`_Collections.kt` 3076), the loop (3077) and `return true` (3078).
            b.int(from);
            b.var(op::ALOAD, 3);
            b.field(op::GETFIELD, CELL, "element", "I");
            b.method(
                op::INVOKESTATIC,
                "kotlin/ranges/RangesKt",
                "until",
                "(II)Lkotlin/ranges/IntRange;",
            );
            b.type_insn(op::CHECKCAST, "java/lang/Iterable");
            b.var(op::ASTORE, 4);
            let this_start = b.label();
            b.mark(this_start);
            b.int(0);
            b.var(op::ISTORE, 5);
            let check = b.label();
            b.mark(check);
            b.line(check, lines[0]);
            let not_empty = b.label();
            let loop_start = b.label();
            let loop_exit = b.label();
            b.var(op::ALOAD, 4);
            b.type_insn(op::INSTANCEOF, "java/util/Collection");
            b.jump(op::IFEQ, not_empty);
            b.var(op::ALOAD, 4);
            b.type_insn(op::CHECKCAST, "java/util/Collection");
            b.method(
                op::INVOKEINTERFACE,
                "java/util/Collection",
                "isEmpty",
                "()Z",
            );
            b.jump(op::IFEQ, not_empty);
            b.op(op::ICONST_1);
            b.jump(op::GOTO, if_label);
            b.mark(not_empty);
            b.line(not_empty, lines[1]);
            b.var(op::ALOAD, 4);
            b.method(
                op::INVOKEINTERFACE,
                "java/lang/Iterable",
                "iterator",
                "()Ljava/util/Iterator;",
            );
            b.var(op::ASTORE, 6);
            b.mark(loop_start);
            b.var(op::ALOAD, 6);
            b.method(op::INVOKEINTERFACE, "java/util/Iterator", "hasNext", "()Z");
            b.jump(op::IFEQ, loop_exit);
            b.var(op::ALOAD, 6);
            b.type_insn(op::CHECKCAST, "kotlin/collections/IntIterator");
            b.method(
                op::INVOKEVIRTUAL,
                "kotlin/collections/IntIterator",
                "nextInt",
                "()I",
            );
            b.var(op::ISTORE, 7);
            let element_start = b.label();
            b.mark(element_start);
            b.var(op::ILOAD, 7);
            b.var(op::ISTORE, 8);
            let it_start = b.label();
            b.mark(it_start);
            b.int(0);
            b.var(op::ISTORE, 9);
            let body_start = b.label();
            b.mark(body_start);
            b.line(body_start, filter.if_line);
            // `n % it == 0`: the remainder is not zero when the predicate is false.
            b.var(op::ALOAD, 3);
            b.field(op::GETFIELD, CELL, "element", "I");
            b.var(op::ILOAD, 8);
            b.op(op::IREM);
            let nonzero = b.label();
            b.jump(op::IFNE, nonzero);
            b.op(op::ICONST_1);
            let predicate_end = b.label();
            b.jump(op::GOTO, predicate_end);
            b.mark(nonzero);
            b.op(op::ICONST_0);
            b.mark(predicate_end);
            b.line(predicate_end, lines[1]);
            b.jump(op::IFEQ, loop_start);
            b.op(op::ICONST_0);
            b.jump(op::GOTO, if_label);
            b.mark(loop_exit);
            b.line(loop_exit, lines[2]);
            b.op(op::ICONST_1);
            // The ranges of the temporaries end where the `if` starts (`if_label`).
            let ends = if_label;
            inlined.push((
                format!("$i$a$-none-{class}$1"),
                "I".to_owned(),
                9,
                body_start,
                predicate_end,
            ));
            inlined.push(("it".to_owned(), "I".to_owned(), 8, it_start, predicate_end));
            inlined.push((
                "element$iv".to_owned(),
                "I".to_owned(),
                7,
                element_start,
                loop_exit,
            ));
            inlined.push(("$i$f$none".to_owned(), "I".to_owned(), 5, check, ends));
            inlined.push((
                "$this$none$iv".to_owned(),
                "Ljava/lang/Iterable;".to_owned(),
                4,
                this_start,
                ends,
            ));
        }
        Cond::Run(divisor) => {
            // `run { n % k == 0 }`: `T.run` with the scope as its receiver (local 5), `fake.kt`'s line 1 (13).
            b.var(op::ALOAD, 2);
            b.var(op::ASTORE, 5);
            let receiver_start = b.label();
            b.mark(receiver_start);
            b.line(receiver_start, lines[0]);
            b.int(0);
            b.var(op::ISTORE, 6);
            let marker_start = b.label();
            b.mark(marker_start);
            b.line(marker_start, filter.if_line);
            b.var(op::ALOAD, 3);
            b.field(op::GETFIELD, CELL, "element", "I");
            b.int(divisor);
            b.op(op::IREM);
            let nonzero = b.label();
            b.jump(op::IFNE, nonzero);
            b.op(op::ICONST_1);
            let result_end = b.label();
            b.jump(op::GOTO, result_end);
            b.mark(nonzero);
            b.op(op::ICONST_0);
            b.mark(result_end);
            b.line(result_end, filter.if_line);
            b.op(op::NOP);
            inlined.push((
                format!("$i$a$-run-{class}$1"),
                "I".to_owned(),
                6,
                marker_start,
                result_end,
            ));
            inlined.push((
                "$this$invokeSuspend_u24lambda_u240".to_owned(),
                "Lkotlin/sequences/SequenceScope;".to_owned(),
                5,
                receiver_start,
                result_end,
            ));
        }
    }
    // The condition's value is tested; false skips the suspension point to `n++`.
    b.mark(if_label);
    b.line(if_label, filter.if_line);
    let inc = b.label();
    b.jump(op::IFEQ, inc);
    b.var(op::ALOAD, 2);
    b.var(op::ALOAD, 3);
    b.field(op::GETFIELD, CELL, "element", "I");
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
    b.int(1);
    b.field(op::PUTFIELD, class, "label", "I");
    b.method(op::INVOKEVIRTUAL, SCOPE, "yield", YIELD_DESC);
    b.op(op::DUP);
    b.var(op::ALOAD, marker);
    let pop = b.label();
    b.jump(op::IF_ACMPNE, pop);
    let ret = b.label();
    b.mark(ret);
    b.line(ret, filter.line);
    b.var(op::ALOAD, marker);
    b.op(op::ARETURN);
    // State 1: the cell is reloaded from `L$1`, then the result is checked and popped.
    b.mark(resume);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "L$1", OBJECT_DESC);
    b.type_insn(op::CHECKCAST, CELL);
    b.var(op::ASTORE, 3);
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
    b.line(pop, filter.inc_line);
    b.op(op::POP);
    // `n++` on the cell, through local 4.
    b.mark(inc);
    b.var(op::ALOAD, 3);
    b.field(op::GETFIELD, CELL, "element", "I");
    b.var(op::ISTORE, 4);
    b.var(op::ALOAD, 3);
    b.var(op::ILOAD, 4);
    b.int(1);
    b.op(op::IADD);
    b.field(op::PUTFIELD, CELL, "element", "I");
    b.jump(op::GOTO, head);
    b.mark(default);
    b.line(default, filter.line);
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
    for (name, descriptor, slot, from, to) in &inlined {
        b.local(name, descriptor, *slot, *from, *to);
    }
    b.local(&filter.name, &cell_desc, 3, init_end, resume);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("$result", OBJECT_DESC, 1, start, end);
    b.local(&filter.name, &cell_desc, 3, restored, default);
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

/// `invoke(SequenceScope, Continuation)`: `create(p1, p2).invokeSuspend(Unit)`.
fn invoke(class: &str, boxed: &str) -> MethodNode {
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
            boxed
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

fn int_array(values: &[i64]) -> AnnotationValue {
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
        Shape::General(_) => unreachable!("a general lambda's tables are `general_debug`'s"),
        // The cell `n` is spilled to `L$1` at the point (row 15u35f2b3b): the point's line is the `if`'s.
        Shape::Filter(filter) => (
            vec![i64::from(filter.if_line)],
            vec![i64::from(filter.inc_line)],
            vec![0, 0],
            vec!["L$0".to_owned(), "L$1".to_owned()],
            vec!["$this$sequence".to_owned(), filter.name.clone()],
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
fn metadata(element: &str) -> AnnotationNode {
    let (d1, d2) = kt_metadata::encode_suspend_lambda(element);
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
    shape: &Shape,
    inline: &[u32],
) -> ClassNode {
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
        // A top-level property's initializer encloses the class by the facade alone (row 15u35f2a1).
        outer: Some((
            code.owner.clone(),
            match code.scope_enclosing {
                Some(None) => None,
                _ => Some((code.function_name.clone(), code.function_descriptor.clone())),
            },
        )),
        header_outer: None,
        copy_order: false,
        inner_classes: {
            let mut inner = vec![InnerClassNode {
                name: name.to_owned(),
                outer: None,
                inner: None,
                access: op::ACC_STATIC | op::ACC_FINAL,
            }];
            // The `Ref$IntRef` cell of a `var` a suspend body's lambda reads (row 15u35f2b3b).
            if matches!(shape, Shape::Filter(_)) {
                inner.push(InnerClassNode {
                    name: "kotlin/jvm/internal/Ref$IntRef".to_owned(),
                    outer: Some("kotlin/jvm/internal/Ref".to_owned()),
                    inner: Some("IntRef".to_owned()),
                    access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
                });
            }
            inner
        },
        visible_annotations: vec![
            debug_metadata(name, source_file, shape),
            metadata(shape.element().internal()),
        ],
        invisible_annotations: Vec::new(),
        fields: {
            // The spilled `int` field comes first, then `label`, then the `Object` fields (fixture `seqspill15u35f2b`).
            let mut fields = Vec::new();
            // The `Ref$IntRef` cell (row 15u35f2b3b) is `L$1`.
            if matches!(shape, Shape::Filter(_)) {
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
            fields
        },
        methods: vec![
            constructor(name, &[]),
            invoke_suspend(name, shape, inline),
            create(name, &[]),
            invoke(name, shape.element().boxed()),
            bridge(name),
        ],
    }
}

/// The open row that a suspend lambda is refused under (row 15u35f2g). `in_property` is a lambda of a property's
/// initializer (row 15u35f2a1a); `nested` is a lambda inside another lambda or an inline function's body (row
/// 15u35f2a3); a builder whose scope is not `SequenceScope<T>` of a non-null `T` (row 15u35f2a2c); a capture that is
/// neither a local's value nor `this` (row 15u35f2d1); any other suspend lambda is the general path's refusal (row
/// 15u35f2h2, `suspend/transform.rs`).
pub(crate) fn open_row(lambda: &Lambda<'_>, in_property: bool, nested: bool) -> &'static str {
    if in_property {
        return "15u35f2a1a";
    }
    if nested {
        return "15u35f2a3";
    }
    let builder = lambda.receiver_name.as_deref();
    if !matches!(builder, Some("sequence" | "iterator")) {
        return "15u35f2";
    }
    if sequence_argument(lambda).is_none() {
        return "15u35f2a2c";
    }
    let values = lambda.captures.iter().all(|capture| {
        matches!(
            capture,
            Capture::This | Capture::Local { shared: false, .. }
        )
    });
    if !values {
        return "15u35f2d1";
    }
    "15u35f2h2"
}

/// The `invokeSuspend` body of a suspend lambda, lowered by `Code` as a lambda body (row 15u35f2h1): slot 0 is
/// `this`, slot 1 the `$result`, slot 2 the scope (`this@sequence`), which the transform loads from `L$0`.
pub(crate) fn general_body<'a>(
    code: &Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    general: &General,
    name: &str,
) -> Result<(kt_asm::tree::CodeNode, Vec<kt_asm::tree::MethodNode>), String> {
    let mut body = code.lambda_child(name);
    body.suspend_state = true;
    // The lambdas of the body are methods of the state machine (`invokeSuspend$lambda$0`, derived from kotlinc
    // output, pending `tests/pending/seqlam15h254e2`): their handles name this class, not the facade.
    body.lambda_owner = Some(name.to_owned());
    // The body's inline markers are named after the state machine's class (`$i$a$-run-MainKt$gen$1$1`), and the
    // receivers of its inlined lambdas after `invokeSuspend` (`$this$invokeSuspend$lambda$0`), as kotlinc names
    // them (derived from kotlinc output, fixture `seqref15u35f2b3b`).
    body.invented = name
        .strip_prefix(&format!("{}$", code.owner))
        .map(str::to_owned);
    body.value_member_lambda_base = Some("invokeSuspend".to_owned());
    // A captured local is a field of the state machine (`this` is slot 0), read in place (`aload_0; getfield`).
    body.this_class = Some(name.to_owned());
    body.this_slot = Some(0);
    for capture in &general.captures {
        match capture {
            GeneralCapture::Local(id, captured, ty) => {
                let descriptor = crate::code::descriptor(ty)?;
                body.captured_fields
                    .insert(*id, (format!("${captured}"), descriptor));
            }
            // The enclosing class's `this` is the field `this$0`, read as `aload_0; getfield this$0` (row 15u35f2h3).
            GeneralCapture::This => {
                let outer = code.this_class.clone().ok_or_else(|| {
                    "a suspend lambda captures `this` in a static method".to_owned()
                })?;
                body.outer_field = Some((outer.clone(), "this$0".to_owned(), format!("L{outer};")));
            }
        }
    }
    let start = body.new_label();
    body.mark(start);
    body.anonymous_parameter("this", OBJECT_DESC, start);
    body.anonymous_parameter("$result", OBJECT_DESC, start);
    // The scope is named after its builder (`$this$sequence`, `$this$iterator`, row 15u35f2f).
    let builder = lambda.receiver_name.as_deref().unwrap_or("sequence");
    let scope = body.anonymous_parameter(
        &format!("$this${builder}"),
        "Lkotlin/sequences/SequenceScope;",
        start,
    );
    body.receiver = Some(scope);
    crate::lambda::lower_body(&mut body, facades, &lambda.body, "V", lambda.line)?;
    let end = body.new_label();
    body.mark(end);
    let lambdas = std::mem::take(&mut body.lambdas);
    Ok((body.finish(end), lambdas))
}

/// The `DebugMetadata` of a general state machine (`transform::StateMachine`): the same tables as `debug_metadata`.
fn general_debug(
    class: &str,
    source_file: &str,
    machine: &transform::StateMachine,
) -> AnnotationNode {
    let fields: Vec<String> = machine
        .spills
        .iter()
        .map(|spill| spill.field.clone())
        .collect();
    let names: Vec<String> = machine
        .spills
        .iter()
        .map(|spill| spill.name.clone())
        .collect();
    let points: Vec<i64> = machine.spills.iter().map(|spill| spill.point).collect();
    AnnotationNode {
        descriptor: "Lkotlin/coroutines/jvm/internal/DebugMetadata;".to_owned(),
        values: vec![
            (
                "f".to_owned(),
                AnnotationValue::String(source_file.to_owned()),
            ),
            ("l".to_owned(), int_array(&machine.lines)),
            ("nl".to_owned(), int_array(&machine.next_lines)),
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

/// The class of a general state machine: the spilled fields (`L$n` objects other than the scope, then `I$n` ints,
/// then `label`, then the scope's `L$0`), the captured fields last, and the methods around `invokeSuspend`.
fn general_class(
    name: &str,
    code: &Code<'_>,
    source_file: &str,
    element: &str,
    machine: transform::StateMachine,
    captured: &[(String, String, Option<String>)],
    lambdas: Vec<kt_asm::tree::MethodNode>,
) -> ClassNode {
    let boxed = boxed_name(element);
    let class_signature = format!(
        "L{RESTRICTED};L{FUNCTION2}<Lkotlin/sequences/SequenceScope<-L{boxed};>;Lkotlin/coroutines/Continuation<-Lkotlin/Unit;>;Ljava/lang/Object;>;"
    );
    let field = |access: i32, name: &str, descriptor: &str| FieldNode {
        access,
        name: name.to_owned(),
        descriptor: descriptor.to_owned(),
        signature: None,
        constant: None,
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
    };
    // The objects (`L$n`, n >= 1) first, then the primitives, each in its letter's order.
    let mut fields: Vec<FieldNode> = machine
        .fields
        .iter()
        .filter(|(_, descriptor)| descriptor == OBJECT_DESC)
        .map(|(name, descriptor)| field(0, name, descriptor))
        .collect();
    fields.extend(
        machine
            .fields
            .iter()
            .filter(|(_, descriptor)| descriptor != OBJECT_DESC)
            .map(|(name, descriptor)| field(0, name, descriptor)),
    );
    fields.push(field(0, "label", "I"));
    fields.push(field(
        op::ACC_PRIVATE | op::ACC_SYNTHETIC,
        "L$0",
        OBJECT_DESC,
    ));
    for (captured_name, descriptor, generic) in captured {
        fields.push(FieldNode {
            access: op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: captured_name.clone(),
            descriptor: descriptor.clone(),
            signature: generic.clone(),
            constant: None,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
    }
    let debug = general_debug(name, source_file, &machine);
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
            match code.scope_enclosing {
                Some(None) => None,
                _ => Some((code.function_name.clone(), code.function_descriptor.clone())),
            },
        )),
        header_outer: None,
        copy_order: false,
        inner_classes: vec![InnerClassNode {
            name: name.to_owned(),
            outer: None,
            inner: None,
            access: op::ACC_STATIC | op::ACC_FINAL,
        }],
        visible_annotations: vec![debug, metadata(element)],
        invisible_annotations: Vec::new(),
        fields,
        methods: vec![
            constructor(name, captured),
            method_node(
                op::ACC_PUBLIC | op::ACC_FINAL,
                "invokeSuspend",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                None,
                machine.code,
            ),
            create(name, captured),
            invoke(name, &boxed),
        ]
        .into_iter()
        .chain(lambdas)
        .chain([bridge(name)])
        .collect(),
    }
}

/// Lowers the suspend lambda `sequence { .. }` of `element` as a general state machine (row 15u35f2h1): its body is
/// lowered by `Code` and transformed (`transform::transform`); the class is registered with the module and its value
/// is emitted as `sequence_lambda` does.
pub(crate) fn general_lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    name: &str,
    general: &General,
    lambda: &Lambda<'a>,
) -> Result<String, String> {
    let name = name.to_owned();
    let source_file = facades.file_name(code.file);
    // The inlined lines of the body are numbered in the class's own source map, as `sequence_lambda`'s are (row
    // 15u35f2h4: `SourceDebugExtension` of `fake.kt` for an inlined `run`). The file's lines are set aside meanwhile.
    let stash = facades.begin_body(code.file);
    let machine =
        general_body(code, facades, lambda, general, &name).and_then(|(body, lambdas)| {
            transform::transform(&name, lambda.line, body).map(|machine| (machine, lambdas))
        });
    let (machine, lambdas) = match machine {
        Ok(machine) => machine,
        Err(error) => {
            facades.end_body(code.file, stash);
            return Err(error);
        }
    };
    let element = general.element.clone();
    // The captured fields, as the constructor takes them, in the lambda's capture order: `$name` with the descriptor of
    // the local's type (a generic one keeps its `Signature`, `List<Int>` is `Ljava/util/List<Ljava/lang/Integer;>;`), and
    // `this$0` with the enclosing class.
    let mut captured: Vec<(String, String, Option<String>)> = Vec::new();
    for capture in &general.captures {
        match capture {
            GeneralCapture::Local(_, captured_name, ty) => {
                let descriptor = crate::code::descriptor(ty)?;
                let generic = crate::code::generic_type_signature(ty, &[])?;
                let generic = (generic != descriptor).then_some(generic);
                captured.push((format!("${captured_name}"), descriptor, generic));
            }
            GeneralCapture::This => {
                let outer = code.this_class.clone().ok_or_else(|| {
                    "a suspend lambda captures `this` in a static method".to_owned()
                })?;
                captured.push(("this$0".to_owned(), format!("L{outer};"), None));
            }
        }
    }
    let mut class = general_class(
        &name,
        code,
        &source_file,
        &element,
        machine,
        &captured,
        lambdas,
    );
    let smap = crate::source_map(
        facades,
        code.file,
        &name,
        &source_file,
        facades.line_count(code.file),
    );
    crate::attach_source_map(&mut class, smap);
    facades.end_body(code.file, stash);
    facades.add_synthetic(class);
    code.insn(Insn::Type(op::NEW, name.clone()));
    code.op(op::DUP);
    for capture in &general.captures {
        match capture {
            GeneralCapture::Local(id, _, _) => {
                crate::code::load_capture(code, *id)?;
            }
            GeneralCapture::This => {
                crate::code::load_current_this(code)?;
            }
        }
    }
    code.op(op::ACONST_NULL);
    let parameters: String = captured
        .iter()
        .map(|(_, descriptor, _)| descriptor.as_str())
        .collect();
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        name.clone(),
        "<init>".to_owned(),
        format!("({parameters}Lkotlin/coroutines/Continuation;)V"),
        false,
    ));
    code.insn(Insn::Type(op::CHECKCAST, FUNCTION2.to_owned()));
    Ok(format!("L{FUNCTION2};"))
}

/// Lowers the suspend lambda of `sequence { yield(..) }` (`yields`, from `sequence_yields`) to its state
/// machine class, registered with the module, and emits its value: `new C(null)`, cast to `Function2`
/// (`MainKt$gen$1`, `gen`, derived from kotlinc output).
pub(crate) fn sequence_lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    name: &str,
    shape: &Shape,
) -> Result<String, String> {
    let name = name.to_owned();
    let source_file = facades.file_name(code.file);
    // A `Filter`'s inlined lines are numbered in the class's own source map, as a lambda class's are: the file's
    // virtual lines start afresh for it (`begin_body`), and its source map is attached to it (row 15u35f2b3c).
    let stash = matches!(shape, Shape::Filter(_)).then(|| facades.begin_body(code.file));
    let inline = match shape {
        Shape::Filter(filter) => inline_lines(facades, code.file, filter),
        _ => Vec::new(),
    };
    let mut class = state_machine_class(&name, code, &source_file, shape, &inline);
    if let Some(stash) = stash {
        let smap = crate::source_map(
            facades,
            code.file,
            &name,
            &source_file,
            facades.line_count(code.file),
        );
        crate::attach_source_map(&mut class, smap);
        facades.end_body(code.file, stash);
    }
    facades.add_synthetic(class);
    code.insn(Insn::Type(op::NEW, name.clone()));
    code.op(op::DUP);
    // The captured `List` is the first constructor argument (`$list`), loaded as any captured value.
    let descriptor = "(Lkotlin/coroutines/Continuation;)V";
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

/// The constructor `<init>(captured.., Continuation)`: `super(2, completion)`. Each captured value is stored in its field
/// before the super call (a state machine with a captured `List`, or a captured local, row 15u35f2h1).
fn constructor(class: &str, captured: &[(String, String, Option<String>)]) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    let mut slot = 1;
    let mut params = String::new();
    let mut signature = String::new();
    for (name, descriptor, generic) in captured {
        b.var(op::ALOAD, 0);
        b.var(load_opcode(descriptor), slot);
        b.field(op::PUTFIELD, class, name, descriptor);
        slot += width(descriptor);
        params.push_str(descriptor);
        signature.push_str(generic.as_deref().unwrap_or(descriptor));
    }
    let completion = slot;
    b.var(op::ALOAD, 0);
    b.int(2);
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
    let mut slot = 1;
    for (name, descriptor, _) in captured {
        // The enclosing class's `this` is the constructor's `$receiver` parameter (kotlinc's name for it).
        let name = if name == "this$0" {
            "$receiver"
        } else {
            name.as_str()
        };
        b.local(name, descriptor, slot, start, end);
        slot += width(descriptor);
    }
    b.local("$completion", CONT_DESC, completion, start, end);
    method_node(
        0,
        "<init>",
        &format!("({params}{CONT_DESC})V"),
        Some(format!(
            "({signature}Lkotlin/coroutines/Continuation<-L{class};>;)V"
        )),
        b.finish(),
    )
}

/// `create(Object, Continuation)`: a new instance whose `L$0` is the receiver `value`; each captured value is read
/// from the field of this instance (`$list`, a captured local).
fn create(class: &str, captured: &[(String, String, Option<String>)]) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.type_insn(op::NEW, class);
    b.op(op::DUP);
    let mut params = String::new();
    for (name, descriptor, _) in captured {
        b.var(op::ALOAD, 0);
        b.field(op::GETFIELD, class, name, descriptor);
        params.push_str(descriptor);
    }
    b.var(op::ALOAD, 2);
    b.method(
        op::INVOKESPECIAL,
        class,
        "<init>",
        &format!("({params}{CONT_DESC})V"),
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

/// The load opcode of a value of `descriptor`.
fn load_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "I" | "Z" | "C" | "B" | "S" => op::ILOAD,
        "J" => op::LLOAD,
        "F" => op::FLOAD,
        "D" => op::DLOAD,
        _ => op::ALOAD,
    }
}

/// The slots a value of `descriptor` takes (`J` and `D` are wide).
fn width(descriptor: &str) -> i32 {
    if matches!(descriptor, "J" | "D") {
        2
    } else {
        1
    }
}
