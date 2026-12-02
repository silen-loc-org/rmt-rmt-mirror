use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

/// Compiles every fixture under `tests/fixtures/<name>/main.kt` with `rmt` and compares the output
/// bytes with the kotlinc 2.4.21 output stored in `tests/fixtures/<name>/expected`.
#[test]
fn fixtures_match_kotlinc_output_byte_for_byte() {
    for (fixture, output) in compile_all("bytes") {
        let name = fixture_name(&fixture);
        assert!(output.1.success(), "{name}: rmt exited with {}", output.1);
        for file in files_under(&fixture.join("expected")) {
            let relative = file.strip_prefix(fixture.join("expected")).unwrap();
            let expected = fs::read(&file).expect("readable fixture output");
            let actual = fs::read(output.0.join(relative))
                .unwrap_or_else(|_| panic!("{name}: rmt did not write {}", relative.display()));
            assert!(
                actual == expected,
                "{name}: {} differs from kotlinc ({} bytes, expected {})",
                relative.display(),
                actual.len(),
                expected.len()
            );
        }
    }
}

/// Counts the fixtures whose every output file (class files and the module file) is byte-identical
/// to kotlinc's. The count is printed; `hello` must match.
#[test]
fn fixture_count() {
    let mut identical = Vec::new();
    let mut total = 0;
    for (fixture, (output, status)) in compile_all("count") {
        total += 1;
        let name = fixture_name(&fixture);
        if !status.success() {
            continue;
        }
        let expected = files_under(&fixture.join("expected"));
        let same = !expected.is_empty()
            && expected.into_iter().all(|file| {
                let relative = file.strip_prefix(fixture.join("expected")).unwrap();
                fs::read(output.join(relative))
                    .is_ok_and(|actual| actual == fs::read(file).unwrap())
            });
        if same {
            identical.push(name);
        }
    }
    println!("fixtures {}/{total}: {identical:?}", identical.len());
    assert!(
        identical.iter().any(|name| name == "hello"),
        "hello must be byte-identical"
    );
}

/// Compiles every fixture, on as many threads as there are cores, and returns each fixture with its
/// output directory and exit status, in the fixtures' order.
fn compile_all(tag: &str) -> Vec<(PathBuf, (PathBuf, ExitStatus))> {
    let fixtures = fixture_dirs();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = fixtures.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let handles: Vec<_> = fixtures
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|fixture| (fixture.clone(), compile(fixture, tag)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a compile thread panicked"))
            .collect()
    })
}

/// Runs `rmt` on a fixture's sources with the fixture's module name and classpath, writing to a
/// directory under the test's temporary directory. Returns that directory and the exit status.
fn compile(fixture: &Path, tag: &str) -> (PathBuf, ExitStatus) {
    let name = fixture_name(fixture);
    let output = Path::new(env!("CARGO_TARGET_TMPDIR")).join(&name).join(tag);
    let _ = fs::remove_dir_all(&output);

    let mut command = Command::new(env!("CARGO_BIN_EXE_rmt"));
    for source in sources_with_extension(fixture, "kt")
        .into_iter()
        .chain(sources_with_extension(fixture, "java"))
    {
        command.arg(source);
    }
    if let Ok(module) = fs::read_to_string(fixture.join("module-name")) {
        command.arg("-module-name").arg(module.trim());
    }
    if let Ok(classpath) = fs::read_to_string(fixture.join("classpath")) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let entries: Vec<PathBuf> = classpath
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| root.join(line))
            .collect();
        command
            .arg("-classpath")
            .arg(std::env::join_paths(entries).expect("classpath entries have no separators"));
    }
    let status = command
        .arg("-d")
        .arg(&output)
        .status()
        .expect("failed to run rmt");
    (output, status)
}

fn fixture_dirs() -> Vec<PathBuf> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut names: Vec<PathBuf> = fs::read_dir(&fixtures)
        .expect("tests/fixtures exists")
        .map(|entry| entry.expect("readable fixture entry").path())
        .filter(|path| path.join("expected").is_dir())
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no fixtures found");
    names
}

fn fixture_name(fixture: &Path) -> String {
    fixture.file_name().unwrap().to_string_lossy().into_owned()
}

/// The sources of a fixture with the given extension, at any depth, in sorted order.
fn sources_with_extension(fixture: &Path, extension: &str) -> Vec<PathBuf> {
    files_under(fixture)
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == extension))
        .collect()
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).expect("readable directory") {
        let path = entry.expect("readable entry").path();
        if path.is_dir() {
            files.extend(files_under(&path));
        } else {
            files.push(path);
        }
    }
    files.sort();
    files
}
