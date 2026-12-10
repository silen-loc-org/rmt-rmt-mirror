//! Resolution of the types written in the sources: every type reference and import names a class,
//! a typealias or a type parameter.
//!
//! Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/scopes/ImportingScopes.kt
//! (`computeImportingScopes`): the scopes, from lowest priority to highest, are the default star
//! imports (high, then the low-priority `java.lang.*`), the explicit star imports, the default named
//! imports of built-in classifiers, the file's package, and the explicit simple imports. Inside them
//! come the type parameters, local classes and the classes the reference is nested in.
//! Default imports: core/compiler.common/src/org/jetbrains/kotlin/resolve/DefaultImportsProvider.kt
//! and compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/resolve/FirJvmDefaultImportsProvider.kt.

use kt_parse::ast::*;

use crate::classpath::Classpath;
use crate::module::{SourceModule, class_name};
use crate::names::ClassId;

/// The packages imported with `*` by default, in order (`DefaultImportsProvider.defaultImports`
/// and the JVM's `kotlin.jvm.*`).
const DEFAULT_STAR_IMPORTS: &[&str] = &[
    "kotlin",
    "kotlin.annotation",
    "kotlin.collections",
    "kotlin.ranges",
    "kotlin.sequences",
    "kotlin.text",
    "kotlin.io",
    "kotlin.comparisons",
    "kotlin.jvm",
];

/// The low-priority default import (`FirJvmDefaultImportsProvider.defaultLowPriorityImports`).
const LOW_PRIORITY_STAR_IMPORT: &str = "java.lang";

/// The built-in packages whose classifiers are imported by name
/// (`StandardClassIds.builtInsPackagesWithDefaultNamedImport`).
const DEFAULT_NAMED_IMPORT_PACKAGES: &[&str] = &[
    "kotlin",
    "kotlin.collections",
    "kotlin.ranges",
    "kotlin.annotation",
];

/// What a type name refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Classifier {
    Class(ClassId),
    /// A typealias, by package and name.
    TypeAlias(String, String),
    TypeParameter(String),
}

/// A type reference or import that names nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unresolved {
    pub file: usize,
    pub line: u32,
    pub name: String,
}

pub struct Resolver<'a> {
    module: &'a SourceModule<'a>,
    classpath: &'a Classpath,
}

/// What a reference inside a file can see besides the file's imports.
#[derive(Default, Clone)]
struct Scope {
    type_parameters: Vec<String>,
    /// The local classes of the enclosing blocks, by simple name: the registered id of a local
    /// class of a top-level function (`MainKt$countDown.Tick`), else `<local>`.
    local_classes: Vec<(String, ClassId)>,
    /// The classes the reference is in, outermost first.
    classes: Vec<ClassId>,
}

impl<'a> Resolver<'a> {
    pub fn new(module: &'a SourceModule<'a>, classpath: &'a Classpath) -> Self {
        Resolver { module, classpath }
    }

    fn class_exists(&self, id: &ClassId) -> bool {
        self.module.classes.contains_key(id) || self.classpath.has_class(id)
    }

    fn package_exists(&self, package: &str) -> bool {
        self.module.packages.contains(package) || self.classpath.has_package(package)
    }

    fn classifier_in_package(
        &self,
        package: &str,
        name: &str,
    ) -> Result<Option<Classifier>, String> {
        let id = ClassId::new(package, name);
        if self.class_exists(&id) {
            return Ok(Some(Classifier::Class(id)));
        }
        if self
            .module
            .typealiases
            .contains(&(package.to_owned(), name.to_owned()))
            || self.classpath.has_typealias(package, name)?
        {
            return Ok(Some(Classifier::TypeAlias(
                package.to_owned(),
                name.to_owned(),
            )));
        }
        Ok(None)
    }

    /// A class nested in `outer` under `name`, or in one of the source supertypes of `outer`.
    fn nested_classifier(
        &self,
        outer: &ClassId,
        name: &str,
        depth: usize,
    ) -> Result<Option<ClassId>, String> {
        let id = outer.nested(name);
        if self.class_exists(&id) {
            return Ok(Some(id));
        }
        if depth > 8 {
            return Ok(None);
        }
        let Some(class) = self.module.classes.get(outer) else {
            return Ok(None);
        };
        let file = class.file;
        let mut scope = Scope::default();
        let mut enclosing = class.outer.clone();
        while let Some(id) = enclosing {
            scope.classes.insert(0, id.clone());
            enclosing = self.module.classes.get(&id).and_then(|c| c.outer.clone());
        }
        for supertype in &class.declaration.supertypes {
            if let TypeRef::Named { parts, .. } = &supertype.ty
                && let Some(Classifier::Class(super_id)) =
                    self.resolve_parts(parts, file, &scope, depth + 1)?
                && let Some(found) = self.nested_classifier(&super_id, name, depth + 1)?
            {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// A classifier named by an import path: a package and a class (possibly nested), or a typealias.
    fn classifier_at_path(&self, path: &[String]) -> Result<Option<Classifier>, String> {
        for split in (1..path.len()).rev() {
            let package = path[..split].join(".");
            if !self.package_exists(&package) {
                continue;
            }
            let Some(mut found) = self.classifier_in_package(&package, &path[split])? else {
                continue;
            };
            for part in &path[split + 1..] {
                let Classifier::Class(id) = &found else {
                    return Ok(None);
                };
                let nested = id.nested(part);
                if !self.class_exists(&nested) {
                    return Ok(None);
                }
                found = Classifier::Class(nested);
            }
            return Ok(Some(found));
        }
        if path.len() == 1 {
            return self.classifier_in_package("", &path[0]);
        }
        Ok(None)
    }

    /// The classifier a simple name refers to in a file and scope.
    fn resolve_simple(
        &self,
        name: &str,
        file: usize,
        scope: &Scope,
        depth: usize,
    ) -> Result<Option<Classifier>, String> {
        if scope.type_parameters.iter().rev().any(|p| p == name) {
            return Ok(Some(Classifier::TypeParameter(name.to_owned())));
        }
        if let Some((_, id)) = scope.local_classes.iter().rev().find(|(c, _)| c == name) {
            return Ok(Some(Classifier::Class(id.clone())));
        }
        for class in scope.classes.iter().rev() {
            if self.module.simple_name(class) == name && self.module.classes.contains_key(class) {
                return Ok(Some(Classifier::Class(class.clone())));
            }
            if let Some(found) = self.nested_classifier(class, name, depth)? {
                return Ok(Some(Classifier::Class(found)));
            }
        }
        let source = &self.module.files[file];
        for import in &source.file.imports {
            if import.star {
                continue;
            }
            let visible = import
                .alias
                .as_deref()
                .unwrap_or_else(|| import.path.last().map(String::as_str).unwrap_or_default());
            if visible == name
                && let Some(found) = self.classifier_at_path(&import.path)?
            {
                return Ok(Some(found));
            }
        }
        let package = source.package();
        if let Some(found) = self.classifier_in_package(&package, name)? {
            return Ok(Some(found));
        }
        for builtin_package in DEFAULT_NAMED_IMPORT_PACKAGES {
            let id = ClassId::new(*builtin_package, name);
            if self.classpath.is_builtin(&id) {
                return Ok(Some(Classifier::Class(id)));
            }
        }
        for import in &source.file.imports {
            if !import.star {
                continue;
            }
            let path = import.path.join(".");
            if let Some(found) = self.classifier_in_package(&path, name)? {
                return Ok(Some(found));
            }
            if let Some(Classifier::Class(id)) = self.classifier_at_path(&import.path)? {
                let nested = id.nested(name);
                if self.class_exists(&nested) {
                    return Ok(Some(Classifier::Class(nested)));
                }
            }
        }
        for package in DEFAULT_STAR_IMPORTS
            .iter()
            .chain([&LOW_PRIORITY_STAR_IMPORT])
        {
            if let Some(found) = self.classifier_in_package(package, name)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// The classifier a possibly qualified type name refers to: the first part as a classifier
    /// followed by nested classes, or a package followed by a class.
    fn resolve_parts(
        &self,
        parts: &[TypePart],
        file: usize,
        scope: &Scope,
        depth: usize,
    ) -> Result<Option<Classifier>, String> {
        let names: Vec<String> = parts.iter().map(|part| part.name.clone()).collect();
        if let Some(first) = self.resolve_simple(&names[0], file, scope, depth)? {
            let mut found = first;
            for name in &names[1..] {
                let Classifier::Class(id) = &found else {
                    return Ok(None);
                };
                match self.nested_classifier(id, name, depth)? {
                    Some(nested) => found = Classifier::Class(nested),
                    None => return Ok(None),
                }
            }
            return Ok(Some(found));
        }
        if names.len() > 1 {
            return self.classifier_at_path(&names);
        }
        Ok(None)
    }

    /// Whether an import names something: a classifier, a top-level callable of a package, a
    /// member of a class (such as an enum entry), or a package for `*`.
    fn import_resolves(&self, import: &Import) -> Result<bool, String> {
        let path = &import.path;
        if import.star {
            return Ok(
                self.package_exists(&path.join(".")) || self.classifier_at_path(path)?.is_some()
            );
        }
        if self.classifier_at_path(path)?.is_some() {
            return Ok(true);
        }
        let (last, prefix) = path
            .split_last()
            .expect("the parser starts every import path with a name (parser.rs `import`)");
        let package = prefix.join(".");
        if self
            .module
            .callables
            .contains(&(package.clone(), last.clone()))
        {
            return Ok(true);
        }
        if self.package_exists(&package) && self.classpath_callable_exists(&package, last)? {
            return Ok(true);
        }
        Ok(matches!(
            self.classifier_at_path(prefix)?,
            Some(Classifier::Class(_))
        ))
    }

    fn classpath_callable_exists(&self, package: &str, name: &str) -> Result<bool, String> {
        self.classpath.has_callable(package, name)
    }

    /// The classifier a type name refers to, seen from inside `classes` (outermost first) with
    /// these type parameters in scope.
    pub fn classifier_in(
        &self,
        parts: &[TypePart],
        file: usize,
        type_parameters: &[String],
        classes: &[ClassId],
    ) -> Result<Option<Classifier>, String> {
        let scope = Scope {
            type_parameters: type_parameters.to_vec(),
            local_classes: Vec::new(),
            classes: classes.to_vec(),
        };
        self.resolve_parts(parts, file, &scope, 0)
    }

    /// The classifier a (possibly qualified) type name refers to at the top level of a file.
    pub fn classifier_at_top_level(
        &self,
        file: usize,
        name: &[&str],
    ) -> Result<Option<Classifier>, String> {
        let parts: Vec<TypePart> = name
            .iter()
            .map(|part| TypePart {
                name: (*part).to_owned(),
                arguments: Vec::new(),
            })
            .collect();
        self.resolve_parts(&parts, file, &Scope::default(), 0)
    }

    /// Every import and written type in the module that names nothing.
    pub fn unresolved(&self) -> Result<Vec<Unresolved>, String> {
        let mut walker = Walker {
            resolver: self,
            file: 0,
            found: Vec::new(),
            error: None,
        };
        for (index, source) in self.module.files.iter().enumerate() {
            walker.file = index;
            for import in &source.file.imports {
                if !self.import_resolves(import)? {
                    walker.found.push(Unresolved {
                        file: index,
                        line: import.line,
                        name: format!("import {}", import.path.join(".")),
                    });
                }
            }
            for annotation in &source.file.annotations {
                walker.annotation(annotation, &Scope::default());
            }
            let package = source.package();
            for declaration in &source.file.declarations {
                walker.declaration(declaration, &Scope::default(), Some(&package));
            }
        }
        match walker.error {
            Some(error) => Err(error),
            None => Ok(walker.found),
        }
    }
}

struct Walker<'r, 'a> {
    resolver: &'r Resolver<'a>,
    file: usize,
    found: Vec<Unresolved>,
    error: Option<String>,
}

impl Walker<'_, '_> {
    fn ty(&mut self, ty: &TypeRef, scope: &Scope) {
        match ty {
            TypeRef::Named { parts, line, .. } => {
                match self.resolver.resolve_parts(parts, self.file, scope, 0) {
                    Ok(Some(_)) => {}
                    Ok(None) => self.found.push(Unresolved {
                        file: self.file,
                        line: *line,
                        name: parts
                            .iter()
                            .map(|part| part.name.as_str())
                            .collect::<Vec<_>>()
                            .join("."),
                    }),
                    Err(error) => self.error = Some(error),
                }
                for part in parts {
                    for argument in &part.arguments {
                        if let TypeArgument::Type { ty, .. } = argument {
                            self.ty(ty, scope);
                        }
                    }
                }
            }
            TypeRef::Function {
                modifiers,
                receiver,
                parameters,
                result,
                ..
            } => {
                self.modifiers(modifiers, scope);
                if let Some(receiver) = receiver {
                    self.ty(receiver, scope);
                }
                for parameter in parameters {
                    self.ty(&parameter.ty, scope);
                }
                self.ty(result, scope);
            }
        }
    }

    fn annotation(&mut self, annotation: &Annotation, scope: &Scope) {
        self.ty(&annotation.ty, scope);
        for argument in &annotation.arguments {
            self.expr(&argument.value, scope);
        }
    }

    fn modifiers(&mut self, modifiers: &Modifiers, scope: &Scope) {
        for annotation in &modifiers.annotations {
            self.annotation(annotation, scope);
        }
    }

    fn type_parameters(&mut self, parameters: &[TypeParameter], scope: &mut Scope) {
        for parameter in parameters {
            scope.type_parameters.push(parameter.name.clone());
        }
        for parameter in parameters {
            self.modifiers(&parameter.modifiers, scope);
            if let Some(bound) = &parameter.bound {
                self.ty(bound, scope);
            }
        }
    }

    fn constraints(&mut self, constraints: &[TypeConstraint], scope: &Scope) {
        for constraint in constraints {
            self.ty(&constraint.bound, scope);
        }
    }

    fn parameters(&mut self, parameters: &[Parameter], scope: &Scope) {
        for parameter in parameters {
            self.modifiers(&parameter.modifiers, scope);
            if let Some(ty) = &parameter.ty {
                self.ty(ty, scope);
            }
            if let Some(default) = &parameter.default {
                self.expr(default, scope);
            }
        }
    }

    /// A declaration; `package` is set for top-level declarations, whose classes have that package.
    fn declaration(&mut self, declaration: &Declaration, scope: &Scope, package: Option<&str>) {
        match declaration {
            Declaration::Class(class) => {
                let id = match (package, scope.classes.last()) {
                    (Some(package), _) => Some(ClassId::new(package, class_name(class))),
                    (None, Some(outer)) => Some(outer.nested(class_name(class))),
                    (None, None) => None,
                };
                self.class(class, id, scope);
            }
            Declaration::Function(function) => self.function(function, scope),
            Declaration::Property(property) => {
                let mut scope = scope.clone();
                self.modifiers(&property.modifiers, &scope);
                self.type_parameters(&property.type_parameters, &mut scope);
                self.constraints(&property.constraints, &scope);
                if let Some(receiver) = &property.receiver {
                    self.ty(receiver, &scope);
                }
                if let Some(ty) = &property.ty {
                    self.ty(ty, &scope);
                }
                if let Some(value) = &property.initializer {
                    self.expr(value, &scope);
                }
                if let Some(value) = &property.delegate {
                    self.expr(value, &scope);
                }
                for accessor in [&property.getter, &property.setter].into_iter().flatten() {
                    self.modifiers(&accessor.modifiers, &scope);
                    if let Some(parameter) = &accessor.parameter {
                        self.parameters(std::slice::from_ref(parameter), &scope);
                    }
                    if let Some(ty) = &accessor.return_type {
                        self.ty(ty, &scope);
                    }
                    if let Some(body) = &accessor.body {
                        self.function_body(body, &scope);
                    }
                }
            }
            Declaration::TypeAlias(alias) => {
                let mut scope = scope.clone();
                self.modifiers(&alias.modifiers, &scope);
                self.type_parameters(&alias.type_parameters, &mut scope);
                self.ty(&alias.ty, &scope);
            }
        }
    }

    /// A class; `id` is `None` for a local class, which has no nested-class scope of its own here.
    fn class(&mut self, class: &ClassDeclaration, id: Option<ClassId>, outer: &Scope) {
        self.modifiers(&class.modifiers, outer);
        let mut scope = outer.clone();
        if let Some(id) = &id {
            scope.classes.push(id.clone());
        }
        // Supertypes see the outer scope and the class's type parameters, not its nested classes.
        let mut header = outer.clone();
        self.type_parameters(&class.type_parameters, &mut header);
        for parameter in &class.type_parameters {
            scope.type_parameters.push(parameter.name.clone());
        }
        self.constraints(&class.constraints, &header);
        for supertype in &class.supertypes {
            self.ty(&supertype.ty, &header);
            if let Some(arguments) = &supertype.arguments {
                for argument in arguments {
                    self.expr(&argument.value, &scope);
                }
            }
            if let Some(delegate) = &supertype.delegate {
                self.expr(delegate, &scope);
            }
        }
        if let Some(constructor) = &class.primary_constructor {
            self.modifiers(&constructor.modifiers, &scope);
            self.parameters(&constructor.parameters, &scope);
        }
        if let Some(body) = &class.body {
            self.class_body(body, &scope);
        }
    }

    fn class_body(&mut self, body: &ClassBody, scope: &Scope) {
        for entry in &body.enum_entries {
            for annotation in &entry.annotations {
                self.annotation(annotation, scope);
            }
            if let Some(arguments) = &entry.arguments {
                for argument in arguments {
                    self.expr(&argument.value, scope);
                }
            }
            if let Some(body) = &entry.body {
                self.class_body(body, scope);
            }
        }
        for member in &body.members {
            match member {
                Member::Declaration(declaration) => self.declaration(declaration, scope, None),
                Member::Initializer(block) => self.block(block, scope),
                Member::SecondaryConstructor(constructor) => {
                    self.modifiers(&constructor.modifiers, scope);
                    self.parameters(&constructor.parameters, scope);
                    if let Some(delegation) = &constructor.delegation {
                        for argument in &delegation.arguments {
                            self.expr(&argument.value, scope);
                        }
                    }
                    if let Some(body) = &constructor.body {
                        self.block(body, scope);
                    }
                }
            }
        }
    }

    fn function(&mut self, function: &FunctionDeclaration, scope: &Scope) {
        let mut scope = scope.clone();
        self.modifiers(&function.modifiers, &scope);
        self.type_parameters(&function.type_parameters, &mut scope);
        self.constraints(&function.constraints, &scope);
        if let Some(receiver) = &function.receiver {
            self.ty(receiver, &scope);
        }
        self.parameters(&function.parameters, &scope);
        if let Some(ty) = &function.return_type {
            self.ty(ty, &scope);
        }
        if let Some(body) = &function.body {
            self.function_body(body, &scope);
        }
    }

    fn function_body(&mut self, body: &FunctionBody, scope: &Scope) {
        match body {
            FunctionBody::Block(block) => self.block(block, scope),
            FunctionBody::Expression(expr) => self.expr(expr, scope),
        }
    }

    fn block(&mut self, block: &Block, scope: &Scope) {
        let mut scope = scope.clone();
        for statement in &block.statements {
            if let Statement::Declaration(Declaration::Class(class)) = statement {
                let id = self
                    .resolver
                    .module
                    .local_classes
                    .get(&std::ptr::from_ref(class.as_ref()))
                    .cloned()
                    .unwrap_or_else(|| ClassId::new("<local>", class_name(class)));
                scope.local_classes.push((class_name(class).to_owned(), id));
            }
        }
        for statement in &block.statements {
            self.statement(statement, &scope);
        }
    }

    fn statement(&mut self, statement: &Statement, scope: &Scope) {
        match statement {
            Statement::Declaration(Declaration::Class(class)) => self.class(class, None, scope),
            Statement::Declaration(declaration) => self.declaration(declaration, scope, None),
            Statement::Destructuring { value, .. } => self.expr(value, scope),
            Statement::Expression(expr) => self.expr(expr, scope),
            Statement::Assignment { target, value, .. } => {
                self.expr(target, scope);
                self.expr(value, scope);
            }
            Statement::For {
                variable,
                iterable,
                body,
                ..
            } => {
                if let LoopVariable::Name { ty: Some(ty), .. } = variable {
                    self.ty(ty, scope);
                }
                self.expr(iterable, scope);
                self.expr(body, scope);
            }
            Statement::While {
                condition, body, ..
            }
            | Statement::DoWhile {
                condition, body, ..
            } => {
                self.expr(condition, scope);
                self.expr(body, scope);
            }
        }
    }

    fn lambda(&mut self, lambda: &Lambda, scope: &Scope) {
        for parameter in &lambda.parameters {
            if let LambdaParameter::Name { ty: Some(ty), .. } = parameter {
                self.ty(ty, scope);
            }
        }
        self.block(&lambda.body, scope);
    }

    fn expr(&mut self, expr: &Expr, scope: &Scope) {
        match expr {
            Expr::Integer { .. }
            | Expr::Real { .. }
            | Expr::Char { .. }
            | Expr::Boolean { .. }
            | Expr::Null { .. }
            | Expr::Name { .. }
            | Expr::This { .. }
            | Expr::Break { .. }
            | Expr::Continue { .. } => {}
            Expr::String { parts, .. } => {
                for part in parts {
                    if let StringPart::Expression(expr) = part {
                        self.expr(expr, scope);
                    }
                }
            }
            Expr::Super { ty, .. } => {
                if let Some(ty) = ty {
                    self.ty(ty, scope);
                }
            }
            Expr::Parenthesized(inner) => self.expr(inner, scope),
            Expr::Call {
                callee,
                type_arguments,
                arguments,
                trailing_lambda,
                ..
            } => {
                self.expr(callee, scope);
                for argument in type_arguments {
                    if let TypeArgument::Type { ty, .. } = argument {
                        self.ty(ty, scope);
                    }
                }
                for argument in arguments {
                    self.expr(&argument.value, scope);
                }
                if let Some(lambda) = trailing_lambda {
                    self.lambda(lambda, scope);
                }
            }
            Expr::Index {
                receiver, indices, ..
            } => {
                self.expr(receiver, scope);
                for index in indices {
                    self.expr(index, scope);
                }
            }
            Expr::Member { receiver, .. } => self.expr(receiver, scope),
            Expr::Prefix { operand, .. } | Expr::Postfix { operand, .. } => {
                self.expr(operand, scope);
            }
            Expr::Binary { left, right, .. } => {
                self.expr(left, scope);
                self.expr(right, scope);
            }
            Expr::Is { value, ty, .. } | Expr::As { value, ty, .. } => {
                self.expr(value, scope);
                self.ty(ty, scope);
            }
            Expr::Lambda(lambda) => self.lambda(lambda, scope),
            Expr::AnonymousFunction(function) => self.function(function, scope),
            Expr::Object {
                supertypes, body, ..
            } => {
                for supertype in supertypes {
                    self.ty(&supertype.ty, scope);
                    if let Some(arguments) = &supertype.arguments {
                        for argument in arguments {
                            self.expr(&argument.value, scope);
                        }
                    }
                    if let Some(delegate) = &supertype.delegate {
                        self.expr(delegate, scope);
                    }
                }
                if let Some(body) = body {
                    self.class_body(body, scope);
                }
            }
            Expr::If {
                condition,
                then,
                otherwise,
                ..
            } => {
                self.expr(condition, scope);
                self.expr(then, scope);
                if let Some(otherwise) = otherwise {
                    self.expr(otherwise, scope);
                }
            }
            Expr::When {
                subject, entries, ..
            } => {
                if let Some(subject) = subject {
                    match subject.as_ref() {
                        WhenSubject::Expression(expr) => self.expr(expr, scope),
                        WhenSubject::Variable { ty, value, .. } => {
                            if let Some(ty) = ty {
                                self.ty(ty, scope);
                            }
                            self.expr(value, scope);
                        }
                    }
                }
                for entry in entries {
                    for condition in &entry.conditions {
                        match condition {
                            WhenCondition::Expression(expr) => self.expr(expr, scope),
                            WhenCondition::In { range, .. } => self.expr(range, scope),
                            WhenCondition::Is { ty, .. } => self.ty(ty, scope),
                        }
                    }
                    self.expr(&entry.body, scope);
                }
            }
            Expr::Try {
                body,
                catches,
                finally,
                ..
            } => {
                self.block(body, scope);
                for catch in catches {
                    self.ty(&catch.ty, scope);
                    self.block(&catch.body, scope);
                }
                if let Some(finally) = finally {
                    self.block(finally, scope);
                }
            }
            Expr::Throw { value, .. } => self.expr(value, scope),
            Expr::Return { value, .. } => {
                if let Some(value) = value {
                    self.expr(value, scope);
                }
            }
            Expr::CallableReference { receiver, .. } => {
                if let Some(receiver) = receiver {
                    self.expr(receiver, scope);
                }
            }
            Expr::ClassLiteral { receiver, .. } => self.expr(receiver, scope),
            Expr::Labeled { value, .. } => self.expr(value, scope),
            Expr::Annotated { annotations, value } => {
                for annotation in annotations {
                    self.annotation(annotation, scope);
                }
                self.expr(value, scope);
            }
            Expr::Block(block) => self.block(block, scope),
            Expr::Statement(statement) => self.statement(statement, scope),
        }
    }
}
