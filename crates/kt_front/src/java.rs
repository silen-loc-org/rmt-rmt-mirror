//! Java generic signatures and descriptors (JVMS 4.7.9.1), read into a small tree that the session
//! turns into Kotlin types.

/// A Java type as a signature writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JType {
    /// A primitive or `V`: one of `B C D F I J S Z V`.
    Primitive(char),
    /// A class type with the type arguments of its innermost class.
    Class {
        name: String,
        args: Vec<JArg>,
    },
    /// A type variable.
    Var(String),
    Array(Box<JType>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JArg {
    Star,
    Exact(JType),
    Extends(JType),
    Super(JType),
}

/// A type parameter of a generic class or method: its name and bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JTypeParam {
    pub name: String,
    pub bounds: Vec<JType>,
}

pub struct ClassSignature {
    pub type_params: Vec<JTypeParam>,
    pub superclass: Option<JType>,
    pub interfaces: Vec<JType>,
}

pub struct MethodSignature {
    pub type_params: Vec<JTypeParam>,
    pub params: Vec<JType>,
    pub result: JType,
}

struct Cursor<'s> {
    text: &'s [u8],
    at: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn next(&mut self) -> Result<u8, String> {
        let byte = self.peek().ok_or("truncated signature")?;
        self.at += 1;
        Ok(byte)
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        if self.next()? == byte {
            Ok(())
        } else {
            Err(format!("expected `{}` in signature", byte as char))
        }
    }

    fn identifier(&mut self, stops: &[u8]) -> Result<String, String> {
        let start = self.at;
        while let Some(byte) = self.peek() {
            if stops.contains(&byte) {
                break;
            }
            self.at += 1;
        }
        String::from_utf8(self.text[start..self.at].to_vec()).map_err(|e| e.to_string())
    }

    fn type_params(&mut self) -> Result<Vec<JTypeParam>, String> {
        let mut params = Vec::new();
        if self.peek() != Some(b'<') {
            return Ok(params);
        }
        self.next()?;
        while self.peek() != Some(b'>') {
            let name = self.identifier(b":")?;
            let mut bounds = Vec::new();
            while self.peek() == Some(b':') {
                self.next()?;
                if matches!(self.peek(), Some(b'L' | b'T' | b'[')) {
                    bounds.push(self.reference()?);
                }
            }
            params.push(JTypeParam { name, bounds });
        }
        self.next()?;
        Ok(params)
    }

    fn ty(&mut self) -> Result<JType, String> {
        match self.peek().ok_or("truncated signature")? {
            primitive @ (b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' | b'V') => {
                self.next()?;
                Ok(JType::Primitive(primitive as char))
            }
            _ => self.reference(),
        }
    }

    fn reference(&mut self) -> Result<JType, String> {
        match self.next()? {
            b'L' => {
                let mut name = self.identifier(b"<;.")?;
                let mut args = self.args()?;
                while self.peek() == Some(b'.') {
                    self.next()?;
                    name.push('$');
                    name.push_str(&self.identifier(b"<;.")?);
                    args = self.args()?;
                }
                self.expect(b';')?;
                Ok(JType::Class { name, args })
            }
            b'T' => {
                let name = self.identifier(b";")?;
                self.expect(b';')?;
                Ok(JType::Var(name))
            }
            b'[' => Ok(JType::Array(Box::new(self.ty()?))),
            other => Err(format!("unexpected `{}` in signature", other as char)),
        }
    }

    fn args(&mut self) -> Result<Vec<JArg>, String> {
        let mut args = Vec::new();
        if self.peek() != Some(b'<') {
            return Ok(args);
        }
        self.next()?;
        while self.peek() != Some(b'>') {
            args.push(match self.peek().ok_or("truncated signature")? {
                b'*' => {
                    self.next()?;
                    JArg::Star
                }
                b'+' => {
                    self.next()?;
                    JArg::Extends(self.reference()?)
                }
                b'-' => {
                    self.next()?;
                    JArg::Super(self.reference()?)
                }
                _ => JArg::Exact(self.reference()?),
            });
        }
        self.next()?;
        Ok(args)
    }
}

pub fn parse_class_signature(text: &str) -> Result<ClassSignature, String> {
    let mut cursor = Cursor {
        text: text.as_bytes(),
        at: 0,
    };
    let type_params = cursor.type_params()?;
    let superclass = Some(cursor.reference()?);
    let mut interfaces = Vec::new();
    while cursor.peek().is_some() {
        interfaces.push(cursor.reference()?);
    }
    Ok(ClassSignature {
        type_params,
        superclass,
        interfaces,
    })
}

/// A method's generic signature or plain descriptor.
pub fn parse_method_signature(text: &str) -> Result<MethodSignature, String> {
    let mut cursor = Cursor {
        text: text.as_bytes(),
        at: 0,
    };
    let type_params = cursor.type_params()?;
    cursor.expect(b'(')?;
    let mut params = Vec::new();
    while cursor.peek() != Some(b')') {
        params.push(cursor.ty()?);
    }
    cursor.next()?;
    let result = cursor.ty()?;
    Ok(MethodSignature {
        type_params,
        params,
        result,
    })
}

/// A field's generic signature or plain descriptor.
pub fn parse_field_signature(text: &str) -> Result<JType, String> {
    let mut cursor = Cursor {
        text: text.as_bytes(),
        at: 0,
    };
    cursor.ty()
}
