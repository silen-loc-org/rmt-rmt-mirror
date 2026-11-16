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
    classpath: Vec<PathBuf>,
    sources: Vec<PathBuf>,
    /// `-Xrmt-parse-only`: parse every source, report each file, and write nothing.
    parse_only: bool,
    /// `-Xrmt-resolve-types`: resolve every import and written type, report the ones that name
    /// nothing, and write nothing.
    resolve_types: bool,
    /// `-Xrmt-load-symbols`: load the symbols of the module and of the classes its declarations
    /// name, report what is missing, and write nothing.
    load_symbols: bool,
    /// `-Xrmt-check`: check every body with the new front end, report each file, write nothing.
    check: bool,
    /// `-Xrmt-new-backend`: compile with the new back end (`kt_backend`) instead of `kt_codegen`.
    new_backend: bool,
}

fn parse_arguments(args: &[String]) -> Result<Arguments, String> {
    let mut parsed = Arguments::default();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-d" => parsed.destination = Some(PathBuf::from(value_of(&mut iter, "-d")?)),
            "-module-name" => parsed.module_name = Some(value_of(&mut iter, "-module-name")?),
            "-Xrmt-parse-only" => parsed.parse_only = true,
            "-Xrmt-resolve-types" => parsed.resolve_types = true,
            "-Xrmt-load-symbols" => parsed.load_symbols = true,
            "-Xrmt-check" => parsed.check = true,
            "-Xrmt-new-backend" => parsed.new_backend = true,
            "-classpath" | "-cp" => {
                let value = value_of(&mut iter, arg)?;
                parsed.classpath.extend(
                    value
                        .split(':')
                        .filter(|entry| !entry.is_empty())
                        .map(PathBuf::from),
                );
            }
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

/// The kotlin-stdlib jar: `RMT_STDLIB` if set, otherwise the one of the `kotlinc` on `PATH`, whose
/// `bin` directory sits next to the `lib` directory that holds the jar.
fn stdlib_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RMT_STDLIB") {
        return Some(PathBuf::from(path));
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("kotlinc"))
        .filter(|candidate| candidate.is_file())
        .filter_map(|candidate| fs::canonicalize(candidate).ok())
        .filter_map(|kotlinc| Some(kotlinc.parent()?.parent()?.join("lib/kotlin-stdlib.jar")))
        .find(|jar| jar.is_file())
}

/// The JDK home: `JAVA_HOME` if set, otherwise the home of the `java` on `PATH`.
fn jdk_home() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        return Some(PathBuf::from(home));
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("java"))
        .filter(|candidate| candidate.is_file())
        .filter_map(|candidate| fs::canonicalize(candidate).ok())
        .find_map(|java| Some(java.parent()?.parent()?.to_path_buf()))
        .filter(|home| home.join("lib/modules").is_file())
}

/// Parses each Kotlin source on its own with the full parser (`kt_parse`) and prints `ok <path>` or `error <path>: <message>`. Fails
/// when any file does not parse; the count of failures is the error.
fn parse_only(sources: &[PathBuf]) -> Result<(), String> {
    let mut failed = 0;
    for source in sources
        .iter()
        .filter(|source| source.extension().and_then(|ext| ext.to_str()) == Some("kt"))
    {
        let text = fs::read_to_string(source)
            .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
        match kt_parse::parse(&text) {
            Ok(_) => println!("ok {}", source.display()),
            Err(error) => {
                failed += 1;
                println!("error {}: {error}", source.display());
            }
        }
    }
    if failed == 0 {
        Ok(())
    } else {
        Err(format!("{failed} files do not parse"))
    }
}

/// Parses the Kotlin sources with the full parser.
fn parse_sources(arguments: &Arguments) -> Result<Vec<kt_front::SourceFile>, String> {
    let mut files = Vec::new();
    for source in arguments
        .sources
        .iter()
        .filter(|source| source.extension().and_then(|ext| ext.to_str()) == Some("kt"))
    {
        let text = fs::read_to_string(source)
            .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
        let file =
            kt_parse::parse(&text).map_err(|error| format!("{}: {error}", source.display()))?;
        files.push(kt_front::SourceFile {
            path: source.display().to_string(),
            lines: text.matches('\n').count() as u32 + 1,
            file,
        });
    }
    Ok(files)
}

/// The classpath of the new front end, with the classes of the module's Java sources.
fn open_front_classpath(
    arguments: &Arguments,
    stdlib: Option<&std::path::Path>,
    jdk: Option<&std::path::Path>,
) -> Result<kt_front::Classpath, String> {
    let mut classpath = kt_front::Classpath::open(stdlib, &arguments.classpath, jdk)?;
    let mut classes = Vec::new();
    for source in arguments
        .sources
        .iter()
        .filter(|source| source.extension().and_then(|ext| ext.to_str()) == Some("java"))
    {
        let text = fs::read_to_string(source)
            .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
        let declared = kt_java::parse_declarations(&text).map_err(|error| {
            format!(
                "{}: line {}: {}",
                source.display(),
                error.line,
                error.message
            )
        })?;
        for class in declared {
            classes.push(kt_classfile::JavaClass {
                access: class.access,
                name: class.name,
                super_name: Some("java/lang/Object".to_owned()),
                interfaces: Vec::new(),
                signature: None,
                fields: Vec::new(),
                methods: class
                    .methods
                    .into_iter()
                    .map(|method| kt_classfile::JavaMember {
                        access: method.access,
                        name: method.name,
                        descriptor: method.descriptor,
                        signature: None,
                        annotations: Vec::new(),
                        parameter_annotations: Vec::new(),
                    })
                    .collect(),
                inner_classes: Vec::new(),
                metadata: None,
            });
        }
    }
    classpath.add_java_sources(classes);
    Ok(classpath)
}

/// Checks every body of the module with the new front end and prints each file's errors.
fn check(arguments: &Arguments) -> Result<(), String> {
    let files = parse_sources(arguments)?;
    let stdlib = stdlib_path();
    let jdk = jdk_home();
    let classpath = open_front_classpath(arguments, stdlib.as_deref(), jdk.as_deref())?;
    let module = kt_front::SourceModule::new(&files);
    let session = kt_front::Session::new(&module, &classpath);
    let result = kt_front::check::check_module(&session)?;
    let mut clean = 0;
    for (index, errors) in result.errors.iter().enumerate() {
        if errors.is_empty() {
            clean += 1;
            println!("ok {}", files[index].path);
        }
        for error in errors {
            println!(
                "error {}:{}: {}",
                files[index].path, error.line, error.message
            );
        }
    }
    println!("check: {clean}/{}", files.len());
    if clean == files.len() {
        Ok(())
    } else {
        Err(format!("{} files with errors", files.len() - clean))
    }
}

/// Compiles the module with the new back end and writes its class files.
fn new_backend(arguments: &Arguments, destination: &std::path::Path) -> Result<(), String> {
    let files = parse_sources(arguments)?;
    let stdlib = stdlib_path();
    let jdk = jdk_home();
    let classpath = open_front_classpath(arguments, stdlib.as_deref(), jdk.as_deref())?;
    let module = kt_front::SourceModule::new(&files);
    let session = kt_front::Session::new(&module, &classpath);
    let check = kt_front::check::check_module(&session)?;
    let module = arguments
        .module_name
        .as_deref()
        .filter(|name| *name != "main");
    let outputs = kt_backend::compile(&files, &check, module, &classpath)?;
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

/// Loads the symbols of the module with the new front end and prints what it found.
fn load_symbols(arguments: &Arguments) -> Result<(), String> {
    let files = parse_sources(arguments)?;
    let stdlib = stdlib_path();
    let jdk = jdk_home();
    let classpath = open_front_classpath(arguments, stdlib.as_deref(), jdk.as_deref())?;
    let module = kt_front::SourceModule::new(&files);
    let session = kt_front::Session::new(&module, &classpath);
    let report = kt_front::report::load_symbols(&session)?;
    println!(
        "symbols: {} source classes, {} Kotlin library classes, {} built-in classes, {} Java classes, {} top-level functions, {} top-level properties",
        report.source_classes,
        report.library_classes,
        report.builtin_classes,
        report.java_classes,
        report.package_functions,
        report.package_properties
    );
    for missing in &report.missing_classes {
        println!("missing class {missing}");
    }
    for error in &report.errors {
        println!("error {error}");
    }
    let diagnostics = session.diagnostics.borrow();
    for diagnostic in diagnostics.iter() {
        let file = diagnostic
            .file
            .map(|file| files[file].path.as_str())
            .unwrap_or("<library>");
        println!(
            "diagnostic {file}:{}: {}",
            diagnostic.line, diagnostic.message
        );
    }
    let problems = report.missing_classes.len() + report.errors.len() + diagnostics.len();
    if problems == 0 {
        Ok(())
    } else {
        Err(format!("{problems} problems loading symbols"))
    }
}

/// Resolves the imports and written types of the sources with the new front end (`kt_front`) and
/// prints `unresolved <path>:<line>: <name>` for each that names nothing.
fn resolve_types(arguments: &Arguments) -> Result<(), String> {
    let mut files = Vec::new();
    for source in arguments
        .sources
        .iter()
        .filter(|source| source.extension().and_then(|ext| ext.to_str()) == Some("kt"))
    {
        let text = fs::read_to_string(source)
            .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
        let file =
            kt_parse::parse(&text).map_err(|error| format!("{}: {error}", source.display()))?;
        files.push(kt_front::SourceFile {
            path: source.display().to_string(),
            lines: text.matches('\n').count() as u32 + 1,
            file,
        });
    }
    let stdlib = stdlib_path();
    let jdk = jdk_home();
    let classpath = open_front_classpath(arguments, stdlib.as_deref(), jdk.as_deref())?;
    let module = kt_front::SourceModule::new(&files);
    let unresolved = kt_front::Resolver::new(&module, &classpath).unresolved()?;
    for entry in &unresolved {
        println!(
            "unresolved {}:{}: {}",
            files[entry.file].path, entry.line, entry.name
        );
    }
    if unresolved.is_empty() {
        Ok(())
    } else {
        Err(format!("{} unresolved names", unresolved.len()))
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let parsed = parse_arguments(args)?;
    if parsed.parse_only {
        return parse_only(&parsed.sources);
    }
    if parsed.resolve_types {
        return resolve_types(&parsed);
    }
    if parsed.load_symbols {
        return load_symbols(&parsed);
    }
    if parsed.check {
        return check(&parsed);
    }
    let destination = parsed
        .destination
        .clone()
        .ok_or_else(|| "missing `-d <directory>`".to_owned())?;
    if parsed.new_backend {
        return new_backend(&parsed, &destination);
    }
    let sources = &parsed.sources;
    let kotlin: Vec<&PathBuf> = sources
        .iter()
        .filter(|source| source.extension().and_then(|ext| ext.to_str()) == Some("kt"))
        .collect();
    if kotlin.is_empty() {
        return Err("no Kotlin source file".to_owned());
    }
    let mut java = Vec::new();
    for path in sources
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("java"))
    {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let classes = kt_java::parse_declarations(&text)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        java.extend(classes);
    }

    let mut compiled = Vec::new();
    for source in &kotlin {
        let text = fs::read_to_string(source)
            .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
        let file =
            kt_syntax::parse(&text).map_err(|error| format!("{}: {error}", source.display()))?;
        let name = source
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("{}: file name is not UTF-8", source.display()))?
            .to_owned();
        let lines = u32::try_from(text.matches('\n').count() + 1).expect("source too long");
        compiled.push(kt_codegen::SourceFile { name, file, lines });
    }
    let options = kt_codegen::Options {
        module_name: parsed
            .module_name
            .clone()
            .unwrap_or_else(|| "main".to_owned()),
    };
    let mut libraries = Vec::new();
    if let Some(path) = stdlib_path() {
        libraries.push(kt_library::Library::open(&path)?);
    }
    for jar in &parsed.classpath {
        libraries.push(kt_library::Library::open(jar)?);
    }
    let jdk = jdk_home()
        .map(|home| kt_library::Jdk::open(&home))
        .transpose()?;
    let outputs = kt_codegen::compile(&compiled, &options, &libraries, jdk.as_ref(), &java)
        .map_err(|error| error.to_string())?;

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
