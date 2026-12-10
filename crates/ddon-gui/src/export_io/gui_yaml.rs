//! Pure-Rust YAML serialization and parsing over `serde_json::Value` for editable GUI
//! documents (`.gui.yaml`).

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Number, Value};
use std::fmt::Write as _;

/// Serializes `value` as a YAML document ending with a newline.
pub(crate) fn to_yaml<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let json = serde_json::to_value(value).map_err(|error| error.to_string())?;
    let mut out = String::new();
    write_value(&json, 0, &mut out);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    Ok(out.into_bytes())
}

/// Deserializes a YAML (or JSON) byte slice into `T`.
pub(crate) fn from_yaml<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    let text = std::str::from_utf8(bytes).map_err(|error| format!("invalid UTF-8: {error}"))?;
    let value = parse_document(text)?;
    serde_json::from_value(value).map_err(|error| error.to_string())
}

fn write_value(value: &Value, indent: usize, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => write_number(n, out),
        Value::String(s) => write_scalar_str(s, out),
        Value::Array(items) => write_array(items, indent, out),
        Value::Object(map) => write_object(map, indent, out),
    }
}

fn write_number(n: &Number, out: &mut String) {
    let _ = write!(out, "{n}");
}

fn write_array(items: &[Value], indent: usize, out: &mut String) {
    if items.is_empty() {
        out.push_str("[]");
        return;
    }
    for (idx, item) in items.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
            push_indent(out, indent);
        }
        match item {
            Value::Array(inner) if !inner.is_empty() => {
                out.push_str("-\n");
                push_indent(out, indent + 2);
                write_array(inner, indent + 2, out);
            }
            Value::Object(inner) if !inner.is_empty() => {
                out.push_str("- ");
                write_object(inner, indent + 2, out);
            }
            other => {
                out.push_str("- ");
                write_value(other, indent + 2, out);
            }
        }
    }
}

fn write_object(map: &Map<String, Value>, indent: usize, out: &mut String) {
    if map.is_empty() {
        out.push_str("{}");
        return;
    }
    for (idx, (key, val)) in map.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
            push_indent(out, indent);
        }
        write_scalar_str(key, out);
        match val {
            Value::Array(items) if !items.is_empty() => {
                out.push_str(":\n");
                push_indent(out, indent + 2);
                write_array(items, indent + 2, out);
            }
            Value::Object(inner) if !inner.is_empty() => {
                out.push_str(":\n");
                push_indent(out, indent + 2);
                write_object(inner, indent + 2, out);
            }
            other => {
                out.push_str(": ");
                write_value(other, indent + 2, out);
            }
        }
    }
}

fn push_indent(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push(' ');
    }
}

fn write_scalar_str(s: &str, out: &mut String) {
    if is_safe_plain_string(s) {
        out.push_str(s);
        return;
    }
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn is_safe_plain_string(s: &str) -> bool {
    if s.is_empty() || s.trim() != s {
        return false;
    }
    if matches!(
        s.to_ascii_lowercase().as_str(),
        "null"
            | "~"
            | "true"
            | "false"
            | "yes"
            | "no"
            | "on"
            | "off"
            | ".inf"
            | "-.inf"
            | "+.inf"
            | ".nan"
    ) || s.parse::<i64>().is_ok()
        || s.parse::<u64>().is_ok()
        || s.parse::<f64>().is_ok()
    {
        return false;
    }
    if let Some(first) = s.chars().next()
        && matches!(
            first,
            '-' | '?'
                | ':'
                | ','
                | '['
                | ']'
                | '{'
                | '}'
                | '#'
                | '&'
                | '*'
                | '!'
                | '|'
                | '>'
                | '\''
                | '"'
                | '%'
                | '@'
                | '`'
        )
    {
        return false;
    }
    !s.contains(": ")
        && !s.contains(" #")
        && !s.ends_with(':')
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c, '[' | ']' | '{' | '}' | ',' | '"' | '\'' | '\\'))
}

#[derive(Clone)]
struct Line<'a> {
    no: usize,
    indent: usize,
    text: &'a str,
}

fn parse_document(raw: &str) -> Result<Value, String> {
    let stripped = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let normalized = stripped.replace("\r\n", "\n");
    let lines = collect_lines(&normalized)?;
    if lines.is_empty() {
        return Ok(Value::Null);
    }
    let mut pos = 0;
    let value = parse_block(&lines, &mut pos, lines[0].indent)?;
    if let Some(extra) = lines.get(pos) {
        return Err(format!("line {}: unexpected trailing content", extra.no));
    }
    Ok(value)
}

fn collect_lines(text: &str) -> Result<Vec<Line<'_>>, String> {
    let mut out = Vec::new();
    for (idx, raw_line) in text.split('\n').enumerate() {
        let no = idx + 1;
        let trimmed_end = strip_comment(raw_line).trim_end();
        if trimmed_end.trim().is_empty() {
            continue;
        }
        let indent = trimmed_end.bytes().take_while(|b| *b == b' ').count();
        if trimmed_end[..indent].contains('\t') {
            return Err(format!("line {no}: tabs are not allowed in indentation"));
        }
        let body = &trimmed_end[indent..];
        if indent == 0 && (body == "---" || body == "...") {
            continue;
        }
        out.push(Line {
            no,
            indent,
            text: body,
        });
    }
    Ok(out)
}

fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_double = false;
    let mut in_single = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_double {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
        } else if in_single {
            if b == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                in_single = false;
            }
        } else {
            match b {
                b'"' => in_double = true,
                b'\'' => in_single = true,
                b'#' if i == 0 || bytes[i - 1].is_ascii_whitespace() => return &line[..i],
                _ => {}
            }
        }
        i += 1;
    }
    line
}

fn parse_block(lines: &[Line<'_>], pos: &mut usize, min_indent: usize) -> Result<Value, String> {
    let Some(first) = lines.get(*pos) else {
        return Ok(Value::Null);
    };
    if first.indent < min_indent {
        return Ok(Value::Null);
    }
    if is_sequence_item(first.text) {
        return parse_sequence(lines, pos, first.indent);
    }
    if split_mapping_key(first.text).is_some() {
        return parse_mapping(lines, pos, first.indent);
    }
    let line = &lines[*pos];
    *pos += 1;
    parse_inline_value(line.text, line.no)
}

fn is_sequence_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ")
}

fn parse_sequence(lines: &[Line<'_>], pos: &mut usize, indent: usize) -> Result<Value, String> {
    let mut items = Vec::new();
    while let Some(line) = lines.get(*pos) {
        if line.indent != indent || !is_sequence_item(line.text) {
            break;
        }
        let line_no = line.no;
        let rest = line.text.strip_prefix('-').unwrap_or("").trim_start();
        *pos += 1;
        if rest.is_empty() {
            if let Some(next) = lines.get(*pos)
                && next.indent > indent
            {
                items.push(parse_block(lines, pos, next.indent)?);
            } else {
                items.push(Value::Null);
            }
        } else if is_sequence_item(rest) {
            let nested_indent = indent + 2;
            let mut synth = vec![Line {
                no: line_no,
                indent: nested_indent,
                text: rest,
            }];
            while let Some(next) = lines.get(*pos) {
                if next.indent <= indent {
                    break;
                }
                synth.push(next.clone());
                *pos += 1;
            }
            let mut inner_pos = 0;
            items.push(parse_block(&synth, &mut inner_pos, nested_indent)?);
        } else if split_mapping_key(rest).is_some() {
            let item_indent = line.indent + (line.text.len() - rest.len());
            let mut synth = vec![Line {
                no: line_no,
                indent: item_indent,
                text: rest,
            }];
            while let Some(next) = lines.get(*pos) {
                if next.indent <= indent {
                    break;
                }
                synth.push(next.clone());
                *pos += 1;
            }
            let mut inner_pos = 0;
            items.push(parse_mapping(&synth, &mut inner_pos, item_indent)?);
        } else {
            items.push(parse_inline_value(rest, line_no)?);
        }
    }
    Ok(Value::Array(items))
}

fn parse_mapping(lines: &[Line<'_>], pos: &mut usize, indent: usize) -> Result<Value, String> {
    let mut map = Map::new();
    while let Some(line) = lines.get(*pos) {
        if line.indent != indent || is_sequence_item(line.text) {
            break;
        }
        let Some((raw_key, raw_val)) = split_mapping_key(line.text) else {
            return Err(format!("line {}: expected mapping key", line.no));
        };
        let key = parse_key_scalar(raw_key, line.no)?;
        let line_no = line.no;
        *pos += 1;
        let val = if raw_val.is_empty() {
            if let Some(next) = lines.get(*pos)
                && (next.indent > indent || (next.indent == indent && is_sequence_item(next.text)))
            {
                parse_block(lines, pos, next.indent)?
            } else {
                Value::Null
            }
        } else {
            parse_inline_value(raw_val, line_no)?
        };
        map.insert(key, val);
    }
    Ok(Value::Object(map))
}

fn split_mapping_key(text: &str) -> Option<(&str, &str)> {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut in_double = false;
    let mut in_single = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_double {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
        } else if in_single {
            if b == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                in_single = false;
            }
        } else {
            match b {
                b'"' => in_double = true,
                b'\'' => in_single = true,
                b'{' | b'[' => return None,
                b':' if i + 1 == bytes.len() || bytes[i + 1].is_ascii_whitespace() => {
                    let key = text[..i].trim();
                    let val = text[i + 1..].trim();
                    return Some((key, val));
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn parse_key_scalar(raw: &str, line_no: usize) -> Result<String, String> {
    match parse_inline_value(raw, line_no)? {
        Value::String(s) => Ok(s),
        Value::Null => Ok("null".to_owned()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Array(_) | Value::Object(_) => {
            Err(format!("line {line_no}: mapping key must be a scalar"))
        }
    }
}

fn parse_inline_value(raw: &str, line_no: usize) -> Result<Value, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Value::Null);
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let mut cursor = FlowCursor::new(trimmed, line_no);
        let val = cursor.parse_value()?;
        cursor.skip_ws();
        if !cursor.is_eof() {
            return Err(format!("line {line_no}: trailing tokens in flow value"));
        }
        return Ok(val);
    }
    if trimmed.starts_with('"') {
        let (s, rest) = parse_double_quoted(trimmed, line_no)?;
        if !rest.trim().is_empty() {
            return Err(format!("line {line_no}: trailing text after quoted string"));
        }
        return Ok(Value::String(s));
    }
    if trimmed.starts_with('\'') {
        let (s, rest) = parse_single_quoted(trimmed, line_no)?;
        if !rest.trim().is_empty() {
            return Err(format!("line {line_no}: trailing text after quoted string"));
        }
        return Ok(Value::String(s));
    }
    Ok(parse_plain_scalar(trimmed))
}

fn parse_plain_scalar(s: &str) -> Value {
    match s {
        "null" | "Null" | "NULL" | "~" => Value::Null,
        "true" | "True" | "TRUE" => Value::Bool(true),
        "false" | "False" | "FALSE" => Value::Bool(false),
        _ => {
            if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))
                && let Ok(v) = u64::from_str_radix(hex, 16)
            {
                return Value::Number(Number::from(v));
            }
            if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                if let Ok(v) = s.parse::<i64>() {
                    return Value::Number(Number::from(v));
                }
                if let Ok(v) = s.parse::<u64>() {
                    return Value::Number(Number::from(v));
                }
            }
            if let Ok(f) = s.parse::<f64>()
                && f.is_finite()
                && let Some(num) = Number::from_f64(f)
            {
                return Value::Number(num);
            }
            Value::String(s.to_owned())
        }
    }
}

fn parse_double_quoted(s: &str, line_no: usize) -> Result<(String, &str), String> {
    let mut chars = s.char_indices();
    let Some((_, '"')) = chars.next() else {
        return Err(format!("line {line_no}: expected '\"'"));
    };
    let mut out = String::new();
    while let Some((idx, ch)) = chars.next() {
        match ch {
            '"' => return Ok((out, &s[idx + 1..])),
            '\\' => {
                let Some((_, esc)) = chars.next() else {
                    return Err(format!("line {line_no}: unterminated escape"));
                };
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '0' => out.push('\0'),
                    'u' => {
                        let mut hex = String::with_capacity(4);
                        for _ in 0..4 {
                            let Some((_, h)) = chars.next() else {
                                return Err(format!("line {line_no}: short \\u escape"));
                            };
                            hex.push(h);
                        }
                        let code = u32::from_str_radix(&hex, 16)
                            .map_err(|_| format!("line {line_no}: invalid \\u escape"))?;
                        let c = char::from_u32(code)
                            .ok_or_else(|| format!("line {line_no}: invalid unicode scalar"))?;
                        out.push(c);
                    }
                    other => out.push(other),
                }
            }
            other => out.push(other),
        }
    }
    Err(format!("line {line_no}: unterminated double-quoted string"))
}

fn parse_single_quoted(s: &str, line_no: usize) -> Result<(String, &str), String> {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'\'') {
        return Err(format!("line {line_no}: expected '\''"));
    }
    let mut i = 1;
    let mut out = String::new();
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            if bytes.get(i + 1) == Some(&b'\'') {
                out.push('\'');
                i += 2;
                continue;
            }
            return Ok((out, &s[i + 1..]));
        }
        let ch = s[i..]
            .chars()
            .next()
            .ok_or_else(|| format!("line {line_no}: invalid UTF-8"))?;
        out.push(ch);
        i += ch.len_utf8();
    }
    Err(format!("line {line_no}: unterminated single-quoted string"))
}

struct FlowCursor<'a> {
    src: &'a str,
    pos: usize,
    line_no: usize,
}

impl<'a> FlowCursor<'a> {
    const fn new(src: &'a str, line_no: usize) -> Self {
        Self {
            src,
            pos: 0,
            line_no,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<Value, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_object(),
            Some(b'"') => {
                let (val, rest) = parse_double_quoted(&self.src[self.pos..], self.line_no)?;
                self.pos = self.src.len() - rest.len();
                Ok(Value::String(val))
            }
            Some(b'\'') => {
                let (val, rest) = parse_single_quoted(&self.src[self.pos..], self.line_no)?;
                self.pos = self.src.len() - rest.len();
                Ok(Value::String(val))
            }
            Some(_) => self.parse_flow_plain(),
            None => Err(format!(
                "line {}: unexpected end of flow value",
                self.line_no
            )),
        }
    }

    fn parse_array(&mut self) -> Result<Value, String> {
        self.pos += 1;
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.pos += 1;
                return Ok(Value::Array(items));
            }
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(format!("line {}: expected ',' or ']'", self.line_no)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, String> {
        self.pos += 1;
        let mut map = Map::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                return Ok(Value::Object(map));
            }
            let key_val = self.parse_value()?;
            let key = match key_val {
                Value::String(s) => s,
                Value::Null => "null".to_owned(),
                Value::Bool(b) => b.to_string(),
                Value::Number(n) => n.to_string(),
                _ => {
                    return Err(format!(
                        "line {}: flow mapping key must be scalar",
                        self.line_no
                    ));
                }
            };
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!(
                    "line {}: expected ':' in flow mapping",
                    self.line_no
                ));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Object(map));
                }
                _ => return Err(format!("line {}: expected ',' or '}}'", self.line_no)),
            }
        }
    }

    fn parse_flow_plain(&mut self) -> Result<Value, String> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if matches!(b, b',' | b']' | b'}' | b':') {
                break;
            }
            self.pos += 1;
        }
        let raw = self.src[start..self.pos].trim();
        if raw.is_empty() {
            return Err(format!("line {}: empty flow token", self.line_no));
        }
        Ok(parse_plain_scalar(raw))
    }
}
