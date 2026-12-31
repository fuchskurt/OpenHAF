//! Line comments of a source file.

use proc_macro2::{TokenStream, TokenTree};
use std::ops::Range;

/// Line comment.
#[derive(Debug)]
struct Comment {
    /// Whether the comment is alone on its line.
    alone: bool,
    /// Line, starting at 1.
    line:  usize,
    /// Text after the slashes, trimmed.
    text:  String,
}

impl Comment {
    /// Whether the comment is `marker` followed by a reason.
    fn gives(&self, marker: &str) -> bool { self.text.strip_prefix(marker).is_some_and(|why| !why.trim().is_empty()) }
}

/// Line comments of a file.
#[derive(Debug)]
pub struct Comments(Vec<Comment>);

impl Comments {
    /// Extract the comments of `source`, whose tokens are `stream`.
    pub fn new(source: &str, stream: TokenStream) -> Self {
        let mut spans = Vec::new();
        spread(stream, &mut spans);
        spans.push(source.len()..source.len());
        let mut found = Vec::new();
        let mut end = 0_usize;
        for span in spans {
            if let Some(gap) = source.get(end..span.start) {
                search(source, end, gap, &mut found);
            }
            end = end.max(span.end);
        }
        Self(found)
    }

    /// Check for `marker` with a reason on `line` or directly above.
    pub fn allow(&self, line: usize, marker: &str) -> bool {
        if self.0.iter().any(|comment| comment.line == line && comment.gives(marker)) {
            return true;
        }
        let mut above = line;
        while let Some(comment) =
            above.checked_sub(1).and_then(|at| self.0.iter().find(|comment| comment.alone && comment.line == at))
        {
            if comment.gives(marker) {
                return true;
            }
            above = comment.line;
        }
        false
    }
}

/// Get the text after the leading block comment, which may be nested.
fn after_block(text: &str) -> &str {
    let mut depth = 0_usize;
    let mut rest = text;
    loop {
        if let Some(inner) = rest.strip_prefix("/*") {
            depth = depth.saturating_add(1);
            rest = inner;
        } else if let Some(outer) = rest.strip_prefix("*/") {
            depth = depth.saturating_sub(1);
            rest = outer;
            if depth == 0 {
                return rest;
            }
        } else {
            let mut characters = rest.chars();
            if characters.next().is_none() {
                return rest;
            }
            rest = characters.as_str();
        }
    }
}

/// Add the line comments of the token-free `gap` at byte `start` of `source`.
fn search(source: &str, start: usize, gap: &str, found: &mut Vec<Comment>) {
    let mut rest = gap;
    while let Some(tail) = rest.find('/').and_then(|at| rest.get(at..)) {
        if tail.starts_with("/*") {
            rest = after_block(tail);
        } else {
            let text = tail.lines().next().unwrap_or(tail);
            let at = start.saturating_add(gap.len().saturating_sub(tail.len()));
            let before = source.get(..at).unwrap_or_default();
            found.push(Comment {
                alone: before.rsplit('\n').next().is_none_or(|left| left.trim().is_empty()),
                line:  before.matches('\n').count().saturating_add(1),
                text:  text.trim_start_matches('/').trim().to_owned(),
            });
            rest = tail.get(text.len()..).unwrap_or_default();
        }
    }
}

/// Append the byte ranges of the tokens of `stream` in order.
fn spread(stream: TokenStream, spans: &mut Vec<Range<usize>>) {
    for tree in stream {
        if let TokenTree::Group(group) = tree {
            spans.push(group.span_open().byte_range());
            spread(group.stream(), spans);
            spans.push(group.span_close().byte_range());
        } else {
            spans.push(tree.span().byte_range());
        }
    }
}
