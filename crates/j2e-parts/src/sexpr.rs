use crate::error::PartsError;

/// S-expression AST node retaining exact byte spans into the source text.
#[derive(Debug, Clone, PartialEq)]
pub struct SExpr {
    pub kind: SExprKind,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SExprKind {
    Atom(String),
    Quoted(String),
    List(Vec<SExpr>),
}

impl SExpr {
    pub fn as_str(&self) -> Option<&str> {
        match &self.kind {
            SExprKind::Atom(s) | SExprKind::Quoted(s) => Some(s.as_str()),
            SExprKind::List(_) => None,
        }
    }

    pub fn as_list(&self) -> Option<&[SExpr]> {
        match &self.kind {
            SExprKind::List(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    pub fn tag(&self) -> Option<&str> {
        self.as_list()?.first()?.as_str()
    }

    pub fn children_by_tag<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a SExpr> {
        self.as_list()
            .into_iter()
            .flat_map(|items| items.iter().skip(1))
            .filter(move |child| child.tag() == Some(name))
    }

    /// Return the exact raw substring of this S-expression in `src`.
    pub fn slice_raw<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }
}

pub fn parse_sexpr(input: &str) -> Result<SExpr, PartsError> {
    let bytes = input.as_bytes();
    let mut pos = 0;
    skip_ws(bytes, &mut pos);
    let expr = parse_node(input, bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos < bytes.len() {
        return Err(PartsError::SExprParse {
            pos,
            message: "unexpected trailing tokens after root S-expression".to_string(),
        });
    }
    Ok(expr)
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn parse_node(input: &str, bytes: &[u8], pos: &mut usize) -> Result<SExpr, PartsError> {
    skip_ws(bytes, pos);
    if *pos >= bytes.len() {
        return Err(PartsError::SExprParse {
            pos: *pos,
            message: "unexpected end of input".to_string(),
        });
    }

    let start = *pos;
    match bytes[*pos] {
        b'(' => {
            *pos += 1;
            let mut items = Vec::new();
            loop {
                skip_ws(bytes, pos);
                if *pos >= bytes.len() {
                    return Err(PartsError::SExprParse {
                        pos: start,
                        message: "unclosed '(' in S-expression".to_string(),
                    });
                }
                if bytes[*pos] == b')' {
                    *pos += 1;
                    return Ok(SExpr {
                        kind: SExprKind::List(items),
                        start,
                        end: *pos,
                    });
                }
                items.push(parse_node(input, bytes, pos)?);
            }
        }
        b')' => Err(PartsError::SExprParse {
            pos: *pos,
            message: "unexpected ')'".to_string(),
        }),
        b'"' => parse_quoted(input, bytes, pos),
        _ => parse_atom(input, bytes, pos),
    }
}

fn parse_quoted(input: &str, bytes: &[u8], pos: &mut usize) -> Result<SExpr, PartsError> {
    let start = *pos;
    *pos += 1;
    let mut out = String::new();
    while *pos < bytes.len() {
        let ch = bytes[*pos];
        if ch == b'"' {
            *pos += 1;
            return Ok(SExpr {
                kind: SExprKind::Quoted(out),
                start,
                end: *pos,
            });
        }
        if ch == b'\\' {
            *pos += 1;
            if *pos >= bytes.len() {
                return Err(PartsError::SExprParse {
                    pos: *pos,
                    message: "unterminated escape in quoted string".to_string(),
                });
            }
            match bytes[*pos] {
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                other => out.push(other as char),
            }
            *pos += 1;
        } else {
            let s = &input[*pos..];
            let c = s.chars().next().ok_or(PartsError::SExprParse {
                pos: *pos,
                message: "invalid UTF-8 in quoted string".to_string(),
            })?;
            out.push(c);
            *pos += c.len_utf8();
        }
    }
    Err(PartsError::SExprParse {
        pos: start,
        message: "unterminated quoted string".to_string(),
    })
}

fn parse_atom(input: &str, bytes: &[u8], pos: &mut usize) -> Result<SExpr, PartsError> {
    let start = *pos;
    while *pos < bytes.len() {
        let b = bytes[*pos];
        if b.is_ascii_whitespace() || b == b'(' || b == b')' || b == b'"' {
            break;
        }
        *pos += 1;
    }
    if *pos == start {
        return Err(PartsError::SExprParse {
            pos: *pos,
            message: "empty atom".to_string(),
        });
    }
    Ok(SExpr {
        kind: SExprKind::Atom(input[start..*pos].to_string()),
        start,
        end: *pos,
    })
}
