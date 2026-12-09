//! The declarations of the sources being compiled, indexed by package and name.

use std::collections::{HashMap, HashSet};

use kt_parse::ast::{
    ClassDeclaration, ClassKind, Declaration, File, FunctionDeclaration, Member,
    PropertyDeclaration, TypeAliasDeclaration,
};

use crate::names::ClassId;

/// A parsed source file.
pub struct SourceFile {
    pub path: String,
    pub file: File,
    /// The number of lines of the text, counting the line after the last newline as kotlinc does.
    pub lines: u32,
}

impl SourceFile {
    pub fn package(&self) -> String {
        self.file.package.join(".")
    }

    /// The name given by `@file:JvmName("X")`, if any.
    pub fn jvm_name(&self) -> Option<String> {
        let annotation = self
            .file
            .annotations
            .iter()
            .find(|annotation| annotation.simple_name() == Some("JvmName"))?;
        match &annotation.arguments.first()?.value {
            kt_parse::ast::Expr::String { parts, .. } => {
                let mut text = String::new();
                for part in parts {
                    match part {
                        kt_parse::ast::StringPart::Text(chunk) => text.push_str(chunk),
                        _ => return None,
                    }
                }
                Some(text)
            }
            _ => None,
        }
    }

    /// Whether the file is annotated `@file:JvmMultifileClass`: its declarations go to a part class,
    /// and its facade (the `@file:JvmName` class) holds a delegate for each.
    pub fn is_multifile(&self) -> bool {
        self.file
            .annotations
            .iter()
            .any(|annotation| annotation.simple_name() == Some("JvmMultifileClass"))
    }

    /// The simple name of the file facade: the `@file:JvmName` name, or `MainKt` for `main.kt`.
    // Kotlin: compiler/frontend.common.jvm/src/org/jetbrains/kotlin/fileClasses/JvmFileClassUtil.kt:getFileClassInfoNoResolve
    // (the `@JvmName` argument, when it is a valid identifier, over the file's part name).
    pub fn facade_simple_name(&self) -> String {
        if let Some(name) = self.jvm_name() {
            return name;
        }
        self.default_facade_simple_name()
    }

    /// The simple name of the file's own facade, from the file name, ignoring `@file:JvmName`: `MainKt`.
    pub fn default_facade_simple_name(&self) -> String {
        let source = std::path::Path::new(&self.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let stem = source.strip_suffix(".kt").unwrap_or(source);
        let mut chars = stem.chars();
        let mut name = match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        };
        name.push_str("Kt");
        name
    }

    /// The simple name of a multifile part: the facade name, `__`, and the file's own facade name
    /// (`Util__MainKt` for `@file:JvmName("Util")` in `main.kt`).
    // Derived from kotlinc output (`p/q/Util__MainKt` for `main.kt` with `@file:JvmName("Util")`).
    pub fn multifile_part_simple_name(&self) -> String {
        format!(
            "{}__{}",
            self.facade_simple_name(),
            self.default_facade_simple_name()
        )
    }
}

/// A class declared in the sources: where it is, and the declaration.
pub struct SourceClass<'a> {
    pub file: usize,
    pub declaration: &'a ClassDeclaration,
    /// The class it is nested in, if any.
    pub outer: Option<ClassId>,
}

pub struct SourceModule<'a> {
    pub files: &'a [SourceFile],
    pub classes: HashMap<ClassId, SourceClass<'a>>,
    /// Top-level typealiases by package.
    pub typealiases: HashSet<(String, String)>,
    /// Top-level functions and properties by package.
    pub callables: HashSet<(String, String)>,
    pub packages: HashSet<String>,
    /// Top-level typealiases by package and name, with their files.
    pub typealias_declarations: HashMap<(String, String), (usize, &'a TypeAliasDeclaration)>,
    /// Top-level functions by package, with their files.
    pub functions: HashMap<String, Vec<(usize, &'a FunctionDeclaration)>>,
    /// Top-level properties by package, with their files.
    pub properties: HashMap<String, Vec<(usize, &'a PropertyDeclaration)>>,
}

/// The name kotlinc gives an unnamed `companion object`.
pub const DEFAULT_COMPANION: &str = "Companion";

/// The name of a class declaration: its own, or `Companion` for an unnamed companion object.
pub fn class_name(declaration: &ClassDeclaration) -> &str {
    declaration.name.as_deref().unwrap_or(DEFAULT_COMPANION)
}

impl<'a> SourceModule<'a> {
    pub fn new(files: &'a [SourceFile]) -> Self {
        let mut module = SourceModule {
            files,
            classes: HashMap::new(),
            typealiases: HashSet::new(),
            callables: HashSet::new(),
            packages: HashSet::new(),
            typealias_declarations: HashMap::new(),
            functions: HashMap::new(),
            properties: HashMap::new(),
        };
        for (index, source) in files.iter().enumerate() {
            let package = source.package();
            let mut prefix = String::new();
            for part in &source.file.package {
                if !prefix.is_empty() {
                    prefix.push('.');
                }
                prefix.push_str(part);
                module.packages.insert(prefix.clone());
            }
            module.packages.insert(package.clone());
            for declaration in &source.file.declarations {
                match declaration {
                    Declaration::Class(class) => {
                        let id = ClassId::new(package.clone(), class_name(class));
                        module.add_class(index, class, id, None);
                    }
                    Declaration::TypeAlias(alias) => {
                        module
                            .typealiases
                            .insert((package.clone(), alias.name.clone()));
                        module
                            .typealias_declarations
                            .insert((package.clone(), alias.name.clone()), (index, alias));
                    }
                    Declaration::Function(function) => {
                        if let Some(name) = &function.name {
                            module.callables.insert((package.clone(), name.clone()));
                        }
                        module
                            .functions
                            .entry(package.clone())
                            .or_default()
                            .push((index, function));
                    }
                    Declaration::Property(property) => {
                        module
                            .callables
                            .insert((package.clone(), property.name.clone()));
                        module
                            .properties
                            .entry(package.clone())
                            .or_default()
                            .push((index, property));
                    }
                }
            }
        }
        module
    }

    fn add_class(
        &mut self,
        file: usize,
        declaration: &'a ClassDeclaration,
        id: ClassId,
        outer: Option<ClassId>,
    ) {
        if let Some(body) = &declaration.body {
            for member in &body.members {
                if let Member::Declaration(Declaration::Class(nested)) = member {
                    let nested_id = id.nested(class_name(nested));
                    self.add_class(file, nested, nested_id, Some(id.clone()));
                }
            }
        }
        self.classes.insert(
            id,
            SourceClass {
                file,
                declaration,
                outer,
            },
        );
    }

    /// The names of the classes nested directly in a source class.
    pub fn nested_names(&self, id: &ClassId) -> Vec<&'a str> {
        let Some(class) = self.classes.get(id) else {
            return Vec::new();
        };
        let Some(body) = &class.declaration.body else {
            return Vec::new();
        };
        body.members
            .iter()
            .filter_map(|member| match member {
                Member::Declaration(Declaration::Class(nested)) => Some(class_name(nested)),
                _ => None,
            })
            .collect()
    }

    /// The companion object of a source class, if it has one.
    pub fn companion(&self, id: &ClassId) -> Option<ClassId> {
        let class = self.classes.get(id)?;
        let body = class.declaration.body.as_ref()?;
        body.members.iter().find_map(|member| match member {
            Member::Declaration(Declaration::Class(nested))
                if nested.kind == ClassKind::Object && nested.modifiers.has("companion") =>
            {
                Some(id.nested(class_name(nested)))
            }
            _ => None,
        })
    }
}
