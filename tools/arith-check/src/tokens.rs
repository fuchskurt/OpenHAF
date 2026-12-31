//! Token search for macros that `syn` cannot parse.

use crate::{
    Kind,
    evidence::is_float_literal,
    names,
    search::{Named, Search},
};
use proc_macro2::{Delimiter, Group, Ident, Spacing, TokenStream, TokenTree};
use syn::{Expr, Lit, Token, ext::IdentExt as _, parse::Parser as _, punctuated::Punctuated};

/// Arithmetic operators.
const ARITHMETIC: [&str; 10] = ["%", "%=", "*", "*=", "+", "+=", "-", "-=", "/", "/="];

/// Keywords of statements with a block, after which `*` or `-` is a prefix.
const BLOCKS: [&str; 17] = [
    "#", "'", "enum", "extern", "fn", "for", "if", "impl", "loop", "match", "mod", "pub", "struct", "trait", "union",
    "unsafe", "while",
];

/// Keywords that cannot end an operand.
const KEYWORDS: [&str; 18] = [
    "as", "break", "const", "dyn", "else", "for", "if", "impl", "in", "let", "match", "move", "mut", "ref", "return",
    "static", "where", "while",
];

/// [`KEYWORDS`] that can start an operand.
const OPENERS: [&str; 2] = ["if", "match"];

/// Shift operators.
const SHIFTS: [&str; 4] = ["<<", "<<=", ">>", ">>="];

impl Search {
    /// Search the tokens `stream`.
    pub fn tokens(&mut self, stream: TokenStream) {
        // The macro may use the tokens at run time.
        self.in_constant(false, |search| search.trees(&stream.into_iter().collect::<Vec<_>>()));
    }

    /// Report an arithmetic method, function or trait at `index`.
    fn name(&mut self, trees: &[TokenTree], index: usize, ident: &Ident) {
        let name = ident.unraw().to_string();
        let is_mark = |at: Option<usize>, mark: char| matches!(at.and_then(|found| trees.get(found)), Some(TokenTree::Punct(punct)) if punct.as_char() == mark);
        let path = is_mark(index.checked_sub(1), ':') && is_mark(index.checked_sub(2), ':');
        let next = index.saturating_add(1);
        let owner = index.checked_sub(3).filter(|_| path).and_then(|at| trees.get(at)).map(ToString::to_string);
        let ops = owner.as_deref() == Some("ops") && (names::is_operator_trait(&name));
        let below = trees.get(index.saturating_add(3)).filter(|_| name == "ops" && is_mark(Some(next), ':'));
        if ops || below.is_some_and(imports_operator) {
            self.report(Kind::Trait, ident.span());
        }
        let method = is_mark(index.checked_sub(1), '.') && !is_mark(index.checked_sub(2), '.');
        let arguments = match trees.get(next) {
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis => Some(expressions(group)),
            _ => None,
        };
        let generic = is_mark(Some(next), ':');
        let strict = name.starts_with("strict_");
        // Otherwise a field, a variable, a module or a local function.
        let is_used = strict || (method && (arguments.is_some() || generic)) || (path && !generic);
        if !is_used {
            return;
        }
        let known = arguments.flatten();
        let mut given = known.iter().flatten();
        let receiver = if path { given.next() } else { None };
        self.named(&Named {
            arguments: known.is_some().then(|| given.collect()),
            name,
            owner,
            receiver,
            span: ident.span(),
        });
    }

    /// Search `trees`.
    fn trees(&mut self, trees: &[TokenTree]) {
        let mut index = 0_usize;
        while let Some(tree) = trees.get(index) {
            let mut taken = 1_usize;
            match tree {
                TokenTree::Group(group) => {
                    if group.delimiter() == Delimiter::Parenthesis && is_mark_before(trees, index, &['$']) {
                        self.repetition(trees, index, group);
                    }
                    self.tokens(group.stream());
                },
                TokenTree::Ident(ident) => self.name(trees, index, ident),
                TokenTree::Punct(first) => {
                    let (name, length) = operator(trees, index);
                    taken = length;
                    if let Some(kind) = calculation(trees, index, &name, length) {
                        self.report(kind, first.span());
                    }
                },
                TokenTree::Literal(_) => {},
            }
            index = index.saturating_add(taken);
        }
    }

    /// Report the operator of a repetition such as `$(+ $a)*` or `$($a)+*`.
    fn repetition(&mut self, trees: &[TokenTree], index: usize, group: &Group) {
        let inner: Vec<_> = group.stream().into_iter().take(2).collect();
        if let [TokenTree::Punct(first), second] = inner.as_slice()
            && ['%', '+', '/'].contains(&first.as_char())
            && starts_operand(second)
        {
            self.report(Kind::Operator, first.span());
        }
        let mut behind = trees.iter().skip(index).skip(1);
        if let (Some(TokenTree::Punct(separator)), Some(TokenTree::Punct(count))) = (behind.next(), behind.next())
            && ['%', '*', '+', '-', '/'].contains(&separator.as_char())
            && separator.spacing() == Spacing::Joint
            && ['*', '+'].contains(&count.as_char())
        {
            self.report(Kind::Operator, separator.span());
        }
    }
}

/// Classify the operator `name` of `length` tokens at `index`.
fn calculation(trees: &[TokenTree], index: usize, name: &str, length: usize) -> Option<Kind> {
    let next = index.saturating_add(length);
    let right = trees.get(next).filter(|tree| starts_operand(tree))?;
    // A literal receiver is not an operand: `1.0.to_bits()`.
    let literal = !matches!(trees.get(next.saturating_add(1)), Some(TokenTree::Punct(dot)) if dot.as_char() == '.');
    let is_literal = literal && matches!(right, TokenTree::Literal(_));
    if !ends_operand(trees, index, name) {
        let sign = name == "-" && !is_literal && !is_repetition_before(trees, index);
        return sign.then_some(Kind::Operator);
    }
    if ARITHMETIC.contains(&name) {
        // A tuple field is not a literal: `a.0.1`.
        let left = index.checked_sub(1).filter(|&at| !is_mark_before(trees, at, &['.'])).and_then(|at| trees.get(at));
        let float = (literal && is_float(right)) || left.is_some_and(is_float);
        return (!float).then_some(Kind::Operator);
    }
    (SHIFTS.contains(&name) && !is_of_types(trees, index, name)).then_some(Kind::Shift)
}

/// Whether an operand ends before the operator `name` at `index`.
fn ends_operand(trees: &[TokenTree], index: usize, name: &str) -> bool {
    let Some(last) = index.checked_sub(1) else { return false };
    match trees.get(last) {
        Some(TokenTree::Group(group)) => {
            !is_mark_before(trees, last, &['#', '$'])
                && (group.delimiter() != Delimiter::Brace || !["*", "-"].contains(&name) || is_value(trees, last))
        },
        Some(TokenTree::Ident(ident)) => !KEYWORDS.contains(&ident.to_string().as_str()),
        Some(TokenTree::Literal(_)) => true,
        // The sign behind a repetition is its count: `$($a)* + 1`.
        Some(TokenTree::Punct(count)) if is_repetition_before(trees, last) => {
            ['*', '+', '?'].contains(&count.as_char()) && ["%", "+", "/"].contains(&name)
        },
        Some(TokenTree::Punct(punct)) => punct.as_char() == '?',
        None => false,
    }
}

/// Parse the arguments in `group`, with macro variables as identifiers.
fn expressions(group: &Group) -> Option<Vec<Expr>> {
    let stream = without_dollars(group.stream());
    Punctuated::<Expr, Token![,]>::parse_terminated.parse2(stream).ok().map(|found| found.into_iter().collect())
}

/// Whether the import `tree` of `ops::` contains an operator trait.
fn imports_operator(tree: &TokenTree) -> bool {
    match tree {
        TokenTree::Group(group) => group.stream().into_iter().any(|inner| match inner {
            TokenTree::Ident(ident) => names::is_operator_trait(&ident.to_string()),
            TokenTree::Group(_) | TokenTree::Literal(_) => false,
            TokenTree::Punct(punct) => punct.as_char() == '*',
        }),
        TokenTree::Punct(punct) => punct.as_char() == '*',
        TokenTree::Ident(_) | TokenTree::Literal(_) => false,
    }
}

/// Whether `tree` is a floating-point literal.
fn is_float(tree: &TokenTree) -> bool {
    matches!(tree, TokenTree::Literal(literal) if is_float_literal(&Lit::new(literal.clone())))
}

/// Whether one of `marks` is before `index`.
fn is_mark_before(trees: &[TokenTree], index: usize, marks: &[char]) -> bool {
    matches!(index.checked_sub(1).and_then(|at| trees.get(at)), Some(TokenTree::Punct(punct)) if marks.contains(&punct.as_char()))
}

/// Whether `<<` or `>>` at `index` is part of nested generics.
fn is_of_types(trees: &[TokenTree], index: usize, name: &str) -> bool {
    if name.starts_with("<<") {
        let mut last = ' ';
        for tree in trees.iter().skip(index) {
            let mark = if let TokenTree::Punct(punct) = tree { punct.as_char() } else { ' ' };
            if last == '>' && mark == ':' {
                return true;
            }
            if mark == ';' {
                return false;
            }
            last = mark;
        }
        return false;
    }
    let mut open = 0_usize;
    let mut before = ' ';
    let mut last = ' ';
    for tree in trees.iter().take(index) {
        let mark = if let TokenTree::Punct(punct) = tree { punct.as_char() } else { ' ' };
        match mark {
            ';' => open = 0,
            // A comparison ends here, but not a type such as `A<&&B>`.
            '&' | '|' if last == mark && !['<', ','].contains(&before) => open = 0,
            '<' => open = open.saturating_add(1),
            '>' if !['-', '='].contains(&last) => open = open.saturating_sub(1),
            _ => {},
        }
        before = last;
        last = mark;
    }
    open > 1
}

/// Whether a macro repetition group is before `index`.
fn is_repetition_before(trees: &[TokenTree], index: usize) -> bool {
    index
        .checked_sub(1)
        .is_some_and(|last| matches!(trees.get(last), Some(TokenTree::Group(_))) && is_mark_before(trees, last, &['$']))
}

/// Whether the braces at `index` are a value, not a statement.
fn is_value(trees: &[TokenTree], index: usize) -> bool {
    let mut start = 0_usize;
    let mut last = ' ';
    for (at, tree) in trees.iter().enumerate().take(index) {
        let mark = if let TokenTree::Punct(punct) = tree { punct.as_char() } else { ' ' };
        if [',', ';'].contains(&mark) || (last == '=' && mark == '>') {
            start = at.saturating_add(1);
        }
        last = mark;
    }
    trees.get(start).is_none_or(|first| !BLOCKS.contains(&first.to_string().as_str()))
}

/// Get the operator at `index` and its token count; arrows are none.
fn operator(trees: &[TokenTree], index: usize) -> (String, usize) {
    let mut name = String::new();
    for tree in trees.iter().skip(index).take(3) {
        let TokenTree::Punct(punct) = tree else { break };
        // A sign or dereference after an operator belongs to the operand.
        if !name.is_empty() && !['&', '.', ':', '<', '=', '>', '|'].contains(&punct.as_char()) {
            break;
        }
        // So does a reference.
        let is_whole = ARITHMETIC.contains(&name.as_str()) || SHIFTS.contains(&name.as_str());
        if is_whole && punct.as_char() != '=' && (name != "-" || punct.as_char() != '>') {
            break;
        }
        name.push(punct.as_char());
        if punct.spacing() == Spacing::Alone {
            break;
        }
    }
    let length = name.chars().count().max(1);
    (name, length)
}

/// Whether `tree` can start an operand.
fn starts_operand(tree: &TokenTree) -> bool {
    match tree {
        TokenTree::Group(_) | TokenTree::Literal(_) => true,
        TokenTree::Ident(ident) => {
            let name = ident.to_string();
            OPENERS.contains(&name.as_str()) || !KEYWORDS.contains(&name.as_str())
        },
        TokenTree::Punct(punct) => ['!', '#', '$', '&', '*', '-', ':', '<'].contains(&punct.as_char()),
    }
}

/// Replace the macro variables `$a` in `stream` with plain identifiers.
fn without_dollars(stream: TokenStream) -> TokenStream {
    let mut out: Vec<TokenTree> = Vec::new();
    for tree in stream {
        let variable = matches!(out.last(), Some(TokenTree::Punct(punct)) if punct.as_char() == '$');
        let next = match tree {
            TokenTree::Ident(ident) if variable => {
                out.pop();
                TokenTree::Ident(Ident::new("variable", ident.span()))
            },
            TokenTree::Group(group) => TokenTree::Group(Group::new(group.delimiter(), without_dollars(group.stream()))),
            other => other,
        };
        out.push(next);
    }
    out.into_iter().collect()
}
