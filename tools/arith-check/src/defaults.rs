//! Removal of syntax that `syn` cannot parse.

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};

/// Move default field values from `stream` to `defaults`, drop `(..)` bounds.
pub fn without_defaults(stream: TokenStream, defaults: &mut Vec<TokenStream>) -> TokenStream {
    let mut out = Vec::new();
    let mut declares = false;
    for tree in stream {
        match tree {
            TokenTree::Group(group) if group.stream().to_string() == ".." => {},
            TokenTree::Group(group) => {
                let fields = declares && group.delimiter() == Delimiter::Brace;
                let mut inner = without_defaults(group.stream(), defaults);
                if fields {
                    declares = false;
                    inner = fields_only(inner, defaults);
                }
                let mut replaced = Group::new(group.delimiter(), inner);
                replaced.set_span(group.span());
                out.push(TokenTree::Group(replaced));
            },
            other => {
                match &other {
                    TokenTree::Ident(ident) if ident == "struct" => declares = true,
                    TokenTree::Punct(punct) if punct.as_char() == ';' => declares = false,
                    _ => {},
                }
                out.push(other);
            },
        }
    }
    out.into_iter().collect()
}

/// Move the default values of the struct fields in `stream` to `defaults`.
fn fields_only(stream: TokenStream, defaults: &mut Vec<TokenStream>) -> TokenStream {
    let mut out = Vec::new();
    let mut value: Option<Vec<TokenTree>> = None;
    let mut angles = 0_usize;
    let mut last = None;
    for tree in stream {
        let mark = if let TokenTree::Punct(punct) = &tree { Some(punct.as_char()) } else { None };
        match mark {
            Some('<') if value.is_none() => angles = angles.saturating_add(1),
            Some('>') if value.is_none() && last != Some('-') => angles = angles.saturating_sub(1),
            _ => {},
        }
        last = mark;
        match (value.as_mut(), mark) {
            (None, Some('=')) if angles == 0 => value = Some(Vec::new()),
            (Some(_), Some(',')) => {
                defaults.extend(value.take().map(|kept| kept.into_iter().collect()));
                out.push(tree);
            },
            (Some(kept), _) => kept.push(tree),
            (None, _) => out.push(tree),
        }
    }
    defaults.extend(value.map(|kept| kept.into_iter().collect()));
    out.into_iter().collect()
}
