//! Reads the declarations of Java sources that are compiled together with Kotlin files. Only what
//! a Kotlin caller needs is kept: the classes of the source, and their methods with the JVM
//! descriptors of their signatures. Method bodies, fields and constructors are skipped.

use kt_classfile::{ClassInfo, MethodInfo};

const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaError {
    pub line: u32,
    pub message: String,
}

impl std::fmt::Display for JavaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for JavaError {}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Ident(String),
    Symbol(char),
    /// A literal: a number, a string or a character.
    Literal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Spanned {
    token: Token,
    line: u32,
}

/// Reads the classes declared in a Java source file. The package of the file names them: a class
/// in package `a.b` has the internal name `a/b/Name`.
pub fn parse_declarations(source: &str) -> Result<Vec<ClassInfo>, JavaError> {
    let tokens = tokenize(source)?;
    let mut parser = Parser {
        tokens,
        position: 0,
    };
    parser.compilation_unit()
}

fn tokenize(source: &str) -> Result<Vec<Spanned>, JavaError> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut line = 1u32;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                if chars[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            if i >= chars.len() {
                return Err(JavaError {
                    line,
                    message: "unterminated comment".to_owned(),
                });
            }
            i += 2;
        } else if c == '"' || c == '\'' {
            let start_line = line;
            i += 1;
            loop {
                match chars.get(i) {
                    None | Some('\n') => {
                        return Err(JavaError {
                            line: start_line,
                            message: "unterminated literal".to_owned(),
                        });
                    }
                    Some('\\') => i += 2,
                    Some(&quote) if quote == c => {
                        i += 1;
                        break;
                    }
                    Some(_) => i += 1,
                }
            }
            tokens.push(Spanned {
                token: Token::Literal,
                line: start_line,
            });
        } else if c.is_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            tokens.push(Spanned {
                token: Token::Ident(chars[start..i].iter().collect()),
                line,
            });
        } else if c.is_ascii_digit() {
            while i < chars.len()
                && (chars[i].is_alphanumeric() || chars[i] == '.' || chars[i] == '_')
            {
                i += 1;
            }
            tokens.push(Spanned {
                token: Token::Literal,
                line,
            });
        } else {
            tokens.push(Spanned {
                token: Token::Symbol(c),
                line,
            });
            i += 1;
        }
    }
    tokens.push(Spanned {
        token: Token::Symbol('\0'),
        line,
    });
    Ok(tokens)
}

const MODIFIERS: &[&str] = &[
    "public",
    "protected",
    "private",
    "static",
    "final",
    "abstract",
    "synchronized",
    "native",
    "strictfp",
    "transient",
    "volatile",
    "default",
    "sealed",
    "non-sealed",
];

struct Parser {
    tokens: Vec<Spanned>,
    position: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.position].token
    }

    fn peek_at(&self, offset: usize) -> &Token {
        let index = (self.position + offset).min(self.tokens.len() - 1);
        &self.tokens[index].token
    }

    fn line(&self) -> u32 {
        self.tokens[self.position].line
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.position].token.clone();
        if token != Token::Symbol('\0') {
            self.position += 1;
        }
        token
    }

    fn at_end(&self) -> bool {
        *self.peek() == Token::Symbol('\0')
    }

    fn is_symbol(&self, symbol: char) -> bool {
        *self.peek() == Token::Symbol(symbol)
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(self.peek(), Token::Ident(name) if name == word)
    }

    fn error(&self, message: impl Into<String>) -> JavaError {
        JavaError {
            line: self.line(),
            message: message.into(),
        }
    }

    fn expect_symbol(&mut self, symbol: char) -> Result<(), JavaError> {
        if self.is_symbol(symbol) {
            self.advance();
            Ok(())
        } else {
            Err(self.error(format!("expected `{symbol}`")))
        }
    }

    fn identifier(&mut self) -> Result<String, JavaError> {
        match self.peek().clone() {
            Token::Ident(name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(self.error("expected a name")),
        }
    }

    /// Skips a balanced group that starts at the current opening symbol.
    fn skip_group(&mut self, open: char, close: char) -> Result<(), JavaError> {
        let mut depth = 0;
        loop {
            if self.at_end() {
                return Err(self.error(format!("unexpected end of file, missing `{close}`")));
            }
            let token = self.advance();
            if token == Token::Symbol(open) {
                depth += 1;
            } else if token == Token::Symbol(close) {
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
            }
        }
    }

    fn compilation_unit(&mut self) -> Result<Vec<ClassInfo>, JavaError> {
        let mut package = String::new();
        if self.is_word("package") {
            self.advance();
            let mut parts = vec![self.identifier()?];
            while self.is_symbol('.') {
                self.advance();
                parts.push(self.identifier()?);
            }
            self.expect_symbol(';')?;
            package = parts.join("/");
        }
        while self.is_word("import") {
            while !self.is_symbol(';') && !self.at_end() {
                self.advance();
            }
            self.expect_symbol(';')?;
        }
        let mut classes = Vec::new();
        while !self.at_end() {
            if self.is_symbol(';') {
                self.advance();
                continue;
            }
            let modifiers = self.modifiers()?;
            if self.is_word("class") {
                self.advance();
                classes.push(self.class_declaration(&package, modifiers)?);
            } else {
                return Err(self.error("expected a class declaration"));
            }
        }
        Ok(classes)
    }

    /// Reads the modifiers and annotations in front of a declaration. Returns the access flags
    /// that matter to a caller.
    fn modifiers(&mut self) -> Result<u16, JavaError> {
        let mut access = 0;
        loop {
            match self.peek().clone() {
                Token::Symbol('@') if !matches!(self.peek_at(1), Token::Ident(word) if word == "interface") =>
                {
                    self.advance();
                    self.identifier()?;
                    while self.is_symbol('.') {
                        self.advance();
                        self.identifier()?;
                    }
                    if self.is_symbol('(') {
                        self.skip_group('(', ')')?;
                    }
                }
                Token::Ident(word) if MODIFIERS.contains(&word.as_str()) => {
                    self.advance();
                    match word.as_str() {
                        "public" => access |= ACC_PUBLIC,
                        "static" => access |= ACC_STATIC,
                        _ => {}
                    }
                }
                _ => return Ok(access),
            }
        }
    }

    fn class_declaration(&mut self, package: &str, access: u16) -> Result<ClassInfo, JavaError> {
        let name = self.identifier()?;
        let internal = if package.is_empty() {
            name.clone()
        } else {
            format!("{package}/{name}")
        };
        if self.is_symbol('<') {
            return Err(self.error("generic classes are not supported yet"));
        }
        while !self.is_symbol('{') {
            if self.at_end() {
                return Err(self.error("expected a class body"));
            }
            self.advance();
        }
        self.expect_symbol('{')?;
        let mut methods = Vec::new();
        while !self.is_symbol('}') {
            if self.at_end() {
                return Err(self.error("unexpected end of file, missing `}`"));
            }
            if self.is_symbol(';') {
                self.advance();
                continue;
            }
            if let Some(method) = self.member(&name)? {
                methods.push(method);
            }
        }
        self.expect_symbol('}')?;
        Ok(ClassInfo {
            access,
            name: internal,
            methods,
            metadata: None,
        })
    }

    /// Reads one member of a class body. Methods are returned when their signature can be
    /// described; fields, constructors, initializers and nested types are skipped.
    fn member(&mut self, class_name: &str) -> Result<Option<MethodInfo>, JavaError> {
        let access = self.modifiers()?;
        if self.is_symbol('{') {
            self.skip_group('{', '}')?;
            return Ok(None);
        }
        if self.is_word("class")
            || self.is_word("interface")
            || self.is_word("enum")
            || self.is_word("record")
        {
            while !self.is_symbol('{') && !self.at_end() {
                self.advance();
            }
            self.skip_group('{', '}')?;
            return Ok(None);
        }
        if self.is_symbol('<') {
            return Err(self.error("generic methods are not supported yet"));
        }
        // The tokens up to `(`, `=` or `;` are a type and a name, or the name of a constructor.
        let mut type_tokens = Vec::new();
        loop {
            match self.peek().clone() {
                Token::Symbol('(') | Token::Symbol('=') | Token::Symbol(';') => break,
                Token::Symbol('<') => return Err(self.error("generic types are not supported yet")),
                Token::Symbol('\0') => return Err(self.error("unexpected end of file")),
                Token::Ident(word) => {
                    type_tokens.push(word);
                    self.advance();
                }
                Token::Symbol(symbol) => {
                    type_tokens.push(symbol.to_string());
                    self.advance();
                }
                Token::Literal => {
                    self.advance();
                }
            }
        }
        if self.is_symbol('=') || self.is_symbol(';') {
            // A field: skip its initializer up to the `;` that ends it.
            let mut depth = 0i32;
            loop {
                match self.advance() {
                    Token::Symbol('{') | Token::Symbol('(') => depth += 1,
                    Token::Symbol('}') | Token::Symbol(')') => depth -= 1,
                    Token::Symbol(';') if depth <= 0 => return Ok(None),
                    Token::Symbol('\0') => return Err(self.error("unexpected end of file")),
                    _ => {}
                }
            }
        }
        let name = type_tokens
            .pop()
            .ok_or_else(|| self.error("expected a member name"))?;
        if name == class_name && type_tokens.is_empty() {
            // A constructor.
            self.skip_group('(', ')')?;
            self.skip_throws_and_body()?;
            return Ok(None);
        }
        let return_type = type_tokens.join("");
        self.expect_symbol('(')?;
        let mut descriptor = String::from("(");
        let mut describable = true;
        while !self.is_symbol(')') {
            self.skip_parameter_modifiers()?;
            let mut parameter = Vec::new();
            while !self.is_symbol(',') && !self.is_symbol(')') {
                match self.advance() {
                    Token::Ident(word) => parameter.push(word),
                    Token::Symbol(symbol) => parameter.push(symbol.to_string()),
                    Token::Literal => {}
                }
                if self.at_end() {
                    return Err(self.error("unexpected end of file in a parameter list"));
                }
            }
            // The last word of a parameter is its name; the rest is its type.
            parameter.pop();
            match descriptor_of(&parameter.join(""), false) {
                Some(part) => descriptor.push_str(&part),
                None => describable = false,
            }
            if self.is_symbol(',') {
                self.advance();
            }
        }
        self.expect_symbol(')')?;
        descriptor.push(')');
        match descriptor_of(&return_type, true) {
            Some(part) => descriptor.push_str(&part),
            None => describable = false,
        }
        self.skip_throws_and_body()?;
        if !describable || access & ACC_PUBLIC == 0 {
            return Ok(None);
        }
        Ok(Some(MethodInfo {
            access: access | ACC_PUBLIC,
            name,
            descriptor,
        }))
    }

    fn skip_parameter_modifiers(&mut self) -> Result<(), JavaError> {
        loop {
            match self.peek().clone() {
                Token::Ident(word) if word == "final" => {
                    self.advance();
                }
                Token::Symbol('@') => {
                    self.advance();
                    self.identifier()?;
                }
                _ => return Ok(()),
            }
        }
    }

    /// Skips a `throws` clause and then either a body or the `;` of an abstract method.
    fn skip_throws_and_body(&mut self) -> Result<(), JavaError> {
        while !self.is_symbol('{') && !self.is_symbol(';') {
            if self.at_end() {
                return Err(self.error("unexpected end of file"));
            }
            self.advance();
        }
        if self.is_symbol('{') {
            self.skip_group('{', '}')?;
        } else {
            self.advance();
        }
        Ok(())
    }
}

/// The JVM descriptor of a Java type written as text, such as `int`, `String` or `int[]`. `None`
/// for types the declarations do not describe.
fn descriptor_of(text: &str, is_result: bool) -> Option<String> {
    if let Some(element) = text.strip_suffix("[]") {
        if is_result || element.is_empty() {
            return None;
        }
        return descriptor_of(element, false).map(|inner| format!("[{inner}"));
    }
    let descriptor = match text {
        "void" if is_result => "V",
        "int" => "I",
        "boolean" => "Z",
        "long" => "J",
        "double" => "D",
        "float" => "F",
        "char" => "C",
        "byte" => "B",
        "short" => "S",
        "String" | "java.lang.String" => "Ljava/lang/String;",
        "CharSequence" | "java.lang.CharSequence" => "Ljava/lang/CharSequence;",
        "Object" | "java.lang.Object" => "Ljava/lang/Object;",
        // The boxed primitives (`Integer ai(int)`): a reference to the wrapper class, read as a platform `Int!`
        // (derived from kotlinc output, probe `j1`, row 15r35aq10a).
        "Integer" | "java.lang.Integer" => "Ljava/lang/Integer;",
        "Long" | "java.lang.Long" => "Ljava/lang/Long;",
        "Double" | "java.lang.Double" => "Ljava/lang/Double;",
        "Float" | "java.lang.Float" => "Ljava/lang/Float;",
        "Short" | "java.lang.Short" => "Ljava/lang/Short;",
        "Byte" | "java.lang.Byte" => "Ljava/lang/Byte;",
        "Character" | "java.lang.Character" => "Ljava/lang/Character;",
        "Boolean" | "java.lang.Boolean" => "Ljava/lang/Boolean;",
        _ => return None,
    };
    Some(descriptor.to_owned())
}

#[cfg(test)]
mod tests {
    use super::parse_declarations;

    #[test]
    fn reads_public_static_methods() {
        let classes = parse_declarations(
            "public class Util {\n    public static int twice(int n) { return n * 2; }\n    private static int hidden(int n) { return n; }\n    static boolean isSmall(int n) { return n < 10; }\n}\n",
        )
        .unwrap();
        assert_eq!(classes[0].name, "Util");
        let methods: Vec<(&str, &str)> = classes[0]
            .methods
            .iter()
            .map(|m| (m.name.as_str(), m.descriptor.as_str()))
            .collect();
        assert_eq!(methods, vec![("twice", "(I)I")]);
    }

    #[test]
    fn packages_name_the_class() {
        let classes = parse_declarations(
            "package a.b;\npublic class C {\n    public static void run() {}\n}\n",
        )
        .unwrap();
        assert_eq!(classes[0].name, "a/b/C");
        assert_eq!(classes[0].methods[0].descriptor, "()V");
    }

    #[test]
    fn skips_fields_constructors_and_comments() {
        let classes = parse_declarations(
            "// header\npublic class Util {\n    /* block */ private static final String NAME = \"a;}\";\n    public Util(int x) { }\n    public static String label() { return \"s\"; }\n    public static String[] names() { return null; }\n    public static long big(long a) { return a; }\n}\n",
        )
        .unwrap();
        let names: Vec<&str> = classes[0].methods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, vec!["label", "big"]);
    }

    #[test]
    fn arrays_of_primitives_are_described() {
        let classes = parse_declarations(
            "public class A {\n    public static int sum(int[] values) { return 0; }\n}\n",
        )
        .unwrap();
        assert_eq!(classes[0].methods[0].descriptor, "([I)I");
    }

    #[test]
    fn rejects_truncated_sources() {
        assert!(parse_declarations("public class A {\n    public static int f() {").is_err());
    }
}
