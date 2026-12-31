//! Classification of expressions without type information.

use crate::names;
use syn::{BinOp, Expr, Lit, Path, Type, UnOp, ext::IdentExt as _, spanned::Spanned as _};

/// Whether `op` is arithmetic; shifts are not.
pub const fn is_arithmetic(op: &BinOp) -> bool {
    matches!(
        op,
        BinOp::Add(_)
            | BinOp::AddAssign(_)
            | BinOp::Div(_)
            | BinOp::DivAssign(_)
            | BinOp::Mul(_)
            | BinOp::MulAssign(_)
            | BinOp::Rem(_)
            | BinOp::RemAssign(_)
            | BinOp::Sub(_)
            | BinOp::SubAssign(_)
    )
}

/// Whether `path` is a constant by its name and none of `parameters`.
fn is_constant(path: &Path, parameters: &[String]) -> bool {
    let Some(last) = path.segments.last() else { return false };
    let name = last.ident.unraw().to_string();
    name.contains(|letter: char| letter.is_ascii_uppercase())
        && !name.contains(|letter: char| letter.is_ascii_lowercase())
        && !(path.segments.len() == 1 && parameters.contains(&name))
}

/// Whether `expr` is evidently a floating-point number.
pub fn is_float(expr: &Expr) -> bool {
    match expr {
        Expr::Binary(binary) => is_arithmetic(&binary.op) && (is_float(&binary.left) || is_float(&binary.right)),
        Expr::Call(call) => matches!(&*call.func, Expr::Path(path)
            if path.path.segments.len() == 2
                && path.path.segments.first().is_some_and(|first| first.ident == "f32" || first.ident == "f64")
                && path.path.segments.last().is_some_and(|last| last.ident == "from")),
        Expr::Cast(cast) => {
            matches!(&*cast.ty, Type::Path(path) if path.path.is_ident("f32") || path.path.is_ident("f64"))
        },
        Expr::Group(group) => is_float(&group.expr),
        Expr::Lit(literal) => is_float_literal(&literal.lit),
        Expr::Paren(paren) => is_float(&paren.expr),
        Expr::Unary(unary) => matches!(unary.op, UnOp::Neg(_)) && is_float(&unary.expr),
        _ => false,
    }
}

/// Whether `literal` is a floating-point number.
pub fn is_float_literal(literal: &Lit) -> bool {
    match literal {
        Lit::Float(_) => true,
        Lit::Int(number) => ["f32", "f64"].contains(&number.suffix()),
        _ => false,
    }
}

/// Whether `expr` is evidently a divisor other than 0 and -1.
pub fn is_nonzero(expr: &Expr, parameters: &[String]) -> bool {
    match expr {
        Expr::Call(call) => {
            let from = matches!(&*call.func, Expr::Path(path)
                if path.path.segments.len() > 1
                    && path.path.segments.last().is_some_and(|last| last.ident == "from"));
            from && call.args.len() == 1 && call.args.iter().all(|value| is_nonzero(value, parameters))
        },
        Expr::Group(group) => is_nonzero(&group.expr, parameters),
        Expr::MethodCall(call) => match (call.method.to_string().as_str(), call.args.first()) {
            ("clamp" | "max", Some(low)) => !matches!(low, Expr::Unary(_)) && is_nonzero(low, parameters),
            ("get" | "into", None) => is_nonzero(&call.receiver, parameters),
            _ => false,
        },
        Expr::Lit(literal) => is_literal_above(&literal.lit, 0),
        Expr::Paren(paren) => is_nonzero(&paren.expr, parameters),
        Expr::Path(path) => is_constant(&path.path, parameters),
        Expr::Unary(unary) => {
            matches!((&unary.op, &*unary.expr), (UnOp::Neg(_), Expr::Lit(literal)) if is_literal_above(&literal.lit, 1))
        },
        _ => false,
    }
}

/// Whether `literal` is an integer above `limit`.
fn is_literal_above(literal: &Lit, limit: u128) -> bool {
    matches!(literal, Lit::Int(number) if number.base10_parse::<u128>().is_ok_and(|value| value > limit))
}

/// Get the span of an operator trait that follows `ops` in `path`.
pub fn operator_trait(path: &Path) -> Option<proc_macro2::Span> {
    path.segments
        .iter()
        .zip(path.segments.iter().skip(1))
        .find(|&(module, name)| module.ident == "ops" && names::is_operator_trait(&name.ident.unraw().to_string()))
        .map(|(_, name)| name.span())
}
