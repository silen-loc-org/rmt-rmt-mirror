//! Round trip of kotlinc's class files through the tree model: each class is read, its tree is
//! replayed into the writer, and the bytes must come out as kotlinc wrote them.

use crate::reader::read_class;

fn round_trip(bytes: &[u8]) -> Vec<u8> {
    read_class(bytes)
        .expect("a class file reads")
        .to_bytes()
        .expect("a read class writes back")
}

#[test]
fn round_trips_a_fixture_class() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/va15f8/expected/MainKt.class");
    let Ok(bytes) = std::fs::read(&path) else {
        eprintln!("skipped: {} is missing", path.display());
        return;
    };
    assert_eq!(round_trip(&bytes), bytes);
}

/// Every class of the http4k-core oracle that is not an inlined function's class must come out of
/// the writer byte for byte. The `$inlined$` classes are left to the inliner (step 15g4e): their
/// constant pools start with constants of the inlined call, which kotlinc's inliner adds.
#[test]
fn oracle_classes_round_trip_except_inlined_ones() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/project/http4k-core/kotlinc");
    if !root.is_dir() {
        eprintln!("skipped: {} is missing", root.display());
        return;
    }
    // `project-fast` rewrites this directory while the gate runs this test, so a read that finds
    // a file gone starts the walk again (bounded) instead of failing.
    let mut attempt = 0;
    let (files, mismatches, inlined) = loop {
        attempt += 1;
        match check_classes(&root) {
            Ok(result) => break result,
            Err(e) if attempt < 10 => {
                eprintln!("retrying: {e}");
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            Err(e) => panic!("reads the oracle classes: {e}"),
        }
    };
    assert!(
        mismatches.is_empty(),
        "{} of {} classes differ: {mismatches:?}",
        mismatches.len(),
        files.len() - inlined
    );
}

type Checked = (Vec<std::path::PathBuf>, Vec<String>, usize);

fn check_classes(root: &std::path::Path) -> std::io::Result<Checked> {
    let mut files = Vec::new();
    collect_classes(root, &mut files)?;
    files.sort();
    let mut mismatches = Vec::new();
    let mut inlined = 0;
    for file in &files {
        let name = file
            .strip_prefix(root)
            .expect("under the root")
            .display()
            .to_string();
        if name.contains("$inlined$") {
            inlined += 1;
            continue;
        }
        let bytes = std::fs::read(file)?;
        if round_trip(&bytes) != bytes {
            mismatches.push(name);
        }
    }
    Ok((files, mismatches, inlined))
}

fn collect_classes(
    dir: &std::path::Path,
    out: &mut Vec<std::path::PathBuf>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_classes(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "class") {
            out.push(path);
        }
    }
    Ok(())
}

#[test]
fn a_built_tree_writes_a_class_that_reads_back_as_the_same_tree() {
    use crate::opcodes as op;
    use crate::tree::{ClassNode, CodeNode, Insn, MethodNode};

    let class = ClassNode {
        version: 52,
        access: op::ACC_PUBLIC | op::ACC_SUPER,
        name: "Adder".to_owned(),
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: None,
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        fields: Vec::new(),
        methods: vec![MethodNode {
            access: op::ACC_PUBLIC | op::ACC_STATIC,
            name: "add".to_owned(),
            descriptor: "(II)I".to_owned(),
            signature: None,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            invisible_parameter_annotations: Vec::new(),
            code: Some(CodeNode {
                inline_refs: Vec::new(),
                label_count: 1,
                insns: vec![
                    Insn::Var(op::ILOAD, 0),
                    Insn::Var(op::ILOAD, 1),
                    Insn::Op(op::IADD),
                    Insn::Op(op::IRETURN),
                    Insn::Label(0),
                ],
                ..CodeNode::default()
            }),
        }],
    };
    let bytes = class.to_bytes().expect("the built class is consistent");
    assert_eq!(read_class(&bytes).expect("the written class reads"), class);
}

/// A class with one static method `f()V` made of `insns`, for the frame computation tests.
fn class_with_code(insns: Vec<crate::tree::Insn>) -> crate::tree::ClassNode {
    use crate::opcodes as op;
    use crate::tree::{ClassNode, CodeNode, MethodNode};

    ClassNode {
        version: 52,
        access: op::ACC_PUBLIC | op::ACC_SUPER,
        name: "Broken".to_owned(),
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: None,
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        fields: Vec::new(),
        methods: vec![MethodNode {
            access: op::ACC_PUBLIC | op::ACC_STATIC,
            name: "f".to_owned(),
            descriptor: "()V".to_owned(),
            signature: None,
            exceptions: Vec::new(),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
            visible_parameter_annotations: Vec::new(),
            annotable_parameters: None,
            invisible_parameter_annotations: Vec::new(),
            code: Some(CodeNode {
                label_count: 1,
                insns,
                ..CodeNode::default()
            }),
        }],
    }
}

/// Row 15r44c7c: two paths reach label 0 with stack depths 0 (the jump) and 1 (the fall-through).
/// The frame computation reports the method and the row instead of panicking.
#[test]
fn a_stack_depth_mismatch_is_an_error_not_a_panic() {
    use crate::opcodes as op;
    use crate::tree::Insn;

    let class = class_with_code(vec![
        Insn::Op(op::ICONST_0),
        Insn::Jump(op::IFEQ, 0),
        Insn::Op(op::ICONST_1),
        Insn::Label(0),
        Insn::Op(op::RETURN),
    ]);
    let error = class.to_bytes().expect_err("the depths differ");
    assert!(error.contains("Broken.f()V"), "names the method: {error}");
    assert!(error.contains("15r44c7c"), "names the row: {error}");
}

/// Row 15r44c7c: a pop below the method's empty input stack, on a path that falls through to a
/// label, is an underflow error.
#[test]
fn a_stack_underflow_is_an_error_not_a_panic() {
    use crate::opcodes as op;
    use crate::tree::Insn;

    let class = class_with_code(vec![
        Insn::Op(op::POP),
        Insn::Op(op::POP),
        Insn::Label(0),
        Insn::Op(op::RETURN),
    ]);
    let error = class.to_bytes().expect_err("the stack underflows");
    assert!(error.contains("underflow"), "says what is wrong: {error}");
    assert!(error.contains("15r44c7c"), "names the row: {error}");
}

/// Row 15r44c7d: a method whose code is 65536 bytes does not fit the `Code` attribute's limit of
/// 65535 bytes. The writer reports the method and the limit instead of writing a truncated length.
#[test]
fn a_method_over_64k_of_code_is_an_error_not_a_panic() {
    use crate::opcodes as op;
    use crate::tree::Insn;

    let mut insns = vec![Insn::Op(op::NOP); 65_536];
    insns.push(Insn::Op(op::RETURN));
    let class = class_with_code(insns);
    let error = class.to_bytes().expect_err("the code is over 65535 bytes");
    assert!(error.contains("Broken.f()V"), "names the method: {error}");
    assert!(error.contains("65537"), "says the size: {error}");
    assert!(error.contains("65535"), "names the limit: {error}");
}

/// Row 15r44c7e1: a method that needs more than 65535 local slots is an error that names the method and
/// the JVM limit (JVMS 4.11), not a class with wrapped slots. `Code` sets the flag past the limit.
#[test]
fn a_method_over_65535_local_slots_is_an_error_not_a_panic() {
    use crate::opcodes as op;
    use crate::tree::Insn;

    let mut class = class_with_code(vec![Insn::Op(op::RETURN)]);
    class.methods[0]
        .code
        .as_mut()
        .expect("the method has code")
        .slot_overflow = true;
    let error = class
        .to_bytes()
        .expect_err("the method needs more slots than the JVM holds");
    assert!(error.contains("Broken.f()V"), "names the method: {error}");
    assert!(error.contains("65535"), "names the limit: {error}");
    assert!(error.contains("15r44c7e1"), "names the row: {error}");
}

/// Row 15r44c7d: a class with more than 65535 constant-pool entries is an error that names the
/// class. Thirty thousand fields, each with its own name and string constant, take three entries
/// apiece (the descriptor is shared), so 90000 in all.
#[test]
fn a_class_over_64k_constant_pool_entries_is_an_error_not_a_panic() {
    use crate::opcodes as op;
    use crate::tree::{ClassNode, FieldNode};

    let fields = (0..30_000)
        .map(|index| FieldNode {
            access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
            name: format!("f{index}"),
            descriptor: "Ljava/lang/String;".to_owned(),
            signature: None,
            constant: Some(crate::symbols::Constant::String(format!("value {index}"))),
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        })
        .collect();
    let class = ClassNode {
        version: 52,
        access: op::ACC_PUBLIC | op::ACC_SUPER,
        name: "Wide".to_owned(),
        signature: None,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: Vec::new(),
        source_file: None,
        source_debug: None,
        outer: None,
        copy_order: false,
        header_outer: None,
        inner_classes: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        fields,
        methods: Vec::new(),
    };
    let error = class
        .to_bytes()
        .expect_err("the pool is over 65535 entries");
    assert!(
        error.contains("cannot write class Wide"),
        "names the class: {error}"
    );
    assert!(
        error.contains("constant pool"),
        "says what is over: {error}"
    );
}

/// Row 15r44c7d: a class file cut short, or one that is not a class file, is a read error, not a
/// panic. This is what a corrupt jar on the classpath gives the reader.
#[test]
fn a_corrupt_class_file_is_a_read_error_not_a_panic() {
    use crate::opcodes as op;
    use crate::tree::Insn;

    let class = class_with_code(vec![
        Insn::Op(op::ICONST_0),
        Insn::Op(op::POP),
        Insn::Op(op::RETURN),
    ]);
    let bytes = class.to_bytes().expect("the class is consistent");
    for cut in [0, 4, 9, bytes.len() / 2, bytes.len() - 1] {
        let error = read_class(&bytes[..cut]).expect_err("a truncated class file");
        assert!(!error.is_empty(), "says why at {cut} bytes");
    }
    let error = read_class(b"PK\x03\x04 not a class").expect_err("a jar entry is not a class");
    assert!(error.contains("magic"), "says what is wrong: {error}");
}

/// Row 15r44c7d: a constant-pool entry with a tag the reader does not know is a read error, not a
/// panic.
#[test]
fn an_unknown_constant_tag_is_a_read_error_not_a_panic() {
    use crate::opcodes as op;
    use crate::tree::Insn;

    let class = class_with_code(vec![Insn::Op(op::RETURN)]);
    let mut bytes = class.to_bytes().expect("the class is consistent");
    // The first constant-pool entry's tag follows the magic (4), the versions (4) and the pool
    // count (2): byte 10.
    bytes[10] = 0xFF;
    let error = read_class(&bytes).expect_err("an unknown constant tag");
    assert!(
        error.contains("unknown constant tag"),
        "says what is wrong: {error}"
    );
}
