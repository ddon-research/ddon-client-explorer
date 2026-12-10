//! Pure text search, line-offset calculation, and RFC 6901 JSON Pointer to line mapping.

/// One case-insensitive match within a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextMatch {
    /// 0-based line index in the document.
    pub line: usize,
    /// Byte start offset within that line.
    pub line_byte_start: usize,
    /// Byte end offset within that line.
    pub line_byte_end: usize,
    /// 0-based Unicode scalar offset from the start of the document.
    pub doc_char_start: usize,
    /// 0-based Unicode scalar end offset from the start of the document.
    pub doc_char_end: usize,
}

/// Finds all non-overlapping case-insensitive matches of `query` in `text`.
#[must_use]
pub fn find_text_matches(text: &str, query: &str) -> Vec<TextMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    let query_chars: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if query_chars.is_empty() {
        return Vec::new();
    }
    let mut matches = Vec::new();
    let mut doc_char_base = 0usize;
    for (line_idx, line) in text.split('\n').enumerate() {
        let trimmed = line.strip_suffix('\r').unwrap_or(line);
        find_line_matches(
            trimmed,
            line_idx,
            doc_char_base,
            query,
            &query_chars,
            &mut matches,
        );
        doc_char_base += line.chars().count() + 1;
    }
    matches
}

fn find_line_matches(
    line: &str,
    line_idx: usize,
    doc_char_base: usize,
    query: &str,
    query_chars: &[char],
    out: &mut Vec<TextMatch>,
) {
    if query.is_ascii() {
        let q = query.as_bytes();
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i + q.len() <= bytes.len() {
            if bytes[i..i + q.len()].eq_ignore_ascii_case(q) {
                let prefix_chars = line[..i].chars().count();
                let match_chars = line[i..i + q.len()].chars().count();
                out.push(TextMatch {
                    line: line_idx,
                    line_byte_start: i,
                    line_byte_end: i + q.len(),
                    doc_char_start: doc_char_base + prefix_chars,
                    doc_char_end: doc_char_base + prefix_chars + match_chars,
                });
                i += q.len();
            } else {
                i += 1;
            }
        }
        return;
    }
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if let Some(end_idx) = match_unicode_at(&chars[i..], query_chars) {
            let line_byte_start = chars[i].0;
            let line_byte_end = chars
                .get(i + end_idx)
                .map_or(line.len(), |(byte_idx, _)| *byte_idx);
            out.push(TextMatch {
                line: line_idx,
                line_byte_start,
                line_byte_end,
                doc_char_start: doc_char_base + i,
                doc_char_end: doc_char_base + i + end_idx,
            });
            i += end_idx.max(1);
        } else {
            i += 1;
        }
    }
}

fn match_unicode_at(hay: &[(usize, char)], needle: &[char]) -> Option<usize> {
    let mut n_pos = 0usize;
    for (idx, &(_, ch)) in hay.iter().enumerate() {
        for lc in ch.to_lowercase() {
            if needle.get(n_pos) != Some(&lc) {
                return None;
            }
            n_pos += 1;
            if n_pos == needle.len() {
                return Some(idx + 1);
            }
        }
    }
    None
}

/// Returns the 0-based character offset of the beginning of 0-based `target_line` in `text`.
#[must_use]
pub fn char_offset_of_line(text: &str, target_line: usize) -> usize {
    if target_line == 0 {
        return 0;
    }
    let mut line = 0usize;
    let mut chars = 0usize;
    for ch in text.chars() {
        chars += 1;
        if ch == '\n' {
            line += 1;
            if line == target_line {
                return chars;
            }
        }
    }
    chars
}

/// Extracts a 0-based line number from a parser error message mentioning `line <N>`.
#[must_use]
pub fn extract_line_from_error(message: &str) -> Option<usize> {
    let lower = message.to_ascii_lowercase();
    let mut rest = lower.as_str();
    while let Some(pos) = rest.find("line ") {
        let after = &rest[pos + 5..];
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty()
            && let Ok(num) = digits.parse::<usize>()
        {
            return num.checked_sub(1);
        }
        rest = after;
    }
    None
}

#[derive(Debug, Clone)]
enum JsonScope {
    Object { key: Option<String> },
    Array { index: usize },
}

/// Resolves an RFC 6901 JSON Pointer (or its closest existing ancestor prefix) to a 0-based line
/// number in JSON `text`.
#[must_use]
pub fn pointer_to_line(text: &str, pointer: &str) -> Option<usize> {
    let target = parse_pointer(pointer)?;
    if target.is_empty() {
        return Some(0);
    }
    let mut scanner = JsonLineScanner::new(text, &target);
    scanner.scan();
    scanner.exact.or(scanner.best_prefix.map(|(_, line)| line))
}

fn parse_pointer(pointer: &str) -> Option<Vec<String>> {
    if pointer.is_empty() {
        return Some(Vec::new());
    }
    let rest = pointer.strip_prefix('/')?;
    Some(
        rest.split('/')
            .map(|seg| seg.replace("~1", "/").replace("~0", "~"))
            .collect(),
    )
}

struct JsonLineScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    target: &'a [String],
    stack: Vec<JsonScope>,
    exact: Option<usize>,
    best_prefix: Option<(usize, usize)>,
}

impl<'a> JsonLineScanner<'a> {
    const fn new(text: &'a str, target: &'a [String]) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
            line: 0,
            target,
            stack: Vec::new(),
            exact: None,
            best_prefix: None,
        }
    }

    fn scan(&mut self) {
        let mut expecting_key = false;
        while self.pos < self.bytes.len() && self.exact.is_none() {
            self.skip_ws();
            let Some(&b) = self.bytes.get(self.pos) else {
                break;
            };
            expecting_key = self.step_byte(b, expecting_key);
        }
    }

    fn step_byte(&mut self, b: u8, expecting_key: bool) -> bool {
        match b {
            b'{' => {
                self.record_value_start(self.line);
                self.stack.push(JsonScope::Object { key: None });
                self.pos += 1;
                true
            }
            b'[' => {
                self.record_value_start(self.line);
                self.stack.push(JsonScope::Array { index: 0 });
                self.pos += 1;
                false
            }
            b'}' | b']' => {
                self.stack.pop();
                self.pos += 1;
                false
            }
            b':' => {
                self.pos += 1;
                false
            }
            b',' => self.step_comma(),
            b'"' => {
                let start_line = self.line;
                let s = self.read_string();
                if expecting_key && let Some(JsonScope::Object { key }) = self.stack.last_mut() {
                    *key = Some(s);
                }
                self.record_value_start(start_line);
                false
            }
            _ => {
                self.record_value_start(self.line);
                self.skip_primitive();
                false
            }
        }
    }

    fn step_comma(&mut self) -> bool {
        self.pos += 1;
        match self.stack.last_mut() {
            Some(JsonScope::Object { key }) => {
                *key = None;
                true
            }
            Some(JsonScope::Array { index }) => {
                *index += 1;
                false
            }
            None => false,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if b == b'\n' {
                self.line += 1;
                self.pos += 1;
            } else if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn read_string(&mut self) -> String {
        self.pos += 1;
        let start = self.pos;
        let mut escaped = false;
        while let Some(&b) = self.bytes.get(self.pos) {
            if b == b'\n' {
                self.line += 1;
            }
            if escaped {
                escaped = false;
                self.pos += 1;
                continue;
            }
            if b == b'\\' {
                escaped = true;
                self.pos += 1;
                continue;
            }
            if b == b'"' {
                let slice = &self.bytes[start..self.pos];
                self.pos += 1;
                return String::from_utf8_lossy(slice).into_owned();
            }
            self.pos += 1;
        }
        String::new()
    }

    fn skip_primitive(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_whitespace() || matches!(b, b',' | b'}' | b']' | b':') {
                break;
            }
            self.pos += 1;
        }
    }

    fn record_value_start(&mut self, line: usize) {
        if self.stack.is_empty() {
            return;
        }
        let mut depth = 0usize;
        for (scope, target_seg) in self.stack.iter().zip(self.target.iter()) {
            let matches = match scope {
                JsonScope::Object { key: Some(k) } => k == target_seg,
                JsonScope::Object { key: None } => false,
                JsonScope::Array { index } => target_seg.parse::<usize>().ok() == Some(*index),
            };
            if !matches {
                return;
            }
            depth += 1;
        }
        if depth == self.target.len() && self.stack.len() == self.target.len() {
            self.exact = Some(line);
        } else if depth > 0
            && self
                .best_prefix
                .is_none_or(|(best_depth, _)| depth > best_depth)
        {
            self.best_prefix = Some((depth, line));
        }
    }
}
