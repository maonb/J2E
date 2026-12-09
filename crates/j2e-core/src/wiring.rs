use indexmap::IndexMap;

use crate::ast::{Endpoint, WireHop, WireOp, WireStatement};
use crate::error::J2eError;

/// Parse a single Mermaid-like wiring statement from the `nets:` list.
///
/// Examples:
/// - `rail(VCC_5V) --> R1.1`
/// - `J1.DP --[USB_DP, diff:USB, Z0:90ohm]--> U1.USB_DP`
/// - `U1.D[0..7] ==[SRAM_DATA, match:0.15mm]==> U2.D[0..7]`
/// - `U1.{GND1, GND2, EPAD} --> rail(GND)`
pub fn parse_wire_statement(index: usize, raw: &str) -> Result<WireStatement, J2eError> {
    let mut cursor = Cursor::new(raw);
    cursor.skip_ws();

    let first = parse_endpoint(&mut cursor).map_err(|msg| J2eError::WiringSyntax {
        index,
        statement: raw.to_string(),
        message: msg,
    })?;

    let mut hops = Vec::new();
    loop {
        cursor.skip_ws();
        if cursor.is_eof() {
            break;
        }
        let op = parse_operator(&mut cursor).map_err(|msg| J2eError::WiringSyntax {
            index,
            statement: raw.to_string(),
            message: msg,
        })?;
        cursor.skip_ws();
        let target = parse_endpoint(&mut cursor).map_err(|msg| J2eError::WiringSyntax {
            index,
            statement: raw.to_string(),
            message: msg,
        })?;
        hops.push(WireHop { op, target });
    }

    if hops.is_empty() {
        return Err(J2eError::WiringSyntax {
            index,
            statement: raw.to_string(),
            message: "expected at least one wiring operator (`-->` or `==>`)".to_string(),
        });
    }

    Ok(WireStatement {
        index,
        raw: raw.to_string(),
        first,
        hops,
    })
}

struct Cursor<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.input[self.pos..]
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn starts_with(&self, pat: &str) -> bool {
        self.rest().starts_with(pat)
    }

    fn consume(&mut self, pat: &str) -> bool {
        if self.starts_with(pat) {
            self.pos += pat.len();
            true
        } else {
            false
        }
    }

    fn take_while<F: Fn(char) -> bool>(&mut self, pred: F) -> &'a str {
        let start = self.pos;
        while let Some(ch) = self.rest().chars().next() {
            if pred(ch) {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        &self.input[start..self.pos]
    }
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '~' | '/')
}

fn is_part_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn parse_endpoint(c: &mut Cursor<'_>) -> Result<Endpoint, String> {
    c.skip_ws();
    if c.consume("rail(") {
        c.skip_ws();
        let name = c.take_while(|ch| ch != ')' && !ch.is_whitespace());
        if name.is_empty() {
            return Err("empty rail name inside `rail(...)`".to_string());
        }
        c.skip_ws();
        if !c.consume(")") {
            return Err(format!("unclosed `rail({name}` — expected `)`"));
        }
        return Ok(Endpoint::Rail(name.to_string()));
    }

    let part = c.take_while(is_part_char);
    if part.is_empty() {
        return Err(format!(
            "expected endpoint (`REF.PIN` or `rail(NAME)`) near `{}`",
            c.rest()
        ));
    }

    if !c.consume(".") {
        return Err(format!(
            "expected `.` after component reference `{part}` near `{}`",
            c.rest()
        ));
    }

    // Multi-pin group: REF.{P1, P2, ...}
    if c.consume("{") {
        let mut pins = Vec::new();
        loop {
            c.skip_ws();
            let pin = c.take_while(|ch| is_ident_char(ch) && ch != ',' && ch != '}');
            if pin.is_empty() {
                return Err(format!("expected pin name inside `{part}.{{...}}`"));
            }
            pins.push(pin.to_string());
            c.skip_ws();
            if c.consume(",") {
                continue;
            }
            if c.consume("}") {
                break;
            }
            return Err(format!(
                "expected `,` or `}}` inside `{part}.{{...}}` near `{}`",
                c.rest()
            ));
        }
        return Ok(Endpoint::PinGroup {
            part: part.to_string(),
            pins,
        });
    }

    // Pin or BusRange: REF.PIN or REF.PREFIX[START..END]
    let pin_or_prefix = c.take_while(|ch| is_ident_char(ch) && ch != '[');
    if c.consume("[") {
        c.skip_ws();
        let start_str = c.take_while(|ch| ch.is_ascii_digit());
        if start_str.is_empty() {
            return Err(format!("expected numeric bus start index in `{part}.{pin_or_prefix}[...]`"));
        }
        c.skip_ws();
        if !c.consume("..") {
            return Err(format!("expected `..` in bus range `{part}.{pin_or_prefix}[...]`"));
        }
        c.skip_ws();
        let end_str = c.take_while(|ch| ch.is_ascii_digit());
        if end_str.is_empty() {
            return Err(format!("expected numeric bus end index in `{part}.{pin_or_prefix}[...]`"));
        }
        c.skip_ws();
        if !c.consume("]") {
            return Err(format!("unclosed bus range `{part}.{pin_or_prefix}[{start_str}..{end_str}`"));
        }
        let start: u32 = start_str
            .parse()
            .map_err(|_| format!("invalid bus start `{start_str}`"))?;
        let end: u32 = end_str
            .parse()
            .map_err(|_| format!("invalid bus end `{end_str}`"))?;
        return Ok(Endpoint::BusRange {
            part: part.to_string(),
            prefix: pin_or_prefix.to_string(),
            start,
            end,
        });
    }

    if pin_or_prefix.is_empty() {
        return Err(format!("expected pin name after `{part}.`"));
    }

    Ok(Endpoint::Pin {
        part: part.to_string(),
        pin: pin_or_prefix.to_string(),
    })
}

fn parse_operator(c: &mut Cursor<'_>) -> Result<WireOp, String> {
    c.skip_ws();
    if c.consume("-->") {
        return Ok(WireOp::Single {
            name: None,
            attrs: IndexMap::new(),
        });
    }
    if c.consume("--[") {
        let (name, attrs) = parse_bracket_meta(c)?;
        if !c.consume("-->") {
            return Err(format!(
                "expected `-->` after `--[...]` near `{}`",
                c.rest()
            ));
        }
        return Ok(WireOp::Single { name, attrs });
    }
    if c.consume("==>") {
        return Ok(WireOp::Bus {
            name: None,
            attrs: IndexMap::new(),
        });
    }
    if c.consume("==[") {
        let (name, attrs) = parse_bracket_meta(c)?;
        if !(c.consume("==>") || c.consume("=>")) {
            return Err(format!(
                "expected `==>` after `==[...]` near `{}`",
                c.rest()
            ));
        }
        return Ok(WireOp::Bus { name, attrs });
    }

    Err(format!(
        "expected wiring operator (`-->`, `--[...]-->`, `==>`, `==[...]==>`) near `{}`",
        c.rest()
    ))
}

fn parse_bracket_meta(c: &mut Cursor<'_>) -> Result<(Option<String>, IndexMap<String, String>), String> {
    let raw_meta = c.take_while(|ch| ch != ']');
    if !c.consume("]") {
        return Err("unclosed `[...]` metadata block in wire operator".to_string());
    }

    let mut name: Option<String> = None;
    let mut attrs: IndexMap<String, String> = IndexMap::new();

    for (i, token) in raw_meta.split(',').enumerate() {
        let item = token.trim();
        if item.is_empty() {
            continue;
        }
        if let Some((k, v)) = item.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key.is_empty() || val.is_empty() {
                return Err(format!("invalid attribute `{item}` inside `[...]`"));
            }
            attrs.insert(key.to_string(), val.to_string());
        } else if i == 0 && name.is_none() {
            name = Some(item.to_string());
        } else {
            return Err(format!(
                "unexpected bare token `{item}` in `[...]` (attributes must use `key:value`)"
            ));
        }
    }

    Ok((name, attrs))
}
