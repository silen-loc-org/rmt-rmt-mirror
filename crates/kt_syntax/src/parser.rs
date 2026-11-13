use crate::ParseError;
use crate::ast::{
    BinaryOp, Call, Class, CompareOp, Comparison, Condition, Expr, File, Function, Import,
    Parameter, Part, Statement, SuperCall, TypeAlias, Visibility, When, WhenBranch,
};
use crate::lexer::{Spanned, Token, tokenize};

pub fn parse(source: &str) -> Result<File, ParseError> {
    let mut parser = Parser {
        tokens: tokenize(source)?,
        position: 0,
        uses_it: false,
        members_may_be_abstract: false,
    };
    let mut package = String::new();
    if parser.is_word("package") {
        parser.advance();
        package = parser.qualified_name()?.join(".");
    }
    let mut imports = Vec::new();
    let mut functions = Vec::new();
    let mut classes = Vec::new();
    let mut type_aliases = Vec::new();
    while !parser.at_end() {
        if parser.is_word("import") {
            imports.push(parser.import()?);
            continue;
        }
        if parser.is_word("typealias") && matches!(parser.peek_next(), Token::Ident(_)) {
            type_aliases.push(parser.type_alias()?);
            continue;
        }
        let modifiers = parser.modifiers()?;
        if modifiers.companion {
            return Err(parser.error("a companion object outside a class".to_owned()));
        }
        let object = parser.is_word("object") && matches!(parser.peek_next(), Token::Ident(_));
        let interface =
            parser.is_word("interface") && matches!(parser.peek_next(), Token::Ident(_));
        let enum_declaration = parser.is_word("enum") && *parser.peek_next() == Token::Class;
        if enum_declaration {
            parser.advance();
        }
        if parser.peek().token == Token::Class || object || interface {
            if modifiers.visibility != Visibility::Public {
                return Err(parser.error("visibility of classes is not supported yet".to_owned()));
            }
            parser.members_may_be_abstract = interface || modifiers.is_abstract;
            let mut class = parser.class(
                modifiers.open,
                modifiers.data,
                modifiers.sealed,
                object,
                enum_declaration,
            )?;
            parser.members_may_be_abstract = false;
            class.interface = interface;
            class.abstract_class = modifiers.is_abstract;
            classes.push(class);
        } else {
            if modifiers.is_abstract {
                return Err(parser.error("abstract functions outside a class".to_owned()));
            }
            functions.push(parser.function(modifiers)?);
        }
    }
    resolve_aliases(&mut functions, &type_aliases);
    Ok(File {
        package,
        imports,
        functions,
        classes,
        type_aliases,
    })
}

/// Replaces the uses of typealiases in the signatures of top-level functions by their targets,
/// and keeps the alias names, which the metadata writes as abbreviations.
fn resolve_aliases(functions: &mut [Function], aliases: &[TypeAlias]) {
    let target_of = |name: &str| {
        aliases
            .iter()
            .find(|alias| alias.name == name)
            .map(|alias| alias.target.clone())
    };
    for function in functions {
        for parameter in &mut function.parameters {
            if let Some(target) = target_of(&parameter.type_name) {
                parameter.alias = Some(std::mem::replace(&mut parameter.type_name, target));
            }
        }
        if let Some(target) = function.return_type.as_deref().and_then(target_of) {
            function.return_alias = function.return_type.replace(target);
        }
    }
}

struct Parser {
    tokens: Vec<Spanned>,
    position: usize,
    /// Whether the lambda being parsed refers to `it`, which makes it a lambda with one parameter.
    uses_it: bool,
    /// Whether the class being parsed is an interface or abstract, whose members may have no body.
    members_may_be_abstract: bool,
}

/// The modifiers in front of a class or function. `open` and `override` are not keywords: they are
/// modifiers only where a declaration starts, so they remain usable as names elsewhere.
#[derive(Clone, Copy, Default)]
struct Modifiers {
    open: bool,
    overrides: bool,
    data: bool,
    inline: bool,
    sealed: bool,
    is_abstract: bool,
    companion: bool,
    visibility: Visibility,
}

impl Parser {
    fn peek(&self) -> &Spanned {
        &self.tokens[self.position]
    }

    fn peek_next(&self) -> &Token {
        let next = (self.position + 1).min(self.tokens.len() - 1);
        &self.tokens[next].token
    }

    fn at_end(&self) -> bool {
        self.peek().token == Token::Eof
    }

    fn advance(&mut self) -> Spanned {
        let token = self.tokens[self.position].clone();
        if !self.at_end() {
            self.position += 1;
        }
        token
    }

    fn expect(&mut self, expected: Token, what: &str) -> Result<Spanned, ParseError> {
        if self.peek().token == expected {
            Ok(self.advance())
        } else {
            Err(self.error(format!("expected {what}")))
        }
    }

    fn identifier(&mut self, what: &str) -> Result<String, ParseError> {
        match self.peek().token.clone() {
            Token::Ident(name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(self.error(format!("expected {what}"))),
        }
    }

    /// The line of the last token consumed.
    fn last_line(&self) -> u32 {
        self.tokens[self.position.saturating_sub(1)].line
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(&self.peek().token, Token::Ident(name) if name == word)
    }

    /// A dotted name such as `app.util`, as a list of its parts.
    fn qualified_name(&mut self) -> Result<Vec<String>, ParseError> {
        let mut parts = vec![self.identifier("a name")?];
        while self.peek().token == Token::Dot && matches!(self.peek_next(), Token::Ident(_)) {
            self.advance();
            parts.push(self.identifier("a name")?);
        }
        Ok(parts)
    }

    /// `import a.b.name` or `import a.b.*`.
    fn import(&mut self) -> Result<Import, ParseError> {
        let line = self.advance().line;
        let mut parts = vec![self.identifier("an imported name")?];
        let mut star = false;
        while self.peek().token == Token::Dot {
            self.advance();
            if self.peek().token == Token::Star {
                self.advance();
                star = true;
                break;
            }
            parts.push(self.identifier("an imported name")?);
        }
        if star {
            return Ok(Import {
                package: parts.join("."),
                name: None,
                line,
            });
        }
        let name = parts.pop().expect("an import has a name");
        Ok(Import {
            package: parts.join("."),
            name: Some(name),
            line,
        })
    }

    fn modifiers(&mut self) -> Result<Modifiers, ParseError> {
        let mut modifiers = Modifiers::default();
        loop {
            if self.peek().token == Token::At {
                self.annotation()?;
                continue;
            }
            let name = match &self.peek().token {
                Token::Ident(name)
                    if matches!(
                        name.as_str(),
                        "open"
                            | "override"
                            | "data"
                            | "inline"
                            | "sealed"
                            | "abstract"
                            | "companion"
                            | "private"
                            | "internal"
                            | "public"
                    ) =>
                {
                    name.clone()
                }
                _ => return Ok(modifiers),
            };
            let followed = matches!(
                self.peek_next(),
                Token::Class | Token::Fun | Token::Ident(_)
            );
            if !followed {
                return Ok(modifiers);
            }
            self.advance();
            match name.as_str() {
                "open" => modifiers.open = true,
                "data" => modifiers.data = true,
                "sealed" => modifiers.sealed = true,
                "abstract" => modifiers.is_abstract = true,
                "companion" => modifiers.companion = true,
                "inline" => modifiers.inline = true,
                "private" => modifiers.visibility = Visibility::Private,
                "internal" => modifiers.visibility = Visibility::Internal,
                "public" => modifiers.visibility = Visibility::Public,
                _ => modifiers.overrides = true,
            }
        }
    }

    /// An annotation before a declaration. `@Suppress(...)` only silences warnings, so it has no
    /// effect on the output; any other annotation changes the class file and is not supported yet.
    fn annotation(&mut self) -> Result<(), ParseError> {
        let line = self.advance().line;
        let name = self.identifier("annotation name")?;
        if name != "Suppress" {
            return Err(ParseError {
                line,
                message: format!("annotation `@{name}` is not supported yet"),
            });
        }
        if self.peek().token == Token::LParen {
            self.advance();
            self.arguments()?;
        }
        Ok(())
    }

    fn type_alias(&mut self) -> Result<TypeAlias, ParseError> {
        let start = self.advance();
        let name = self.identifier("typealias name")?;
        self.expect(Token::Assign, "`=`")?;
        let target = self.type_name("the type of a typealias")?;
        Ok(TypeAlias {
            name,
            target,
            line: start.line,
        })
    }

    fn class(
        &mut self,
        open: bool,
        data: bool,
        sealed: bool,
        object: bool,
        enum_declaration: bool,
    ) -> Result<Class, ParseError> {
        let start = self.advance();
        let name = self.identifier("class name")?;
        let parameters = if self.peek().token == Token::LParen {
            self.advance();
            self.parameter_list(true)?
        } else {
            Vec::new()
        };
        let superclass = if self.peek().token == Token::Colon {
            self.advance();
            let line = self.peek().line;
            let name = self.identifier("superclass name")?;
            self.expect(Token::LParen, "`(`")?;
            let args = self.arguments()?;
            Some(SuperCall { name, args, line })
        } else {
            None
        };
        if self.peek().token != Token::LBrace {
            return Ok(Class {
                name,
                interface: false,
                abstract_class: false,
                object,
                companion_object: None,
                companion: false,
                enum_entries: enum_declaration.then(Vec::new),
                open,
                data,
                sealed,
                parameters,
                superclass,
                methods: Vec::new(),
                line: start.line,
                end_line: start.line,
            });
        }
        self.expect(Token::LBrace, "`{`")?;
        let mut enum_entries = enum_declaration.then(Vec::new);
        if let Some(entries) = enum_entries.as_mut() {
            while let Token::Ident(entry) = self.peek().token.clone() {
                self.advance();
                entries.push(entry);
                if self.peek().token == Token::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
            if self.peek().token == Token::Semicolon {
                self.advance();
            }
        }
        let mut methods = Vec::new();
        let mut companion_object = None;
        while self.peek().token != Token::RBrace {
            if self.at_end() {
                return Err(self.error("unexpected end of file, missing `}`".to_owned()));
            }
            let modifiers = self.modifiers()?;
            if modifiers.companion {
                if companion_object.is_some() {
                    return Err(self.error("more than one companion object".to_owned()));
                }
                companion_object = Some(Box::new(self.companion_object(&name)?));
                continue;
            }
            if self.peek().token != Token::Fun {
                return Err(self.error("expected a member function".to_owned()));
            }
            methods.push(self.function(modifiers)?);
        }
        let end = self.advance();
        Ok(Class {
            name,
            interface: false,
            abstract_class: false,
            object,
            companion_object,
            companion: false,
            enum_entries,
            open,
            data,
            sealed,
            parameters,
            superclass,
            methods,
            line: start.line,
            end_line: end.line,
        })
    }

    /// The `companion object { ... }` of the class `outer`, which is a class named `outer$Companion`
    /// with the functions of its body. A name, a superclass or other members are refused.
    fn companion_object(&mut self, outer: &str) -> Result<Class, ParseError> {
        if !self.is_word("object") {
            return Err(self.error("expected `object` after `companion`".to_owned()));
        }
        let start = self.advance();
        if let Token::Ident(_) = self.peek().token {
            return Err(self.error("a named companion object".to_owned()));
        }
        if self.peek().token == Token::Colon {
            return Err(self.error("a companion object with a superclass".to_owned()));
        }
        self.expect(Token::LBrace, "`{`")?;
        let mut methods = Vec::new();
        while self.peek().token != Token::RBrace {
            if self.at_end() {
                return Err(self.error("unexpected end of file, missing `}`".to_owned()));
            }
            let modifiers = self.modifiers()?;
            if modifiers.companion {
                return Err(self.error("a companion object inside a companion object".to_owned()));
            }
            if self.peek().token != Token::Fun {
                return Err(self.error("expected a member function".to_owned()));
            }
            methods.push(self.function(modifiers)?);
        }
        let end = self.advance();
        Ok(Class {
            name: format!("{outer}$Companion"),
            interface: false,
            abstract_class: false,
            object: false,
            companion_object: None,
            companion: true,
            enum_entries: None,
            open: false,
            data: false,
            sealed: false,
            parameters: Vec::new(),
            superclass: None,
            methods,
            line: start.line,
            end_line: end.line,
        })
    }

    /// Parameters up to and including the closing parenthesis. Constructor parameters may be
    /// `val` properties; function parameters may not.
    fn parameter_list(&mut self, constructor: bool) -> Result<Vec<Parameter>, ParseError> {
        let mut parameters = Vec::new();
        while self.peek().token != Token::RParen {
            let line = self.peek().line;
            let mut property = false;
            if constructor && self.peek().token == Token::Val {
                self.advance();
                property = true;
            } else if self.peek().token == Token::Var {
                return Err(self.error("`var` properties are not supported yet".to_owned()));
            }
            let vararg = self.is_word("vararg") && matches!(self.peek_next(), Token::Ident(_));
            if vararg {
                if constructor {
                    return Err(self.error(
                        "vararg parameters of a constructor are not supported yet".to_owned(),
                    ));
                }
                self.advance();
            }
            let name = self.identifier("parameter name")?;
            self.expect(Token::Colon, "`:`")?;
            let type_name = self.type_name("parameter type")?;
            let default = if self.peek().token == Token::Assign {
                self.advance();
                Some(self.default_value()?)
            } else {
                None
            };
            parameters.push(Parameter {
                name,
                type_name,
                alias: None,
                vararg,
                property,
                default,
                line,
            });
            if self.peek().token == Token::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(Token::RParen, "`)`")?;
        Ok(parameters)
    }

    /// The literal default value of a parameter: an `Int`, a `Boolean`, a `Char`, or a `String`
    /// without templates. Any other expression is refused.
    fn default_value(&mut self) -> Result<Expr, ParseError> {
        let is_literal = match &self.peek().token {
            Token::Minus => matches!(self.peek_next(), Token::Int(_)),
            Token::Int(_) | Token::Str(_) | Token::Char(_) => true,
            Token::Ident(name) => name == "true" || name == "false",
            _ => false,
        };
        if is_literal {
            let value = self.atom()?;
            if !matches!(value, Expr::Template(_))
                && matches!(self.peek().token, Token::Comma | Token::RParen)
            {
                return Ok(value);
            }
        }
        Err(self.error("default values that are not literals are not supported yet".to_owned()))
    }

    /// A type name, with `?` when it is nullable. A function type such as `(Int) -> Int` is named
    /// by its text.
    fn type_name(&mut self, what: &str) -> Result<String, ParseError> {
        if self.peek().token == Token::LParen {
            self.advance();
            let mut parameters = Vec::new();
            while self.peek().token != Token::RParen {
                parameters.push(self.identifier("a parameter type of a function type")?);
                if self.peek().token == Token::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect(Token::RParen, "`)`")?;
            self.expect(Token::Arrow, "`->`")?;
            let result = self.identifier("the result type of a function type")?;
            return Ok(format!("({}) -> {result}", parameters.join(", ")));
        }
        let mut name = self.identifier(what)?;
        if self.peek().token == Token::Lt {
            self.advance();
            let mut arguments = Vec::new();
            loop {
                arguments.push(self.identifier("a type argument")?);
                if self.peek().token == Token::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect(Token::Gt, "`>`")?;
            name = format!("{name}<{}>", arguments.join(", "));
        }
        if self.peek().token == Token::Question {
            self.advance();
            name.push('?');
        }
        Ok(name)
    }

    fn error(&self, message: String) -> ParseError {
        ParseError {
            line: self.peek().line,
            message,
        }
    }

    /// The type parameters in `<T, U>` before a function's name, or none.
    fn type_parameters(&mut self) -> Result<Vec<String>, ParseError> {
        let mut names = Vec::new();
        if self.peek().token != Token::Lt {
            return Ok(names);
        }
        self.advance();
        loop {
            names.push(self.identifier("a type parameter name")?);
            if self.peek().token == Token::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(Token::Gt, "`>`")?;
        Ok(names)
    }

    fn function(&mut self, modifiers: Modifiers) -> Result<Function, ParseError> {
        let start = self.expect(Token::Fun, "`fun`")?;
        let type_params = self.type_parameters()?;
        let name = self.identifier("function name")?;
        self.expect(Token::LParen, "`(`")?;
        let parameters = self.parameter_list(false)?;
        let return_type = if self.peek().token == Token::Colon {
            self.advance();
            Some(self.type_name("return type")?)
        } else {
            None
        };
        if self.peek().token == Token::Assign {
            self.advance();
            let line = self.peek().line;
            let value = self.expression()?;
            return Ok(Function {
                name,
                type_params,
                open: modifiers.open,
                overrides: modifiers.overrides,
                inline: modifiers.inline,
                visibility: modifiers.visibility,
                abstract_member: false,
                parameters,
                return_type,
                return_alias: None,
                body: vec![Statement::Return {
                    value: Some(value),
                    line,
                    end_line: self.last_line(),
                }],
                line: start.line,
                end_line: line,
            });
        }
        if (self.members_may_be_abstract || modifiers.is_abstract)
            && self.peek().token != Token::LBrace
        {
            return Ok(Function {
                name,
                type_params,
                open: modifiers.open,
                overrides: modifiers.overrides,
                inline: modifiers.inline,
                visibility: modifiers.visibility,
                abstract_member: true,
                parameters,
                return_type,
                return_alias: None,
                body: Vec::new(),
                line: start.line,
                end_line: self.last_line(),
            });
        }
        let (body, end_line) = self.block()?;
        Ok(Function {
            name,
            type_params,
            open: modifiers.open,
            overrides: modifiers.overrides,
            inline: modifiers.inline,
            visibility: modifiers.visibility,
            abstract_member: false,
            parameters,
            return_type,
            return_alias: None,
            body,
            line: start.line,
            end_line,
        })
    }

    /// A `{ ... }` block. Returns its statements and the line of the closing brace.
    fn block(&mut self) -> Result<(Vec<Statement>, u32), ParseError> {
        self.expect(Token::LBrace, "`{`")?;
        let mut body = Vec::new();
        while self.peek().token != Token::RBrace {
            if self.at_end() {
                return Err(self.error("unexpected end of file, missing `}`".to_owned()));
            }
            body.push(self.statement()?);
            if self.peek().token == Token::Semicolon {
                self.advance();
            }
        }
        let end = self.advance();
        Ok((body, end.line))
    }

    fn statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.peek().line;
        match self.peek().token.clone() {
            Token::Return => {
                self.advance();
                let ends = matches!(self.peek().token, Token::RBrace | Token::Semicolon);
                let value = if ends { None } else { Some(self.expression()?) };
                Ok(Statement::Return {
                    value,
                    line,
                    end_line: line,
                })
            }
            Token::Continue => {
                self.advance();
                Ok(Statement::Continue { line })
            }
            Token::Break => {
                self.advance();
                Ok(Statement::Break { line })
            }
            Token::If => self.if_statement(),
            Token::When => Ok(Statement::When(self.when_expression()?)),
            Token::While => {
                self.advance();
                let condition = self.parenthesized_condition()?;
                let (body, _) = self.block()?;
                Ok(Statement::While {
                    condition,
                    body,
                    line,
                })
            }
            Token::For => self.for_statement(),
            Token::Val | Token::Var => {
                let mutable = self.advance().token == Token::Var;
                let name = self.identifier("variable name")?;
                self.expect(Token::Assign, "`=`")?;
                let value = self.expression()?;
                Ok(Statement::Local {
                    name,
                    mutable,
                    value,
                    line,
                })
            }
            Token::Ident(name) if *self.peek_next() == Token::Assign => {
                self.advance();
                self.advance();
                let value = self.expression()?;
                Ok(Statement::Assign { name, value, line })
            }
            _ => {
                let expr = self.expression()?;
                if !matches!(
                    expr,
                    Expr::Call(_) | Expr::Member { .. } | Expr::SuperCall { .. }
                ) {
                    return Err(ParseError {
                        line,
                        message: "only calls can be used as statements yet".to_owned(),
                    });
                }
                Ok(Statement::Expr { expr, line })
            }
        }
    }

    /// `when (name) { conditions -> body ... else -> body }`.
    fn when_expression(&mut self) -> Result<When, ParseError> {
        let line = self.advance().line;
        self.expect(Token::LParen, "`(`")?;
        let subject = self.identifier("a subject name")?;
        self.expect(Token::RParen, "`)`")?;
        self.expect(Token::LBrace, "`{`")?;
        let mut branches = Vec::new();
        let mut else_branch = None;
        while self.peek().token != Token::RBrace {
            if self.at_end() {
                return Err(self.error("unexpected end of file, missing `}`".to_owned()));
            }
            let branch_line = self.peek().line;
            if self.peek().token == Token::Else {
                self.advance();
                self.expect(Token::Arrow, "`->`")?;
                let (body, value) = self.when_body()?;
                else_branch = Some(WhenBranch {
                    conditions: Vec::new(),
                    body,
                    value,
                    line: branch_line,
                });
                continue;
            }
            let mut conditions = Vec::new();
            loop {
                conditions.push(self.when_condition()?);
                if self.peek().token == Token::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect(Token::Arrow, "`->`")?;
            let (body, value) = self.when_body()?;
            branches.push(WhenBranch {
                conditions,
                body,
                value,
                line: branch_line,
            });
        }
        let end_line = self.advance().line;
        Ok(When {
            subject,
            branches,
            else_branch,
            line,
            end_line,
        })
    }

    /// A condition of a `when` branch: a constant, or `is Class`.
    fn when_condition(&mut self) -> Result<Expr, ParseError> {
        if self.peek().token == Token::Is {
            let line = self.advance().line;
            let class = self.identifier("a class name")?;
            return Ok(Expr::Is { class, line });
        }
        self.expression()
    }

    /// The body of a `when` branch: a block, a statement, or a single expression.
    fn when_body(&mut self) -> Result<(Vec<Statement>, Option<Expr>), ParseError> {
        if self.peek().token == Token::LBrace {
            let (body, _) = self.block()?;
            return Ok((body, None));
        }
        let statement = match self.peek().token {
            Token::Return
            | Token::Break
            | Token::Continue
            | Token::If
            | Token::While
            | Token::For
            | Token::Val
            | Token::Var => true,
            Token::Ident(_) => *self.peek_next() == Token::Assign,
            _ => false,
        };
        if statement {
            return Ok((vec![self.statement()?], None));
        }
        Ok((Vec::new(), Some(self.expression()?)))
    }

    /// The body of an `if` or `else`: a block, or a single statement without braces.
    fn branch_body(&mut self) -> Result<Vec<Statement>, ParseError> {
        if self.peek().token == Token::LBrace {
            return Ok(self.block()?.0);
        }
        Ok(vec![self.statement()?])
    }

    fn if_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.advance().line;
        let condition = self.parenthesized_condition()?;
        let then_body = self.branch_body()?;
        let else_body = if self.peek().token == Token::Else {
            self.advance();
            Some(self.branch_body()?)
        } else {
            None
        };
        Ok(Statement::If {
            condition,
            then_body,
            else_body,
            line,
        })
    }

    fn for_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.advance().line;
        self.expect(Token::LParen, "`(`")?;
        let name = self.identifier("loop variable")?;
        self.expect(Token::In, "`in`")?;
        let from = self.expression()?;
        self.expect(Token::DotDot, "`..`")?;
        let to = self.expression()?;
        self.expect(Token::RParen, "`)`")?;
        let (body, _) = self.block()?;
        Ok(Statement::For {
            name,
            from,
            to,
            body,
            line,
        })
    }

    /// `( condition )`, the condition of an `if` or `while`.
    fn parenthesized_condition(&mut self) -> Result<Condition, ParseError> {
        self.expect(Token::LParen, "`(`")?;
        let condition = self.or_condition()?;
        self.expect(Token::RParen, "`)`")?;
        Ok(condition)
    }

    /// `||` of `&&` terms, the lowest precedence of conditions.
    fn or_condition(&mut self) -> Result<Condition, ParseError> {
        let mut left = self.and_condition()?;
        while self.peek().token == Token::OrOr {
            self.advance();
            let right = self.and_condition()?;
            left = Condition::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn and_condition(&mut self) -> Result<Condition, ParseError> {
        let mut left = self.unary_condition()?;
        while self.peek().token == Token::AndAnd {
            self.advance();
            let right = self.unary_condition()?;
            left = Condition::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary_condition(&mut self) -> Result<Condition, ParseError> {
        if self.peek().token == Token::Bang {
            self.advance();
            return Ok(Condition::Not(Box::new(self.unary_condition()?)));
        }
        self.comparison()
    }

    /// `left <comparison> right`, or a `Boolean` value on its own.
    fn comparison(&mut self) -> Result<Condition, ParseError> {
        let line = self.peek().line;
        let left = self.expression()?;
        let op = match self.peek().token {
            Token::EqEq => CompareOp::Eq,
            Token::NotEq => CompareOp::Ne,
            Token::Lt => CompareOp::Lt,
            Token::Le => CompareOp::Le,
            Token::Gt => CompareOp::Gt,
            Token::Ge => CompareOp::Ge,
            _ => return Ok(Condition::Truth { value: left, line }),
        };
        self.advance();
        let right = self.expression()?;
        Ok(Condition::Compare(Comparison {
            op,
            left,
            right,
            line,
        }))
    }

    /// `left ?: right`, the lowest precedence of the expression grammar.
    fn expression(&mut self) -> Result<Expr, ParseError> {
        let left = self.additive()?;
        if self.peek().token == Token::Elvis {
            let line = self.advance().line;
            let right = self.expression()?;
            return Ok(Expr::Elvis {
                left: Box::new(left),
                right: Box::new(right),
                line,
            });
        }
        Ok(left)
    }

    fn additive(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.term()?;
        loop {
            let op = match self.peek().token {
                Token::Plus => BinaryOp::Add,
                Token::Minus => BinaryOp::Subtract,
                _ => return Ok(left),
            };
            let line = self.advance().line;
            let right = self.term()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                line,
            };
        }
    }

    fn term(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.primary()?;
        loop {
            let op = match self.peek().token {
                Token::Star => BinaryOp::Multiply,
                Token::Slash => BinaryOp::Divide,
                Token::Percent => BinaryOp::Remainder,
                _ => return Ok(left),
            };
            let line = self.advance().line;
            let right = self.primary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                line,
            };
        }
    }

    /// An atom followed by any number of `!!`.
    fn primary(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.atom()?;
        loop {
            match self.peek().token {
                Token::Dot => {
                    let line = self.advance().line;
                    let name = self.identifier("member name")?;
                    if self.peek().token == Token::LParen {
                        self.advance();
                        let mut args = self.arguments()?;
                        if self.peek().token == Token::LBrace {
                            args.push(self.lambda()?);
                        }
                        expr = Expr::Member {
                            receiver: Box::new(expr),
                            name,
                            args,
                            line,
                        };
                    } else if self.peek().token == Token::LBrace {
                        let lambda = self.lambda()?;
                        expr = Expr::Member {
                            receiver: Box::new(expr),
                            name,
                            args: vec![lambda],
                            line,
                        };
                    } else {
                        expr = Expr::Property {
                            receiver: Box::new(expr),
                            name,
                            line,
                        };
                    }
                }
                Token::BangBang => {
                    let line = self.advance().line;
                    expr = Expr::NotNull {
                        expr: Box::new(expr),
                        line,
                    };
                }
                _ => return Ok(expr),
            }
        }
    }

    fn atom(&mut self) -> Result<Expr, ParseError> {
        let line = self.peek().line;
        match self.peek().token.clone() {
            Token::Minus if matches!(self.peek_next(), Token::Int(_)) => {
                self.advance();
                match self.advance().token {
                    Token::Int(value) => Ok(Expr::Int(-value)),
                    _ => unreachable!("checked by the guard"),
                }
            }
            Token::Int(value) => {
                self.advance();
                Ok(Expr::Int(value))
            }
            Token::Null => {
                self.advance();
                Ok(Expr::Null)
            }
            Token::Char(value) => {
                self.advance();
                Ok(Expr::Char(value))
            }
            Token::Ident(name) if name == "true" || name == "false" => {
                self.advance();
                Ok(Expr::Bool(name == "true"))
            }
            Token::When => Ok(Expr::When(Box::new(self.when_expression()?))),
            Token::Str(parts) => {
                self.advance();
                Ok(string_expr(parts))
            }
            Token::LParen => {
                self.advance();
                let inner = self.expression()?;
                self.expect(Token::RParen, "`)`")?;
                Ok(inner)
            }
            Token::Ident(name) if name == "super" && *self.peek_next() == Token::Dot => {
                self.advance();
                self.advance();
                let name = self.identifier("member name")?;
                self.expect(Token::LParen, "`(`")?;
                let args = self.arguments()?;
                Ok(Expr::SuperCall { name, args, line })
            }
            Token::Ident(name) if self.type_arguments_call_ahead() => {
                self.advance();
                self.advance();
                let mut type_args = Vec::new();
                while self.peek().token != Token::Gt {
                    type_args.push(self.identifier("a type argument")?);
                    if self.peek().token == Token::Comma {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(Token::Gt, "`>`")?;
                self.expect(Token::LParen, "`(`")?;
                let args = self.arguments()?;
                Ok(Expr::Call(Call {
                    callee: name,
                    type_args,
                    args,
                    line,
                }))
            }
            Token::Ident(name) => {
                self.advance();
                if self.peek().token == Token::LParen {
                    self.advance();
                    return self.call_arguments(name, line);
                }
                if name == "it" {
                    self.uses_it = true;
                }
                if self.peek().token == Token::LBrace {
                    let lambda = self.lambda()?;
                    return Ok(Expr::Call(Call {
                        callee: name,
                        type_args: Vec::new(),
                        args: vec![lambda],
                        line,
                    }));
                }
                Ok(Expr::Name(name))
            }
            _ => Err(self.error("unsupported expression".to_owned())),
        }
    }

    /// Whether the tokens ahead are `name<Type>(`, a call with explicit type arguments.
    fn type_arguments_call_ahead(&self) -> bool {
        let at =
            |offset: usize| &self.tokens[(self.position + offset).min(self.tokens.len() - 1)].token;
        *at(1) == Token::Lt
            && matches!(at(2), Token::Ident(_))
            && *at(3) == Token::Gt
            && *at(4) == Token::LParen
    }

    fn call_arguments(&mut self, callee: String, line: u32) -> Result<Expr, ParseError> {
        let mut args = self.arguments()?;
        if self.peek().token == Token::LBrace {
            args.push(self.lambda()?);
        }
        Ok(Expr::Call(Call {
            callee,
            type_args: Vec::new(),
            args,
            line,
        }))
    }

    /// A lambda literal, which starts at its `{`. Its parameter is `x` in `{ x -> ... }`, or `it`
    /// when the body refers to `it` without a declared parameter.
    fn lambda(&mut self) -> Result<Expr, ParseError> {
        let line = self.expect(Token::LBrace, "`{`")?.line;
        let explicit = match &self.peek().token {
            Token::Ident(name) if *self.peek_next() == Token::Arrow => Some(name.clone()),
            _ => None,
        };
        if explicit.is_some() {
            self.advance();
            self.advance();
        }
        let outer = std::mem::replace(&mut self.uses_it, false);
        let mut body = Vec::new();
        while self.peek().token != Token::RBrace {
            if self.at_end() {
                return Err(self.error("unexpected end of file, missing `}`".to_owned()));
            }
            body.push(self.lambda_statement()?);
            if self.peek().token == Token::Semicolon {
                self.advance();
            }
        }
        let end_line = self.advance().line;
        let uses_it = std::mem::replace(&mut self.uses_it, outer);
        let parameter = explicit.or_else(|| uses_it.then(|| "it".to_owned()));
        Ok(Expr::Lambda {
            parameter,
            body,
            line,
            end_line,
        })
    }

    /// A statement of a lambda body. Unlike a statement of a block, it may be any expression, since
    /// the last expression of a lambda is its result.
    fn lambda_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.peek().line;
        match self.peek().token.clone() {
            Token::Return
            | Token::Break
            | Token::Continue
            | Token::If
            | Token::When
            | Token::While
            | Token::For
            | Token::Val
            | Token::Var => self.statement(),
            Token::Ident(_) if *self.peek_next() == Token::Assign => self.statement(),
            _ => {
                let expr = match self.comparison()? {
                    Condition::Truth { value, .. } => value,
                    condition => Expr::Test(Box::new(condition)),
                };
                Ok(Statement::Expr { expr, line })
            }
        }
    }

    /// The arguments of a call, up to and including the closing parenthesis.
    fn arguments(&mut self) -> Result<Vec<Expr>, ParseError> {
        let mut args = Vec::new();
        while self.peek().token != Token::RParen {
            if matches!(self.peek().token, Token::Ident(_)) && *self.peek_next() == Token::Assign {
                return Err(self.error("named arguments are not supported yet".to_owned()));
            }
            args.push(self.expression()?);
            if self.peek().token == Token::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(Token::RParen, "`)`")?;
        Ok(args)
    }
}

/// A string literal without templates is a constant; any other literal is a template.
fn string_expr(parts: Vec<Part>) -> Expr {
    if parts.iter().all(|part| matches!(part, Part::Text(_))) {
        let text = parts
            .into_iter()
            .map(|part| match part {
                Part::Text(text) => text,
                Part::Name(_) => unreachable!("checked above"),
            })
            .collect();
        Expr::String(text)
    } else {
        Expr::Template(parts)
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::ast::{BinaryOp, Call, CompareOp, Comparison, Part, Statement};
    use crate::{Condition, Expr, ParseError};

    fn only_statement(source: &str) -> Statement {
        parse(source).unwrap().functions.remove(0).body.remove(0)
    }

    #[test]
    fn parses_hello() {
        let file = parse("fun main() {\n    println(\"Hello, world!\")\n}\n").unwrap();
        let function = &file.functions[0];
        assert_eq!(function.name, "main");
        assert_eq!(function.line, 1);
        assert_eq!(function.end_line, 3);
        assert_eq!(
            only_statement("fun main() {\n    println(\"Hello, world!\")\n}\n"),
            Statement::Expr {
                expr: Expr::Call(Call {
                    callee: "println".to_owned(),
                    type_args: Vec::new(),
                    args: vec![Expr::String("Hello, world!".to_owned())],
                    line: 2,
                }),
                line: 2,
            }
        );
    }

    #[test]
    fn parses_templates_and_names() {
        let file = parse("fun greet(name: String) {\n    println(\"Hi $name\")\n}\n").unwrap();
        let Statement::Expr {
            expr: Expr::Call(call),
            ..
        } = &file.functions[0].body[0]
        else {
            panic!("expected a call");
        };
        assert_eq!(
            call.args,
            vec![Expr::Template(vec![
                Part::Text("Hi ".to_owned()),
                Part::Name("name".to_owned()),
            ])]
        );
    }

    #[test]
    fn arithmetic_has_precedence() {
        let Statement::Return {
            value: Some(value), ..
        } = only_statement("fun f(n: Int): Int {\n    return n + 2 * 3\n}\n")
        else {
            panic!("expected a return with a value");
        };
        let Expr::Binary { op, right, .. } = value else {
            panic!("expected a binary expression");
        };
        assert_eq!(op, BinaryOp::Add);
        assert!(matches!(
            *right,
            Expr::Binary {
                op: BinaryOp::Multiply,
                ..
            }
        ));
    }

    #[test]
    fn parses_if_else_with_a_comparison() {
        let Statement::If {
            condition,
            then_body,
            else_body,
            ..
        } = only_statement(
            "fun f(n: Int) {\n    if (n >= 2) {\n        return\n    } else {\n        return\n    }\n}\n",
        )
        else {
            panic!("expected an if statement");
        };
        assert!(matches!(
            condition,
            Condition::Compare(Comparison {
                op: CompareOp::Ge,
                ..
            })
        ));
        assert_eq!(then_body.len(), 1);
        assert_eq!(else_body.map(|body| body.len()), Some(1));
    }

    #[test]
    fn parses_locals_assignments_and_loops() {
        let file = parse(
            "fun f(n: Int) {\n    var i = 1\n    i = i + 1\n    while (i <= n) {\n        i = i + 1\n    }\n    for (k in 1..3) {\n        println(k)\n    }\n}\n",
        )
        .unwrap();
        let body = &file.functions[0].body;
        assert!(matches!(body[0], Statement::Local { mutable: true, .. }));
        assert!(matches!(body[1], Statement::Assign { .. }));
        assert!(matches!(body[2], Statement::While { .. }));
        assert!(matches!(
            body[3],
            Statement::For {
                from: Expr::Int(1),
                to: Expr::Int(3),
                ..
            }
        ));
    }

    #[test]
    fn rejects_non_call_statements() {
        let error = parse("fun f() {\n    1\n}\n").unwrap_err();
        assert_eq!(
            error,
            ParseError {
                line: 2,
                message: "only calls can be used as statements yet".to_owned()
            }
        );
    }

    #[test]
    fn parses_parameters() {
        let file = parse("fun f(n: Int, name: String) {}\n").unwrap();
        assert_eq!(file.functions[0].parameters[0].type_name, "Int");
        assert_eq!(file.functions[0].parameters[1].name, "name");
    }

    #[test]
    fn parses_primary_constructor_with_properties() {
        let file = parse("class Greeter(val name: String, n: Int) {\n}\n").unwrap();
        let parameters = &file.classes[0].parameters;
        assert_eq!(parameters.len(), 2);
        assert!(parameters[0].property);
        assert!(!parameters[1].property);
        assert_eq!(parameters[1].type_name, "Int");
    }

    #[test]
    fn parses_open_classes_superclass_calls_and_super_calls() {
        let file = parse(
            "open class Animal(val name: String) {\n    open fun sound(): String = \"...\"\n}\n\nclass Dog(name: String) : Animal(name) {\n    override fun sound(): String = super.sound()\n}\n",
        )
        .unwrap();
        assert!(file.classes[0].open);
        assert!(file.classes[0].methods[0].open);
        let dog = &file.classes[1];
        assert!(!dog.open);
        let superclass = dog.superclass.as_ref().unwrap();
        assert_eq!(superclass.name, "Animal");
        assert_eq!(superclass.args, vec![Expr::Name("name".to_owned())]);
        assert!(dog.methods[0].overrides);
        assert!(matches!(
            &dog.methods[0].body[0],
            Statement::Return {
                value: Some(Expr::SuperCall { name, .. }),
                ..
            } if name == "sound"
        ));
    }

    #[test]
    fn parses_package_and_imports() {
        let file =
            parse("package app.util\n\nimport app.util.twice\nimport app.text.*\n\nfun f() {}\n")
                .unwrap();
        assert_eq!(file.package, "app.util");
        assert_eq!(file.imports.len(), 2);
        assert_eq!(file.imports[0].package, "app.util");
        assert_eq!(file.imports[0].name.as_deref(), Some("twice"));
        assert_eq!(file.imports[1].package, "app.text");
        assert_eq!(file.imports[1].name, None);
    }

    #[test]
    fn parses_class_without_body() {
        let file = parse("class Box(val n: Int)\n").unwrap();
        assert_eq!(file.classes[0].parameters[0].name, "n");
        assert!(file.classes[0].methods.is_empty());
    }

    #[test]
    fn rejects_var_properties() {
        let error = parse("class Box(var n: Int) {\n}\n").unwrap_err();
        assert_eq!(error.message, "`var` properties are not supported yet");
    }

    #[test]
    fn parses_literal_default_values() {
        let file = parse("fun f(a: Int = -1, b: String = \"x\", c: Boolean = true) {}\n").unwrap();
        let parameters = &file.functions[0].parameters;
        assert_eq!(parameters[0].default, Some(Expr::Int(-1)));
        assert_eq!(parameters[1].default, Some(Expr::String("x".to_owned())));
        assert_eq!(parameters[2].default, Some(Expr::Bool(true)));
    }

    #[test]
    fn rejects_default_values_that_are_not_literals() {
        let error = parse("fun f(a: Int = 1 + 2) {}\n").unwrap_err();
        assert_eq!(
            error.message,
            "default values that are not literals are not supported yet"
        );
        let error = parse("fun f(a: String = \"$a\") {}\n").unwrap_err();
        assert_eq!(
            error.message,
            "default values that are not literals are not supported yet"
        );
    }

    #[test]
    fn rejects_named_arguments() {
        let error = parse("fun main() {\n    f(n = 1)\n}\n").unwrap_err();
        assert_eq!(error.message, "named arguments are not supported yet");
    }

    #[test]
    fn parses_companion_object_as_a_class_named_after_its_outer_class() {
        let file = parse("class Counter {\n    companion object {\n        fun make(): String = \"c\"\n    }\n}\n").unwrap();
        let outer = &file.classes[0];
        assert!(outer.methods.is_empty());
        let companion = outer
            .companion_object
            .as_deref()
            .expect("a companion object");
        assert_eq!(companion.name, "Counter$Companion");
        assert!(companion.companion);
        assert_eq!(companion.line, 2);
        assert_eq!(companion.methods[0].name, "make");
    }

    #[test]
    fn rejects_named_companion_objects_and_properties_in_them() {
        let error = parse("class Counter {\n    companion object Named {\n    }\n}\n").unwrap_err();
        assert_eq!(error.message, "a named companion object");
        let error = parse("class Counter {\n    companion object {\n        val n = 1\n    }\n}\n")
            .unwrap_err();
        assert_eq!(error.message, "expected a member function");
    }
}
