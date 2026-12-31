//! Names of arithmetic methods and traits in the standard library.

/// Methods with implicit overflow behaviour and their number of arguments.
const IMPLICIT: [(&str, usize); 6] =
    [("abs", 0), ("next_multiple_of", 1), ("next_power_of_two", 0), ("pow", 1), ("product", 0), ("sum", 0)];

/// Integer types.
const INTEGERS: [&str; 12] = ["i128", "i16", "i32", "i64", "i8", "isize", "u128", "u16", "u32", "u64", "u8", "usize"];

/// Methods that panic for zero and their number of arguments.
const NONZERO: [(&str, usize); 18] = [
    ("chunks", 1),
    ("chunks_exact", 1),
    ("chunks_exact_mut", 1),
    ("chunks_mut", 1),
    ("div_ceil", 1),
    ("div_euclid", 1),
    ("div_exact", 1),
    ("div_floor", 1),
    ("ilog", 1),
    ("ilog10", 0),
    ("ilog2", 0),
    ("rchunks", 1),
    ("rchunks_exact", 1),
    ("rchunks_exact_mut", 1),
    ("rchunks_mut", 1),
    ("rem_euclid", 1),
    ("step_by", 1),
    ("windows", 1),
];

/// Arithmetic operator traits and their methods.
const OPERATORS: [(&str, &str); 15] = [
    ("Add", "add"),
    ("AddAssign", "add_assign"),
    ("Div", "div"),
    ("DivAssign", "div_assign"),
    ("Mul", "mul"),
    ("MulAssign", "mul_assign"),
    ("Neg", "neg"),
    ("Rem", "rem"),
    ("RemAssign", "rem_assign"),
    ("Shl", "shl"),
    ("ShlAssign", "shl_assign"),
    ("Shr", "shr"),
    ("ShrAssign", "shr_assign"),
    ("Sub", "sub"),
    ("SubAssign", "sub_assign"),
];

/// Prefixes of division methods that define overflow but still panic for zero.
const PREFIXES: [&str; 4] = ["overflowing_", "saturating_", "strict_", "wrapping_"];

/// Get the argument count of `name` if its overflow is implicit.
pub fn implicit(name: &str) -> Option<usize> {
    if let Some(rest) = name.strip_prefix("unchecked_") {
        return Some(usize::from(!["cast", "neg"].contains(&rest)));
    }
    IMPLICIT.iter().find(|&&(method, _)| method == name).map(|&(_, count)| count)
}

/// Get the argument count of `name` if it panics for zero.
pub fn nonzero(name: &str) -> Option<usize> {
    let divides = PREFIXES
        .iter()
        .filter_map(|prefix| name.strip_prefix(prefix))
        .any(|rest| ["div", "div_euclid", "rem", "rem_euclid"].contains(&rest));
    if divides {
        return Some(1);
    }
    NONZERO.iter().find(|&&(method, _)| method == name).map(|&(_, count)| count)
}

/// Get the argument count of the operator trait method `name` in `owner`.
pub fn operator_method(name: &str, owner: Option<&str>, traits: &[String]) -> Option<usize> {
    let &(operator, _) = OPERATORS.iter().find(|&&(_, method)| method == name)?;
    let calculates = owner
        .map_or_else(|| traits.iter().any(|known| known == operator), |of| of == operator || INTEGERS.contains(&of));
    calculates.then(|| usize::from(name != "neg"))
}

/// Whether `name` is an arithmetic operator trait.
pub fn is_operator_trait(name: &str) -> bool { OPERATORS.iter().any(|&(operator, _)| operator == name) }
