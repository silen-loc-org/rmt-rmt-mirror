use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Compiles every fixture under `tests/fixtures/<name>/main.kt` with `rmt` and compares the output
/// bytes with the kotlinc 2.4.21 output stored in `tests/fixtures/<name>/expected`.
#[test]
fn fixtures_match_kotlinc_output_byte_for_byte() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut names: Vec<PathBuf> = fs::read_dir(&fixtures)
        .expect("tests/fixtures exists")
        .map(|entry| entry.expect("readable fixture entry").path())
        .filter(|path| path.join("expected").is_dir())
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no fixtures found");

    for fixture in names {
        let name = fixture.file_name().unwrap().to_string_lossy().into_owned();
        let output = Path::new(env!("CARGO_TARGET_TMPDIR")).join(&name);
        let _ = fs::remove_dir_all(&output);

        let mut command = Command::new(env!("CARGO_BIN_EXE_rmt"));
        for source in sources_with_extension(&fixture, "kt")
            .into_iter()
            .chain(sources_with_extension(&fixture, "java"))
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
        assert!(status.success(), "{name}: rmt exited with {status}");

        for file in files_under(&fixture.join("expected")) {
            let relative = file.strip_prefix(fixture.join("expected")).unwrap();
            let expected = fs::read(&file).expect("readable fixture output");
            let actual = fs::read(output.join(relative))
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
