//! Detection of code that is not Rust.

use crate::{Finding, Kind};
use proc_macro2::{Delimiter, LineColumn, Literal, Span, TokenStream, TokenTree};
use syn::{LitStr, ext::IdentExt as _};

/// Attributes that bring in foreign code.
const ATTRIBUTES: [&str; 2] = ["link", "naked"];

/// Assembly macros without `asm`, which is also a module of `riscv`.
const MACROS: [&str; 2] = ["global_asm", "naked_asm"];

/// Data sections.
const SECTIONS: [&str; 6] = [".bss", ".data", ".rodata", ".sbss", ".sdata", ".srodata"];

/// Report code in `stream` that is not Rust.
pub fn search(stream: TokenStream, findings: &mut Vec<Finding>) {
    let trees: Vec<_> = stream.into_iter().collect();
    for (index, tree) in trees.iter().enumerate() {
        match tree {
            TokenTree::Group(group) => {
                if group.delimiter() == Delimiter::Bracket && is_attribute(&trees, index) {
                    attribute(&trees, index, group.stream(), findings);
                }
                search(group.stream(), findings);
            },
            TokenTree::Ident(ident) => {
                let name = ident.unraw().to_string();
                let found = MACROS.contains(&name.as_str())
                    || (name == "asm" && is_call(&trees, index))
                    || (name == "arch" && is_module(&trees, index));
                if found {
                    findings.push(finding(ident.span()));
                }
            },
            TokenTree::Literal(_) | TokenTree::Punct(_) => {},
        }
    }
}

/// Report foreign code in the attribute at `index` with the tokens `stream`.
fn attribute(trees: &[TokenTree], index: usize, stream: TokenStream, findings: &mut Vec<Finding>) {
    let mut parts = Vec::new();
    flatten(stream.clone(), &mut parts);
    for part in &parts {
        if let TokenTree::Ident(ident) = part
            && ATTRIBUTES.contains(&ident.unraw().to_string().as_str())
        {
            findings.push(finding(ident.span()));
        }
    }
    if !is_function(trees, index) {
        findings.extend(places_of_code(stream));
    }
}

/// Create a finding at `span`.
fn finding(span: Span) -> Finding {
    let LineColumn { line, column } = span.start();
    Finding { column: column.saturating_add(1), kind: Kind::Assembly, line }
}

/// Append the tokens of `stream` and its groups to `parts`.
fn flatten(stream: TokenStream, parts: &mut Vec<TokenTree>) {
    for tree in stream {
        if let TokenTree::Group(group) = tree {
            flatten(group.stream(), parts);
        } else {
            parts.push(tree);
        }
    }
}

/// Whether the group at `index` belongs to an attribute.
fn is_attribute(trees: &[TokenTree], index: usize) -> bool {
    is_mark(trees, index.checked_sub(1), '#')
        || (is_mark(trees, index.checked_sub(1), '!') && is_mark(trees, index.checked_sub(2), '#'))
}

/// Whether the name at `index` is a macro call.
fn is_call(trees: &[TokenTree], index: usize) -> bool {
    is_mark(trees, index.checked_add(1), '!')
        && matches!(index.checked_add(2).and_then(|at| trees.get(at)), Some(TokenTree::Group(_)))
}

/// Whether the token at `index` is `mark`.
fn is_mark(trees: &[TokenTree], index: Option<usize>, mark: char) -> bool {
    matches!(index.and_then(|at| trees.get(at)), Some(TokenTree::Punct(punct)) if punct.as_char() == mark)
}

/// Whether `value` of `link_section` names one of [`SECTIONS`].
fn is_data(value: &[TokenTree]) -> bool {
    let (name, whole) = match value {
        [TokenTree::Punct(_), TokenTree::Literal(literal), ..] => (text(literal).unwrap_or_default(), true),
        [TokenTree::Punct(_), TokenTree::Ident(concat), TokenTree::Punct(_), TokenTree::Group(group), ..]
            if concat == "concat" =>
        {
            joined(group.stream())
        },
        _ => return false,
    };
    SECTIONS.iter().any(|section| {
        name.strip_prefix(section).is_some_and(|rest| rest.starts_with('.') || (whole && rest.is_empty()))
    })
}

/// Whether the attribute at `index` belongs to a function.
fn is_function(trees: &[TokenTree], index: usize) -> bool {
    let item = trees.iter().skip(index).find(|tree| match tree {
        TokenTree::Group(group) => group.delimiter() == Delimiter::Brace,
        TokenTree::Ident(ident) => ident == "fn" || ident == "static",
        TokenTree::Punct(punct) => punct.as_char() == ';',
        TokenTree::Literal(_) => false,
    });
    matches!(item, Some(TokenTree::Ident(ident)) if ident == "fn")
}

/// Whether `arch` at `index` is the module of `core` and not a variable.
fn is_module(trees: &[TokenTree], index: usize) -> bool {
    let next = index.checked_add(1);
    let path = |first: Option<usize>, second: Option<usize>| is_mark(trees, first, ':') && is_mark(trees, second, ':');
    path(next, index.checked_add(2))
        || path(index.checked_sub(1), index.checked_sub(2))
        || matches!(next.and_then(|at| trees.get(at)), Some(TokenTree::Ident(ident)) if ident == "as")
}

/// Join the leading strings in `stream`; `true` if there is nothing else.
fn joined(stream: TokenStream) -> (String, bool) {
    let mut name = String::new();
    for tree in stream {
        match tree {
            TokenTree::Literal(literal) if let Some(part) = text(&literal) => name.push_str(&part),
            TokenTree::Punct(_) => {},
            TokenTree::Group(_) | TokenTree::Ident(_) | TokenTree::Literal(_) => return (name, false),
        }
    }
    (name, true)
}

/// Report sections in the attribute `stream` that do not hold data.
fn places_of_code(stream: TokenStream) -> Vec<Finding> {
    let trees: Vec<_> = stream.into_iter().collect();
    let mut findings = Vec::new();
    for (index, tree) in trees.iter().enumerate() {
        match tree {
            TokenTree::Group(group) => findings.append(&mut places_of_code(group.stream())),
            TokenTree::Ident(ident) if ident.unraw() == "link_section" => {
                let value = trees.get(index.saturating_add(1)..).unwrap_or_default();
                if !is_data(value) {
                    findings.push(finding(ident.span()));
                }
            },
            TokenTree::Ident(_) | TokenTree::Literal(_) | TokenTree::Punct(_) => {},
        }
    }
    findings
}

/// Get the value of the string `literal`, raw or escaped.
fn text(literal: &Literal) -> Option<String> {
    syn::parse2::<LitStr>(TokenTree::Literal(literal.clone()).into()).ok().map(|string| string.value())
}

#[cfg(test)] mod tests;
