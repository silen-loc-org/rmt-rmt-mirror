//! A recursive-descent parser for Kotlin, following upstream's PSI parser.
//!
//! Kotlin: compiler/psi/parser/src/org/jetbrains/kotlin/parsing/KotlinParsing.java (declarations,
//! types) and KotlinExpressionParsing.java (expressions); precedence from
//! compiler/psi/psi-api/src/org/jetbrains/kotlin/lang/BinaryOperationPrecedence.kt.
//!
//! Newlines: inside `(`, `[` and `<...>` they are ignored, inside `{` they count. A newline ends a
//! binary or postfix expression unless the next token is one of `.`, `?.`, `:`, `as`, `as?`, `?:`,
//! `&&`, `||` (`ALLOW_NEWLINE_OPERATIONS`).

use crate::ParseError;
use crate::ast::*;
use crate::lexer::{LexPart, Tok, Token};

const MODIFIER_WORDS: &[&str] = &[
    "public",
    "private",
    "protected",
    "internal",
    "open",
    "final",
    "abstract",
    "sealed",
    "override",
    "data",
    "enum",
    "annotation",
    "inner",
    "value",
    "companion",
    "inline",
    "noinline",
    "crossinline",
    "reified",
    "vararg",
    "lateinit",
    "const",
    "external",
    "tailrec",
    "operator",
    "infix",
    "suspend",
    "expect",
    "actual",
    "out",
];

/// Binary precedences, lowest number binds tightest (`BinaryOperationPrecedence` order).
const AS: u8 = 0;
const MULTIPLICATIVE: u8 = 1;
const ADDITIVE: u8 = 2;
const RANGE: u8 = 3;
const INFIX: u8 = 4;
const ELVIS: u8 = 5;
const IN_OR_IS: u8 = 6;
const COMPARISON: u8 = 7;
const EQUALITY: u8 = 8;
const CONJUNCTION: u8 = 9;
const DISJUNCTION: u8 = 10;
const ASSIGNMENT: u8 = 11;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    /// Whether newlines count, innermost last.
    newlines: Vec<bool>,
    /// In the expression after `by` in a class header: a `{` is the class body, not a lambda.
    by_clause: bool,
}

type Result<T> = std::result::Result<T, ParseError>;

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser {
            tokens,
            pos: 0,
            newlines: vec![true],
            by_clause: false,
        }
    }

    // ---- token helpers ----

    fn token(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn tok(&self) -> &Tok {
        &self.token().tok
    }

    fn look(&self, ahead: usize) -> &Token {
        &self.tokens[(self.pos + ahead).min(self.tokens.len() - 1)]
    }

    fn line(&self) -> u32 {
        self.token().line
    }

    fn last_line(&self) -> u32 {
        self.tokens[self.pos.saturating_sub(1)].line
    }

    fn advance(&mut self) -> Token {
        let token = self.token().clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        token
    }

    fn at_op(&self, op: &str) -> bool {
        matches!(self.tok(), Tok::Op(o) if *o == op)
    }

    fn at_word(&self, word: &str) -> bool {
        matches!(self.tok(), Tok::Word(w) if *w == word)
    }

    fn at_ident(&self, name: &str) -> bool {
        matches!(self.tok(), Tok::Ident(n) if n == name)
    }

    fn at_eof(&self) -> bool {
        *self.tok() == Tok::Eof
    }

    fn at_name(&self) -> bool {
        matches!(self.tok(), Tok::Ident(_) | Tok::Quoted(_))
    }

    /// A newline before the current token, where newlines count.
    fn newline(&self) -> bool {
        self.token().newline_before && *self.newlines.last().expect("never empty")
    }

    fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError {
            line: self.line(),
            message: message.into(),
        }
    }

    fn expect_op(&mut self, op: &str) -> Result<Token> {
        if self.at_op(op) {
            Ok(self.advance())
        } else {
            Err(self.error(format!("expected `{op}`, found {}", describe(self.tok()))))
        }
    }

    fn expect_word(&mut self, word: &str) -> Result<Token> {
        if self.at_word(word) {
            Ok(self.advance())
        } else {
            Err(self.error(format!("expected `{word}`, found {}", describe(self.tok()))))
        }
    }

    fn name(&mut self) -> Result<String> {
        match self.tok().clone() {
            Tok::Ident(name) | Tok::Quoted(name) => {
                self.advance();
                Ok(name)
            }
            other => Err(self.error(format!("expected a name, found {}", describe(&other)))),
        }
    }

    fn eat_op(&mut self, op: &str) -> bool {
        if self.at_op(op) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn with_newlines<T>(
        &mut self,
        enabled: bool,
        f: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        self.newlines.push(enabled);
        let by_clause = std::mem::replace(&mut self.by_clause, false);
        let result = f(self);
        self.by_clause = by_clause;
        self.newlines.pop();
        result
    }

    /// Runs `f`; on failure the position goes back to where it was and `None` is returned.
    fn attempt<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Option<T> {
        let pos = self.pos;
        let depth = self.newlines.len();
        let by_clause = self.by_clause;
        match f(self) {
            Ok(value) => Some(value),
            Err(_) => {
                self.pos = pos;
                self.newlines.truncate(depth);
                self.by_clause = by_clause;
                None
            }
        }
    }

    fn skip_semicolons(&mut self) {
        while self.at_op(";") {
            self.advance();
        }
    }

    /// The end of a statement or declaration: a newline, `;`, or a closing token.
    fn end_of_statement(&mut self) -> Result<()> {
        if self.at_op(";") {
            self.skip_semicolons();
            return Ok(());
        }
        if self.token().newline_before || self.at_op("}") || self.at_eof() || self.at_op(")") {
            return Ok(());
        }
        Err(self.error(format!(
            "expected the end of the statement, found {}",
            describe(self.tok())
        )))
    }

    // ---- file ----

    pub fn file(&mut self) -> Result<File> {
        let mut annotations = Vec::new();
        while self.at_op("@") && matches!(&self.look(1).tok, Tok::Ident(n) if n == "file") {
            annotations.extend(self.annotation_group()?);
        }
        let mut package = Vec::new();
        if self.at_word("package") {
            self.advance();
            package = self.dotted_name()?;
            self.end_of_statement()?;
        }
        let mut imports = Vec::new();
        while self.at_ident("import") {
            let line = self.advance().line;
            let mut path = vec![self.name()?];
            let mut star = false;
            while self.at_op(".") {
                self.advance();
                if self.eat_op("*") {
                    star = true;
                    break;
                }
                path.push(self.name()?);
            }
            let alias = if self.at_word("as") {
                self.advance();
                Some(self.name()?)
            } else {
                None
            };
            imports.push(Import {
                path,
                star,
                alias,
                line,
            });
            self.end_of_statement()?;
        }
        let mut declarations = Vec::new();
        self.skip_semicolons();
        while !self.at_eof() {
            let modifiers = self.modifiers()?;
            declarations.push(self.declaration(modifiers, false)?);
            self.end_of_statement()?;
        }
        Ok(File {
            annotations,
            package,
            imports,
            declarations,
        })
    }

    fn dotted_name(&mut self) -> Result<Vec<String>> {
        let mut parts = vec![self.name()?];
        while self.at_op(".") && matches!(self.look(1).tok, Tok::Ident(_) | Tok::Quoted(_)) {
            self.advance();
            parts.push(self.name()?);
        }
        Ok(parts)
    }

    // ---- modifiers and annotations ----

    fn modifiers(&mut self) -> Result<Modifiers> {
        let mut modifiers = Modifiers::default();
        loop {
            if self.at_op("@") {
                modifiers.annotations.extend(self.annotation_group()?);
                continue;
            }
            let word = match self.tok() {
                Tok::Ident(name) if MODIFIER_WORDS.contains(&name.as_str()) => name.clone(),
                Tok::Word("fun") if matches!(self.look(1).tok, Tok::Word("interface")) => {
                    "fun".to_owned()
                }
                _ => return Ok(modifiers),
            };
            let next = &self.look(1).tok;
            let continues = matches!(
                next,
                Tok::Word("fun" | "val" | "var" | "class" | "interface" | "object" | "typealias")
                    | Tok::Ident(_)
                    | Tok::Quoted(_)
                    | Tok::Op("@")
            );
            if !continues {
                return Ok(modifiers);
            }
            self.advance();
            modifiers.keywords.push(word);
        }
    }

    /// An annotation, or a bracketed group of them (`@[A B(x)]`), which share a use-site target.
    fn annotation_group(&mut self) -> Result<Vec<Annotation>> {
        let is_group = matches!(self.look(1).tok, Tok::Op("["))
            || (matches!(self.look(2).tok, Tok::Op(":"))
                && matches!(self.look(3).tok, Tok::Op("[")));
        if !is_group {
            return Ok(vec![self.annotation()?]);
        }
        let line = self.expect_op("@")?.line;
        let target = if self.at_name() {
            let target = self.name()?;
            self.expect_op(":")?;
            Some(target)
        } else {
            None
        };
        self.expect_op("[")?;
        self.with_newlines(false, |p| {
            let mut annotations = Vec::new();
            while !p.at_op("]") {
                let ty = p.user_type()?;
                let arguments = if p.at_op("(") {
                    p.value_arguments()?
                } else {
                    Vec::new()
                };
                annotations.push(Annotation {
                    target: target.clone(),
                    ty,
                    arguments,
                    line,
                });
            }
            p.expect_op("]")?;
            Ok(annotations)
        })
    }

    fn annotation(&mut self) -> Result<Annotation> {
        let line = self.expect_op("@")?.line;
        let target = if matches!(self.look(1).tok, Tok::Op(":"))
            && !self.look(1).space_before
            && self.at_name()
        {
            let target = self.name()?;
            self.advance();
            Some(target)
        } else {
            None
        };
        let ty = self.user_type()?;
        let arguments = if self.at_op("(") && !self.token().newline_before {
            self.value_arguments()?
        } else {
            Vec::new()
        };
        Ok(Annotation {
            target,
            ty,
            arguments,
            line,
        })
    }

    // ---- declarations ----

    /// A declaration after its modifiers. `local` is a declaration inside a block.
    fn declaration(&mut self, modifiers: Modifiers, local: bool) -> Result<Declaration> {
        match self.tok() {
            Tok::Word("class") | Tok::Word("interface") | Tok::Word("object") => {
                Ok(Declaration::Class(Box::new(self.class(modifiers)?)))
            }
            Tok::Word("fun") => Ok(Declaration::Function(Box::new(self.function(modifiers)?))),
            Tok::Word("val") | Tok::Word("var") => Ok(Declaration::Property(Box::new(
                self.property(modifiers, local)?,
            ))),
            Tok::Word("typealias") => {
                let line = self.advance().line;
                let name = self.name()?;
                let type_parameters = self.type_parameters()?;
                self.expect_op("=")?;
                let ty = self.type_ref()?;
                Ok(Declaration::TypeAlias(Box::new(TypeAliasDeclaration {
                    modifiers,
                    name,
                    type_parameters,
                    ty,
                    line,
                })))
            }
            other => Err(self.error(format!("expected a declaration, found {}", describe(other)))),
        }
    }

    fn class(&mut self, modifiers: Modifiers) -> Result<ClassDeclaration> {
        let start = self.advance();
        let kind = match start.tok {
            Tok::Word("class") => ClassKind::Class,
            Tok::Word("interface") => ClassKind::Interface,
            _ => ClassKind::Object,
        };
        let name = if self.at_name() {
            Some(self.name()?)
        } else {
            None
        };
        let type_parameters = self.type_parameters()?;
        let primary_constructor = self.primary_constructor()?;
        let mut supertypes = Vec::new();
        if self.at_op(":") {
            self.advance();
            supertypes = self.supertypes()?;
        }
        let constraints = self.type_constraints()?;
        let enum_class = modifiers.has("enum");
        let body = if self.at_op("{") {
            Some(self.class_body(enum_class)?)
        } else {
            None
        };
        Ok(ClassDeclaration {
            modifiers,
            kind,
            name,
            type_parameters,
            primary_constructor,
            supertypes,
            constraints,
            body,
            line: start.line,
            end_line: self.last_line(),
        })
    }

    fn primary_constructor(&mut self) -> Result<Option<PrimaryConstructor>> {
        let line = self.line();
        if self.at_op("(") {
            let parameters = self.value_parameters()?;
            return Ok(Some(PrimaryConstructor {
                modifiers: Modifiers::default(),
                parameters,
                line,
                end_line: self.last_line(),
            }));
        }
        let found = self.attempt(|p| {
            let modifiers = p.modifiers()?;
            if !p.at_ident("constructor") {
                return Err(p.error("no constructor"));
            }
            p.advance();
            let parameters = p.value_parameters()?;
            Ok(PrimaryConstructor {
                modifiers,
                parameters,
                line,
                end_line: p.last_line(),
            })
        });
        Ok(found)
    }

    fn supertypes(&mut self) -> Result<Vec<Supertype>> {
        let mut supertypes = Vec::new();
        loop {
            let line = self.line();
            let ty = self.type_ref()?;
            let mut supertype = Supertype {
                ty,
                arguments: None,
                delegate: None,
                line,
            };
            if self.at_ident("by") {
                self.advance();
                let by_clause = std::mem::replace(&mut self.by_clause, true);
                let delegate = self.expression();
                self.by_clause = by_clause;
                supertype.delegate = Some(delegate?);
            } else if self.at_op("(") {
                supertype.arguments = Some(self.value_arguments()?);
            }
            supertypes.push(supertype);
            if !self.eat_op(",") {
                return Ok(supertypes);
            }
        }
    }

    fn class_body(&mut self, enum_class: bool) -> Result<ClassBody> {
        self.expect_op("{")?;
        self.with_newlines(true, |p| {
            let mut body = ClassBody::default();
            p.skip_semicolons();
            if enum_class {
                while p.at_op("@") || (p.at_name() && p.at_enum_entry()) {
                    let mut annotations = Vec::new();
                    while p.at_op("@") {
                        annotations.extend(p.annotation_group()?);
                    }
                    let line = p.line();
                    let name = p.name()?;
                    let arguments = if p.at_op("(") {
                        Some(p.value_arguments()?)
                    } else {
                        None
                    };
                    let entry_body = if p.at_op("{") {
                        Some(p.class_body(false)?)
                    } else {
                        None
                    };
                    body.enum_entries.push(EnumEntry {
                        annotations,
                        name,
                        arguments,
                        body: entry_body,
                        line,
                    });
                    if !p.eat_op(",") {
                        break;
                    }
                }
                p.skip_semicolons();
            }
            while !p.at_op("}") {
                if p.at_eof() {
                    return Err(p.error("expected `}`"));
                }
                body.members.push(p.member()?);
                p.end_of_statement()?;
            }
            body.end_line = p.line();
            p.advance();
            Ok(body)
        })
    }

    /// Whether the name at the current position is an enum entry: it is followed by `,`, `;`, `(`,
    /// `{`, `}` or a newline, which a member's first word never is.
    fn at_enum_entry(&self) -> bool {
        let next = self.look(1);
        next.newline_before
            || matches!(
                next.tok,
                Tok::Op(",") | Tok::Op(";") | Tok::Op("(") | Tok::Op("{") | Tok::Op("}")
            )
    }

    fn member(&mut self) -> Result<Member> {
        if self.at_ident("init") && matches!(self.look(1).tok, Tok::Op("{")) {
            self.advance();
            return Ok(Member::Initializer(self.block()?));
        }
        let modifiers = self.modifiers()?;
        if self.at_ident("constructor") {
            let line = self.advance().line;
            let parameters = self.value_parameters()?;
            let delegation = if self.at_op(":") {
                self.advance();
                let line = self.line();
                let this = if self.at_word("this") {
                    true
                } else if self.at_word("super") {
                    false
                } else {
                    return Err(self.error("expected `this` or `super`"));
                };
                self.advance();
                let arguments = self.value_arguments()?;
                let end_line = self.last_line();
                Some(ConstructorDelegation {
                    this,
                    arguments,
                    line,
                    end_line,
                })
            } else {
                None
            };
            let body = if self.at_op("{") {
                Some(self.block()?)
            } else {
                None
            };
            return Ok(Member::SecondaryConstructor(Box::new(
                SecondaryConstructor {
                    modifiers,
                    parameters,
                    delegation,
                    body,
                    line,
                },
            )));
        }
        Ok(Member::Declaration(self.declaration(modifiers, false)?))
    }

    fn type_parameters(&mut self) -> Result<Vec<TypeParameter>> {
        if !self.at_op("<") {
            return Ok(Vec::new());
        }
        self.advance();
        self.with_newlines(false, |p| {
            let mut parameters = Vec::new();
            loop {
                let mut modifiers = Modifiers::default();
                loop {
                    if p.at_op("@") {
                        modifiers.annotations.extend(p.annotation_group()?);
                    } else if p.at_word("in") {
                        p.advance();
                        modifiers.keywords.push("in".to_owned());
                    } else if (p.at_ident("out") || p.at_ident("reified"))
                        && matches!(p.look(1).tok, Tok::Ident(_) | Tok::Quoted(_))
                    {
                        let Tok::Ident(word) = p.advance().tok else {
                            unreachable!()
                        };
                        modifiers.keywords.push(word);
                    } else {
                        break;
                    }
                }
                let line = p.line();
                let name = p.name()?;
                let bound = if p.eat_op(":") {
                    Some(p.type_ref()?)
                } else {
                    None
                };
                parameters.push(TypeParameter {
                    modifiers,
                    name,
                    bound,
                    line,
                });
                if !p.eat_op(",") || p.at_op(">") {
                    break;
                }
            }
            p.expect_op(">")?;
            Ok(parameters)
        })
    }

    fn type_constraints(&mut self) -> Result<Vec<TypeConstraint>> {
        let mut constraints = Vec::new();
        if !self.at_ident("where") {
            return Ok(constraints);
        }
        self.advance();
        loop {
            while self.at_op("@") {
                self.annotation_group()?;
            }
            let name = self.name()?;
            self.expect_op(":")?;
            let bound = self.type_ref()?;
            constraints.push(TypeConstraint { name, bound });
            if !self.eat_op(",") {
                return Ok(constraints);
            }
        }
    }

    /// The receiver and the name of a function or property: `Type.name`, or `name` alone. The
    /// receiver ends at the last `.` before the name (`lastDotAfterReceiver` patterns upstream).
    fn receiver_and_name(&mut self) -> Result<(Option<TypeRef>, String)> {
        if self.at_name()
            && !matches!(
                self.look(1).tok,
                Tok::Op(".") | Tok::Op("<") | Tok::Op("?") | Tok::Op("?.")
            )
        {
            return Ok((None, self.name()?));
        }
        let ty = self.type_ref()?;
        if self.at_op(".") {
            self.advance();
            return Ok((Some(ty), self.name()?));
        }
        // `String?.name`: the lexer reads `?.` as one token, the `?` of the type and the dot.
        if self.at_op("?.") {
            self.advance();
            return Ok((Some(make_nullable(ty)), self.name()?));
        }
        match ty {
            TypeRef::Named {
                mut parts,
                nullable: false,
                line,
            } if parts.len() > 1 && parts.last().is_some_and(|part| part.arguments.is_empty()) => {
                let name = parts.pop().expect("more than one part").name;
                Ok((
                    Some(TypeRef::Named {
                        parts,
                        nullable: false,
                        line,
                    }),
                    name,
                ))
            }
            TypeRef::Named {
                parts,
                nullable: false,
                ..
            } if parts.len() == 1 && parts[0].arguments.is_empty() => {
                Ok((None, parts.into_iter().next().expect("one part").name))
            }
            _ => Err(self.error("expected a name")),
        }
    }

    fn function(&mut self, modifiers: Modifiers) -> Result<FunctionDeclaration> {
        let order = self.pos as u32;
        let start = self.expect_word("fun")?;
        let mut type_parameters = self.type_parameters()?;
        let receiver_function = if self.at_op("(") {
            self.attempt(|p| {
                let (receiver, name) = p.receiver_and_name()?;
                if receiver.is_none() {
                    return Err(p.error("no receiver"));
                }
                Ok((receiver, Some(name)))
            })
        } else {
            None
        };
        let (receiver, name) = if let Some(found) = receiver_function {
            found
        } else if self.at_op("(") {
            (None, None)
        } else {
            let (receiver, name) = self.receiver_and_name()?;
            (receiver, Some(name))
        };
        if type_parameters.is_empty() {
            type_parameters = self.type_parameters()?;
        }
        let parameters = self.value_parameters()?;
        let return_type = if self.at_op(":") {
            self.advance();
            Some(self.type_ref()?)
        } else {
            None
        };
        let constraints = self.type_constraints()?;
        let body = self.function_body()?;
        Ok(FunctionDeclaration {
            modifiers,
            type_parameters,
            receiver,
            name,
            parameters,
            return_type,
            constraints,
            body,
            line: start.line,
            order,
            end_line: self.last_line(),
        })
    }

    fn function_body(&mut self) -> Result<Option<FunctionBody>> {
        if self.at_op("=") {
            self.advance();
            return Ok(Some(FunctionBody::Expression(self.expression()?)));
        }
        if self.at_op("{") {
            return Ok(Some(FunctionBody::Block(self.block()?)));
        }
        Ok(None)
    }

    fn property(&mut self, modifiers: Modifiers, local: bool) -> Result<PropertyDeclaration> {
        let order = self.pos as u32;
        let start = self.advance();
        let mutable = start.tok == Tok::Word("var");
        let type_parameters = self.type_parameters()?;
        let (receiver, name) = self.receiver_and_name()?;
        let ty = if self.at_op(":") {
            self.advance();
            Some(self.type_ref()?)
        } else {
            None
        };
        let constraints = self.type_constraints()?;
        let mut initializer = None;
        let mut delegate = None;
        if self.at_op("=") {
            self.advance();
            initializer = Some(self.expression()?);
        } else if self.at_ident("by") {
            self.advance();
            delegate = Some(self.expression()?);
        }
        let mut getter = None;
        let mut setter = None;
        if !local {
            // Kotlin: compiler/psi/parser/src/org/jetbrains/kotlin/parsing/KotlinParsing.java:parseProperty
            // A `;` followed by a newline ends the property (no accessors). Any other `;` after the
            // initializer may come before the first accessor (`var y = 0; private set`). After a `= expr`
            // accessor, a `;` may come before the next one (`parseFunctionBody` and `parsePropertyComponent`);
            // a block body takes none (`get() { } ; set(v) { }` is refused). A `;` no accessor follows is
            // left for the caller's end of statement.
            if !(self.at_op(";") && self.look(1).newline_before) {
                let mut semicolon_allowed = true;
                for _ in 0..2 {
                    let before = self.pos;
                    if semicolon_allowed && self.at_op(";") {
                        self.advance();
                    }
                    let Some((is_getter, accessor)) = self.attempt(|p| p.accessor()) else {
                        self.pos = before;
                        break;
                    };
                    semicolon_allowed = matches!(accessor.body, Some(FunctionBody::Expression(_)));
                    match (is_getter, accessor) {
                        (true, accessor) if getter.is_none() => getter = Some(accessor),
                        (false, accessor) if setter.is_none() => setter = Some(accessor),
                        _ => return Err(self.error("duplicate accessor")),
                    }
                }
            }
        }
        Ok(PropertyDeclaration {
            modifiers,
            mutable,
            type_parameters,
            receiver,
            name,
            ty,
            constraints,
            initializer,
            delegate,
            getter,
            setter,
            line: start.line,
            order,
            end_line: self.last_line(),
        })
    }

    /// A getter (`true`) or setter (`false`) of a property.
    fn accessor(&mut self) -> Result<(bool, Accessor)> {
        let modifiers = self.modifiers()?;
        let getter = if self.at_ident("get") {
            true
        } else if self.at_ident("set") {
            false
        } else {
            return Err(self.error("no accessor"));
        };
        let has_modifiers = !modifiers.keywords.is_empty() || !modifiers.annotations.is_empty();
        let line = self.advance().line;
        if !self.at_op("(") {
            if !has_modifiers && !self.at_op("=") && !self.at_op("{") {
                // A bare `get` or `set` must at least have modifiers to be an accessor.
                return Err(self.error("no accessor"));
            }
            return Ok((
                getter,
                Accessor {
                    modifiers,
                    parameter: None,
                    return_type: None,
                    body: None,
                    line,
                    end_line: line,
                },
            ));
        }
        self.advance();
        let parameter = self.with_newlines(false, |p| {
            let parameter = if !getter && !p.at_op(")") {
                let modifiers = p.modifiers()?;
                let line = p.line();
                let name = p.name()?;
                let ty = if p.eat_op(":") {
                    Some(p.type_ref()?)
                } else {
                    None
                };
                Some(Parameter {
                    modifiers,
                    property: None,
                    name,
                    ty,
                    default: None,
                    line,
                })
            } else {
                None
            };
            p.expect_op(")")?;
            Ok(parameter)
        })?;
        let return_type = if self.at_op(":") {
            self.advance();
            Some(self.type_ref()?)
        } else {
            None
        };
        let body = self.function_body()?;
        Ok((
            getter,
            Accessor {
                modifiers,
                parameter,
                return_type,
                body,
                line,
                end_line: self.last_line(),
            },
        ))
    }

    fn value_parameters(&mut self) -> Result<Vec<Parameter>> {
        self.expect_op("(")?;
        self.with_newlines(false, |p| {
            let mut parameters = Vec::new();
            while !p.at_op(")") {
                let modifiers = p.modifiers()?;
                let property = if p.at_word("val") {
                    p.advance();
                    Some(false)
                } else if p.at_word("var") {
                    p.advance();
                    Some(true)
                } else {
                    None
                };
                let line = p.line();
                let name = p.name()?;
                let ty = if p.eat_op(":") {
                    Some(p.type_ref()?)
                } else {
                    None
                };
                let default = if p.eat_op("=") {
                    Some(p.expression()?)
                } else {
                    None
                };
                parameters.push(Parameter {
                    modifiers,
                    property,
                    name,
                    ty,
                    default,
                    line,
                });
                if !p.eat_op(",") {
                    break;
                }
            }
            p.expect_op(")")?;
            Ok(parameters)
        })
    }

    // ---- types ----

    pub fn type_ref(&mut self) -> Result<TypeRef> {
        let line = self.line();
        let mut modifiers = Modifiers::default();
        loop {
            if self.at_op("@") {
                modifiers.annotations.extend(self.annotation_group()?);
            } else if self.at_ident("suspend")
                && !matches!(self.look(1).tok, Tok::Op(".") | Tok::Op("<"))
            {
                self.advance();
                modifiers.keywords.push("suspend".to_owned());
            } else {
                break;
            }
        }
        let mut ty = if self.at_op("(") {
            let save = self.pos;
            if let Some(parameters) = self.attempt(|p| p.function_type_parameters())
                && self.at_op("->")
            {
                self.advance();
                let result = self.type_ref()?;
                return Ok(TypeRef::Function {
                    modifiers,
                    receiver: None,
                    parameters,
                    result: Box::new(result),
                    nullable: false,
                    line,
                });
            }
            self.pos = save;
            self.advance();
            self.with_newlines(false, |p| {
                let inner = p.type_ref()?;
                p.expect_op(")")?;
                Ok(inner)
            })?
        } else {
            self.user_type()?
        };
        while self.at_op("?") {
            self.advance();
            ty = make_nullable(ty);
        }
        if self.at_op(".") && matches!(self.look(1).tok, Tok::Op("(")) {
            self.advance();
            let parameters = self.function_type_parameters()?;
            self.expect_op("->")?;
            let result = self.type_ref()?;
            return Ok(TypeRef::Function {
                modifiers,
                receiver: Some(Box::new(ty)),
                parameters,
                result: Box::new(result),
                nullable: false,
                line,
            });
        }
        Ok(ty)
    }

    fn function_type_parameters(&mut self) -> Result<Vec<FunctionTypeParameter>> {
        self.expect_op("(")?;
        self.with_newlines(false, |p| {
            let mut parameters = Vec::new();
            while !p.at_op(")") {
                let name = if p.at_name() && matches!(p.look(1).tok, Tok::Op(":")) {
                    let name = p.name()?;
                    p.advance();
                    Some(name)
                } else {
                    None
                };
                let ty = p.type_ref()?;
                parameters.push(FunctionTypeParameter { name, ty });
                if !p.eat_op(",") {
                    break;
                }
            }
            p.expect_op(")")?;
            Ok(parameters)
        })
    }

    fn user_type(&mut self) -> Result<TypeRef> {
        let line = self.line();
        let mut parts = Vec::new();
        loop {
            let name = self.name()?;
            let arguments = if self.at_op("<") {
                self.type_arguments()?
            } else {
                Vec::new()
            };
            parts.push(TypePart { name, arguments });
            if self.at_op(".") && matches!(self.look(1).tok, Tok::Ident(_) | Tok::Quoted(_)) {
                self.advance();
                continue;
            }
            return Ok(TypeRef::Named {
                parts,
                nullable: false,
                line,
            });
        }
    }

    fn type_arguments(&mut self) -> Result<Vec<TypeArgument>> {
        self.expect_op("<")?;
        self.with_newlines(false, |p| {
            let mut arguments = Vec::new();
            loop {
                while p.at_op("@") {
                    p.annotation_group()?;
                }
                if p.eat_op("*") {
                    arguments.push(TypeArgument::Star);
                } else {
                    let variance = if p.at_word("in") {
                        p.advance();
                        Some("in".to_owned())
                    } else if p.at_ident("out")
                        && !matches!(
                            p.look(1).tok,
                            Tok::Op(",")
                                | Tok::Op(">")
                                | Tok::Op(".")
                                | Tok::Op("<")
                                | Tok::Op("?")
                        )
                    {
                        p.advance();
                        Some("out".to_owned())
                    } else {
                        None
                    };
                    let ty = p.type_ref()?;
                    arguments.push(TypeArgument::Type { variance, ty });
                }
                if !p.eat_op(",") || p.at_op(">") {
                    break;
                }
            }
            p.expect_op(">")?;
            Ok(arguments)
        })
    }

    // ---- statements ----

    pub fn block(&mut self) -> Result<Block> {
        let line = self.expect_op("{")?.line;
        self.with_newlines(true, |p| {
            let statements = p.statements()?;
            let end = p.expect_op("}")?;
            Ok(Block {
                statements,
                line,
                end_line: end.line,
            })
        })
    }

    /// Statements up to (not including) `}` or the end of input.
    fn statements(&mut self) -> Result<Vec<Statement>> {
        let mut statements = Vec::new();
        self.skip_semicolons();
        while !self.at_op("}") && !self.at_eof() {
            statements.push(self.statement()?);
            self.end_of_statement()?;
        }
        Ok(statements)
    }

    fn statement(&mut self) -> Result<Statement> {
        if let Some(declaration) = self.attempt(|p| p.local_declaration()) {
            return Ok(declaration);
        }
        let expr = self.expression()?;
        Ok(match expr {
            Expr::Statement(statement) => *statement,
            expr => Statement::Expression(expr),
        })
    }

    fn local_declaration(&mut self) -> Result<Statement> {
        // A soft modifier word that ends its line is an identifier, not a modifier: `else value` followed by
        // a `fun` declaration on the next line is not a local declaration `value fun ...` (sweep `y07`; the
        // `else` branch was an empty block, `a block without a value`).
        if matches!(self.tok(), Tok::Ident(name) if MODIFIER_WORDS.contains(&name.as_str()))
            && self.look(1).newline_before
        {
            return Err(self.error("not a declaration"));
        }
        let modifiers = self.modifiers()?;
        if (self.at_word("val") || self.at_word("var")) && matches!(self.look(1).tok, Tok::Op("("))
        {
            let start = self.advance();
            let names = self.destructuring_names()?;
            if self.eat_op(":") {
                self.type_ref()?;
            }
            self.expect_op("=")?;
            let value = self.expression()?;
            return Ok(Statement::Destructuring {
                mutable: start.tok == Tok::Word("var"),
                names,
                value,
                line: start.line,
            });
        }
        let declaration_start = match self.tok() {
            Tok::Word("val" | "var" | "class" | "interface" | "typealias") => true,
            Tok::Word("object") => matches!(self.look(1).tok, Tok::Ident(_) | Tok::Quoted(_)),
            Tok::Word("fun") => !matches!(self.look(1).tok, Tok::Op("(")),
            _ => false,
        };
        if !declaration_start {
            return Err(self.error("not a declaration"));
        }
        // A `fun` with a receiver and no name is an anonymous function: try the declaration first.
        Ok(Statement::Declaration(self.declaration(modifiers, true)?))
    }

    fn destructuring_names(&mut self) -> Result<Vec<Option<String>>> {
        self.expect_op("(")?;
        self.with_newlines(false, |p| {
            let mut names = Vec::new();
            while !p.at_op(")") {
                let name = p.name()?;
                if p.eat_op(":") {
                    p.type_ref()?;
                }
                names.push(if name == "_" { None } else { Some(name) });
                if !p.eat_op(",") {
                    break;
                }
            }
            p.expect_op(")")?;
            Ok(names)
        })
    }

    /// The body of `if`, `when` entries and loops: a block, or a single statement.
    /// `parseControlStructureBody`: at `{`, a lambda when it declares parameters with `->`, and a
    /// block otherwise (`preferBlock`).
    fn control_body(&mut self) -> Result<Expr> {
        if self.at_op("{") {
            let save = self.pos;
            self.advance();
            let has_parameters =
                self.with_newlines(true, |p| Ok(p.attempt(|p| p.lambda_parameters()).is_some()))?;
            self.pos = save;
            if has_parameters {
                return Ok(Expr::Lambda(Box::new(self.lambda(None)?)));
            }
            return Ok(Expr::Block(self.block()?));
        }
        if let Some(declaration) = self.attempt(|p| p.local_declaration()) {
            return Ok(Expr::Statement(Box::new(declaration)));
        }
        self.expression()
    }

    // ---- expressions ----

    pub fn expression(&mut self) -> Result<Expr> {
        Ok(self.binary(ASSIGNMENT)?.0)
    }

    fn interrupted_with_newline(&self) -> bool {
        self.newline()
            && !matches!(
                self.tok(),
                Tok::Op(".")
                    | Tok::Op("?.")
                    | Tok::Op(":")
                    | Tok::Op("?:")
                    | Tok::Op("&&")
                    | Tok::Op("||")
                    | Tok::Word("as")
                    | Tok::Word("as?")
            )
    }

    fn binary_precedence(&self) -> Option<u8> {
        Some(match self.tok() {
            Tok::Word("as") | Tok::Word("as?") => AS,
            Tok::Op("*") | Tok::Op("/") | Tok::Op("%") => MULTIPLICATIVE,
            Tok::Op("+") | Tok::Op("-") => ADDITIVE,
            Tok::Op("..") | Tok::Op("..<") => RANGE,
            Tok::Ident(_) => INFIX,
            Tok::Op("?:") => ELVIS,
            Tok::Word("in") | Tok::Word("!in") | Tok::Word("is") | Tok::Word("!is") => IN_OR_IS,
            Tok::Op("<") | Tok::Op(">") | Tok::Op("<=") | Tok::Op(">=") => COMPARISON,
            Tok::Op("==") | Tok::Op("!=") | Tok::Op("===") | Tok::Op("!==") => EQUALITY,
            Tok::Op("&&") => CONJUNCTION,
            Tok::Op("||") => DISJUNCTION,
            Tok::Op("=")
            | Tok::Op("+=")
            | Tok::Op("-=")
            | Tok::Op("*=")
            | Tok::Op("/=")
            | Tok::Op("%=") => ASSIGNMENT,
            _ => return None,
        })
    }

    /// `parseBinaryExpression`: returns the expression and the lowest precedence still allowed
    /// after it.
    fn binary(&mut self, max: u8) -> Result<(Expr, u8)> {
        let mut left = self.prefix()?;
        let mut min = AS;
        while !self.interrupted_with_newline() {
            let Some(precedence) = self.binary_precedence() else {
                break;
            };
            if precedence > max || precedence < min {
                break;
            }
            let operator = self.advance();
            let line = left.line();
            match operator.tok {
                Tok::Word(word @ ("as" | "as?")) => {
                    let ty = self.type_ref()?;
                    left = Expr::As {
                        value: Box::new(left),
                        safe: word == "as?",
                        ty,
                        line,
                    };
                    min = AS;
                }
                Tok::Word(word @ ("is" | "!is")) => {
                    let ty = self.type_ref()?;
                    left = Expr::Is {
                        value: Box::new(left),
                        negated: word == "!is",
                        ty,
                        line,
                    };
                    min = IN_OR_IS;
                }
                tok => {
                    let text = match tok {
                        Tok::Op(op) => op.to_owned(),
                        Tok::Word(word) => word.to_owned(),
                        Tok::Ident(name) => name,
                        _ => unreachable!("a binary operator"),
                    };
                    let (right, right_min) = self.binary(precedence - 1)?;
                    min = right_min;
                    left = if precedence == ASSIGNMENT {
                        Expr::Statement(Box::new(Statement::Assignment {
                            operator: text,
                            target: left,
                            value: right,
                            line,
                        }))
                    } else {
                        Expr::Binary {
                            operator: text,
                            left: Box::new(left),
                            right: Box::new(right),
                            line,
                        }
                    };
                }
            }
        }
        Ok((left, min))
    }

    fn at_label_definition(&self) -> bool {
        self.at_name() && matches!(self.look(1).tok, Tok::Op("@")) && !self.look(1).space_before
    }

    fn prefix(&mut self) -> Result<Expr> {
        if self.at_op("@") {
            let mut annotations = Vec::new();
            while self.at_op("@") {
                annotations.extend(self.annotation_group()?);
            }
            let value = self.prefix()?;
            return Ok(Expr::Annotated {
                annotations,
                value: Box::new(value),
            });
        }
        if self.at_label_definition() {
            let line = self.line();
            let label = self.name()?;
            self.advance();
            let value = self.prefix()?;
            return Ok(Expr::Labeled {
                label,
                value: Box::new(value),
                line,
            });
        }
        if let Tok::Op(op @ ("-" | "+" | "!" | "++" | "--")) = *self.tok() {
            let line = self.advance().line;
            let operand = self.prefix()?;
            return Ok(Expr::Prefix {
                operator: op.to_owned(),
                operand: Box::new(operand),
                line,
            });
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Expr> {
        let mut expr = if self.at_op("::") {
            let line = self.advance().line;
            let name = self.name()?;
            Expr::CallableReference {
                receiver: None,
                name,
                line,
            }
        } else {
            self.atomic()?
        };
        loop {
            if self.interrupted_with_newline() {
                break;
            }
            if self.at_op("[") {
                let line = expr.line();
                self.advance();
                let indices = self.with_newlines(false, |p| {
                    let mut indices = Vec::new();
                    while !p.at_op("]") {
                        indices.push(p.expression()?);
                        if !p.eat_op(",") {
                            break;
                        }
                    }
                    p.expect_op("]")?;
                    Ok(indices)
                })?;
                expr = Expr::Index {
                    receiver: Box::new(expr),
                    indices,
                    line,
                };
                continue;
            }
            if let Some(call) = self.call_suffix(&expr)? {
                expr = call;
                continue;
            }
            if self.at_op(".") || self.at_op("?.") {
                let safe = self.advance().tok == Tok::Op("?.");
                let line = self.line();
                let name = match self.tok().clone() {
                    Tok::Ident(name) | Tok::Quoted(name) => {
                        self.advance();
                        name
                    }
                    Tok::Word("class") => {
                        self.advance();
                        "class".to_owned()
                    }
                    other => {
                        return Err(self.error(format!(
                            "expected a member name, found {}",
                            describe(&other)
                        )));
                    }
                };
                expr = Expr::Member {
                    receiver: Box::new(expr),
                    name,
                    safe,
                    line,
                };
                continue;
            }
            if let Tok::Op(op @ ("++" | "--" | "!!")) = *self.tok() {
                self.advance();
                let line = expr.line();
                expr = Expr::Postfix {
                    operator: op.to_owned(),
                    operand: Box::new(expr),
                    line,
                };
                continue;
            }
            if self.at_op("::") {
                self.advance();
                let line = expr.line();
                if self.at_word("class") {
                    self.advance();
                    expr = Expr::ClassLiteral {
                        receiver: Box::new(expr),
                        line,
                    };
                } else {
                    let name = self.name()?;
                    expr = Expr::CallableReference {
                        receiver: Some(Box::new(expr)),
                        name,
                        line,
                    };
                }
                continue;
            }
            break;
        }
        Ok(expr)
    }

    /// `parseCallSuffix`: type arguments, value arguments and trailing lambdas after `callee`.
    fn call_suffix(&mut self, callee: &Expr) -> Result<Option<Expr>> {
        let line = callee.line();
        let mut type_arguments = Vec::new();
        if self.at_op("<") {
            match self.attempt(|p| p.type_arguments()) {
                Some(arguments) => type_arguments = arguments,
                None => return Ok(None),
            }
        }
        let mut arguments = Vec::new();
        let mut parenthesized = false;
        if self.at_op("(") && !self.newline() {
            arguments = self.value_arguments()?;
            parenthesized = true;
        }
        let trailing_lambda = if !self.newline() && !self.by_clause {
            self.annotated_lambda()?
        } else {
            None
        };
        if type_arguments.is_empty() && !parenthesized && trailing_lambda.is_none() {
            return Ok(None);
        }
        let end_line = self.last_line();
        Ok(Some(Expr::Call {
            callee: Box::new(callee.clone()),
            type_arguments,
            arguments,
            trailing_lambda: trailing_lambda.map(Box::new),
            parenthesized,
            line,
            end_line,
        }))
    }

    /// A lambda after a call, possibly with a label (`label@{ ... }`).
    fn annotated_lambda(&mut self) -> Result<Option<Lambda>> {
        if self.at_op("{") {
            return Ok(Some(self.lambda(None)?));
        }
        if self.at_label_definition() && matches!(self.look(2).tok, Tok::Op("{")) {
            let label = self.name()?;
            self.advance();
            return Ok(Some(self.lambda(Some(label))?));
        }
        Ok(None)
    }

    fn value_arguments(&mut self) -> Result<Vec<Argument>> {
        self.expect_op("(")?;
        self.with_newlines(false, |p| {
            let mut arguments = Vec::new();
            while !p.at_op(")") {
                let name = if p.at_name() && matches!(p.look(1).tok, Tok::Op("=")) {
                    let name = p.name()?;
                    p.advance();
                    Some(name)
                } else {
                    None
                };
                let spread = p.eat_op("*");
                let value = p.expression()?;
                arguments.push(Argument {
                    name,
                    spread,
                    value,
                });
                if !p.eat_op(",") {
                    break;
                }
            }
            p.expect_op(")")?;
            Ok(arguments)
        })
    }

    fn lambda(&mut self, label: Option<String>) -> Result<Lambda> {
        let line = self.expect_op("{")?.line;
        self.with_newlines(true, |p| {
            let parameters = p.attempt(|p| p.lambda_parameters());
            let has_arrow = parameters.is_some();
            let statements = p.statements()?;
            let end = p.expect_op("}")?;
            Ok(Lambda {
                label,
                parameters: parameters.unwrap_or_default(),
                has_arrow,
                body: Block {
                    statements,
                    line,
                    end_line: end.line,
                },
                line,
            })
        })
    }

    /// The parameters of a lambda, up to and including `->`. Fails when there is no `->`.
    fn lambda_parameters(&mut self) -> Result<Vec<LambdaParameter>> {
        let mut parameters = Vec::new();
        if self.eat_op("->") {
            return Ok(parameters);
        }
        loop {
            if self.at_op("(") {
                parameters.push(LambdaParameter::Destructuring(self.destructuring_names()?));
            } else {
                let name = self.name()?;
                let ty = if self.eat_op(":") {
                    Some(self.type_ref()?)
                } else {
                    None
                };
                parameters.push(LambdaParameter::Name { name, ty });
            }
            if !self.eat_op(",") {
                break;
            }
        }
        self.expect_op("->")?;
        Ok(parameters)
    }

    fn parenthesized_condition(&mut self) -> Result<Expr> {
        self.expect_op("(")?;
        self.with_newlines(false, |p| {
            let condition = p.expression()?;
            p.expect_op(")")?;
            Ok(condition)
        })
    }

    fn atomic(&mut self) -> Result<Expr> {
        let token = self.token().clone();
        let line = token.line;
        match token.tok {
            Tok::Op("(") => {
                self.advance();
                let inner = self.with_newlines(false, |p| {
                    let inner = p.expression()?;
                    p.expect_op(")")?;
                    Ok(inner)
                })?;
                Ok(Expr::Parenthesized(Box::new(inner)))
            }
            Tok::Op("{") => Ok(Expr::Lambda(Box::new(self.lambda(None)?))),
            Tok::Integer(text) => {
                self.advance();
                Ok(Expr::Integer { text, line })
            }
            Tok::Real(text) => {
                self.advance();
                Ok(Expr::Real { text, line })
            }
            Tok::Char(value) => {
                self.advance();
                Ok(Expr::Char { value, line })
            }
            Tok::Str { parts, raw } => {
                self.advance();
                let mut converted = Vec::with_capacity(parts.len());
                for part in parts {
                    converted.push(match part {
                        LexPart::Text(text) => StringPart::Text(text),
                        LexPart::Name(name, line) if name == "this" => {
                            StringPart::Expression(Expr::This { label: None, line })
                        }
                        LexPart::Name(name, line) => {
                            StringPart::Expression(Expr::Name { name, line })
                        }
                        LexPart::Expr(tokens, _) => {
                            let mut inner = Parser::new(tokens);
                            let expr = inner.expression()?;
                            if !inner.at_eof() {
                                return Err(inner.error("expected `}` in a template"));
                            }
                            StringPart::Expression(expr)
                        }
                    });
                }
                Ok(Expr::String {
                    parts: converted,
                    raw,
                    line,
                })
            }
            Tok::Word("true") | Tok::Word("false") => {
                self.advance();
                Ok(Expr::Boolean {
                    value: token.tok == Tok::Word("true"),
                    line,
                })
            }
            Tok::Word("null") => {
                self.advance();
                Ok(Expr::Null { line })
            }
            Tok::Word("this") => {
                self.advance();
                let label = self.jump_label()?;
                Ok(Expr::This { label, line })
            }
            Tok::Word("super") => {
                self.advance();
                let ty = if self.at_op("<") {
                    self.advance();
                    let ty = self.with_newlines(false, |p| {
                        let ty = p.type_ref()?;
                        p.expect_op(">")?;
                        Ok(ty)
                    })?;
                    Some(ty)
                } else {
                    None
                };
                let label = self.jump_label()?;
                Ok(Expr::Super { label, ty, line })
            }
            Tok::Word("if") => {
                self.advance();
                let condition = self.parenthesized_condition()?;
                let then = if self.at_word("else") || self.at_op(";") {
                    Expr::Block(Block {
                        statements: Vec::new(),
                        line,
                        end_line: line,
                    })
                } else {
                    self.control_body()?
                };
                if self.at_op(";") && matches!(self.look(1).tok, Tok::Word("else")) {
                    self.advance();
                }
                // `else ->` is the next entry of an enclosing `when`, not this `if`'s branch.
                let otherwise =
                    if self.at_word("else") && !matches!(self.look(1).tok, Tok::Op("->")) {
                        self.advance();
                        Some(Box::new(self.control_body()?))
                    } else {
                        None
                    };
                Ok(Expr::If {
                    condition: Box::new(condition),
                    then: Box::new(then),
                    otherwise,
                    line,
                })
            }
            Tok::Word("when") => self.when(),
            Tok::Word("try") => {
                self.advance();
                let body = self.block()?;
                let mut catches = Vec::new();
                while self.at_ident("catch") {
                    let line = self.advance().line;
                    self.expect_op("(")?;
                    let (name, ty) = self.with_newlines(false, |p| {
                        while p.at_op("@") {
                            p.annotation_group()?;
                        }
                        let name = p.name()?;
                        p.expect_op(":")?;
                        let ty = p.type_ref()?;
                        p.eat_op(",");
                        p.expect_op(")")?;
                        Ok((name, ty))
                    })?;
                    let body = self.block()?;
                    catches.push(Catch {
                        name,
                        ty,
                        body,
                        line,
                    });
                }
                let finally = if self.at_ident("finally") {
                    self.advance();
                    Some(self.block()?)
                } else {
                    None
                };
                Ok(Expr::Try {
                    body,
                    catches,
                    finally,
                    line,
                })
            }
            Tok::Word("object") => {
                self.advance();
                let supertypes = if self.eat_op(":") {
                    self.supertypes()?
                } else {
                    Vec::new()
                };
                let body = if self.at_op("{") {
                    Some(self.class_body(false)?)
                } else {
                    None
                };
                Ok(Expr::Object {
                    supertypes,
                    body,
                    line,
                })
            }
            Tok::Word("fun") => {
                let function = self.function(Modifiers::default())?;
                Ok(Expr::AnonymousFunction(Box::new(function)))
            }
            Tok::Word("throw") => {
                self.advance();
                let value = self.expression()?;
                Ok(Expr::Throw {
                    value: Box::new(value),
                    line,
                })
            }
            Tok::Word("return") => {
                self.advance();
                let label = self.jump_label()?;
                let value = if !self.newline() && self.expression_starts() {
                    Some(Box::new(self.expression()?))
                } else {
                    None
                };
                Ok(Expr::Return { label, value, line })
            }
            Tok::Word("break") => {
                self.advance();
                let label = self.jump_label()?;
                Ok(Expr::Break { label, line })
            }
            Tok::Word("continue") => {
                self.advance();
                let label = self.jump_label()?;
                Ok(Expr::Continue { label, line })
            }
            Tok::Word("for") => {
                self.advance();
                self.expect_op("(")?;
                let (variable, iterable) = self.with_newlines(false, |p| {
                    while p.at_op("@") {
                        p.annotation_group()?;
                    }
                    let variable = if p.at_op("(") {
                        LoopVariable::Destructuring(p.destructuring_names()?)
                    } else {
                        let name = p.name()?;
                        let ty = if p.eat_op(":") {
                            Some(p.type_ref()?)
                        } else {
                            None
                        };
                        LoopVariable::Name { name, ty }
                    };
                    p.expect_word("in")?;
                    let iterable = p.expression()?;
                    p.expect_op(")")?;
                    Ok((variable, iterable))
                })?;
                let body = self.loop_body(line)?;
                Ok(Expr::Statement(Box::new(Statement::For {
                    label: None,
                    variable,
                    iterable,
                    body: Box::new(body),
                    line,
                })))
            }
            Tok::Word("while") => {
                self.advance();
                let condition = self.parenthesized_condition()?;
                let body = self.loop_body(line)?;
                Ok(Expr::Statement(Box::new(Statement::While {
                    label: None,
                    condition,
                    body: Box::new(body),
                    line,
                })))
            }
            Tok::Word("do") => {
                self.advance();
                let body = if self.at_word("while") {
                    Expr::Block(Block {
                        statements: Vec::new(),
                        line,
                        end_line: line,
                    })
                } else {
                    self.control_body()?
                };
                self.expect_word("while")?;
                let condition = self.parenthesized_condition()?;
                Ok(Expr::Statement(Box::new(Statement::DoWhile {
                    label: None,
                    body: Box::new(body),
                    condition,
                    line,
                })))
            }
            Tok::Ident(name) | Tok::Quoted(name) => {
                self.advance();
                Ok(Expr::Name { name, line })
            }
            other => Err(self.error(format!(
                "expected an expression, found {}",
                describe(&other)
            ))),
        }
    }

    fn loop_body(&mut self, line: u32) -> Result<Expr> {
        if self.at_op(";") {
            return Ok(Expr::Block(Block {
                statements: Vec::new(),
                line,
                end_line: line,
            }));
        }
        self.control_body()
    }

    /// A `@label` right after `return`, `break`, `continue`, `this` or `super` (no space between).
    fn jump_label(&mut self) -> Result<Option<String>> {
        if self.at_op("@") && !self.token().space_before {
            self.advance();
            return Ok(Some(self.name()?));
        }
        Ok(None)
    }

    /// Whether the current token can start an expression (`EXPRESSION_FIRST` upstream).
    fn expression_starts(&self) -> bool {
        match self.tok() {
            Tok::Ident(_)
            | Tok::Quoted(_)
            | Tok::Integer(_)
            | Tok::Real(_)
            | Tok::Char(_)
            | Tok::Str { .. } => true,
            Tok::Word(word) => matches!(
                *word,
                "true"
                    | "false"
                    | "null"
                    | "this"
                    | "super"
                    | "if"
                    | "when"
                    | "try"
                    | "object"
                    | "fun"
                    | "throw"
                    | "return"
                    | "break"
                    | "continue"
                    | "for"
                    | "while"
                    | "do"
            ),
            Tok::Op(op) => matches!(*op, "(" | "{" | "-" | "+" | "!" | "++" | "--" | "::" | "@"),
            Tok::Eof => false,
        }
    }

    fn when(&mut self) -> Result<Expr> {
        let line = self.expect_word("when")?.line;
        let subject = if self.at_op("(") {
            self.advance();
            let subject = self.with_newlines(false, |p| {
                let subject = if p.at_word("val") {
                    p.advance();
                    let name = p.name()?;
                    let ty = if p.eat_op(":") {
                        Some(p.type_ref()?)
                    } else {
                        None
                    };
                    p.expect_op("=")?;
                    let value = p.expression()?;
                    WhenSubject::Variable { name, ty, value }
                } else {
                    WhenSubject::Expression(p.expression()?)
                };
                p.expect_op(")")?;
                Ok(subject)
            })?;
            Some(Box::new(subject))
        } else {
            None
        };
        self.expect_op("{")?;
        let entries = self.with_newlines(true, |p| {
            let mut entries = Vec::new();
            p.skip_semicolons();
            while !p.at_op("}") {
                let line = p.line();
                let mut conditions = Vec::new();
                if p.at_word("else") {
                    p.advance();
                } else {
                    loop {
                        conditions.push(p.when_condition()?);
                        if !p.eat_op(",") || p.at_op("->") {
                            break;
                        }
                    }
                }
                p.expect_op("->")?;
                let body = p.control_body()?;
                entries.push(WhenEntry {
                    conditions,
                    body,
                    line,
                });
                // Kotlin: compiler/psi/src/org/jetbrains/kotlin/parsing/KotlinExpressionParsing.java:parseWhen
                // An entry needs no newline or `;` before the next entry: the loop goes on
                // until `}`, with an optional `;` consumed (derived from kotlinc 2.4.21 output too).
                p.skip_semicolons();
            }
            Ok(entries)
        })?;
        let end_line = self.expect_op("}")?.line;
        Ok(Expr::When {
            subject,
            entries,
            line,
            end_line,
        })
    }

    fn when_condition(&mut self) -> Result<WhenCondition> {
        match self.tok() {
            Tok::Word("in") | Tok::Word("!in") => {
                let negated = self.advance().tok == Tok::Word("!in");
                Ok(WhenCondition::In {
                    negated,
                    range: self.expression()?,
                })
            }
            Tok::Word("is") | Tok::Word("!is") => {
                let negated = self.advance().tok == Tok::Word("!is");
                Ok(WhenCondition::Is {
                    negated,
                    ty: self.type_ref()?,
                })
            }
            _ => Ok(WhenCondition::Expression(self.expression()?)),
        }
    }
}

fn make_nullable(ty: TypeRef) -> TypeRef {
    match ty {
        TypeRef::Named { parts, line, .. } => TypeRef::Named {
            parts,
            nullable: true,
            line,
        },
        TypeRef::Function {
            modifiers,
            receiver,
            parameters,
            result,
            line,
            ..
        } => TypeRef::Function {
            modifiers,
            receiver,
            parameters,
            result,
            nullable: true,
            line,
        },
    }
}

fn describe(tok: &Tok) -> String {
    match tok {
        Tok::Ident(name) | Tok::Quoted(name) => format!("`{name}`"),
        Tok::Word(word) | Tok::Op(word) => format!("`{word}`"),
        Tok::Integer(text) | Tok::Real(text) => format!("`{text}`"),
        Tok::Char(_) => "a character literal".to_owned(),
        Tok::Str { .. } => "a string".to_owned(),
        Tok::Eof => "the end of the file".to_owned(),
    }
}
