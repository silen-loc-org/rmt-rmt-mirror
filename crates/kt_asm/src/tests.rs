//! Round trip of kotlinc's class files through the tree model: each class is read, its tree is
//! replayed into the writer, and the bytes must come out as kotlinc wrote them.

use crate::reader::read_class;

fn round_trip(bytes: &[u8]) -> Vec<u8> {
    read_class(bytes).to_bytes()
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
    assert_eq!(read_class(&class.to_bytes()), class);
}
