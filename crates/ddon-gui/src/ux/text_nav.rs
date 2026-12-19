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
    let mut matches = Vec::new();
    let mut doc_char_base = 0usize;
    if query.is_ascii() {
        let lower_q: Vec<u8> = query.bytes().map(|b| b.to_ascii_lowercase()).collect();
        let finder = memchr::memmem::Finder::new(&lower_q);
        let mut scratch = Vec::new();
        for (line_idx, line) in text.split('\n').enumerate() {
            let trimmed = line.strip_suffix('\r').unwrap_or(line);
            find_line_matches_ascii(
                trimmed,
                line_idx,
                doc_char_base,
                &lower_q,
                &finder,
                &mut scratch,
                &mut matches,
            );
            doc_char_base += line.chars().count() + 1;
        }
        return matches;
    }
    let lower_q: String = query.chars().flat_map(char::to_lowercase).collect();
    if lower_q.is_empty() {
        return Vec::new();
    }
    let finder = memchr::memmem::Finder::new(lower_q.as_bytes());
    let mut folded = String::new();
    let mut orig_map: Vec<(usize, usize, usize)> = Vec::new();
    for (line_idx, line) in text.split('\n').enumerate() {
        let trimmed = line.strip_suffix('\r').unwrap_or(line);
        find_line_matches_unicode(
            trimmed,
            line_idx,
            doc_char_base,
            lower_q.len(),
            &finder,
            &mut folded,
            &mut orig_map,
            &mut matches,
        );
        doc_char_base += line.chars().count() + 1;
    }
    matches
}

fn find_line_matches_ascii(
    line: &str,
    line_idx: usize,
    doc_char_base: usize,
    lower_q: &[u8],
    finder: &memchr::memmem::Finder<'_>,
    scratch: &mut Vec<u8>,
    out: &mut Vec<TextMatch>,
) {
    if line.len() < lower_q.len() {
        return;
    }
    let haystack = if line.bytes().any(|b| b.is_ascii_uppercase()) {
        scratch.clear();
        scratch.extend(line.bytes().map(|b| b.to_ascii_lowercase()));
        scratch.as_slice()
    } else {
        line.as_bytes()
    };
    let mut pos = 0usize;
    let mut prev_byte = 0usize;
    let mut prev_chars = 0usize;
    while let Some(rel) = finder.find(&haystack[pos..]) {
        let start = pos + rel;
        let end = start + lower_q.len();
        let prefix_chars = prev_chars + line[prev_byte..start].chars().count();
        let match_chars = line[start..end].chars().count();
        out.push(TextMatch {
            line: line_idx,
            line_byte_start: start,
            line_byte_end: end,
            doc_char_start: doc_char_base + prefix_chars,
            doc_char_end: doc_char_base + prefix_chars + match_chars,
        });
        prev_byte = end;
        prev_chars = prefix_chars + match_chars;
        pos = end;
    }
}

/// Case-insensitive substring matcher backed by `memchr::memmem::Finder`.
///
/// Uses an ASCII fast path over lowercased bytes in a caller-owned scratch buffer when the
/// needle is ASCII, and falls back to `char::to_lowercase()` folding for non-ASCII needles,
/// rejecting match starts inside expanded lowercase sequences.
pub(crate) struct SubstrFinder {
    is_ascii: bool,
    needle_len: usize,
    finder: memchr::memmem::Finder<'static>,
}

/// Reusable scratch buffers for [`SubstrFinder::is_match`].
#[derive(Default)]
pub(crate) struct SubstrScratch {
    ascii_buf: Vec<u8>,
    folded: String,
    orig_map: Vec<(usize, usize, usize)>,
}

impl SubstrFinder {
    /// Compiles a case-insensitive substring matcher for `needle`.
    pub(crate) fn new(needle: &str) -> Self {
        if needle.is_ascii() {
            let lower: Vec<u8> = needle.bytes().map(|b| b.to_ascii_lowercase()).collect();
            let needle_len = lower.len();
            let finder = memchr::memmem::Finder::new(&lower).into_owned();
            Self {
                is_ascii: true,
                needle_len,
                finder,
            }
        } else {
            let lower: String = needle.chars().flat_map(char::to_lowercase).collect();
            let needle_len = lower.len();
            let finder = memchr::memmem::Finder::new(lower.as_bytes()).into_owned();
            Self {
                is_ascii: false,
                needle_len,
                finder,
            }
        }
    }

    /// Returns the underlying ASCII finder when the needle is ASCII.
    pub(crate) const fn ascii_finder(&self) -> Option<&memchr::memmem::Finder<'static>> {
        if self.is_ascii {
            Some(&self.finder)
        } else {
            None
        }
    }

    /// Returns whether `haystack` contains the needle in any case.
    pub(crate) fn is_match(&self, haystack: &str, scratch: &mut SubstrScratch) -> bool {
        if self.needle_len == 0 {
            return true;
        }
        if self.is_ascii {
            if haystack.len() < self.needle_len {
                return false;
            }
            let bytes = if haystack.bytes().any(|b| b.is_ascii_uppercase()) {
                scratch.ascii_buf.clear();
                scratch
                    .ascii_buf
                    .extend(haystack.bytes().map(|b| b.to_ascii_lowercase()));
                scratch.ascii_buf.as_slice()
            } else {
                haystack.as_bytes()
            };
            return self.finder.find(bytes).is_some();
        }
        fold_unicode_map(haystack, &mut scratch.folded, &mut scratch.orig_map);
        let bytes = scratch.folded.as_bytes();
        let mut pos = 0usize;
        while let Some(rel) = self.finder.find(&bytes[pos..]) {
            let start_f = pos + rel;
            let end_f = start_f + self.needle_len;
            if is_valid_unicode_span(&scratch.orig_map, start_f, end_f).is_some() {
                return true;
            }
            pos = start_f + 1;
        }
        false
    }
}

fn fold_unicode_map(line: &str, folded: &mut String, orig_map: &mut Vec<(usize, usize, usize)>) {
    folded.clear();
    orig_map.clear();
    let mut char_idx = 0usize;
    for (byte_idx, ch) in line.char_indices() {
        for lc in ch.to_lowercase() {
            orig_map.push((folded.len(), byte_idx, char_idx));
            folded.push(lc);
        }
        char_idx += 1;
    }
    orig_map.push((folded.len(), line.len(), char_idx));
}

fn is_valid_unicode_span(
    orig_map: &[(usize, usize, usize)],
    start_f: usize,
    end_f: usize,
) -> Option<(usize, usize)> {
    let si = orig_map
        .binary_search_by_key(&start_f, |entry| entry.0)
        .ok()?;
    if si > 0 && orig_map[si].1 == orig_map[si - 1].1 {
        return None;
    }
    let ei = orig_map
        .binary_search_by_key(&end_f, |entry| entry.0)
        .ok()?;
    Some((si, ei))
}

#[expect(
    clippy::too_many_arguments,
    reason = "reuses caller-owned scratch buffers across lines"
)]
fn find_line_matches_unicode(
    line: &str,
    line_idx: usize,
    doc_char_base: usize,
    needle_len: usize,
    finder: &memchr::memmem::Finder<'_>,
    folded: &mut String,
    orig_map: &mut Vec<(usize, usize, usize)>,
    out: &mut Vec<TextMatch>,
) {
    fold_unicode_map(line, folded, orig_map);
    let haystack = folded.as_bytes();
    let mut pos = 0usize;
    while let Some(rel) = finder.find(&haystack[pos..]) {
        let start_f = pos + rel;
        let end_f = start_f + needle_len;
        if let Some((si, ei)) = is_valid_unicode_span(orig_map, start_f, end_f) {
            let start = orig_map[si];
            let end = orig_map[ei];
            out.push(TextMatch {
                line: line_idx,
                line_byte_start: start.1,
                line_byte_end: end.1,
                doc_char_start: doc_char_base + start.2,
                doc_char_end: doc_char_base + end.2,
            });
            pos = end_f.max(start_f + 1);
        } else {
            pos = start_f + 1;
        }
    }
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
