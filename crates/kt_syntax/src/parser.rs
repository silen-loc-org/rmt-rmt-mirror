use crate::ParseError;
use crate::ast::{
    BinaryOp, Call, CompareOp, Condition, Expr, File, Function, Parameter, Part, Statement,
};
use crate::lexer::{Spanned, Token, tokenize};

pub fn parse(source: &str) -> Result<File, ParseError> {
    let mut parser = Parser {
        tokens: tokenize(source)?,
        position: 0,
    };
    let mut functions = Vec::new();
    while !parser.at_end() {
        functions.push(parser.function()?);
    }
    Ok(File { functions })
}

struct Parser {
    tokens: Vec<Spanned>,
    position: usize,
}

impl Parser {
    fn peek(&self) -> &Spanned {
        &self.tokens[self.position]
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

    fn error(&self, message: String) -> ParseError {
        ParseError {
            line: self.peek().line,
            message,
        }
    }

    fn function(&mut self) -> Result<Function, ParseError> {
        let start = self.expect(Token::Fun, "`fun`")?;
        let name = self.identifier("function name")?;
        self.expect(Token::LParen, "`(`")?;
        let mut parameters = Vec::new();
        while self.peek().token != Token::RParen {
            let line = self.peek().line;
            let name = self.identifier("parameter name")?;
            self.expect(Token::Colon, "`:`")?;
            let type_name = self.identifier("parameter type")?;
            parameters.push(Parameter {
                name,
                type_name,
                line,
            });
            if self.peek().token == Token::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(Token::RParen, "`)`")?;
        let return_type = if self.peek().token == Token::Colon {
            self.advance();
            Some(self.identifier("return type")?)
        } else {
            None
        };
        let (body, end_line) = self.block()?;
        Ok(Function {
            name,
            parameters,
            return_type,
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
        match self.peek().token {
            Token::Return => {
                self.advance();
                let ends = matches!(self.peek().token, Token::RBrace | Token::Semicolon);
                let value = if ends { None } else { Some(self.expression()?) };
                Ok(Statement::Return { value, line })
            }
            Token::If => self.if_statement(),
            _ => {
                let expr = self.expression()?;
                if !matches!(expr, Expr::Call(_)) {
                    return Err(ParseError {
                        line,
                        message: "only calls can be used as statements yet".to_owned(),
                    });
                }
                Ok(Statement::Expr { expr, line })
            }
        }
    }

    fn if_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.advance().line;
        self.expect(Token::LParen, "`(`")?;
        let left = self.expression()?;
        let op = match self.peek().token {
            Token::EqEq => CompareOp::Eq,
            Token::NotEq => CompareOp::Ne,
            Token::Lt => CompareOp::Lt,
            Token::Le => CompareOp::Le,
            Token::Gt => CompareOp::Gt,
            Token::Ge => CompareOp::Ge,
            _ => return Err(self.error("expected a comparison".to_owned())),
        };
        self.advance();
        let right = self.expression()?;
        self.expect(Token::RParen, "`)`")?;
        let (then_body, _) = self.block()?;
        let else_body = if self.peek().token == Token::Else {
            self.advance();
            Some(self.block()?.0)
        } else {
            None
        };
        Ok(Statement::If {
            condition: Condition {
                op,
                left,
                right,
                line,
            },
            then_body,
            else_body,
            line,
        })
    }

    /// `additive`, the lowest precedence of the expression grammar.
    fn expression(&mut self) -> Result<Expr, ParseError> {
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

    fn primary(&mut self) -> Result<Expr, ParseError> {
        let line = self.peek().line;
        match self.peek().token.clone() {
            Token::Int(value) => {
                self.advance();
                Ok(Expr::Int(value))
            }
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
            Token::Ident(name) => {
                self.advance();
                if self.peek().token == Token::LParen {
                    self.advance();
                    return self.call_arguments(name, line);
                }
                Ok(Expr::Name(name))
            }
            _ => Err(self.error("unsupported expression".to_owned())),
        }
    }

    fn call_arguments(&mut self, callee: String, line: u32) -> Result<Expr, ParseError> {
        let mut args = Vec::new();
        while self.peek().token != Token::RParen {
            args.push(self.expression()?);
            if self.peek().token == Token::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(Token::RParen, "`)`")?;
        Ok(Expr::Call(Call { callee, args, line }))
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
    use crate::ast::{BinaryOp, Call, CompareOp, Part, Statement};
    use crate::{Expr, ParseError};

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
        assert_eq!(condition.op, CompareOp::Ge);
        assert_eq!(then_body.len(), 1);
        assert_eq!(else_body.map(|body| body.len()), Some(1));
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
}
