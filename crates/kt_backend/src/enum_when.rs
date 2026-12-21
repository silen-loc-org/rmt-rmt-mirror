//! `when` over an enum, as kotlinc compiles it: each entry that a `when` names is numbered in a
//! synthetic `int[]` (`$EnumSwitchMapping$N` of `<Owner>$WhenMappings`), which `<clinit>` fills with
//! the number of each entry's ordinal, one guarded by `NoSuchFieldError`; the `when` switches on the
//! mapped ordinal of its subject.

use kt_asm::opcodes as op;
use kt_asm::tree::{ClassNode, FieldNode, Insn, MethodNode, TryCatchNode};
use kt_front::fir::{EqualityOperator, Expr, LocalId, Statement, WhenBranch};
use kt_front::types::Type;

use crate::code::{self, Code};
use crate::module::Module;

/// Numbers the enum `when`s nested in the branches of an enum `when` before that `when`, as kotlinc's
/// lowering does (post-order: the inner `when` is lowered first). Derived from kotlinc output (fixture
/// `enumnest15u41jd`): `Input`, the inner `when`'s enum, is `$EnumSwitchMapping$0` and `Gate`, the outer
/// one, is `$EnumSwitchMapping$1`. Reaches the `when`s in blocks, `if`s, `try`s and nested `when`s; other
/// expressions are not searched.
pub fn number_nested(facades: &Module<'_>, owner: &str, branches: &[WhenBranch<'_>]) {
    for branch in branches {
        number_in(facades, owner, &branch.body);
    }
}

fn number_in(facades: &Module<'_>, owner: &str, expr: &Expr<'_>) {
    match expr {
        Expr::Block { statements, .. } => {
            for statement in statements {
                match statement {
                    Statement::Expr(value) => number_in(facades, owner, value),
                    Statement::Local {
                        value: Some(value), ..
                    } => number_in(facades, owner, value),
                    _ => {}
                }
            }
        }
        Expr::If {
            then, otherwise, ..
        } => {
            number_in(facades, owner, then);
            if let Some(otherwise) = otherwise {
                number_in(facades, owner, otherwise);
            }
        }
        Expr::Try {
            body,
            catches,
            finally,
            ..
        } => {
            number_in(facades, owner, body);
            for catch in catches {
                number_in(facades, owner, &catch.body);
            }
            if let Some(finally) = finally {
                number_in(facades, owner, finally);
            }
        }
        Expr::When {
            subject: Some((temporary, value)),
            branches,
            ..
        } => {
            number_nested(facades, owner, branches);
            if let Some(enum_class) = nested_enum(facades, *temporary, value, branches) {
                for branch in branches {
                    for condition in &branch.conditions {
                        if let Some((class, entry)) = entry_condition(condition, *temporary)
                            && class == enum_class
                        {
                            facades.enum_switch(owner, &class, &entry);
                        }
                    }
                }
                facades.enum_field(owner, &enum_class);
            }
        }
        _ => {}
    }
}

/// The enum class of a `when` over an enum subject, as `enum_when`'s caller finds it.
fn nested_enum(
    facades: &Module<'_>,
    temporary: LocalId,
    value: &Expr<'_>,
    branches: &[WhenBranch<'_>],
) -> Option<String> {
    let entry_class = branches
        .iter()
        .flat_map(|branch| branch.conditions.iter())
        .find_map(|condition| entry_condition(condition, temporary))
        .map(|(class, _)| class);
    if entry_class.is_some() {
        return entry_class;
    }
    let has_null = branches
        .iter()
        .flat_map(|branch| branch.conditions.iter())
        .any(|condition| null_condition(condition, temporary));
    match value.ty() {
        Type::Class { id, .. }
            if has_null
                && code::is_nullable(&value.ty())
                && facades.is_enum(&id.internal_name()) =>
        {
            Some(id.internal_name())
        }
        _ => None,
    }
}

/// The mappings of one owner class (a file facade): its enum classes, each with its entries in the
/// order the `when`s name them.
#[derive(Clone, Default)]
pub struct OwnerMappings {
    pub owner: String,
    pub enums: Vec<(String, Vec<String>)>,
}

/// The mapping class of an owner: `<Owner>$WhenMappings`.
pub fn mapping_class_name(owner: &str) -> String {
    format!("{owner}$WhenMappings")
}

/// The number of an entry of an enum class in the owner's mappings, and the field that holds its
/// array. Numbers are assigned in the order the entries are first named.
pub fn switch_value(
    mappings: &mut Vec<OwnerMappings>,
    owner: &str,
    enum_class: &str,
    entry: &str,
) -> (String, i32) {
    let (position, enum_index) = enum_position(mappings, owner, enum_class);
    let entries = &mut mappings[position].enums[enum_index].1;
    let value = match entries.iter().position(|e| e == entry) {
        Some(index) => index,
        None => {
            entries.push(entry.to_owned());
            entries.len() - 1
        }
    } as i32
        + 1;
    (format!("$EnumSwitchMapping${enum_index}"), value)
}

/// The field of an enum's array in the owner's mappings, with the enum registered (with no entries
/// when no entry names it). Derived from kotlinc output (fixture `whennullonly15u41i1c`): a `when`
/// whose only enum condition is `null` still maps through the enum's array.
pub fn switch_field(mappings: &mut Vec<OwnerMappings>, owner: &str, enum_class: &str) -> String {
    let (_, enum_index) = enum_position(mappings, owner, enum_class);
    format!("$EnumSwitchMapping${enum_index}")
}

/// The positions of an owner's mappings and of an enum class in them, registered when absent.
fn enum_position(
    mappings: &mut Vec<OwnerMappings>,
    owner: &str,
    enum_class: &str,
) -> (usize, usize) {
    let position = match mappings.iter().position(|m| m.owner == owner) {
        Some(index) => index,
        None => {
            mappings.push(OwnerMappings {
                owner: owner.to_owned(),
                enums: Vec::new(),
            });
            mappings.len() - 1
        }
    };
    let owner_mappings = &mut mappings[position];
    let enum_index = match owner_mappings
        .enums
        .iter()
        .position(|(e, _)| e == enum_class)
    {
        Some(index) => index,
        None => {
            owner_mappings
                .enums
                .push((enum_class.to_owned(), Vec::new()));
            owner_mappings.enums.len() - 1
        }
    };
    (position, enum_index)
}

/// The mapping class of an owner, with one array per enum class and the `<clinit>` that fills them.
pub fn mapping_class(owner: &OwnerMappings) -> ClassNode {
    let class = mapping_class_name(&owner.owner);
    let mut fields = Vec::new();
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    for (index, (enum_class, entries)) in owner.enums.iter().enumerate() {
        fields.push(FieldNode {
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: format!("$EnumSwitchMapping${index}"),
            descriptor: "[I".to_owned(),
            signature: None,
            constant: None,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            enum_class.clone(),
            "values".to_owned(),
            format!("()[L{enum_class};"),
            false,
        ));
        code.op(op::ARRAYLENGTH);
        code.insn(Insn::IntOp(op::NEWARRAY, 10));
        // With no entry the new array is stored directly, with no temporary (derived from kotlinc output, fixture
        // `whennullonly15u41i1c`: `invokestatic values; arraylength; newarray int; putstatic`).
        if entries.is_empty() {
            code.insn(Insn::Field(
                op::PUTSTATIC,
                class.clone(),
                format!("$EnumSwitchMapping${index}"),
                "[I".to_owned(),
            ));
            continue;
        }
        let saved = code.save_slots();
        let array = code.temporary("[I");
        code.store("[I", array);
        let exception = code.temporary("Ljava/lang/Throwable;");
        for (number, entry) in entries.iter().enumerate() {
            let after = code.new_label();
            let guard = code.new_label();
            code.mark(guard);
            code.op(op::NOP);
            code.load("[I", array);
            code.insn(Insn::Field(
                op::GETSTATIC,
                enum_class.clone(),
                entry.clone(),
                format!("L{enum_class};"),
            ));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                enum_class.clone(),
                "ordinal".to_owned(),
                "()I".to_owned(),
                false,
            ));
            code.push_int(number as i32 + 1);
            code.op(op::IASTORE);
            let end_guard = code.new_label();
            code.mark(end_guard);
            code.insn(Insn::Jump(op::GOTO, after));
            let handler = code.new_label();
            code.mark(handler);
            code.store("Ljava/lang/NoSuchFieldError;", exception);
            code.mark(after);
            code.handlers.push(TryCatchNode {
                start: guard,
                end: end_guard,
                handler,
                catch_type: Some("java/lang/NoSuchFieldError".to_owned()),
            });
        }
        code.load("[I", array);
        code.insn(Insn::Field(
            op::PUTSTATIC,
            class.clone(),
            format!("$EnumSwitchMapping${index}"),
            "[I".to_owned(),
        ));
        code.free_temporaries(saved);
    }
    code.op(op::RETURN);
    let end = code.new_label();
    code.mark(end);
    let clinit = MethodNode {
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
    };
    ClassNode {
        version: crate::facade::JAVA_8_MAJOR_VERSION,
        access: op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER | op::ACC_SYNTHETIC,
        name: class,
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: None,
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: vec![mapping_entry(&owner.owner)],
        visible_annotations: vec![mapping_metadata()],
        invisible_annotations: Vec::new(),
        fields,
        methods: vec![clinit],
    }
}

/// The `kotlin.Metadata` of a `$WhenMappings` class: a synthetic class with the extra flags of the
/// other synthetic classes (`1328`), not the `$DefaultImpls` ones.
fn mapping_metadata() -> kt_asm::tree::AnnotationNode {
    let mut annotation = crate::facade::synthetic_metadata_annotation();
    for (name, value) in &mut annotation.values {
        if name == "xi" {
            *value = kt_asm::annotation::AnnotationValue::Int(1328);
        }
    }
    annotation
}

/// The `InnerClasses` entry of a `$WhenMappings` class: a public static final member of its owner.
pub fn mapping_entry(owner: &str) -> kt_asm::tree::InnerClassNode {
    kt_asm::tree::InnerClassNode {
        name: mapping_class_name(owner),
        outer: Some(owner.to_owned()),
        inner: Some("WhenMappings".to_owned()),
        access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL | op::ACC_SYNTHETIC,
    }
}

/// Whether a `when` condition is `null` compared with the subject (`null ->`).
pub fn null_condition(condition: &Expr<'_>, subject: LocalId) -> bool {
    match condition {
        Expr::Equality {
            operator: EqualityOperator::Equals,
            left,
            right,
            ..
        } => matches!(
            (&**left, &**right),
            (
                Expr::GetLocal { id, .. },
                Expr::Const {
                    value: kt_front::fir::Constant::Null,
                    ..
                }
            ) if *id == subject
        ),
        _ => false,
    }
}

/// The enum entry that a `when` condition names, with its enum class, when the condition compares
/// the subject with an entry.
pub fn entry_condition<'a>(condition: &Expr<'a>, subject: LocalId) -> Option<(String, String)> {
    match condition {
        Expr::Equality {
            operator: EqualityOperator::Equals,
            left,
            right,
            ..
        } => match (&**left, &**right) {
            (Expr::GetLocal { id, .. }, Expr::EnumEntry { class, name, .. }) if *id == subject => {
                Some((class.internal_name(), name.clone()))
            }
            _ => None,
        },
        _ => None,
    }
}

/// `when` over an enum subject: the subject's ordinal, mapped through the owner's array, is the key
/// of a `tableswitch` (or `lookupswitch`), and each branch is one number. An exhaustive `when`
/// without `else` throws `NoWhenBranchMatchedException` by default.
#[allow(clippy::too_many_arguments)]
pub fn enum_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    temporary: LocalId,
    slot: Option<u16>,
    descriptor: &str,
    branches: &[WhenBranch<'a>],
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
    owner: &str,
    enum_class: &str,
    nullable: bool,
) -> Result<bool, String> {
    code.switch_lowered += 1;
    let unit_switch = std::mem::take(&mut code.unit_when);
    // A switched `Unit` value: each branch leaves its own `Unit` on the stack (`when_branch` pushes it).
    let result = if unit_switch {
        Some("Lkotlin/Unit;")
    } else {
        result
    };
    number_nested(facades, owner, branches);
    let mut cases: Vec<(i32, usize)> = Vec::new();
    let mut else_index = None;
    for (index, branch) in branches.iter().enumerate() {
        if branch.conditions.is_empty() {
            else_index = Some(index);
        }
        for condition in &branch.conditions {
            if null_condition(condition, temporary) {
                // Derived from kotlinc output (`tests/pending/whennullenum15u41i1b`): `null` maps to `-1`,
                // which no entry does (entries are numbered from 1), and is a case of its own.
                if !nullable {
                    return Err(
                        "15u41i1b: a when over a non-null enum takes no null branch".to_owned()
                    );
                }
                if !cases.iter().any(|(case, _)| *case == -1) {
                    cases.push((-1, index));
                }
                continue;
            }
            let (class, entry) = entry_condition(condition, temporary)
                .ok_or_else(|| "a when over an enum takes entries only".to_owned())?;
            if class != enum_class {
                return Err("a when over an enum takes entries of its enum class".to_owned());
            }
            let (_, value) = facades.enum_switch(owner, &class, &entry);
            if !cases.iter().any(|(case, _)| *case == value) {
                cases.push((value, index));
            }
        }
    }
    let end = code.new_label();
    let default_label = code.new_label();
    let labels: Vec<usize> = branches.iter().map(|_| code.new_label()).collect();
    let mut reachable = vec![false; branches.len()];
    for (_, index) in &cases {
        reachable[*index] = true;
    }
    let last_reachable = reachable.iter().rposition(|&reached| reached);
    // Without an `else`, the last branch falls to the end, unless the default throws there.
    let exit_is_next =
        |index: usize| else_index.is_none() && !exhaustive && Some(index) == last_reachable;
    let mapping_class = mapping_class_name(owner);
    let field = facades.enum_field(owner, enum_class);
    // A named subject (`when (val x = e)`) is a variable: its slot is read after the mapping
    // (`getstatic; aload_1; invokevirtual ordinal`, probe `enumSub`). An unnamed subject in a slot is read
    // first and swapped under the mapping (`aload_0; getstatic; swap`, fixture `whenenum1a15u41i1`).
    // Derived from kotlinc output.
    let named = code
        .names
        .get(&temporary)
        .is_some_and(|name| !name.starts_with('<'));
    let get_mapping = Insn::Field(op::GETSTATIC, mapping_class, field, "[I".to_owned());
    // A nullable subject maps `null` to `-1` before the `ordinal()` call, so `ordinal()` is never called on
    // `null` (`dup; ifnonnull L; pop; iconst_m1; goto M; L: <mapped ordinal>; M:`). Derived from kotlinc output
    // (fixture `whennullenum15u41i1b`: `f`, `h`, `k`, `m`, `n3` property, `n4` call result, `n8`): the same for
    // a local, a property and a call result subject. No upstream rule cited (`SwitchGenerator` not fetched).
    // A named nullable subject is read from its slot as an unnamed one is (`aload_1; dup; ifnonnull`, fixture
    // `whennamednull15u41i1d`, derived from kotlinc output); only a named non-null subject reads the mapping first.
    let mapped = code.new_label();
    match slot {
        Some(slot) if named && !nullable => {
            code.insn(get_mapping);
            code.load(descriptor, slot);
        }
        _ => {
            if let Some(slot) = slot {
                code.load(descriptor, slot);
            }
            if nullable {
                let present = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNONNULL, present));
                code.op(op::POP);
                code.push_int(-1);
                code.insn(Insn::Jump(op::GOTO, mapped));
                code.mark(present);
            }
            code.insn(get_mapping);
            code.op(op::SWAP);
        }
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        enum_class.to_owned(),
        "ordinal".to_owned(),
        "()I".to_owned(),
        false,
    ));
    code.op(op::IALOAD);
    code.mark(mapped);
    // One constant is an `if` on the mapped ordinal, not a switch (kotlinc output, `whenenum1a15u41i1`:
    // `iconst_1; if_icmpne`). Derived from kotlinc output; no upstream rule cited. Two or more constants,
    // including several in one entry, are a switch (`m1`, `m7`).
    // The branch's line is marked at the check, as kotlinc does for expression and statement alike
    // (`line 5: 15` in `whenenum1a15u41i1`, `line 4: 15` in `m3`). Derived from kotlinc output.
    let mut checked = None;
    if let [(value, index)] = cases.as_slice() {
        code.line(branches[*index].line);
        checked = Some(*index);
        code.push_int(*value);
        code.insn(Insn::Jump(op::IF_ICMPNE, default_label));
    } else {
        let mut sorted: Vec<(i32, usize)> = cases
            .iter()
            .map(|&(value, index)| (value, labels[index]))
            .collect();
        sorted.sort_by_key(|&(value, _)| value);
        let low = sorted.first().map_or(0, |s| s.0);
        let high = sorted.last().map_or(0, |s| s.0);
        let range = i64::from(high) - i64::from(low) + 1;
        if range > 2 * sorted.len() as i64 {
            code.insn(Insn::LookupSwitch {
                default: default_label,
                keys: sorted.iter().map(|&(value, _)| value).collect(),
                labels: sorted.iter().map(|&(_, label)| label).collect(),
            });
        } else {
            let targets = (0..range)
                .map(|offset| {
                    let value = (i64::from(low) + offset) as i32;
                    sorted
                        .iter()
                        .find(|(case, _)| *case == value)
                        .map_or(default_label, |&(_, label)| label)
                })
                .collect();
            code.insn(Insn::TableSwitch {
                min: low,
                max: high,
                default: default_label,
                labels: targets,
            });
        }
    }
    for (index, branch) in branches.iter().enumerate() {
        if !reachable[index] {
            continue;
        }
        code.mark(labels[index]);
        if !matches!(branch.body, Expr::Block { .. }) && checked != Some(index) {
            code.line(branch.line);
        }
        code::when_branch(code, facades, &branch.body, result)?;
        if !code::ends_with_return(&branch.body) && !exit_is_next(index) {
            code.insn(Insn::Jump(op::GOTO, end));
        }
    }
    code.mark(default_label);
    match else_index {
        Some(index) => {
            if unit_switch {
                code.line_again(branches[index].line);
            } else if !matches!(branches[index].body, Expr::Block { .. }) {
                code.line(branches[index].line);
            }
            code::when_branch(code, facades, &branches[index].body, result)?;
        }
        None if exhaustive => {
            code.line(line);
            code.insn(Insn::Type(
                op::NEW,
                "kotlin/NoWhenBranchMatchedException".to_owned(),
            ));
            code.op(op::DUP);
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                "kotlin/NoWhenBranchMatchedException".to_owned(),
                "<init>".to_owned(),
                "()V".to_owned(),
                false,
            ));
            code.op(op::ATHROW);
        }
        None => {}
    }
    code.mark(end);
    Ok(unit_switch)
}
