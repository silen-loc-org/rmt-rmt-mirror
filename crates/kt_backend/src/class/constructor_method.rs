use super::*;

/// `static { INSTANCE = new C(); }`: the static initializer of an `object`, with no line numbers.
/// The declaration line of the property whose initializer lambda is `name` (`LINK$lambda$0$0` is
/// `LINK`'s, and a `by lazy` lambda `standardTypes_delegate$lambda$0` is `standardTypes`'s).
pub(super) fn property_lambda_line(
    name: &str,
    initializers: &[kt_front::check::CheckedProperty<'_>],
) -> Option<u32> {
    let prefix = name.split("$lambda$").next()?;
    initializers
        .iter()
        .find(|property| {
            let property_name = &property.symbol.name;
            prefix == property_name || prefix == format!("{property_name}_delegate")
        })
        .map(|property| property.line)
}

/// The smallest line of a lambda method, which is the line of its lambda expression.
pub(super) fn lambda_source_line(method: &MethodNode) -> Option<u32> {
    method
        .code
        .as_ref()?
        .lines
        .iter()
        .map(|(_, line)| *line)
        .min()
}

pub(super) fn object_initializer<'a>(
    class: &str,
    file: usize,
    facades: &Module<'a>,
    initializers: &[kt_front::check::CheckedProperty<'a>],
    init_blocks: &[(u32, u32, kt_front::fir::Body<'a>)],
    delegates: &[DelegatedRef],
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    code.owner = class.to_owned();
    // The initializers' inlined lines are mapped in the source map of the class's file.
    code.file = file;
    code.drops_static_copy = true;
    let start = code.new_label();
    code.mark(start);
    // `$$delegatedProperties` is built first, before the instance (derived from kotlinc output: `Obj`). It holds the
    // object's delegated properties and its member functions' local user delegates, in source order (`class_delegated_refs`;
    // derived from kotlinc output, probe `ph`: `o` is `0`, the local `y` of `f` is `1`).
    if !delegates.is_empty() {
        emit_delegated_refs(&mut code, class, delegates);
    }
    code.insn(Insn::Type(op::NEW, class.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    code.insn(Insn::Field(
        op::PUTSTATIC,
        class.to_owned(),
        "INSTANCE".to_owned(),
        format!("L{class};"),
    ));
    // The properties are initialized after the instance is set, and their references are enclosed by the object.
    code.reference_scope = Some(class.to_owned());
    // kotlinc generates an object's `<clinit>` after its other methods, lambda methods included, so its
    // inlined lines come after theirs in the source map (derived from kotlinc output:
    // `ServerFilters$ValidateRequestTracingHeaders`).
    let lines = facades.begin_lambda_lines(file);
    let initialized = initialize_properties_and_inits(
        &mut code,
        class,
        facades,
        initializers,
        init_blocks,
        true,
        None,
        &mut no_secondaries,
    );
    facades.end_lambda_lines(file, lines, "<clinit>", "()V");
    initialized?;
    if !delegates.is_empty() {
        code.drop_all_lines();
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let lambdas = std::mem::take(&mut code.lambdas);
    Ok((
        MethodNode {
            access: op::ACC_STATIC,
            name: "<clinit>".to_owned(),
            descriptor: "()V".to_owned(),
            signature: None,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            invisible_parameter_annotations: Vec::new(),
            code: Some(code.finish(end)),
        },
        lambdas,
    ))
}

/// Whether a constructor is marked by a value class parameter: a constructor that is not private, with a value class
/// parameter, has its public synthetic constructor with the `DefaultConstructorMarker` (`mangle::constructor_marked`).
pub(super) fn marks_constructor(symbol: &kt_front::symbols::FunctionSymbol<'_>) -> bool {
    symbol.visibility != Visibility::Private
        && crate::mangle::constructor_marked(symbol.params.iter().map(|parameter| &parameter.ty))
}

/// `public Foo(String name) { checkNotNullParameter; super(); this.name = name; }`: the parameters
/// are null-checked as kotlinc checks them, the super constructor is called, and each `val` is
/// stored in its field. The line of the class declaration is set at the super call.
/// A secondary constructor: its parameters are checked as the primary's are, the `this(...)` (or
/// `super(...)`) call is made on `this`, and then the body runs. A `vararg` parameter makes the
/// method `ACC_VARARGS`. The line is the delegation's, as kotlinc sets it.
pub(super) fn secondary_constructor<'a>(
    class: &str,
    checked: &kt_front::check::CheckedConstructor<'a>,
    facades: &Module<'a>,
    outer: Option<&str>,
    markers: &mut std::collections::HashMap<String, u32>,
) -> Result<MethodNode, String> {
    let symbol = &checked.symbol;
    let mut code = Code::default();
    // The local classes and markers of a constructor are named in the class's scope.
    code.owner = class.to_owned();
    code.function_name = "_init_".to_owned();
    // The inline markers of the class's constructors share one count, in source order (derived from kotlinc
    // output, probe `p3`: `$i$a$-also-A$1` for the secondary, `$2` for the `init` between two of them).
    code.marker_counts = std::mem::take(markers);
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.set_names(&checked.locals);
    // An inner class's secondary constructor takes the outer instance first, which its delegation passes on
    // (the primary constructor stores it, so the secondary one does not).
    let outer_slot =
        outer.map(|outer| code.anonymous_parameter("this$0", &format!("L{outer};"), start));
    // The outer instance is read from its parameter in the whole constructor, its delegation's arguments and its body
    // included: `this$0` is stored by the primary constructor only (derived from kotlinc output, probes `fd`, `s1`:
    // `aload_1; invokevirtual Outer.getBase` in the body).
    if let (Some(outer), Some(slot)) = (outer, outer_slot) {
        code.outer_hoist = Some((outer.to_owned(), slot, format!("L{outer};")));
    }
    let mut descriptors = Vec::new();
    if let Some(outer) = outer {
        descriptors.push(format!("L{outer};"));
    }
    for (parameter, id) in symbol.params.iter().zip(&checked.parameters) {
        let descriptor = code::parameter_descriptor(parameter)?;
        code.parameter(*id, &descriptor, start);
        descriptors.push(descriptor);
    }
    let mut parameter_annotations = Vec::new();
    for (parameter, id) in symbol.params.iter().zip(&checked.parameters) {
        parameter_annotations.push(
            nullability(&parameter.ty)
                .map(annotation)
                .into_iter()
                .collect(),
        );
        // A declared private secondary constructor has no null checks of its parameters (derived from kotlinc output,
        // probe 15u40j4 `private constructor(i: Long, t: String) : this(t)`: `aload_0; aload_3; invokespecial`).
        if nullability(&parameter.ty) == Some(NOT_NULL) && symbol.visibility != Visibility::Private
        {
            let (slot, _) = code.slot_of(*id)?;
            code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            code.insn(Insn::Ldc(Constant::String(parameter.name.clone())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    let delegation = checked.delegation.as_ref().ok_or_else(|| {
        format!("{class}: a secondary constructor without a delegation is not lowered yet")
    })?;
    let Expr::New {
        constructor,
        args,
        line,
        ..
    } = delegation
    else {
        return Err(format!(
            "{class}: a delegation of a constructor is expected"
        ));
    };
    let Owner::Class(target) = &constructor.owner else {
        return Err(format!("{class}: a constructor of a class is expected"));
    };
    code.line(*line);
    code.insn(Insn::Var(op::ALOAD, 0));
    if let Some(slot) = outer_slot {
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
    }
    // Each argument on its own line gets that line's entry, and the call's line is restored after them
    // (kotlinc's delegating call, derived from kotlinc output).
    let mask =
        code::arguments_with_lines(&mut code, facades, constructor, args, *line, true, true)?;
    // A delegation with omitted arguments calls the target's `$default` constructor: the mask and a `null` marker
    // follow the arguments, and the descriptor takes `int, DefaultConstructorMarker` after the parameters
    // (derived from kotlinc output, probe row 15u40j6 `constructor(s: String) : this(s.length, 1)`:
    // `aload_0; s.length; iconst_1; aconst_null; iconst_4; aconst_null; invokespecial <init>(IILjava/lang/String;ILDefaultConstructorMarker;)V`).
    // A delegation to a constructor marked by a value class parameter goes to its marker constructor, which takes a
    // `null` marker after the arguments (derived from kotlinc output, probe 15u40j4 `constructor(c: Int) : this(V(c), 0)`:
    // `aload_0; ...; iconst_0; aconst_null; invokespecial <init>(II, DefaultConstructorMarker)V`).
    let marked_target =
        matches!(constructor.origin, Origin::Source { .. }) && marks_constructor(constructor);
    if mask != 0 {
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
    } else if marked_target {
        code.op(op::ACONST_NULL);
    }
    // A delegating call whose last argument is an inline call (`this(HashMap<Int, Long>().also { .. })`) writes the call's
    // line again at the `invokespecial`, after the argument's expansion (derived from kotlinc output, row 15u48baaaaa).
    if matches!(args.last(), Some(kt_front::fir::Argument::Value(Expr::Call { function, .. })) if function.flags.inline)
    {
        code.line_again(*line);
    }
    let target_descriptor = {
        let descriptor = code::function_descriptor(constructor)?;
        let rest = if mask == 0 && marked_target {
            crate::access::marked_constructor(&descriptor)
        } else if mask == 0 {
            format!("{}V", &descriptor[..=descriptor.rfind(')').unwrap_or(0)])
        } else {
            format!(
                "{}I{MARKER_DESCRIPTOR})V",
                &descriptor[..descriptor.rfind(')').unwrap_or(0)]
            )
        };
        match outer {
            Some(outer) => format!("(L{outer};{}", &rest[1..]),
            None => rest,
        }
    };
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        target.internal_name(),
        "<init>".to_owned(),
        target_descriptor,
        false,
    ));
    if let Some(body) = &checked.body {
        match body {
            Expr::Block {
                statements,
                end_line,
                ..
            } => {
                for statement in statements {
                    code::statement(&mut code, facades, statement)?;
                }
                // The return is on the closing brace's line, as a function's is; on the delegation's
                // line too, where kotlinc writes it again (`Second(int)`, `line 21: 49`).
                code.line_mark_again(*end_line);
            }
            _ => {
                return Err(format!(
                    "{class}: a constructor body that is not a block is not lowered yet"
                ));
            }
        }
    }
    // A constructor without a body returns on the line of its delegation's closing parenthesis.
    if checked.body.is_none() {
        code.line(checked.delegation_end_line);
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    *markers = std::mem::take(&mut code.marker_counts);
    let vararg = symbol
        .params
        .last()
        .is_some_and(|parameter| parameter.vararg_element.is_some());
    // A secondary constructor with a value class parameter is private, and the class holds its public synthetic
    // constructor that takes the `DefaultConstructorMarker` and forwards to it (derived from kotlinc output, probe
    // 15u40j4 `G(V, int = 1)`: `private G(II)V`, `public G(II, DefaultConstructorMarker)V` after the members; the
    // same as the primary constructor's marker, `mangle::constructor_marked`). The inner class's secondary is not
    // marked yet (its descriptor has the outer instance first).
    let marked = outer.is_none() && marks_constructor(symbol);
    let access = if marked {
        op::ACC_PRIVATE
    } else {
        match symbol.visibility {
            Visibility::Private => op::ACC_PRIVATE,
            Visibility::Protected => op::ACC_PROTECTED,
            _ => op::ACC_PUBLIC,
        }
    } | if vararg { op::ACC_VARARGS } else { 0 };
    if marked {
        facades.request_member_at(
            class,
            crate::access::Synthetic::Constructor {
                descriptor: format!("({})V", descriptors.concat()),
                names: symbol
                    .params
                    .iter()
                    .map(|param| param.name.clone())
                    .collect(),
            },
            u32::MAX,
            false,
        );
    }
    let mut node = method(
        access,
        "<init>",
        format!("({})V", descriptors.concat()),
        code,
        end,
        Vec::new(),
        parameter_annotations,
    );
    // The parameter annotations of an inner class's constructor list the Kotlin parameters only.
    node.annotable_parameters = outer.map(|_| symbol.params.len());
    // A private secondary constructor, and the private constructor a marked one becomes, has no parameter annotations
    // (derived from kotlinc output, probes 15u40j4 `private Y(long, String)` and `private G(int, int)`: no
    // `RuntimeInvisibleParameterAnnotations`, as the primary constructor's private one has none).
    if access & op::ACC_PRIVATE != 0 {
        node.visible_parameter_annotations.clear();
        node.invisible_parameter_annotations.clear();
    }
    Ok(node)
}

#[allow(clippy::too_many_arguments)]
/// Runs the initializers of the body properties and the `init { ... }` blocks in the order they are
/// declared in the class body (`order`): a constructor's, or an object's static initializer's.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InitializersLowering.kt:InitializersLoweringBase.extractInitializers
// (the class's declarations in order: fields and anonymous initializers, each in its place).
pub(super) fn initialize_properties_and_inits<'a>(
    code: &mut Code<'a>,
    class: &str,
    facades: &Module<'a>,
    initializers: &[kt_front::check::CheckedProperty<'a>],
    init_blocks: &[(u32, u32, kt_front::fir::Body<'a>)],
    statics: bool,
    after: Option<u32>,
    hook: &mut MarkerHook<'_>,
) -> Result<(), String> {
    enum Step<'b, 'a> {
        Prop(&'b kt_front::check::CheckedProperty<'a>),
        Init(&'b kt_front::fir::Body<'a>),
    }
    // Each step with its line: a property's declaration line, a block's start line.
    let mut steps: Vec<(u32, u32, Step<'_, 'a>)> = initializers
        .iter()
        .map(|prop| (prop.order, prop.line, Step::Prop(prop)))
        .chain(
            init_blocks
                .iter()
                .map(|(order, line, body)| (*order, *line, Step::Init(body))),
        )
        .collect();
    steps.sort_by_key(|(order, _, _)| *order);
    for index in 0..steps.len() {
        // The constructors declared before this step are generated first, on the shared markers' count.
        let mut markers = std::mem::take(&mut code.marker_counts);
        let before = hook(Some(steps[index].0), &mut markers);
        code.marker_counts = markers;
        before?;
        // The line of the code after this step: the next step's, or `after` for the last one.
        let next_line = steps.get(index + 1).map(|(_, line, _)| *line).or(after);
        match &steps[index].2 {
            Step::Prop(prop) => match &prop.delegate {
                Some(delegate) if member_holder(initializers, delegate).is_some() => {
                    read_holder_delegate(code, facades, prop, delegate)?;
                }
                _ => initialize_properties(
                    code,
                    class,
                    facades,
                    std::slice::from_ref(prop),
                    statics,
                )?,
            },
            Step::Init(body) => initialize_block(code, facades, body, next_line)?,
        }
    }
    Ok(())
}

/// Runs one `init { ... }` block: its statements, as a block of kotlinc's `SYNTHESIZED_INIT_BLOCK` origin.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InitializersLowering.kt:InitializersLoweringBase.handleAnonymousInitializer
// The block's own line gets a `nop` only when its first statement is on another line; on one line
// the statement's entry covers it (derived from kotlinc output: `InitOrder`, `init { println(..) }`
// on line 3, has no `nop` at its start; `S3`, with `init {` on line 6 and `println` on line 7, has one).
// Its end line is written again after the last statement, even on the same line (`InitOrder` line 3 at 39).
pub(super) fn initialize_block<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &kt_front::fir::Body<'a>,
    next_line: Option<u32>,
) -> Result<(), String> {
    // The lambdas of an `init` block are methods named after `_init_`, in a class's constructor and in an
    // object's or companion's static initializer alike (derived from kotlinc output, probes `h` and `O`:
    // `K` has `_init_$lambda$0` and `_init_$lambda$1` around the property `a$lambda$0`, and `O`'s `init`
    // has `_init_$lambda$0`). The counter is shared with the constructor's other `_init_` lambdas.
    let function = std::mem::replace(&mut code.function_name, "_init_".to_owned());
    let result = initialize_block_statements(code, facades, body, next_line);
    code.function_name = function;
    result
}

pub(super) fn initialize_block_statements<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &kt_front::fir::Body<'a>,
    next_line: Option<u32>,
) -> Result<(), String> {
    let saved = code.save_slots();
    code.set_names(&body.locals);
    if let Some(expr) = &body.body {
        match expr {
            Expr::Block {
                statements,
                line,
                end_line,
                ..
            } => {
                code.line(*line);
                let first_on_line = statements
                    .first()
                    .and_then(statement_line)
                    .is_some_and(|first| first == *line);
                if !first_on_line {
                    code.op(op::NOP);
                }
                // The block's locals end with it, before its end marker (derived from kotlinc output, probe
                // `Holder`: `val k` in the first `init` block has its range end at the block's `nop`).
                let scope = code.open_scope();
                for statement in statements {
                    code::statement(code, facades, statement)?;
                }
                let end_of_locals = code.here();
                code.close_scope(scope, end_of_locals);
                // The block's end is marked as kotlinc's `markLineNumber(startOffset = false)` does it: not
                // when the line is the last one's (`v03`, `init { }` on the class line, derived from kotlinc output).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitBlock
                let mapped = code.map_line(*end_line);
                code.line_mark(mapped);
                // The end gets a `nop` only when the code after it is on another line (derived from
                // kotlinc output: `OneLine`, `init { .. }` and `val b` both on line 7, has none;
                // `InitOrder`, with `val b` on line 4, has one; `WithCompanion`, last, has none). A block on one
                // line has it only when its last statement is an inline call (`init { println(..) }`, `Gap`); `init
                // { total += 1 }` has none (probes `c1` `A` and `C`; sweep `s15u37d`, `Acc`).
                let ends_inline = matches!(
                    statements.last(),
                    Some(kt_front::fir::Statement::Expr(Expr::Call { function, .. })) if function.flags.inline
                );
                if next_line.is_some_and(|next| next != *end_line)
                    && (*line != *end_line || ends_inline)
                {
                    code.op(op::NOP);
                }
            }
            other => {
                code::statement(
                    code,
                    facades,
                    &kt_front::fir::Statement::Expr(other.clone()),
                )?;
            }
        }
    }
    code.free_temporaries(saved);
    Ok(())
}

/// The line of a statement that has one of its own, for ordering a block's own line against it.
pub(super) fn statement_line(statement: &kt_front::fir::Statement<'_>) -> Option<u32> {
    match statement {
        kt_front::fir::Statement::Expr(expr) => Some(expr.line()),
        kt_front::fir::Statement::Local { line, .. } => Some(*line),
        _ => None,
    }
}

/// A constant that is the JVM default of its field's type: zero of a number, `false`, `null`, or the
/// zero char (a field starts with it, so kotlinc stores none).
/// Whether a field initialized with `value` is left unstored. `null` always is; the JVM default of a primitive is
/// (derived from kotlinc output, probe `d` of row 15u35a5aaa: `val enabled: Any = false` in an object is stored as
/// `Boolean.FALSE`, `val a: Any? = 0` as `Integer.valueOf(0)`). A reference field of any other value is stored.
pub(super) fn is_default_store(value: &kt_front::fir::Constant, ty: &Type) -> bool {
    matches!(value, kt_front::fir::Constant::Null)
        || (code::descriptor(ty).is_ok_and(|descriptor| descriptor.len() == 1)
            && is_default_constant(value))
}

pub(super) fn is_default_constant(value: &kt_front::fir::Constant) -> bool {
    use kt_front::fir::Constant;
    match value {
        Constant::Int(v) => *v == 0,
        Constant::Long(v) => *v == 0,
        Constant::Short(v) => *v == 0,
        Constant::Byte(v) => *v == 0,
        Constant::Double(v) => v.to_bits() == 0,
        Constant::Float(v) => v.to_bits() == 0,
        Constant::Char(v) => *v == 0,
        Constant::Boolean(v) => !*v,
        Constant::Null => true,
        Constant::String(_) => false,
    }
}

/// Reads a class member's delegate that is another property of the class (`by data`, `member_holder`) and pops it: the
/// constructor (or an object's `<clinit>`) reads the property in declaration order and stores nothing (derived from
/// kotlinc output, probe `m1`: `aload_0; getfield data; pop`; probe `m3`, an object: `getstatic INSTANCE; pop` then
/// `getstatic data; pop`).
fn read_holder_delegate<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    initialized: &kt_front::check::CheckedProperty<'a>,
    delegate: &Expr<'a>,
) -> Result<(), String> {
    code.set_names(&initialized.locals);
    code.lambda_count = 0;
    code.line(initialized.line);
    let saved = code.save_slots();
    let pushed = code::expression(code, facades, delegate)?;
    if !pushed.starts_with('L') {
        return Err(format!(
            "{}: a delegate that is a property does not hold a reference",
            initialized.symbol.name
        ));
    }
    code.op(op::POP);
    code.free_temporaries(saved);
    Ok(())
}

pub(super) fn initialize_properties<'a>(
    code: &mut Code<'a>,
    class: &str,
    facades: &Module<'a>,
    initializers: &[kt_front::check::CheckedProperty<'a>],
    statics: bool,
) -> Result<(), String> {
    for initialized in initializers {
        if code::is_const_property(&initialized.symbol) {
            continue;
        }
        code.set_names(&initialized.locals);
        code.lambda_count = 0;
        if let Some(delegate) = &initialized.delegate {
            let field = format!("{}$delegate", initialized.symbol.name);
            let lazy = delegate_descriptor(&initialized.symbol.name, delegate)?;
            code.line(initialized.line);
            // An instance property's field is stored on `this`; an object's static field needs no receiver.
            if !statics {
                code.insn(Insn::Var(op::ALOAD, 0));
            }
            let saved = code.save_slots();
            // A `Delegates.observable` copy is named `special`, enclosed by the constructor (or the static
            // initializer of an object), as an inline call in a field initializer is (derived from kotlinc
            // output: `Thermostat$special$$inlined$observable$1`, fixture `observable15r44a1a2`).
            let interface = initialized
                .delegate_accessors
                .as_ref()
                .is_some_and(|accessors| accessors.interface);
            // An array literal (`intArrayOf(1, 2)`) as the initial value of a `Delegates` property takes its
            // temporary in the initial value's slot, in `library.rs` (`late_call`, `is_array_literal`), as kotlinc
            // does (derived from kotlinc output, row 15r44a1a2f, probe `obsarray15r44a1a2f`).
            // An object's `Delegates` property (its copy in `<clinit>`) has no SMAP in kotlinc's output (probe
            // `s2`); refused until measured (row 15r44a1a2c1).

            // A `Delegates.observable` delegate has no lambda class, so its markers are named after the
            // property (`$i$a$-observable-Thermostat$target$2`), not `target_delegate`.
            let function = std::mem::replace(
                &mut code.function_name,
                if interface {
                    initialized.symbol.name.clone()
                } else {
                    format!("{}_delegate", initialized.symbol.name)
                },
            );
            // A `Delegates.observable` copy is named `special`, enclosed by the constructor (or the static
            // initializer of an object), as an inline call in a field initializer is (derived from kotlinc
            // output: `Thermostat$special$$inlined$observable$1`, fixture `observable15r44a1a2`). Its marker
            // is the second of its property (`$2`: the first number is taken by the delegate itself).
            let copy = interface.then(|| {
                code.initializer_copy.replace((
                    "special".to_owned(),
                    if statics { "<clinit>" } else { "<init>" }.to_owned(),
                ))
            });
            // The markers of the delegate are numbered from the property's own count, not the constructor's.
            let saved_markers = code.method_markers;
            if interface {
                let base = code.marker_base();
                code.marker_counts.insert(base, 1);
            }
            // Its classes are named after the property (`Owner$x$2`) and enclosed by the constructor.
            let class_scope = code.class_scope.replace(initialized.symbol.name.clone());
            // The inline markers of a class's delegate are named after the property (`$i$a$-mapValues-Settings$theme$2`),
            // while its lambdas keep `theme_delegate` (derived from kotlinc output, probe `e12`).
            let saved_accessor = code
                .accessor_marker
                .replace(initialized.symbol.name.clone());
            let saved_enclosing = if !statics {
                code.enclosing_method.replace("<init>".to_owned())
            } else {
                code.enclosing_method.clone()
            };
            // The copy's expansions are recorded as the copy's in an object's or an interface companion's static
            // initializer, so the source map leaves them out (`Module::set_copying`; probe `ph`).
            facades.set_copying(code.file, copy.is_some() && code.drops_static_copy);
            let pushed = code::expression(code, facades, delegate);
            facades.set_copying(code.file, false);
            if let Some(copy) = copy {
                code.initializer_copy = copy;
                code.method_markers = saved_markers;
            }
            code.function_name = function;
            code.accessor_marker = saved_accessor;
            code.class_scope = class_scope;
            code.enclosing_method = saved_enclosing;
            let pushed = pushed?;
            if pushed != lazy {
                return Err(format!(
                    "{}: the delegate does not have the type of the delegate field",
                    initialized.symbol.name
                ));
            }
            code.insn(Insn::Field(
                if statics { op::PUTSTATIC } else { op::PUTFIELD },
                class.to_owned(),
                field,
                lazy,
            ));
            code.free_temporaries(saved);
            continue;
        }
        let Some(initializer) = &initialized.initializer else {
            continue;
        };
        // A property whose initializer is the JVM default of its type (`0`, `0L`, `0.0`, `false`, `null`,
        // a `'\u0000'` char) is not stored, for a `var` or a `val` alike, as kotlinc does not store it
        // (derived from kotlinc output: `private var count = 0L` and `val f = 0` have no `putfield`).
        if matches!(
            initializer,
            Expr::Const { value, .. } if is_default_store(value, &initialized.symbol.ty)
        ) {
            continue;
        }
        let descriptor = code::descriptor(&initialized.symbol.ty)?;
        code::mark_field_line(code, initializer);
        code.field_store_line = code::is_inline_call(initializer);
        if !statics {
            code.insn(Insn::Var(op::ALOAD, 0));
        }
        let saved = code.save_slots();
        let function = std::mem::replace(&mut code.function_name, initialized.symbol.name.clone());
        let saved_enclosing = if !statics {
            code.enclosing_method.replace("<init>".to_owned())
        } else {
            code.enclosing_method.clone()
        };
        // An inline call stored in a field is marked with its line again after the expansion's
        // return, as one stored in a local is (`code.stored_expansion`).
        code.stored_expansion =
            matches!(initializer, Expr::Call { function, .. } if function.flags.inline);
        // A copy made by an inline call in the initializer is named `special` and enclosed by the
        // constructor (`Holder$special$$inlined$composite$1`), or the static initializer of an object.
        let copy = code.initializer_copy.replace((
            "special".to_owned(),
            if statics { "<clinit>" } else { "<init>" }.to_owned(),
        ));
        let pushed = code::expression(code, facades, initializer);
        code.initializer_copy = copy;
        code.stored_expansion = false;
        code.function_name = function;
        code.enclosing_method = saved_enclosing;
        let mut pushed = pushed?;
        // A primitive stored in a field of a reference type is boxed to its wrapper first, then cast to the declared
        // supertype as below (`val a: Any? = 5` is `aload_0; iconst_5; Integer.valueOf; putfield`; `val n: Number = 5`
        // adds `checkcast Number`). Derived from kotlinc output (probe `h6`, row 15u35a5aaa).
        if pushed.len() == 1 && descriptor.starts_with('L') {
            pushed = code::box_for(code, &pushed, &initialized.symbol.ty);
        }
        // A field takes a value of its declared class (a reference of another type is cast to it).
        if pushed.starts_with('L') && descriptor.starts_with('L') && pushed != descriptor {
            code::checkcast_parameter(code, initializer, &pushed, &initialized.symbol.ty)?;
            pushed = descriptor.clone();
        }
        // An array of another element class (`arrayOf(1)` pushed as `Integer[]` for `Array<out Number>`) is cast
        // to the field's array type, as kotlinc writes it: `checkcast [Ljava/lang/Number;`. Derived from kotlinc
        // output (probe `arrayof15u35m2c`); upstream path not fetched.
        if pushed.starts_with('[') && descriptor.starts_with('[') && pushed != descriptor {
            code.insn(Insn::Type(op::CHECKCAST, descriptor.clone()));
            pushed = descriptor.clone();
        }
        if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L')) {
            return Err(format!(
                "{}: the initializer does not have the type of the property",
                initialized.symbol.name
            ));
        }
        // A platform value stored in a property of a non-null type is checked, under the text of
        // its call (`toString(...)`), as kotlinc checks it.
        if (pushed.starts_with('L') || pushed.starts_with('['))
            && nullability(&initialized.symbol.ty) == Some(NOT_NULL)
            && let Some(text) = code::platform_text(initializer)
        {
            code.op(op::DUP);
            code.insn(Insn::Ldc(Constant::String(text)));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullExpressionValue".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
        code::mark_field_store_line(code, initializer);
        code.insn(Insn::Field(
            if statics { op::PUTSTATIC } else { op::PUTFIELD },
            class.to_owned(),
            initialized.symbol.name.clone(),
            descriptor,
        ));
        code.free_temporaries(saved);
    }
    Ok(())
}

/// The captured locals of a local class, in capture order (`checked.captures`).
pub(super) fn local_captures(
    checked: &CheckedClass<'_>,
    class_scope: &TypeScope,
    facades: &Module<'_>,
) -> Result<Vec<LocalCapture>, String> {
    let name = checked.symbol.id.internal_name();
    checked
        .captures
        .iter()
        .map(|(capture, field)| match capture {
            // A `var` is taken as its `Ref` cell, typed and signed as the anonymous object's (row 15u37d3c).
            Capture::Local {
                id,
                name: local,
                ty,
                shared,
            } => {
                let generic = parameter_generic_signature(ty, facades)?;
                let field_generic = generic_property_signature(ty, class_scope, facades)?;
                Ok(LocalCapture {
                    id: *id,
                    name: format!("${local}"),
                    ty: ty.clone(),
                    descriptor: code::captured_descriptor(ty, *shared)?,
                    generic: if *shared {
                        code::shared_signature(ty, generic)?
                    } else {
                        generic
                    },
                    field: *field,
                    field_signature: if *shared {
                        code::shared_signature(ty, field_generic)?
                    } else {
                        field_generic
                    },
                })
            }
            _ => Err(format!(
                "{name}: a local class that captures a `this` or a receiver is not lowered yet (row 15u37d3b)"
            )),
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn constructor_method<'a>(
    class: &str,
    file: usize,
    start_line: u32,
    line: u32,
    parameters: &[&kt_front::symbols::ValueParam],
    descriptor: &str,
    properties: &[std::rc::Rc<kt_front::symbols::PropertySymbol<'a>>],
    super_call: Option<&Expr<'a>>,
    super_locals: &[kt_front::fir::Local],
    delegate_inits: &[(String, String, &kt_front::check::CheckedDelegate<'a>)],
    initializers: &[kt_front::check::CheckedProperty<'a>],
    init_blocks: &[(u32, u32, kt_front::fir::Body<'a>)],
    facades: &Module<'a>,
    private: bool,
    // The primary constructor of a class with a value class parameter (`mangled`): private, yet its non-null
    // parameters are checked and annotated, and its nullable ones are not annotated (derived from kotlinc output,
    // probes `c01`'s `Receive` and fixture `elvis15r35g`'s `Directives`).
    mangled: bool,
    outer: Option<&str>,
    captured: &[LocalCapture],
    markers: &mut std::collections::HashMap<String, u32>,
    hook: &mut MarkerHook<'_>,
) -> Result<(MethodNode, Vec<MethodNode>), String> {
    let mut code = Code::default();
    code.owner = class.to_owned();
    code.file = file;
    // The class's constructors share the inline markers' count, in source order (see `secondary_constructor`).
    code.marker_counts = std::mem::take(markers);
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    // The captured locals of a local class come first, each in its own slot, and read as the local there
    // (derived from kotlinc output, probe `cap2`: `<init>(String, int, int, int)` takes `$s`, `$z`, `$k`, `n`).
    let captured_slots: Vec<u16> = captured
        .iter()
        .map(|capture| code.anonymous_parameter(&capture.name, &capture.descriptor, start))
        .collect();
    for (capture, slot) in captured.iter().zip(&captured_slots) {
        code.alias(capture.id, *slot, &capture.descriptor);
        code.captured_slots
            .insert(capture.id, (*slot, capture.descriptor.clone()));
        // A `var` the class takes is its `Ref` cell, read and written through `element` (row 15u37d3c).
        if code::is_cell(&capture.descriptor) {
            code.shared_locals.insert(capture.id);
        }
    }
    // The outer instance comes first, in its own slot, after `this` (`Outer$In.<init>(LOuter;)V`).
    let outer_slot =
        outer.map(|outer| code.anonymous_parameter("this$0", &format!("L{outer};"), start));
    let mut slots = Vec::new();
    let mut parameter_annotations = Vec::new();
    for parameter in parameters {
        let parameter_descriptor = code::descriptor(&parameter.ty)?;
        let slot = code.anonymous_parameter(&parameter.name, &parameter_descriptor, start);
        code.alias(index_id(slots.len()), slot, &parameter_descriptor);
        slots.push(slot);
        // A private constructor's parameters are neither checked nor annotated, as kotlinc writes them.
        // The primary constructor of a value class parameter has no parameter annotations (kotlinc writes none on
        // the private one or on the synthetic marker one; derived from kotlinc output, probe `c01`, fixture `elvis15r35g`).
        parameter_annotations.push(if private || mangled {
            Vec::new()
        } else {
            nullability(&parameter.ty)
                .map(annotation)
                .into_iter()
                .collect()
        });
    }
    for (parameter, slot) in parameters.iter().zip(&slots) {
        if (!private || mangled) && nullability(&parameter.ty) == Some(NOT_NULL) {
            code.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
            code.insn(Insn::Ldc(Constant::String(parameter.name.clone())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    // A captured local that a member reads is stored in its field before the superclass call (kotlinc's
    // `aload_0; iload_2; putfield $z; aload_0; invokespecial Object.<init>`), and the constructor's line is
    // marked after the stores, at the call (derived from kotlinc output, probe `cap2`: `line 6: 15`).
    for (capture, slot) in captured.iter().zip(&captured_slots) {
        if capture.field {
            code.insn(Insn::Var(op::ALOAD, 0));
            code.load(&capture.descriptor, *slot);
            code.insn(Insn::Field(
                op::PUTFIELD,
                class.to_owned(),
                capture.name.clone(),
                capture.descriptor.clone(),
            ));
        }
    }
    code.line(start_line);
    code.function_descriptor = descriptor.to_owned();
    // The outer instance is stored before the superclass constructor call (kotlinc's
    // `aload_0; aload_1; putfield this$0; aload_0; invokespecial Object.<init>`).
    if let (Some(outer), Some(slot)) = (outer, outer_slot) {
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Field(
            op::PUTFIELD,
            class.to_owned(),
            "this$0".to_owned(),
            format!("L{outer};"),
        ));
    }
    // The initializers read the outer instance from the field just stored, as kotlinc does (`aload_0; getfield
    // this$0; invokevirtual Tree.getLabel`; derived from kotlinc output, probe `i7`: `val owner = label` of an inner class).
    if let (Some(outer), Some(_)) = (outer, outer_slot) {
        code.outer_field = Some((outer.to_owned(), "this$0".to_owned(), format!("L{outer};")));
    }
    // An inner superclass takes this class's outer instance, from its own slot (kotlinc's `aload_0; aload_1;
    // iconst_5; invokespecial Outer$A.<init>(LOuter;I)V`).
    let super_outer = outer_slot.zip(outer);
    super_constructor_call(
        &mut code,
        start_line,
        super_call,
        super_locals,
        super_outer,
        facades,
    )?;
    for property in properties {
        let slot = parameters
            .iter()
            .position(|parameter| parameter.name == property.name)
            .map(|index| slots[index])
            .ok_or_else(|| format!("property {} has no constructor parameter", property.name))?;
        let descriptor = code::descriptor(&property.ty)?;
        // The store is on the line of the property's parameter, as kotlinc numbers it.
        if let Some(parameter) = property.constructor_parameter {
            code.line(parameter.line);
        }
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Var(code_load_opcode(&descriptor), i32::from(slot)));
        code.insn(Insn::Field(
            op::PUTFIELD,
            class.to_owned(),
            property.name.clone(),
            descriptor,
        ));
    }
    // In an initializer, a constructor property is read from its field, which is set by now.
    for (index, property) in parameters_of_properties(parameters, properties) {
        code.slots.remove(&index_id(index));
        code.captured_fields.insert(
            index_id(index),
            (property.name.clone(), code::descriptor(&property.ty)?),
        );
    }
    for (field_name, field_desc, delegate) in delegate_inits {
        code.insn(Insn::Var(op::ALOAD, 0));
        let saved_unnamed = code.reference_unnamed;
        let saved_enclosing = code.enclosing_method.clone();
        let saved_desc = code.function_descriptor.clone();
        let saved_reflect = code.reference_reflect;
        code.reference_unnamed = true;
        code.enclosing_method = Some("<init>".to_owned());
        code.function_descriptor = descriptor.to_owned();
        code.reference_reflect = matches!(delegate.expr, Expr::CallableReference { .. });
        let pushed = code::expression(&mut code, facades, &delegate.expr);
        code.reference_unnamed = saved_unnamed;
        code.enclosing_method = saved_enclosing;
        code.function_descriptor = saved_desc;
        code.reference_reflect = saved_reflect;
        let pushed = pushed?;
        if field_desc == "Lkotlin/reflect/KFunction;" && pushed != "Lkotlin/reflect/KFunction;" {
            code.insn(Insn::Type(
                op::CHECKCAST,
                "kotlin/reflect/KFunction".to_owned(),
            ));
        }
        code.insn(Insn::Field(
            op::PUTFIELD,
            class.to_owned(),
            field_name.clone(),
            field_desc.clone(),
        ));
    }
    initialize_properties_and_inits(
        &mut code,
        class,
        facades,
        initializers,
        init_blocks,
        false,
        Some(line),
        hook,
    )?;
    if !properties.is_empty()
        || !initializers.is_empty()
        || !init_blocks.is_empty()
        || super_call.is_some()
    {
        code.line(line);
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let lambdas = std::mem::take(&mut code.lambdas);
    *markers = std::mem::take(&mut code.marker_counts);
    Ok((
        MethodNode {
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/FunctionCodegen.kt:calculateMethodFlags
            // (`ACC_VARARGS` only when the last parameter is the `vararg`)
            access: (if private {
                op::ACC_PRIVATE
            } else {
                op::ACC_PUBLIC
            }) | if parameters
                .last()
                .is_some_and(|parameter| parameter.vararg_element.is_some())
            {
                op::ACC_VARARGS
            } else {
                0
            },
            name: "<init>".to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            invisible_parameter_annotations: if parameter_annotations
                .iter()
                .any(|a: &Vec<_>| !a.is_empty())
            {
                parameter_annotations
            } else {
                Vec::new()
            },
            // kotlinc's table of an inner class's constructor lists the Kotlin parameters, not the outer
            // instance (derived from kotlinc output: `Outer$In.<init>(LOuter;String;I)V` has 2 entries).
            annotable_parameters: outer.map(|_| parameters.len()),
            code: Some(code.finish(end)),
        },
        lambdas,
    ))
}

/// `public final T getName() { return this.name; }`: the field, read in the class, with the line of
/// the class declaration.
/// `public void setX(T value)`: a `value` that is not null is checked as `<set-?>`, then stored in the
/// field.
/// The setter method of a property written with a block (`set(v) { field = v * 2 }`): the block is its body,
/// `field` is the backing field and the parameter is slot 1. Derived from kotlinc output (fixture
/// `setbody15r19j`: `setY` is `aload_0; iload_1; iconst_1; iadd; putfield`, its lines are the body's, then
/// the closing brace). A `private set` is `private final`.
pub(super) fn custom_setter_method<'a>(
    class: &str,
    property: &kt_front::symbols::PropertySymbol<'a>,
    descriptor: &str,
    setter: &kt_front::check::CheckedSetter<'a>,
    locals: &[kt_front::fir::Local],
    companion_outer: Option<&str>,
    facades: &Module<'a>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    // A setter's inline calls name their markers after the property, as a getter's do (`$i$a$-run-C$x$1`;
    // derived from kotlinc output, probe `b29a`, not from upstream source).
    code.owner = class.to_owned();
    code.function_name = format!("_set_{}_", property.name);
    code.accessor_marker = Some(property.name.clone());
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.set_names(locals);
    // A member extension property's setter takes its receiver first, `$this$name`, checked for null unless it is
    // private, as its getter does (derived from kotlinc output, probe `pc`: `setTotal(List, int)`, `<this>` check).
    let receiver_descriptor = property
        .receiver
        .as_ref()
        .map(code::descriptor)
        .transpose()?;
    let mut receiver_annotations: Vec<Vec<_>> = Vec::new();
    if let (Some(receiver_ty), Some(receiver_desc)) = (&property.receiver, &receiver_descriptor) {
        let receiver_slot =
            code.anonymous_parameter(&format!("$this${}", property.name), receiver_desc, start);
        code.receiver = Some(receiver_slot);
        let private = code::private_setter(property) || property.visibility == Visibility::Private;
        receiver_annotations.push(if private {
            Vec::new()
        } else {
            nullability(receiver_ty)
                .map(annotation)
                .into_iter()
                .collect::<Vec<_>>()
        });
        if !private && nullability(receiver_ty) == Some(NOT_NULL) {
            code.insn(Insn::Var(op::ALOAD, i32::from(receiver_slot)));
            code.insn(Insn::Ldc(Constant::String("<this>".to_owned())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    code.parameter(setter.value, descriptor, start);
    let slot = code
        .slots
        .get(&setter.value)
        .map(|(slot, _)| *slot)
        .ok_or_else(|| format!("{}: the setter's value has no slot", property.name))?;
    let value_name = code
        .names
        .get(&setter.value)
        .cloned()
        .unwrap_or_else(|| "value".to_owned());
    // A private setter has no parameter check: kotlinc checks the parameters of public and internal functions
    // only (derived from kotlinc output, probe `pm`: `private var note` with `set(value)` starts with `new StringBuilder`).
    let private_setter_method =
        code::private_setter(property) || property.visibility == Visibility::Private;
    if nullability(&property.ty) == Some(NOT_NULL)
        && !private_setter_method
        && (descriptor.starts_with('L') || descriptor.starts_with('['))
    {
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Ldc(Constant::String(value_name)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    code.backing_field = Some(code::BackingField {
        local: setter.field,
        owner: class.to_owned(),
        name: property.name.clone(),
        descriptor: descriptor.to_owned(),
        is_static: code::is_object_class(class),
        companion_outer: companion_outer.map(str::to_owned),
    });
    let pushed = code::setter_body(&mut code, facades, &setter.body)?;
    let pushed = code::setter_body_value(&mut code, pushed);
    if pushed != "V" {
        return Err(format!(
            "{}: the custom setter's block does not return Unit",
            property.name
        ));
    }
    code::setter_end_line(&mut code, &setter.body, setter.expression);
    code.return_value("V");
    code.backing_field = None;
    let end = code.new_label();
    code.mark(end);
    let mut name = crate::code::setter_name(&property.name);
    if code::setter_module_mangled(property) {
        name = format!("{name}${}", facades.module_suffix());
    }
    let access = if code::private_setter(property) || property.visibility == Visibility::Private {
        op::ACC_PRIVATE | op::ACC_FINAL
    } else if setter_access_visibility(property) == Visibility::Protected {
        op::ACC_PROTECTED
            | if overrides(property) || property.modality == Modality::Open {
                0
            } else {
                op::ACC_FINAL
            }
    } else {
        op::ACC_PUBLIC
            | if overrides(property) || property.modality == Modality::Open {
                0
            } else {
                op::ACC_FINAL
            }
    };
    // The receiver's entry comes first, and then the value's: kotlinc writes an entry for the value even without
    // an annotation once the receiver has one (probe `pc`, `parameter 1:`).
    let mut invisible_parameter_annotations = receiver_annotations;
    if let Some(annotations) = match nullability(&property.ty) {
        Some(nullability)
            if !private_setter_method
                && (descriptor.starts_with('L') || descriptor.starts_with('[')) =>
        {
            Some(vec![annotation(nullability)])
        }
        _ => None,
    } {
        invisible_parameter_annotations.push(annotations);
    } else if !invisible_parameter_annotations.is_empty() {
        invisible_parameter_annotations.push(Vec::new());
    }
    // A private setter with a private receiver has no parameter annotations at all.
    if invisible_parameter_annotations.iter().all(Vec::is_empty) {
        invisible_parameter_annotations = Vec::new();
    }
    Ok(MethodNode {
        access,
        name,
        descriptor: format!("({}{descriptor})V", receiver_descriptor.unwrap_or_default()),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations,
        code: Some(code.finish(end)),
    })
}

pub(super) fn setter_method(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    descriptor: &str,
    facades: &Module<'_>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
    // The check of a non-null value has no line; the store is on the property's line (kotlinc,
    // measured on `jvm15g9f`).
    if nullability(&property.ty) == Some(NOT_NULL)
        && (descriptor.starts_with('L') || descriptor.starts_with('['))
    {
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Ldc(Constant::String("<set-?>".to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    code.line(line);
    // An object's backing field is static: its setter stores the value with no receiver.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/MoveCompanionObjectFieldsLowering.kt:RemapObjectFieldAccesses
    let object = code::is_object_class(class);
    if !object {
        code.insn(Insn::Var(op::ALOAD, 0));
    }
    code.load(descriptor, slot);
    code.insn(Insn::Field(
        if object { op::PUTSTATIC } else { op::PUTFIELD },
        class.to_owned(),
        property.name.clone(),
        descriptor.to_owned(),
    ));
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let mut setter = crate::code::setter_name(&property.name);
    if code::setter_module_mangled(property) {
        setter = format!("{setter}${}", facades.module_suffix());
    }
    MethodNode {
        // An `override` or `open` property's setter is not `final`, as its getter.
        // A `protected set` is a protected setter (kotlinc: `protected final setProt`).
        access: (if setter_access_visibility(property) == Visibility::Protected {
            op::ACC_PROTECTED
        } else {
            op::ACC_PUBLIC
        }) | if overrides(property) || property.modality == Modality::Open {
            0
        } else {
            op::ACC_FINAL
        },
        name: setter,
        descriptor: format!("({descriptor})V"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: match nullability(&property.ty) {
            Some(nullability) if descriptor.starts_with('L') || descriptor.starts_with('[') => {
                vec![vec![annotation(nullability)]]
            }
            _ => Vec::new(),
        },
        code: Some(code.finish(end)),
    }
}

/// The getter's descriptor for a property that overrides a property of a type parameter (`override val value:
/// Int` of `Map.Entry<String, Int>`, whose `V` is erased to `Object`): the getter returns the boxed type, and a
/// bridge returns `Object` (derived from kotlinc output, probe `15u42a6b3b`, `E.getValue()Integer` with
/// `getValue()Object` bridge; the same rule as `overrides_generic_primitive` for functions). The field keeps `own`.
pub(super) fn generic_getter_descriptor(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
    own: String,
) -> String {
    let overrides_generic = checked
        .property_overrides
        .iter()
        .any(|(own_property, overridden)| {
            own_property.name == property.name && matches!(overridden.ty, Type::Param { .. })
        });
    if overrides_generic && own.len() == 1 {
        crate::lambda::boxed(&own)
    } else {
        own
    }
}

/// The descriptor of a getter with no backing field that overrides a getter whose erasure is a reference
/// (`override val length get() = ...` of a `Long?` property): kotlinc keeps the overridden reference type,
/// so the getter returns the boxed value and no bridge is needed. Other getters keep `own`.
pub(super) fn overridden_getter_descriptor(
    checked: &CheckedClass<'_>,
    property: &kt_front::symbols::PropertySymbol<'_>,
    own: String,
) -> Result<String, String> {
    let Some((_, overridden)) = checked
        .property_overrides
        .iter()
        .find(|(own_property, _)| own_property.name == property.name)
    else {
        return Ok(own);
    };
    let erased = code::descriptor(&overridden.ty)?;
    if own.len() == 1 && erased.starts_with('L') {
        Ok(erased)
    } else {
        Ok(own)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn getter_method<'a>(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'a>,
    getter: &str,
    descriptor: &str,
    body: Option<&Expr<'a>>,
    getter_field: Option<kt_front::fir::LocalId>,
    locals: &[kt_front::fir::Local],
    companion_outer: Option<&str>,
    captured: Option<&Fields>,
    facades: &Module<'a>,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    // The field keeps the property's own type; the getter's may be the wrapper of a generic override.
    let field_descriptor = code::descriptor(&property.ty)?;
    // An extension property's getter takes its receiver as its first parameter, `$this$name`, checked for null unless
    // it is private, as the top-level getter is (derived from kotlinc output, probes `f1` to `f3`, row 15r44a5f).
    let receiver_descriptor = property
        .receiver
        .as_ref()
        .map(code::descriptor)
        .transpose()?;
    let mut parameter_annotations: Vec<Vec<_>> = Vec::new();
    if let (Some(receiver_ty), Some(receiver_desc)) = (&property.receiver, &receiver_descriptor) {
        let slot =
            code.anonymous_parameter(&format!("$this${}", property.name), receiver_desc, start);
        code.receiver = Some(slot);
        // A private getter has no nullability annotations (derived from kotlinc output, probe `f3`).
        let private = property.visibility == kt_front::symbols::Visibility::Private;
        if !private {
            parameter_annotations.push(
                nullability(receiver_ty)
                    .map(annotation)
                    .into_iter()
                    .collect::<Vec<_>>(),
            );
        }
        if !private && nullability(receiver_ty) == Some(NOT_NULL) {
            code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            code.insn(Insn::Ldc(Constant::String("<this>".to_owned())));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    // A getter of an anonymous object reads the values it captures through its fields, as a method does.
    if let Some(fields) = captured {
        code.captured_fields = fields.captured.clone();
        code.captured_types = fields.captured_types.clone();
        code.anonymous_class = fields.anonymous_class;
        code.receiver_fields = fields.receivers.clone();
        code.outer_field = fields.outer.clone();
        code.outer_chain = fields.outer_chain.clone();
    }
    // A getter's inline lambdas are methods named `_get_<name>_$lambda$n` of the class, and its markers
    // are named after the property (derived from kotlinc output, fixture `getlambda15r19o`).
    code.owner = class.to_owned();
    code.function_name = format!("_get_{}_", property.name);
    code.accessor_marker = Some(property.name.clone());
    match body {
        // A getter whose block has its own statements is a function body: its `return` returns from the
        // getter, and it has no value of its own on the stack (fixture `getmulti15r19l`). Its `field` is
        // the member's backing field, as for an expression getter.
        Some(Expr::Block { statements, .. }) => {
            code.set_names(locals);
            code.function_descriptor = format!("(){descriptor}");
            code.backing_field = getter_field.map(|local| code::BackingField {
                local,
                owner: class.to_owned(),
                name: property.name.clone(),
                descriptor: field_descriptor.clone(),
                is_static: code::is_object_class(class),
                companion_outer: companion_outer.map(str::to_owned),
            });
            let lowered = code::block_statements(&mut code, facades, statements);
            code.backing_field = None;
            lowered?;
        }
        // A getter written as `get() = expr` returns the expression. Its `field` is the member's backing
        // field, static in an object (fixture `getblock15r19k`).
        Some(expr) => {
            // A getter's body is on the line of its expression or `return` (kotlinc, fixture `getblock15r19k`).
            // Its locals are named as a block getter's are: an inlined lambda's `it` is in the table
            // (kotlinc `47 8 6 it LItem;` in `Bundle.getCents`, `sumOf { it.cents }`; derived from kotlinc output, row 15u41k3).
            code.set_names(locals);
            code.line(expr.line());
            code.backing_field = getter_field.map(|local| code::BackingField {
                local,
                owner: class.to_owned(),
                name: property.name.clone(),
                descriptor: field_descriptor.clone(),
                is_static: code::is_object_class(class),
                companion_outer: companion_outer.map(str::to_owned),
            });
            let mut pushed = code::expression(&mut code, facades, expr)?;
            code.backing_field = None;
            // A primitive value returned from a getter whose descriptor is the boxed type (an override of
            // a `Long?` getter) is boxed, as kotlinc does.
            if pushed.len() == 1
                && descriptor.starts_with('L')
                && crate::lambda::boxed(&pushed) == descriptor
            {
                pushed = crate::lambda::box_value(&mut code, &pushed);
            }
            if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L')) {
                return Err(format!(
                    "{}: the getter does not have the type of the property",
                    property.name
                ));
            }
            // A reference value of an erased type parameter is cast to the getter's return, as a function body's
            // return is (`get() = this.sorted()[0]` of `T : Comparable<T>`: `List.get; checkcast Comparable; areturn`,
            // derived from kotlinc output, probe `pn`, row 15u37l2m).
            if pushed != descriptor && pushed.starts_with('L') && descriptor.starts_with('L') {
                code::checkcast_parameter(&mut code, expr, &pushed, &property.ty)?;
            }
            code::closing_line_of(&mut code, expr);
            code.return_value(descriptor);
        }
        None => {
            code.line(line);
            if code::is_object_class(class) {
                code.insn(Insn::Field(
                    op::GETSTATIC,
                    class.to_owned(),
                    property.name.clone(),
                    field_descriptor.clone(),
                ));
            } else {
                code.insn(Insn::Var(op::ALOAD, 0));
                code.insn(Insn::Field(
                    op::GETFIELD,
                    class.to_owned(),
                    property.name.clone(),
                    field_descriptor.clone(),
                ));
            }
            // A getter of a generic override returns the wrapper of its field's primitive (`generic_getter_descriptor`).
            if field_descriptor != descriptor {
                crate::lambda::box_value(&mut code, &field_descriptor);
            }
            // A `lateinit` getter checks its field for null (fixture `lateinit15r19m`).
            if property.is_lateinit {
                code::lateinit_getter_return(&mut code, &property.name, descriptor);
            } else {
                code.return_value(descriptor);
            }
        }
    }
    let end = code.new_label();
    code.mark(end);
    // A non-null value boxed for a reference getter (an override of a `Long?` getter) is `NotNull`.
    // A private getter has none (derived from kotlinc output, probe `f3`: `private final String getPlain()`).
    let return_annotation = if property.visibility == kt_front::symbols::Visibility::Private {
        None
    } else {
        nullability(&property.ty).or_else(|| {
            (descriptor.starts_with('L') && !code::is_nullable(&property.ty))
                .then_some("Lorg/jetbrains/annotations/NotNull;")
        })
    };
    let return_annotations = return_annotation.map(annotation).into_iter().collect();
    Ok(MethodNode {
        access: getter_access(property),
        name: getter.to_owned(),
        descriptor: format!(
            "({}){descriptor}",
            receiver_descriptor.as_deref().unwrap_or("")
        ),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: return_annotations,
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: parameter_annotations,
        code: Some(code.finish(end)),
    })
}

/// `public final T getName() { return this.name$delegate.getValue(); }`: the delegate is kept in a
/// temporary while its `getValue` is called, and the result is cast to the property's type.
/// The value of a delegate on the stack, which a getter returns: the delegate is kept in a temporary
/// while its `getValue` is called, the result is cast to the property's type, and the return is on
/// the line of the property.
pub(crate) fn delegate_value(
    code: &mut Code<'_>,
    line: u32,
    descriptor: &str,
    platform: Option<&str>,
) {
    let slot = code.temporary(LAZY);
    code.store(LAZY, slot);
    code.load(LAZY, slot);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/Lazy".to_owned(),
        "getValue".to_owned(),
        format!("(){OBJECT_DESCRIPTOR}"),
        true,
    ));
    // A `lazy` whose initializer is a platform value (a Java call's result) is checked where its
    // getter returns it, under the text of `getValue(...)`, as kotlinc checks it.
    let checked = platform.filter(|_| descriptor.starts_with('L'));
    if let Some(text) = checked {
        // The line of the getter is on the check, which kotlinc's line table starts there.
        code.line_again(line);
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text.to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    if let Some(internal) = descriptor
        .strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .filter(|internal| *internal != "java/lang/Object")
    {
        code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
    } else if !descriptor.starts_with('L') {
        // A primitive value is unboxed from its wrapper, which the delegate returns.
        crate::lambda::unbox_result(code, descriptor).expect("a primitive descriptor is unboxed");
    }
    if checked.is_none() {
        code.line_again(line);
    }
    code.return_value(descriptor);
}

/// `T getName()` of a companion's delegated property: the delegate is read from the outer class's
/// `access$getName$delegate$cp` accessor, which the outer class holds. A public getter is `final` and
/// annotated with its result's nullability; a private one has no annotation.
#[allow(clippy::too_many_arguments)]
pub(super) fn companion_delegated_getter(
    companion: &str,
    outer: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter: &str,
    descriptor: &str,
    public: bool,
    in_interface: bool,
    facades: &Module<'_>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(companion, start);
    code.line(line);
    if in_interface {
        // In an interface's companion the `Lazy` field is the companion's own `getstatic` (no accessor).
        code.insn(Insn::Field(
            op::GETSTATIC,
            companion.to_owned(),
            format!("{}$delegate", property.name),
            LAZY.to_owned(),
        ));
    } else {
        // The outer class's accessor of its delegate field is requested here, when the getter is lowered, so it
        // follows the members the companion asked for before (kotlinc's `SyntheticAccessorLowering`).
        facades.request_member_at(
            outer,
            crate::access::Synthetic::CompanionField {
                field: format!("{}$delegate", property.name),
                descriptor: LAZY.to_owned(),
            },
            line,
            false,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer.to_owned(),
            format!("access$get{}$delegate$cp", capitalize_name(&property.name)),
            format!("(){LAZY}"),
            false,
        ));
    }
    delegate_value(&mut code, line, descriptor, None);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: if public {
            op::ACC_PUBLIC | op::ACC_FINAL
        } else {
            op::ACC_PRIVATE | op::ACC_FINAL
        },
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        // A private getter has no `NotNull` annotation, as kotlinc leaves it out.
        invisible_annotations: if public {
            nullability(&property.ty)
                .map(annotation)
                .into_iter()
                .collect()
        } else {
            Vec::new()
        },
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}

/// Pushes a companion's `ReadWriteProperty` delegate field: in an interface's companion the field is the companion's
/// own `getstatic` (derived from kotlinc output, probe `ifacecompdeleg15r44a1a2c6`), otherwise the outer class's
/// `access$getY$delegate$cp()` accessor, which is requested here (kotlinc's `SyntheticAccessorLowering`).
pub(super) fn push_delegate_field(
    code: &mut Code<'_>,
    companion: &str,
    outer: &str,
    property: &kt_front::symbols::PropertySymbol<'_>,
    in_interface: bool,
    facades: &Module<'_>,
    line: u32,
) {
    if in_interface {
        code.insn(Insn::Field(
            op::GETSTATIC,
            companion.to_owned(),
            format!("{}$delegate", property.name),
            READ_WRITE_PROPERTY.to_owned(),
        ));
        return;
    }
    facades.request_member_at(
        outer,
        crate::access::Synthetic::CompanionField {
            field: format!("{}$delegate", property.name),
            descriptor: READ_WRITE_PROPERTY.to_owned(),
        },
        line,
        false,
    );
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        outer.to_owned(),
        format!("access$get{}$delegate$cp", capitalize_name(&property.name)),
        format!("(){READ_WRITE_PROPERTY}"),
        false,
    ));
}

/// `int getY()` of a companion's `Delegates.observable` property: the outer class's `access$getY$delegate$cp()`
/// gives the `ReadWriteProperty`, then `getValue(this, $$delegatedProperties[index])` through the interface and
/// `checkcast Number; intValue`. Derived from kotlinc output (probe `compdeleg15r44a1a2c2`).
#[allow(clippy::too_many_arguments)]
pub(super) fn companion_interface_getter(
    companion: &str,
    outer: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    getter: &str,
    descriptor: &str,
    index: usize,
    in_interface: bool,
    facades: &Module<'_>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(companion, start);
    code.line(line);
    push_delegate_field(
        &mut code,
        companion,
        outer,
        property,
        in_interface,
        facades,
        line,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETSTATIC,
        companion.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/properties/ReadWriteProperty".to_owned(),
        "getValue".to_owned(),
        "(Ljava/lang/Object;Lkotlin/reflect/KProperty;)Ljava/lang/Object;".to_owned(),
        true,
    ));
    crate::lambda::unbox_result(&mut code, descriptor).expect("an `Int` delegate value is unboxed");
    code.return_value(descriptor);
    let end = code.new_label();
    code.mark(end);
    // A `private` property's getter is `private final` with no `NotNull` annotation (derived from kotlinc output,
    // probe `comppriv15r44a1a2c9`, as `companion_delegated_getter`).
    let private = property.visibility == kt_front::symbols::Visibility::Private;
    MethodNode {
        access: if private {
            op::ACC_PRIVATE | op::ACC_FINAL
        } else {
            op::ACC_PUBLIC | op::ACC_FINAL
        },
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: if private {
            Vec::new()
        } else {
            nullability(&property.ty)
                .map(annotation)
                .into_iter()
                .collect()
        },
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    }
}

/// `void setY(int)` of a companion's `Delegates.observable` property: `access$getY$delegate$cp().setValue(this,
/// $$delegatedProperties[index], Integer.valueOf(value))`. Derived from kotlinc output (probe `compdeleg15r44a1a2c2`).
#[allow(clippy::too_many_arguments)]
pub(super) fn companion_interface_setter(
    companion: &str,
    outer: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'_>,
    descriptor: &str,
    index: usize,
    in_interface: bool,
    facades: &Module<'_>,
) -> MethodNode {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(companion, start);
    let slot = code.anonymous_parameter("<set-?>", descriptor, start);
    // The null check of a non-null reference value has no line (as in `delegated_interface_setter`).
    if nullability(&property.ty) == Some(NOT_NULL)
        && (descriptor.starts_with('L') || descriptor.starts_with('['))
    {
        code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        code.insn(Insn::Ldc(Constant::String("<set-?>".to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    code.line(line);
    push_delegate_field(
        &mut code,
        companion,
        outer,
        property,
        in_interface,
        facades,
        line,
    );
    code.insn(Insn::Var(op::ALOAD, 0));
    code.insn(Insn::Field(
        op::GETSTATIC,
        companion.to_owned(),
        DELEGATED_PROPERTIES.to_owned(),
        DELEGATED_PROPERTIES_DESC.to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    code.load(descriptor, slot);
    crate::lambda::box_value(&mut code, descriptor);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/properties/ReadWriteProperty".to_owned(),
        "setValue".to_owned(),
        "(Ljava/lang/Object;Lkotlin/reflect/KProperty;Ljava/lang/Object;)V".to_owned(),
        true,
    ));
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    MethodNode {
        access: if property.visibility == kt_front::symbols::Visibility::Private {
            op::ACC_PRIVATE | op::ACC_FINAL
        } else {
            op::ACC_PUBLIC | op::ACC_FINAL
        },
        name: crate::code::setter_name(&property.name),
        descriptor: format!("({descriptor})V"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: match nullability(&property.ty) {
            Some(nullability) if descriptor.starts_with('L') || descriptor.starts_with('[') => {
                vec![vec![annotation(nullability)]]
            }
            _ => Vec::new(),
        },
        code: Some(code.finish(end)),
    }
}

/// The getter of a delegated property of a class: it reads the delegate field.
pub(super) fn delegated_getter<'a>(
    class: &str,
    line: u32,
    property: &kt_front::symbols::PropertySymbol<'a>,
    getter: &str,
    descriptor: &str,
    platform: Option<&str>,
    object: bool,
) -> Result<MethodNode, String> {
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    code.this_local(class, start);
    code.line(line);
    // An object's delegate field is static, so its getter reads it without `this` (derived from kotlinc output).
    // A private `lazy` getter has no nullability annotation (fixture `privdeleg15r44a1a6b`: `private final getIndex()`).
    if object {
        code.insn(Insn::Field(
            op::GETSTATIC,
            class.to_owned(),
            format!("{}$delegate", property.name),
            LAZY.to_owned(),
        ));
    } else {
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            format!("{}$delegate", property.name),
            LAZY.to_owned(),
        ));
    }
    delegate_value(&mut code, line, descriptor, platform);
    let end = code.new_label();
    code.mark(end);
    Ok(MethodNode {
        access: getter_access(property),
        name: getter.to_owned(),
        descriptor: format!("(){descriptor}"),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: if property.visibility == Visibility::Private {
            Vec::new()
        } else {
            nullability(&property.ty)
                .map(annotation)
                .into_iter()
                .collect()
        },
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(code.finish(end)),
    })
}

/// Whether a property is an `override`, which is open, and whose getter is not final.
pub(crate) fn overrides(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property
        .declaration
        .is_some_and(|declaration| declaration.modifiers.has("override"))
        || property
            .constructor_parameter
            .is_some_and(|parameter| parameter.modifiers.has("override"))
}

/// The visibility of a setter: its own `private` or `protected` modifier, else the property's visibility
/// (a `protected open var` has a `protected` setter; an `override` inherits it, as its getter does).
/// Derived from kotlinc output: `b08` (`Counter.setStep`, `DoubleCounter.setStep`).
pub(super) fn setter_access_visibility(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Visibility {
    code::setter_visibility(property).unwrap_or(property.visibility)
}

/// The visibility bit of an abstract property's accessors: `protected` for a `protected` property, else
/// `public` (derived from kotlinc output, probe `p2`: `protected abstract String getAb()`).
pub(super) fn abstract_accessor_visibility(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> i32 {
    if property.visibility == Visibility::Protected {
        op::ACC_PROTECTED
    } else {
        op::ACC_PUBLIC
    }
}

/// The access of a getter: visibility matches the property (`protected` -> `ACC_PROTECTED`), and
/// an `override` or `open` getter is not `final`.
pub(super) fn getter_access(property: &kt_front::symbols::PropertySymbol<'_>) -> i32 {
    let vis = match property.visibility {
        Visibility::Protected => op::ACC_PROTECTED,
        Visibility::Private => op::ACC_PRIVATE,
        _ => op::ACC_PUBLIC,
    };
    if overrides(property) || property.modality == Modality::Open {
        vis
    } else {
        vis | op::ACC_FINAL
    }
}

/// The delegate of a property written as `by expr`, from the checked initializers.
/// The line of a property's accessors: its declaration, or its constructor parameter, or else the
/// line of the class.
/// The index of a property among the class body's members (`CheckedProperty.order`), or `None` for a
/// property that is not in the body (a constructor's).
pub(crate) fn property_order(checked: &CheckedClass<'_>, name: &str) -> Option<u32> {
    checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == name)
        .map(|initialized| initialized.order)
}

/// The sort key of a member written by kotlinc: its line, then its index among the class body's members
/// (`0` for a member that is not in the body), so the members of one line keep their declaration order.
pub(crate) fn member_key(line: u32, order: Option<u32>) -> (u32, u32) {
    (line, order.map_or(0, |order| order + 1))
}

pub(super) fn property_line(
    property: &kt_front::symbols::PropertySymbol<'_>,
    checked: &CheckedClass<'_>,
) -> u32 {
    property
        .constructor_parameter
        .map(|parameter| parameter.line)
        .or_else(|| property.declaration.map(|declaration| declaration.line))
        .unwrap_or(checked.line)
}

/// The text of the platform check of a `lazy` delegate whose initializer is a flexible (Java) value.
pub(super) fn lazy_platform_text(delegate: &Expr<'_>) -> Option<String> {
    let Expr::Call { args, .. } = delegate else {
        return None;
    };
    args.iter().find_map(|argument| match argument {
        kt_front::fir::Argument::Value(Expr::Lambda(lambda))
            if matches!(lambda.body.ty(), Type::Flexible(..)) =>
        {
            Some("getValue(...)".to_owned())
        }
        _ => None,
    })
}

/// Whether a property overrides a property of a class of the standard library (`kotlin.*`), whose
/// metadata marks its return value as must-use.
pub(super) fn overrides_stdlib_property(checked: &CheckedClass<'_>, name: &str) -> bool {
    checked
        .property_overrides
        .iter()
        .find(|(own, _)| own.name == name)
        .is_some_and(|(_, overridden)| {
            !matches!(
                overridden.origin,
                kt_front::symbols::Origin::Source { .. } | kt_front::symbols::Origin::Java
            ) && matches!(&overridden.owner, kt_front::symbols::Owner::Class(class)
                    if class.package == "kotlin" || class.package.starts_with("kotlin."))
        })
}

pub(super) fn delegate_of<'c, 'a>(
    checked: &'c CheckedClass<'a>,
    name: &str,
) -> Option<&'c Expr<'a>> {
    checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == name)
        .and_then(|initialized| initialized.delegate.as_ref())
}

/// The descriptor of the field that holds a delegate: a `Lazy` for `lazy`, else the delegate's own
/// class (a user class whose member `getValue` and `setValue` the checker resolved).
pub(super) fn delegate_descriptor(name: &str, delegate: &Expr<'_>) -> Result<String, String> {
    // A delegate that is a property of the class (`by data`) has no field of its own: it is read through
    // the property's field (`member_holder`, `delegate_field_descriptor`). Any other property is refused.
    if matches!(delegate, Expr::GetProperty { .. }) {
        return Err(format!(
            "{name}: a delegate that is a property of another class, or a property with a custom getter or a `Lazy` type, is not lowered yet (row 15r44a1a3a)"
        ));
    }
    holder_descriptor(name, delegate)
}

/// The member property a class member's `by` expression reads (`by data`, a property of the same class): its name,
/// when it is a plain property of the class, with a backing field, no custom getter, no delegate, no receiver and
/// not `const`, and not a `Lazy` (`delegated_getter` holds those). `None` for any other delegate.
/// Derived from kotlinc output (probes `m1`, `m2`): the delegate is the property's own field, so no `name$delegate`
/// field is written, the constructor reads the property and pops it, and a `private static getX$delegate(C)` returns it
/// (row 15r44a1a3a).
pub(super) fn member_holder(
    initializers: &[kt_front::check::CheckedProperty<'_>],
    delegate: &Expr<'_>,
) -> Option<String> {
    let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(target),
        dispatch: Some(_),
        extension: None,
        ..
    } = delegate
    else {
        return None;
    };
    // A constructor parameter's property has no initializer entry: it is plain, with its own declaration checked.
    let declared = initializers
        .iter()
        .find(|candidate| candidate.symbol.name == target.name);
    let plain = target.receiver.is_none()
        && !code::has_custom_getter(target)
        && !code::is_const_property(target)
        && target.modality != Modality::Abstract
        && declared
            .is_none_or(|candidate| candidate.getter.is_none() && candidate.delegate.is_none())
        && !matches!(delegate.ty().class_id(), Some(id) if id.internal_name() == "kotlin/Lazy");
    plain.then(|| target.name.clone())
}

/// The descriptor of a class member's delegate read through a property's field (`member_holder`): the type of the
/// property, as `holder_descriptor` maps it.
pub(super) fn delegate_field_descriptor(
    initializers: &[kt_front::check::CheckedProperty<'_>],
    name: &str,
    delegate: &Expr<'_>,
) -> Result<String, String> {
    if member_holder(initializers, delegate).is_some() {
        holder_descriptor(name, delegate)
    } else {
        delegate_descriptor(name, delegate)
    }
}

/// The member property a class property's delegate is read through (`member_holder` of its `by` expression), by name.
pub(super) fn holder_of(checked: &CheckedClass<'_>, name: &str) -> Option<String> {
    delegate_of(checked, name)
        .and_then(|delegate| member_holder(&checked.property_initializers, delegate))
}

/// The field a property's delegate is read from: the holder property's field (`holder_of`), else the property's own
/// `name$delegate`.
pub(super) fn delegate_read_field(checked: &CheckedClass<'_>, name: &str) -> String {
    holder_of(checked, name).unwrap_or_else(|| format!("{name}$delegate"))
}

/// The field descriptor of a delegate's type (`Map` as `java.util.Map`, a user class by its name).
fn holder_descriptor(name: &str, delegate: &Expr<'_>) -> Result<String, String> {
    match delegate.ty() {
        Type::Class { id, .. } if id.internal_name() == "kotlin/Lazy" => Ok(LAZY.to_owned()),
        // A `Map` or `MutableMap` delegate is held as `java.util.Map` (its erasure).
        Type::Class { id, .. }
            if matches!(
                id.internal_name().as_str(),
                "kotlin/collections/Map" | "kotlin/collections/MutableMap"
            ) =>
        {
            Ok("Ljava/util/Map;".to_owned())
        }
        Type::Class { id, .. } => Ok(format!("L{};", id.internal_name())),
        _ => Err(format!(
            "{name}: delegates other than `lazy` are not lowered yet (row 15r44a1a)"
        )),
    }
}

/// Whether a companion of a class mixes user-class delegates with `Delegates.observable` or `vetoable` ones (and
/// `lazy`, which `companion_user_delegates_lowered` accepts). Each `observable` keeps its own `ReadWriteProperty`
/// field, as `companion_statics` makes it. Derived from kotlinc output (probe `s15r44a1a5a4`, sweep).
pub(super) fn companion_mixed_delegates_lowered(checked: &CheckedClass<'_>) -> bool {
    let mut user = false;
    let mut observable = false;
    for initialized in &checked.property_initializers {
        let Some(delegate) = initialized.delegate.as_ref() else {
            continue;
        };
        if code::private_setter(&initialized.symbol)
            || initialized.getter.is_some()
            || initialized.setter.is_some()
        {
            return false;
        }
        match initialized.delegate_accessors.as_ref() {
            None if matches!(
                delegate,
                Expr::Call { function, .. } if function.name == "lazy"
            ) => {}
            Some(accessors) if accessors.interface => {
                if !crate::class::is_observable_or_not_null_call(delegate)
                    || initialized.symbol.visibility == Visibility::Private
                {
                    return false;
                }
                observable = true;
            }
            Some(accessors) if !accessors.map => user = true,
            _ => return false,
        }
    }
    user && observable
}

/// Whether the delegated properties of a companion all use a user class's `getValue` and `setValue`
/// (`val q: String by Named()`), and the companion has at least one: a public property with no custom accessor, no
/// `private set`, not a `Map` delegate, and no `lazy` or `Delegates` property beside it; a `private` one is lowered
/// too (row 15r44a1a5a1). Derived from kotlinc output
/// (probes `ifacecompuser15r44a1a2c6c` for an interface's companion, `m2` and `compuser15r44a1a5a` for a class's).
pub(super) fn companion_user_delegates_lowered(checked: &CheckedClass<'_>) -> bool {
    let mut any = false;
    for initialized in &checked.property_initializers {
        if initialized.delegate.is_none() {
            continue;
        }
        let Some(accessors) = initialized.delegate_accessors.as_ref() else {
            // A `lazy` property beside the user delegates is a field of `Lazy` in the outer class (row 15r44a1a5a4).
            if matches!(
                initialized.delegate.as_ref(),
                Some(Expr::Call { function, .. }) if function.name == "lazy"
            ) {
                continue;
            }
            return false;
        };
        any = true;
        if accessors.interface
            || (accessors.map && initialized.symbol.visibility == Visibility::Private)
            || code::setter_visibility(&initialized.symbol)
                .is_some_and(|visibility| visibility != Visibility::Private)
            || initialized.getter.is_some()
            || initialized.setter.is_some()
        {
            return false;
        }
    }
    any
}

/// The boxed type of a descriptor as a generic type argument (`I` is `Ljava/lang/Integer;`, a reference
/// is itself). Derived from kotlinc output (probes `compdeleg15r44a1a2c4`, `c4` variants).
pub(super) fn boxed_signature(descriptor: &str) -> String {
    match descriptor {
        "I" => "Ljava/lang/Integer;".to_owned(),
        "J" => "Ljava/lang/Long;".to_owned(),
        "D" => "Ljava/lang/Double;".to_owned(),
        "F" => "Ljava/lang/Float;".to_owned(),
        "Z" => "Ljava/lang/Boolean;".to_owned(),
        "C" => "Ljava/lang/Character;".to_owned(),
        "B" => "Ljava/lang/Byte;".to_owned(),
        "S" => "Ljava/lang/Short;".to_owned(),
        _ => descriptor.to_owned(),
    }
}

/// The member operators of a property whose delegate is a user class's (not `lazy`), as the checker
/// resolved them.
pub(super) fn user_delegate<'c, 'a>(
    checked: &'c CheckedClass<'a>,
    name: &str,
) -> Option<&'c kt_front::check::DelegateAccessors<'a>> {
    checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == name)
        .and_then(|initialized| initialized.delegate_accessors.as_ref())
}

/// The index of a property in `$$delegatedProperties`: the user-delegated properties in declaration
/// order (a `lazy` delegate is not in the array; derived from kotlinc output, `Holder` in
/// `delegprop15r44a1a`: `n` is `[2]` with `lz` between).
pub(super) fn user_delegate_index(checked: &CheckedClass<'_>, name: &str) -> usize {
    // The index is counted by the front end in source order, among the members' locals too (row 15u35a2bb).
    checked
        .property_initializers
        .iter()
        .find(|initialized| initialized.symbol.name == name)
        .map_or(0, |initialized| initialized.delegate_index)
}

/// The JVM descriptors of a user delegate's `getValue` and `setValue`. The first parameter is the `thisRef`, any
/// class type (`Any?`, or the owner's supertype such as `Holder`; no cast, the owner is passed). The second is the
/// `KProperty`, or `Object` (whatever its declared type). A `getValue` of a generic `T` returns `Object`, and the
/// getter casts it to the property's type (`checkcast`, or for an `Int`, `checkcast Number; intValue`); a
/// `getValue` returning a primitive subtype (`Int` for an `Any` property) is boxed (`Integer.valueOf`). A `setValue`
/// of a generic `T` takes `Object`, and an `Int` value is boxed (`Integer.valueOf`), and a `Number` parameter gets
/// `checkcast Number` after it. Derived from kotlinc output (`Upper.getValue:(Ljava/lang/Object;Lkotlin/reflect/
/// KProperty;)Ljava/lang/String;`; probe `d1`: `MapDelegate.getValue:(Ljava/lang/Object;Ljava/lang/Object;)
/// Ljava/lang/Object;`, `checkcast Number; intValue` for `Int`, `Integer.valueOf` before `setValue`; probes `g2`,
/// `v1`, `v8`, `v9`). Anything else is refused.
pub(crate) fn accessor_descriptors(
    accessors: &kt_front::check::DelegateAccessors<'_>,
    name: &str,
    descriptor: &str,
) -> Result<(String, Option<String>), String> {
    let refuse = format!(
        "{name}: a delegate whose accessors do not take (Any?, KProperty<*>) and the property's type is not lowered yet (row 15r44a1a7)"
    );
    let head = ["Ljava/lang/Object;", "Lkotlin/reflect/KProperty;"];
    let parameters = |function: &FunctionSymbol<'_>| -> Result<Vec<String>, String> {
        function
            .params
            .iter()
            .map(|parameter| code::descriptor(&parameter.ty))
            .collect()
    };
    let Some(get_function) = &accessors.get else {
        return Err(refuse);
    };
    let get = parameters(get_function)?;
    if get.len() != 2 || !get[0].starts_with('L') || (get[1] != head[0] && get[1] != head[1]) {
        return Err(refuse);
    }
    let returned = code::descriptor(&get_function.return_type)?;
    let generic_result = returned == OBJECT_DESCRIPTOR && descriptor != OBJECT_DESCRIPTOR;
    let castable =
        descriptor == "I" || (descriptor.starts_with('L') && descriptor != OBJECT_DESCRIPTOR);
    // A primitive result of `getValue` is boxed for an `Object` or its wrapper property (probe `v1`, `v8`).
    let boxed_result = crate::lambda::is_primitive_descriptor(&returned)
        && (descriptor == OBJECT_DESCRIPTOR || descriptor == boxed_signature(&returned));
    if returned != descriptor && !(generic_result && castable) && !boxed_result {
        return Err(refuse);
    }
    let set = match &accessors.set {
        Some(set) => {
            let parameters = parameters(set)?;
            // An `Int` value is passed to a `Number` parameter boxed and cast (probe `v9`).
            let value_ok = parameters[2] == descriptor
                || parameters[2] == OBJECT_DESCRIPTOR
                || (descriptor == "I" && parameters[2] == "Ljava/lang/Number;");
            if parameters.len() != 3
                || !parameters[0].starts_with('L')
                || (parameters[1] != head[0] && parameters[1] != head[1])
                || !value_ok
            {
                return Err(refuse);
            }
            Some(format!(
                "({}{}{})V",
                parameters[0], parameters[1], parameters[2]
            ))
        }
        None => None,
    };
    Ok((format!("({}{}){returned}", get[0], get[1]), set))
}

/// The owner of a delegate's field descriptor (`LUpper;` is `Upper`).
pub(crate) fn delegate_owner(descriptor: &str) -> String {
    descriptor[1..descriptor.len() - 1].to_owned()
}

/// Loads a property's delegate: `this.x$delegate` for a class, the static `x$delegate` of an object
/// (kotlinc, fixture `delegprop15r44a1a5`: `getstatic`, then the `this` of the call).
pub(super) fn load_delegate(
    code: &mut Code,
    class: &str,
    field: &str,
    delegate: &str,
    object: bool,
) {
    if object {
        code.insn(Insn::Field(
            op::GETSTATIC,
            class.to_owned(),
            field.to_owned(),
            delegate.to_owned(),
        ));
    } else {
        code.insn(Insn::Var(op::ALOAD, 0));
        code.insn(Insn::Field(
            op::GETFIELD,
            class.to_owned(),
            field.to_owned(),
            delegate.to_owned(),
        ));
    }
}

/// Loads a companion's user-class delegate in the companion's `getValue` or `setValue`: the outer class's static
/// `access$getX$delegate$cp()` accessor (a companion of a class; kotlinc's `SyntheticAccessorLowering`), or the field
/// of `load_delegate` when there is no outer class (a companion of an interface). Derived from kotlinc output (probe
/// `m2`, `Comp$Companion.getY`: `invokestatic Comp.access$getY$delegate$cp:()LCounter;`).
pub(super) fn load_user_delegate(
    code: &mut Code,
    class: &str,
    outer: Option<&str>,
    name: &str,
    field: &str,
    delegate: &str,
    object: bool,
) {
    match outer {
        Some(outer) => code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer.to_owned(),
            format!("access$get{}$delegate$cp", capitalize_name(name)),
            format!("(){delegate}"),
            false,
        )),
        None => load_delegate(code, class, field, delegate, object),
    }
}
