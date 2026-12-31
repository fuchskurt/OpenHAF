//! Tests of the rules.

use super::*;

/// Get the kinds of the findings in `source`, in order.
fn kinds(source: &str) -> Vec<Kind> {
    check(source, false).expect("the source is Rust").iter().map(|found| found.kind).collect()
}

#[test]
fn operators_are_found_in_code_constants_and_types() {
    assert_eq!(kinds("fn f(a: u32) -> u32 { a + 1 }"), [Kind::Operator]);
    assert_eq!(kinds("const A: u32 = 257 * 8192;"), [Kind::Operator]);
    assert_eq!(kinds("static A: [u8; N - 1] = [0; N - 1];"), [Kind::Operator; 2]);
    assert_eq!(kinds("fn f(mut a: u32) { a += 1; a %= 3; }"), [Kind::Operator; 2]);
    assert_eq!(kinds("fn f(a: i32) -> i32 { -a }"), [Kind::Operator]);
    assert_eq!(kinds("impl X { const A: usize = B / 2; }"), [Kind::Operator]);
}

#[test]
fn operators_are_found_in_macros() {
    assert_eq!(kinds("fn f(a: u32) { assert_eq!(a + 1, 2, \"{}\", a * 2); }"), [Kind::Operator; 2]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a - 1 }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr, $b:expr) => { const X: u8 = $a * $b; }; }"), [Kind::Operator]);
    assert_eq!(kinds("m! { field: u8 = 4 + 5; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { 1 << $a }; }"), [Kind::Shift]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a.strict_add(1) }; }"), [Kind::Strict]);
}

#[test]
fn a_macro_s_repetitions_arrows_and_dereferences_are_no_operators() {
    let source = "macro_rules! m { ($($a:ident),* $(,)?) => { $(fn $a(x: &u8) -> u8 { *x })* }; ($($b:tt)+) => {}; }";
    assert_eq!(kinds(source), []);
    assert_eq!(kinds("macro_rules! m { ($($a:ident),+ $(,)?) => {}; }"), []);
    assert_eq!(kinds("fn f(a: &u8) { assert_eq!(*a, -1); }"), []);
}

#[test]
fn a_shift_is_a_method_and_no_operator() {
    assert_eq!(kinds("const A: u32 = 1 << 26; const B: u32 = X >> 3_u32;"), [Kind::Shift; 2]);
    assert_eq!(kinds("fn f(mut a: u32) { a <<= 1; a >>= 2; }"), [Kind::Shift; 2]);
    assert_eq!(kinds("m! { a << 1 }"), [Kind::Shift]);
    assert_eq!(kinds("fn f(a: u32) -> u32 { a.wrapping_shl(1) }"), []);
    assert_eq!(kinds("const A: u32 = 1 << B;"), [Kind::Shift]);
}

#[test]
fn floating_point_and_bounds_are_left_alone() {
    assert_eq!(kinds("fn f(a: f64) -> f64 { f64::from(a) * 2.0 + b as f64 }"), []);
    assert_eq!(kinds("fn f<T: Copy + Send>(a: T) {}"), []);
}

#[test]
fn strict_needs_a_reason_at_run_time_only() {
    assert_eq!(kinds("fn f(a: u32) -> u32 { a.strict_add(1) }"), [Kind::Strict]);
    assert_eq!(kinds("fn f(a: u32) -> u32 { u32::strict_add(a, 1) }"), [Kind::Strict]);
    assert_eq!(kinds("const A: u32 = B.strict_mul(2);"), []);
    assert_eq!(kinds("#[test] fn f() { a.strict_add(1); }"), []);
    assert_eq!(kinds("#[cfg(test)] mod t { fn f() { a.strict_add(1); } }"), []);
    assert_eq!(kinds("fn f(a: u8) -> u32 {\n    // strict: a u8 and 1 fit\n    u32::from(a).strict_add(1)\n}"), []);
    assert_eq!(kinds("fn f(a: u8) {\n    // strict: a u8\n    // and 1 fit\n    a.strict_add(1)\n}"), []);
    assert_eq!(kinds("fn f(a: u8) {\n    // strict: far away\n\n    a.strict_add(1)\n}"), [Kind::Strict]);
    assert_eq!(kinds("fn f(a: u8) -> u32 {\n    // strict:\n    a.strict_add(1)\n}"), [Kind::Strict]);
}

#[test]
fn conversions_say_what_they_do_with_a_number_that_does_not_fit() {
    assert_eq!(kinds("fn f(a: u32) -> u8 { a.saturating_cast() }"), []);
    assert_eq!(kinds("fn f(a: u32) -> Option<u8> { a.checked_cast::<u8>() }"), []);
    assert_eq!(kinds("fn f(a: [u32; 2]) -> [u8; 2] { a.map(u32::wrapping_cast) }"), []);
    assert_eq!(kinds("fn f(a: u32) -> u8 { a.truncate::<u8>().widen::<u16>().saturating_truncate() }"), []);
    assert_eq!(kinds("fn f(a: u32) -> u8 { a.strict_cast() }"), [Kind::Strict]);
    assert_eq!(kinds("fn f(a: u32) -> u8 { u32::strict_cast::<u8>(a) }"), [Kind::Strict]);
    assert_eq!(kinds("const A: u8 = B.strict_cast();"), []);
    assert_eq!(kinds("fn f(a: u32) -> u8 { unsafe { a.unchecked_cast() } }"), [Kind::Method]);
    assert_eq!(kinds("fn f(a: u32) -> u8 { unsafe { u32::unchecked_cast(a) } }"), [Kind::Method]);
}

#[test]
fn no_reason_allows_an_operator() {
    assert_eq!(kinds("fn f(a: X) -> X { a + a } // strict: nonzero: floats"), [Kind::Operator]);
}

#[test]
fn default_values_of_fields_are_searched() {
    let source = "struct A { a: u32 = 4 + 1, b: Option<u8> = None, c: X = X { d: 1 } }";
    assert_eq!(kinds(source), [Kind::Operator]);
    assert_eq!(kinds("struct A { a: P<&'a dyn F<O = ()>>, b: u8 = 1 - 1 }"), [Kind::Operator]);
}

#[test]
fn a_bound_on_a_return_type_does_not_stop_the_search() {
    assert_eq!(kinds("fn f<D>() where D: Delay<wait(..): Send> { 1 + 1; }"), [Kind::Operator]);
}

#[test]
fn a_path_through_two_types_is_no_shift() {
    assert_eq!(kinds("macro_rules! m { ($c:ty) => { fn f() -> R<<$c as T>::V, E> {} }; }"), []);
}

#[test]
fn what_runs_later_in_a_constant_is_no_constant() {
    assert_eq!(kinds("const N: fn(u32) -> u32 = |a| a.strict_add(1);"), [Kind::Strict]);
    assert_eq!(kinds("static T: [fn(u32, u32) -> u32; 1] = [u32::strict_add];"), [Kind::Strict]);
    assert_eq!(kinds("const _: () = { impl S { fn f(a: u32) -> u32 { a.strict_add(1) } } };"), [Kind::Strict]);
    assert_eq!(kinds("const _: () = { fn f(a: u32) -> u32 { a.strict_add(1) } };"), [Kind::Strict]);
    assert_eq!(kinds("const _: () = { trait T { fn f(a: u32) -> u32 { a.strict_add(1) } } };"), [Kind::Strict]);
    assert_eq!(kinds("fn f() { const { |a: u32| a.strict_add(1) }; }"), [Kind::Strict]);
    assert_eq!(kinds("struct S { f: fn(u32) -> u32 = |a| a.strict_mul(2) }"), [Kind::Strict]);
    assert_eq!(kinds("static F: X = async { a.strict_add(1) };"), [Kind::Strict]);
    assert_eq!(kinds("const F: fn(u32, u32) -> u32 = u32::wrapping_div;"), [Kind::Zero]);
    // The constant state ends with the length, not with a closure.
    assert_eq!(kinds("const N: u32 = f(|a| a, B.strict_add(1));"), []);
    assert_eq!(kinds("fn f() { [0; A.strict_add(1)]; a.strict_add(1); }"), [Kind::Strict]);
}

#[test]
fn what_the_compiler_calculates_is_a_constant_everywhere() {
    assert_eq!(kinds("enum E { A = B.strict_add(1) } trait T { const A: u32 = B.strict_add(1); }"), []);
    assert_eq!(kinds("fn f(a: X<{ B.strict_add(1) }>) { g::<{ B.strict_add(1) }>(); }"), []);
    assert_eq!(kinds("struct S { a: u32 = B.strict_add(1) }"), []);
}

#[test]
fn a_test_stays_one_in_its_closures() {
    assert_eq!(kinds("#[test] fn f() { g(|a| a.strict_add(1), u32::strict_add); }"), []);
    assert_eq!(kinds("#[cfg(all(test, unix))] mod t { fn f() { a.strict_add(1); } }"), []);
    assert_eq!(kinds("#[cfg(any(test, unix))] mod t { fn f() { a.strict_add(1); } }"), [Kind::Strict]);
    assert_eq!(kinds("#[cfg(not(test))] mod t { fn f() { a.strict_add(1); } }"), [Kind::Strict]);
}

#[test]
fn raw_and_new_names_are_the_same_names() {
    assert_eq!(kinds("use x::strict_add as add;"), [Kind::Strict]);
    assert_eq!(kinds("fn f(a: u32) { a.r#strict_add(1); u32::r#strict_add(a, 1); a.r#pow(2); }"), [
        Kind::Strict,
        Kind::Strict,
        Kind::Method
    ]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a.r#strict_add(1) }; }"), [Kind::Strict]);
}

#[test]
fn a_marker_in_a_literal_or_another_comment_is_none() {
    assert_eq!(kinds("fn f(a: u32) { g(\"// strict: text\", a.strict_add(1)); }"), [Kind::Strict]);
    assert_eq!(kinds("fn f(a: u32) { g(r#\"\n// strict: \"text\"\n\"#); a.strict_add(1); }"), [Kind::Strict]);
    assert_eq!(kinds("fn f(a: u32) { g(\"\n// strict: text\n\", a.strict_add(1)); }"), [Kind::Strict]);
    assert_eq!(kinds("fn f(a: u32) {\n/* /* */ // strict: text */ a.strict_add(1); }"), [Kind::Strict]);
    assert_eq!(kinds("mod m {\n/// strict: text\nfn f(a: u32) { a.strict_add(1); } }"), [Kind::Strict]);
    // Multi-byte characters and a byte order mark must not shift positions.
    assert_eq!(kinds("\u{FEFF}fn f(a: u32) { g(\"// ä\", 'ß', a.strict_add(1)); } // strict: fits"), []);
}

#[test]
fn a_marker_is_about_one_call() {
    let two = "fn f(a: u32) {\n    // strict: a u8 fits\n    a.strict_add(1).strict_mul(9)\n}";
    assert_eq!(kinds(two), [Kind::Strict; 2]);
    assert_eq!(kinds("fn f() { a.div_ceil(b).div_ceil(c) } // nonzero: both"), [Kind::Zero; 2]);
    let each = "fn f(a: u32) {\n    // strict: a u8 fits\n    a.strict_add(1)\n    // strict: so does this\n    .strict_mul(9)\n}";
    assert_eq!(kinds(each), []);
}

#[test]
fn a_call_is_no_evidence_of_a_float() {
    assert_eq!(kinds("fn f(a: u32) -> u32 { f32::to_bits(1.0) * a }"), [Kind::Operator]);
    assert_eq!(kinds("fn f(a: u32) -> u32 { 1.0_f32.to_bits() * a }"), [Kind::Operator]);
    assert_eq!(kinds("fn f(a: u32) -> u32 { a.scale(1.0) + a }"), [Kind::Operator]);
    assert_eq!(kinds("fn f(a: f32) -> f32 { (a * 1.5) / a - -(2.0) }"), []);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a * 1.0.to_bits() }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a.0.1 * $a }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a * 1.5 + 2_f32 }; }"), []);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a * 0x1f32 }; }"), [Kind::Operator]);
}

#[test]
fn a_negation_in_a_macro_is_an_operator() {
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { let x: i32 = -$a; }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { f(-($a)) }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a == -$a }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { f(-1, 'a'..=-2, |x| -> u8 { 1 }) }; }"), []);
    assert_eq!(kinds("macro_rules! m { ($($a:ident)-*) => {}; }"), [Kind::Operator]);
}

#[test]
fn braces_in_a_macro_are_operands() {
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { { $a } + 1 }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { { $a } * 2 }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { 1 - { $a } }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { let x = if $a { 1 } else { 2 } * 2; }; }"), [Kind::Operator]);
    // The block ends a statement.
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { if $a { f(); } *x = 1; if $a { f(); } -1 }; }"), []);
}

#[test]
fn other_operands_in_a_macro_are_found() {
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a? + 1 }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a + ::core::primitive::u32::MAX }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($($a:tt)*) => { $($a)* + 1 }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { 1 + if $a { 1 } else { 2 } }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a - &$a }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a.f()+-1 }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($($a:expr)*) => { 0 $(+$a)* }; }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { ($($a:expr),*) => { f($($a)+*) }; }"), [Kind::Operator]);
}

#[test]
fn a_shift_in_a_macro_is_told_from_types() {
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { 1 << $a as u32 }; }"), [Kind::Shift]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { x >> $a as u32 }; }"), [Kind::Shift]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { 1 << 2.max($a) }; }"), [Kind::Shift]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { 1 <<&$a }; }"), [Kind::Shift]);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a < 1 && $a < $a >> 2 }; }"), [Kind::Shift]);
    assert_eq!(kinds("macro_rules! m { ($a:ty) => { fn f() -> A<B<&&$a>> { } }; }"), []);
    assert_eq!(kinds("macro_rules! m { ($a:ty) => { impl T<A<B<$a>>> for X<Y<$a>> {} fn f() -> A<B<$a>> { } }; }"), []);
}

#[test]
fn definitions_of_macros_are_searched_everywhere() {
    let inner = "macro_rules! m { ($a:expr) => { $a + 1 }; }";
    assert_eq!(kinds(&format!("fn f() {{ {inner} }}")), [Kind::Operator]);
    assert_eq!(kinds(&format!("mod n {{ {inner} }}")), [Kind::Operator]);
    assert_eq!(kinds(&format!("const _: () = {{ {inner} }};")), [Kind::Operator]);
    assert_eq!(kinds("pub macro m($a:expr) { $a + 1 }"), [Kind::Operator]);
    assert_eq!(kinds("macro_rules! m { () => { struct S { a: u8 = $a + 1 } }; }"), [Kind::Operator]);
    assert_eq!(kinds("#[entry(a + 1)] fn f() {}"), [Kind::Operator]);
}

#[test]
fn a_division_needs_a_divisor_that_is_evidently_not_zero() {
    for call in [
        "a.wrapping_div(b)",
        "a.wrapping_rem(b)",
        "a.saturating_div(b)",
        "a.overflowing_rem_euclid(b)",
        "a.div_ceil(b)",
        "a.div_euclid(b)",
        "a.rem_euclid(-1)",
        "a.wrapping_div(0)",
        "a.wrapping_div(b.max(0))",
        "a.wrapping_div(b.max(-2))",
        "a.wrapping_div(b.min(1))",
        "a.wrapping_div(u32::from(b))",
        "a.ilog2()",
        "a.ilog(10)",
        "a.step_by(b)",
        "a.chunks_exact(b)",
        "a.windows(b.len())",
        "u32::wrapping_div(A, b)",
        "<u32>::div_ceil(A, b)",
        "f(u32::div_ceil)",
        "m!(wrapping_div)",
    ] {
        assert_eq!(kinds(&format!("fn f() {{ {call}; }}")), [Kind::Zero], "{call}");
        assert_eq!(kinds(&format!("fn f() {{\n    // nonzero: checked\n    {call};\n}}")), [], "{call}");
    }
    for call in [
        "a.wrapping_div(10)",
        "a.wrapping_div(-2)",
        "a.wrapping_div(TEN)",
        "a.wrapping_div(Self::TEN_2)",
        "a.div_ceil(u32::from(b.max(1)))",
        "a.div_ceil(b.clamp(1, 9).into())",
        "a.div_ceil(TEN.get())",
        "a.checked_div(b)",
        "a.is_multiple_of(b)",
        "A.ilog2()",
        "u32::wrapping_div(a, 2)",
        "self.chunks.get(b)",
        "chunks(a, b)",
    ] {
        assert_eq!(kinds(&format!("fn f() {{ {call}; }}")), [], "{call}");
    }
    assert_eq!(kinds("fn f(a: u32) { a.strict_div(b); }"), [Kind::Strict, Kind::Zero]);
    assert_eq!(kinds("fn f<const N: usize>(a: usize) { a.wrapping_div(N); }"), [Kind::Zero]);
    assert_eq!(kinds("const A: u32 = B.wrapping_div(f());"), []);
}

#[test]
fn a_division_in_a_macro_needs_the_same() {
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a.wrapping_div(10); $a.div_ceil(2) }; }"), []);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a.wrapping_div($a.max(1)) }; }"), []);
    assert_eq!(kinds("macro_rules! m { ($a:expr) => { $a.wrapping_div($a) }; }"), [Kind::Zero]);
    assert_eq!(kinds("macro_rules! m { ($A:expr) => { u32::wrapping_div(1, $A) }; }"), [Kind::Zero]);
}

#[test]
fn methods_that_calculate_are_operators() {
    for call in [
        "a.iter().sum::<u32>()",
        "a.iter().product()",
        "a.pow(2)",
        "a.abs()",
        "a.next_power_of_two()",
        "a.next_multiple_of(8)",
        "a.unchecked_add(1)",
        "a.unchecked_neg()",
        "i32::abs(a)",
        "g(i32::pow)",
        "Iterator::sum(a)",
    ] {
        assert_eq!(kinds(&format!("fn f() {{ {call}; }}")), [Kind::Method], "{call}");
        assert_eq!(kinds(&format!("macro_rules! m {{ ($a:expr) => {{ $a; {call}; }}; }}")), [Kind::Method], "{call}");
    }
    for call in ["sum", "self.sum", "sum(a, b)", "a.isqrt()", "a.unsigned_abs()", "a.wrapping_pow(2)", "1.5_f32.abs()"]
    {
        assert_eq!(kinds(&format!("fn f() {{ {call}; }}")), [], "{call}");
    }
}

#[test]
fn the_traits_of_operators_are_operators() {
    assert_eq!(kinds("use core::ops::Add;"), [Kind::Trait]);
    assert_eq!(kinds("use core::{fmt, ops::{Neg as _, Range, Sub}};"), [Kind::Trait; 2]);
    assert_eq!(kinds("use core::ops::*;"), [Kind::Trait]);
    assert_eq!(kinds("use core::ops as o;"), [Kind::Trait]);
    assert_eq!(kinds("impl core::ops::Mul for X {}"), [Kind::Trait]);
    assert_eq!(kinds("fn f() { Add::add(a, b); u32::add(a, b); <u32 as Mul>::mul(a, b); }"), [Kind::Method; 3]);
    assert_eq!(kinds("use core::ops::Add; fn f(a: X) { a.add(b); }"), [Kind::Trait, Kind::Method]);
    assert_eq!(kinds("macro_rules! m { () => { use core::ops::{Add, Range}; }; }"), [Kind::Trait]);
    assert_eq!(kinds("macro_rules! m { () => { impl core::ops::Add for X {} }; }"), [Kind::Trait]);
    assert_eq!(kinds("use core::ops::Range; use model::Action::Add; fn f() { queue.push(a); }"), []);
    assert_eq!(kinds("fn f() { chunks.add(b); pointer.sub(1); }"), []);
}

#[test]
fn a_module_with_the_name_of_tests_is_for_tests() {
    assert_eq!(kinds("mod tests;"), [Kind::Module]);
    assert_eq!(kinds("#[cfg(any(test, unix))] mod test_support;"), [Kind::Module]);
    assert_eq!(kinds("#[path = \"tests/run.rs\"] mod run;"), [Kind::Module]);
    assert_eq!(kinds("#[cfg(test)] mod tests; #[cfg(all(test, unix))] mod test_support;"), []);
}
