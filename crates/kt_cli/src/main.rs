//! `rmt`: a Kotlin/JVM compiler that accepts the kotlinc command line for the supported subset.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Default)]
struct Arguments {
    destination: Option<PathBuf>,
    module_name: Option<String>,
    sources: Vec<PathBuf>,
}

fn parse_arguments(args: &[String]) -> Result<Arguments, String> {
    let mut parsed = Arguments::default();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-d" => parsed.destination = Some(PathBuf::from(value_of(&mut iter, "-d")?)),
            "-module-name" => parsed.module_name = Some(value_of(&mut iter, "-module-name")?),
            flag if flag.starts_with('-') => return Err(format!("unsupported option `{flag}`")),
            path => parsed.sources.push(PathBuf::from(path)),
        }
    }
    Ok(parsed)
}

fn value_of<'a>(
    iter: &mut impl Iterator<Item = &'a String>,
    option: &str,
) -> Result<String, String> {
    iter.next()
        .cloned()
        .ok_or_else(|| format!("option `{option}` needs a value"))
}

fn run(args: &[String]) -> Result<(), String> {
    let parsed = parse_arguments(args)?;
    let destination = parsed
        .destination
        .ok_or_else(|| "missing `-d <directory>`".to_owned())?;
    let [source] = parsed.sources.as_slice() else {
        return Err("exactly one Kotlin source file is supported for now".to_owned());
    };
    if source.extension().and_then(|ext| ext.to_str()) != Some("kt") {
        return Err(format!("{}: not a .kt file", source.display()));
    }

    let text = fs::read_to_string(source)
        .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
    let file = kt_syntax::parse(&text).map_err(|error| format!("{}: {error}", source.display()))?;
    let source_file = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{}: file name is not UTF-8", source.display()))?
        .to_owned();
    let options = kt_codegen::Options {
        source_file,
        module_name: parsed.module_name.unwrap_or_else(|| "main".to_owned()),
    };
    let outputs = kt_codegen::compile(&file, &options)
        .map_err(|error| format!("{}: {error}", source.display()))?;

    for output in outputs {
        let path = destination.join(&output.path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        fs::write(&path, &output.bytes)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    Ok(())
}
