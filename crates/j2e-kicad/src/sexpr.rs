use thiserror::Error;

#[derive(Debug, Error)]
pub enum KicadError {
    #[error("S-expression parse error at byte {pos}: {message}")]
    SExprParse { pos: usize, message: String },

    #[error("Invalid KiCad schematic: {0}")]
    InvalidSchematic(String),

    #[error("J2E core error: {0}")]
    Core(#[from] j2e_core::error::J2eError),

    #[error("YAML serialization error: {0}")]
    Yaml(#[from] serde_yaml::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// KiCad S-expression AST node.
#[derive(Debug, Clone, PartialEq)]
pub enum SExpr {
    Atom(String),
    Quoted(String),
    List(Vec<SExpr>),
}

impl SExpr {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            SExpr::Atom(s) | SExpr::Quoted(s) => Some(s.as_str()),
            SExpr::List(_) => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        self.as_str()?.parse::<f64>().ok()
    }

    pub fn as_list(&self) -> Option<&[SExpr]> {
        match self {
            SExpr::List(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    /// Return the leading tag atom if this node is a non-empty list starting with an atom.
    pub fn tag(&self) -> Option<&str> {
        self.as_list()?.first()?.as_str()
    }

    /// Find the first child list whose tag matches `name`.
    pub fn find_child(&self, name: &str) -> Option<&SExpr> {
        self.as_list()?
            .iter()
            .skip(1)
            .find(|child| child.tag() == Some(name))
    }

    /// Iterate over all child lists whose tag matches `name`.
    pub fn children_by_tag<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a SExpr> {
        self.as_list()
            .into_iter()
            .flat_map(|items| items.iter().skip(1))
            .filter(move |child| child.tag() == Some(name))
    }

    /// Pretty-print back to KiCad S-expression format.
    pub fn to_kicad_string(&self) -> String {
        let mut out = String::new();
        self.fmt_indent(&mut out, 0);
        out
    }

    fn fmt_indent(&self, out: &mut String, depth: usize) {
        match self {
            SExpr::Atom(s) => out.push_str(s),
            SExpr::Quoted(s) => {
                out.push('"');
                for ch in s.chars() {
                    match ch {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        _ => out.push(ch),
                    }
                }
                out.push('"');
            }
            SExpr::List(items) => {
                let has_nested_list = items.iter().any(|i| matches!(i, SExpr::List(_)));
                out.push('(');
                if !has_nested_list || items.len() <= 3 && !items.iter().any(|i| matches!(i, SExpr::List(v) if v.len() > 4)) {
                    for (idx, item) in items.iter().enumerate() {
                        if idx > 0 {
                            out.push(' ');
                        }
                        item.fmt_indent(out, depth + 1);
                    }
                } else {
                    for (idx, item) in items.iter().enumerate() {
                        if idx == 0 {
                            item.fmt_indent(out, depth + 1);
                        } else if matches!(item, SExpr::List(_)) {
                            out.push('\n');
                            for _ in 0..(depth + 1) {
                                out.push_str("  ");
                            }
                            item.fmt_indent(out, depth + 1);
                        } else {
                            out.push(' ');
                            item.fmt_indent(out, depth + 1);
                        }
                    }
                }
                out.push(')');
            }
        }
    }
}

/// Parse a KiCad S-expression string into a root `SExpr`.
pub fn parse_sexpr(input: &str) -> Result<SExpr, KicadError> {
    let bytes = input.as_bytes();
    let mut pos = 0;
    skip_ws(bytes, &mut pos);
    let expr = parse_node(input, bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos < bytes.len() {
        return Err(KicadError::SExprParse {
            pos,
            message: "unexpected trailing tokens after root S-expression".to_string(),
        });
    }
    Ok(expr)
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() {
        if bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        } else {
            break;
        }
    }
}

fn parse_node(input: &str, bytes: &[u8], pos: &mut usize) -> Result<SExpr, KicadError> {
    skip_ws(bytes, pos);
    if *pos >= bytes.len() {
        return Err(KicadError::SExprParse {
            pos: *pos,
            message: "unexpected end of input".to_string(),
        });
    }

    match bytes[*pos] {
        b'(' => {
            *pos += 1;
            let mut items = Vec::new();
            loop {
                skip_ws(bytes, pos);
                if *pos >= bytes.len() {
                    return Err(KicadError::SExprParse {
                        pos: *pos,
                        message: "unclosed '(' in S-expression".to_string(),
                    });
                }
                if bytes[*pos] == b')' {
                    *pos += 1;
                    break;
                }
                items.push(parse_node(input, bytes, pos)?);
            }
            Ok(SExpr::List(items))
        }
        b')' => Err(KicadError::SExprParse {
            pos: *pos,
            message: "unexpected ')'".to_string(),
        }),
        b'"' => {
            *pos += 1;
            let mut s = String::new();
            while *pos < bytes.len() {
                let ch = input[*pos..].chars().next().unwrap();
                *pos += ch.len_utf8();
                match ch {
                    '"' => return Ok(SExpr::Quoted(s)),
                    '\\' => {
                        if *pos >= bytes.len() {
                            return Err(KicadError::SExprParse {
                                pos: *pos,
                                message: "unterminated escape sequence in string".to_string(),
                            });
                        }
                        let esc = input[*pos..].chars().next().unwrap();
                        *pos += esc.len_utf8();
                        match esc {
                            'n' => s.push('\n'),
                            'r' => s.push('\r'),
                            't' => s.push('\t'),
                            '"' => s.push('"'),
                            '\\' => s.push('\\'),
                            other => {
                                s.push('\\');
                                s.push(other);
                            }
                        }
                    }
                    other => s.push(other),
                }
            }
            Err(KicadError::SExprParse {
                pos: *pos,
                message: "unterminated quoted string".to_string(),
            })
        }
        _ => {
            let start = *pos;
            while *pos < bytes.len()
                && !bytes[*pos].is_ascii_whitespace()
                && bytes[*pos] != b'('
                && bytes[*pos] != b')'
            {
                *pos += 1;
            }
            Ok(SExpr::Atom(input[start..*pos].to_string()))
        }
    }
}
