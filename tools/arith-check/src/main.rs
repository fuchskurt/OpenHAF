//! Lint for integer arithmetic, panicking calls and code that is not Rust.

#![forbid(unsafe_code)]

mod assembly;
mod comments;
mod defaults;
mod evidence;
mod files;
mod names;
mod search;
#[cfg(test)] mod tests;
mod tokens;

use crate::{
    comments::Comments,
    search::{Parameters, Search},
};
use proc_macro2::{LineColumn, TokenStream, TokenTree};
use std::{collections::BTreeSet, env, fs, path::PathBuf, process::ExitCode};
use syn::{Expr, File, visit::Visit as _};

/// Kind of a finding.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    /// Code that is not Rust.
    Assembly,
    /// Method with implicit overflow behaviour.
    Method,
    /// Module named like a test module but compiled outside tests.
    Module,
    /// Arithmetic operator.
    Operator,
    /// Shift operator.
    Shift,
    /// `strict_*` call at run time without a reason.
    Strict,
    /// Operator trait.
    Trait,
    /// Division by a possibly zero value at run time.
    Zero,
}

impl Kind {
    /// Get the comment marker that allows this kind, if any.
    const fn marker(self) -> Option<&'static str> {
        match self {
            Self::Assembly | Self::Method | Self::Operator | Self::Shift | Self::Trait => None,
            Self::Module | Self::Strict => Some("strict:"),
            Self::Zero => Some("nonzero:"),
        }
    }

    /// Get the message for this kind.
    const fn rule(self) -> &'static str {
        match self {
            Self::Assembly => "this is not Rust: the crates riscv and riscv-rt have what Rust has no words for",
            Self::Method => {
                "a method does not say what it does on overflow: use its checked_, saturating_ or wrapping_ form"
            },
            Self::Module => "a module with the name of one of tests is compiled without #[cfg(test)]",
            Self::Operator => "an operator does not say what it does on overflow",
            Self::Shift => {
                "a shift is a method here: wrapping_shl, wrapping_shr, or their strict_ forms in constants and tests"
            },
            Self::Strict => {
                "strict_* can panic: say why not in a comment of its own, or use checked_, saturating_ or wrapping_"
            },
            Self::Trait => "an operator's trait makes methods that do not say what they do on overflow",
            Self::Zero => {
                "zero panics here: say why it is none in a comment `// nonzero: ..` of its own, or use checked_"
            },
        }
    }
}

/// Rule violation in a source file.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Finding {
    /// Column, starting at 1.
    column: usize,
    /// Kind of the violation.
    kind:   Kind,
    /// Line, starting at 1.
    line:   usize,
}

/// Check the file `source`; `test` marks a test file.
fn check(source: &str, test: bool) -> syn::Result<Vec<Finding>> {
    // The parser drops the byte order mark, which would shift every position.
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    let stream = source.parse::<TokenStream>()?;
    let mut foreign = Vec::new();
    assembly::search(stream.clone(), &mut foreign);
    let mut names = BTreeSet::new();
    collect_names(stream.clone(), &mut names);
    let traits = names.iter().filter(|name| names.contains("ops") && names::is_operator_trait(name)).cloned().collect();
    let comments = Comments::new(source, stream.clone());
    let mut values = Vec::new();
    let file: File = syn::parse2(defaults::without_defaults(stream, &mut values))?;
    let mut parameters = Parameters::default();
    parameters.visit_file(&file);
    let mut search = Search::new(comments, parameters.0, test, traits);
    search.visit_file(&file);
    for value in values {
        if let Ok(parsed) = syn::parse2::<Expr>(value.clone()) {
            search.in_constant(true, |inner| inner.visit_expr(&parsed));
        } else {
            // Default value inside the rules of a macro.
            search.tokens(value);
        }
    }
    let mut findings = search.finish();
    findings.append(&mut foreign);
    findings.sort_by_key(|found| (found.line, found.column, found.kind));
    Ok(findings)
}

/// Collect all identifiers in `stream` into `names`.
fn collect_names(stream: TokenStream, names: &mut BTreeSet<String>) {
    for tree in stream {
        match tree {
            TokenTree::Group(group) => collect_names(group.stream(), names),
            TokenTree::Ident(ident) => {
                names.insert(ident.to_string());
            },
            TokenTree::Literal(_) | TokenTree::Punct(_) => {},
        }
    }
}

fn main() -> ExitCode {
    let paths: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    if paths.is_empty() {
        eprintln!("usage: arith-check <path>...");
        return ExitCode::from(2);
    }
    let files = match files::collect(&paths) {
        Ok(files) => files,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        },
    };
    let mut count = 0_usize;
    let mut failed = false;
    for (path, line) in &files.foreign {
        count = count.saturating_add(1);
        println!("{}:{line}:1: {}", path.display(), Kind::Assembly.rule());
    }
    for path in &files.sources {
        let read = fs::read_to_string(path).and_then(|source| Ok((source, files::is_test_file(path)?)));
        let checked = read.map_err(|error| error.to_string()).and_then(|(source, test)| {
            check(&source, test).map_err(|error| {
                let LineColumn { line, column } = error.span().start();
                format!("{line}:{column}: {error}")
            })
        });
        match checked {
            Ok(findings) => {
                count = count.saturating_add(findings.len());
                for Finding { column, kind, line } in findings {
                    println!("{}:{line}:{column}: {}", path.display(), kind.rule());
                }
            },
            Err(error) => {
                eprintln!("{}: {error}", path.display());
                failed = true;
            },
        }
    }
    println!("{} files, {count} findings", files.sources.len());
    if failed {
        ExitCode::from(2)
    } else if count > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
