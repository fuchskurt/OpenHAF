//! Syntax tree visitor.

use crate::{
    Finding,
    Kind,
    comments::Comments,
    evidence::{is_arithmetic, is_float, is_nonzero, operator_trait},
    names,
};
use proc_macro2::{LineColumn, Span, TokenStream};
use std::{mem, path::Path};
use syn::{
    Attribute,
    BinOp,
    Block,
    Expr,
    Lit,
    Macro,
    Meta,
    Token,
    UnOp,
    UseTree,
    ext::IdentExt as _,
    parse::Parser as _,
    punctuated::Punctuated,
    spanned::Spanned as _,
    visit::{self, Visit},
};

/// Method or function that is called, or named without arguments.
pub struct Named<'expr> {
    /// Arguments after the receiver, `None` for a function pointer.
    pub arguments: Option<Vec<&'expr Expr>>,
    /// Name.
    pub name:      String,
    /// Path segment before the name.
    pub owner:     Option<String>,
    /// Receiver, if known.
    pub receiver:  Option<&'expr Expr>,
    /// Position of the name.
    pub span:      Span,
}

/// Visitor state for one file.
pub struct Search {
    /// Comments of the file.
    comments:   Comments,
    /// Whether the visitor is in code evaluated at compile time.
    constant:   bool,
    /// Findings, including allowed ones.
    findings:   Vec<Finding>,
    /// Names of the const generic parameters.
    parameters: Vec<String>,
    /// Whether the visitor is in a test.
    test:       bool,
    /// Operator traits named in the file.
    traits:     Vec<String>,
}

impl Search {
    /// Create a visitor; `test` marks a test file.
    pub const fn new(comments: Comments, parameters: Vec<String>, test: bool, traits: Vec<String>) -> Self {
        Self { comments, constant: false, findings: Vec::new(), parameters, test, traits }
    }

    /// Get the findings without a reason; a reason allows one call per line.
    pub fn finish(mut self) -> Vec<Finding> {
        self.findings.sort_by_key(|found| (found.line, found.column, found.kind));
        self.findings.dedup();
        let refused = |found: &&Finding| {
            let same =
                self.findings.iter().filter(|other| (other.line, other.kind) == (found.line, found.kind)).count();
            same > 1 || !found.kind.marker().is_some_and(|marker| self.comments.allow(found.line, marker))
        };
        self.findings.iter().filter(refused).cloned().collect()
    }

    /// Run `inner` with the compile-time state set to `constant`.
    pub fn in_constant<F>(&mut self, constant: bool, inner: F)
    where
        F: FnOnce(&mut Self),
    {
        let before = mem::replace(&mut self.constant, constant);
        inner(self);
        self.constant = before;
    }

    /// Report `named` if it can overflow implicitly or panic.
    pub fn named(&mut self, named: &Named<'_>) {
        let Named { arguments, name, owner, receiver, span } = named;
        // A function pointer from a constant can be called at run time.
        let runs = !self.test && (!self.constant || arguments.is_none());
        let takes = |count: usize| arguments.as_ref().is_none_or(|given| given.len() == count);
        if runs && name.starts_with("strict_") {
            self.report(Kind::Strict, *span);
        }
        if receiver.is_some_and(is_float) {
            return;
        }
        let implicit = names::implicit(name).or_else(|| names::operator_method(name, owner.as_deref(), &self.traits));
        if implicit.is_some_and(takes) {
            self.report(Kind::Method, *span);
        }
        if runs && names::nonzero(name).is_some_and(takes) {
            // The base of `ilog` is not checked, though a base below 2 panics.
            let divisor = match name.as_str() {
                "ilog" => None,
                "ilog10" | "ilog2" => *receiver,
                _ => arguments.as_ref().and_then(|given| given.first().copied()),
            };
            if !divisor.is_some_and(|value| is_nonzero(value, &self.parameters)) {
                self.report(Kind::Zero, *span);
            }
        }
    }

    /// Report `kind` at `span`.
    pub fn report(&mut self, kind: Kind, span: Span) {
        let LineColumn { line, column } = span.start();
        self.findings.push(Finding { column: column.saturating_add(1), kind, line });
    }

    /// Report the function `path`, a function pointer without `arguments`.
    fn function(&mut self, path: &syn::ExprPath, arguments: Option<&Punctuated<Expr, Token![,]>>) {
        let mut segments = path.path.segments.iter().rev().map(|segment| segment.ident.unraw().to_string());
        let Some(name) = segments.next() else { return };
        let owner = segments.next();
        // A bare name such as `sum` may be a variable or a local function.
        let of_type = owner.is_some() || path.qself.is_some() || (arguments.is_none() && name.contains('_'));
        if of_type || name.starts_with("strict_") {
            self.named(&Named {
                arguments: arguments.map(|given| given.iter().skip(1).collect()),
                name,
                owner,
                receiver: arguments.and_then(Punctuated::first),
                span: path.path.segments.last().map_or_else(|| path.span(), |last| last.ident.span()),
            });
        }
    }

    /// Run `inner` with the test state set if `test`.
    fn in_test<F>(&mut self, test: bool, inner: F)
    where
        F: FnOnce(&mut Self),
    {
        let before = self.test;
        self.test |= test;
        inner(self);
        self.test = before;
    }

    /// Report operator traits imported by `tree`; `ops` if below `core::ops`.
    fn imports(&mut self, tree: &UseTree, ops: bool) {
        match tree {
            UseTree::Glob(glob) if ops => self.report(Kind::Trait, glob.span()),
            UseTree::Group(group) => group.items.iter().for_each(|item| self.imports(item, ops)),
            UseTree::Name(name) if ops && names::is_operator_trait(&name.ident.unraw().to_string()) => {
                self.report(Kind::Trait, name.span());
            },
            UseTree::Path(path) => self.imports(&path.tree, path.ident == "ops"),
            UseTree::Rename(rename)
                if rename.ident == "ops"
                    || (ops
                        && (rename.ident == "self" || names::is_operator_trait(&rename.ident.unraw().to_string()))) =>
            {
                self.report(Kind::Trait, rename.span());
            },
            // Calls through the new name would not be detected.
            UseTree::Rename(rename) if !self.test && rename.ident.unraw().to_string().starts_with("strict_") => {
                self.report(Kind::Strict, rename.span());
            },
            UseTree::Glob(_) | UseTree::Name(_) | UseTree::Rename(_) => {},
        }
    }
}

impl<'ast> Visit<'ast> for Search {
    fn visit_const_param(&mut self, node: &'ast syn::ConstParam) {
        self.in_constant(true, |search| visit::visit_const_param(search, node));
    }

    fn visit_expr_async(&mut self, node: &'ast syn::ExprAsync) {
        self.in_constant(false, |search| visit::visit_expr_async(search, node));
    }

    fn visit_expr_binary(&mut self, node: &'ast syn::ExprBinary) {
        if is_arithmetic(&node.op) {
            if !is_float(&node.left) && !is_float(&node.right) {
                self.report(Kind::Operator, node.op.span());
            }
        } else if matches!(node.op, BinOp::Shl(_) | BinOp::ShlAssign(_) | BinOp::Shr(_) | BinOp::ShrAssign(_)) {
            self.report(Kind::Shift, node.op.span());
        }
        visit::visit_expr_binary(self, node);
    }

    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        if let Expr::Path(path) = &*node.func {
            self.function(path, Some(&node.args));
            visit::visit_expr_path(self, path);
        } else {
            self.visit_expr(&node.func);
        }
        node.attrs.iter().for_each(|attribute| self.visit_attribute(attribute));
        node.args.iter().for_each(|argument| self.visit_expr(argument));
    }

    fn visit_expr_closure(&mut self, node: &'ast syn::ExprClosure) {
        self.in_constant(false, |search| visit::visit_expr_closure(search, node));
    }

    fn visit_expr_const(&mut self, node: &'ast syn::ExprConst) {
        self.in_constant(true, |search| visit::visit_expr_const(search, node));
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        self.named(&Named {
            arguments: Some(node.args.iter().collect()),
            name:      node.method.unraw().to_string(),
            owner:     None,
            receiver:  Some(&node.receiver),
            span:      node.method.span(),
        });
        visit::visit_expr_method_call(self, node);
    }

    fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
        self.function(node, None);
        visit::visit_expr_path(self, node);
    }

    fn visit_expr_repeat(&mut self, node: &'ast syn::ExprRepeat) {
        self.visit_expr(&node.expr);
        self.in_constant(true, |search| search.visit_expr(&node.len));
    }

    fn visit_expr_unary(&mut self, node: &'ast syn::ExprUnary) {
        if matches!(node.op, UnOp::Neg(_)) && !matches!(*node.expr, Expr::Lit(_)) && !is_float(&node.expr) {
            self.report(Kind::Operator, node.op.span());
        }
        visit::visit_expr_unary(self, node);
    }

    fn visit_generic_argument(&mut self, node: &'ast syn::GenericArgument) {
        let constant = matches!(node, syn::GenericArgument::AssocConst(_) | syn::GenericArgument::Const(_));
        self.in_constant(constant || self.constant, |search| visit::visit_generic_argument(search, node));
    }

    fn visit_impl_item_const(&mut self, node: &'ast syn::ImplItemConst) {
        self.in_constant(true, |search| visit::visit_impl_item_const(search, node));
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.in_test(is_test(&node.attrs), |search| {
            search.in_constant(false, |inner| visit::visit_impl_item_fn(inner, node));
        });
    }

    fn visit_item_const(&mut self, node: &'ast syn::ItemConst) {
        self.in_constant(true, |search| visit::visit_item_const(search, node));
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.in_test(is_test(&node.attrs), |search| {
            search.in_constant(false, |inner| visit::visit_item_fn(inner, node));
        });
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        self.in_test(is_test(&node.attrs), |search| visit::visit_item_impl(search, node));
    }

    fn visit_item_macro(&mut self, node: &'ast syn::ItemMacro) {
        // The rules of a macro definition are not an expression.
        if node.ident.is_some() { self.tokens(node.mac.tokens.clone()) } else { visit::visit_item_macro(self, node) }
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        let test = is_test(&node.attrs);
        if node.content.is_none() && !test && !self.test && is_test_module(node) {
            self.report(Kind::Module, node.ident.span());
        }
        self.in_test(test, |search| visit::visit_item_mod(search, node));
    }

    fn visit_item_static(&mut self, node: &'ast syn::ItemStatic) {
        self.in_constant(true, |search| visit::visit_item_static(search, node));
    }

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) { self.imports(&node.tree, false); }

    fn visit_macro(&mut self, node: &'ast Macro) {
        let tokens = &node.tokens;
        if let Ok(arguments) = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(tokens.clone()) {
            arguments.iter().for_each(|argument| self.visit_expr(argument));
        } else if let Ok(statements) = Block::parse_within.parse2(tokens.clone()) {
            statements.iter().for_each(|statement| self.visit_stmt(statement));
        } else {
            self.tokens(tokens.clone());
        }
    }

    fn visit_meta_list(&mut self, node: &'ast syn::MetaList) { self.tokens(node.tokens.clone()); }

    fn visit_path(&mut self, node: &'ast syn::Path) {
        if let Some(span) = operator_trait(node) {
            self.report(Kind::Trait, span);
        }
        visit::visit_path(self, node);
    }

    fn visit_token_stream(&mut self, node: &'ast TokenStream) { self.tokens(node.clone()); }

    fn visit_trait_item_const(&mut self, node: &'ast syn::TraitItemConst) {
        self.in_constant(true, |search| visit::visit_trait_item_const(search, node));
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.in_constant(false, |search| visit::visit_trait_item_fn(search, node));
    }

    fn visit_type_array(&mut self, node: &'ast syn::TypeArray) {
        self.visit_type(&node.elem);
        self.in_constant(true, |search| search.visit_expr(&node.len));
    }

    fn visit_variant(&mut self, node: &'ast syn::Variant) {
        node.attrs.iter().for_each(|attribute| self.visit_attribute(attribute));
        self.visit_fields(&node.fields);
        if let Some((_, value)) = &node.discriminant {
            self.in_constant(true, |search| search.visit_expr(value));
        }
    }
}

/// Names of the const generic parameters of a file.
#[derive(Default)]
pub struct Parameters(pub Vec<String>);

impl<'ast> Visit<'ast> for Parameters {
    fn visit_const_param(&mut self, node: &'ast syn::ConstParam) { self.0.push(node.ident.unraw().to_string()); }
}

/// Check for `#[test]`, `#[cfg(test)]` or `#[cfg(all(test, ..))]`.
fn is_test(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        attribute.path().is_ident("test")
            || (attribute.path().is_ident("cfg") && attribute.parse_args::<Meta>().is_ok_and(|it| is_test_only(&it)))
    })
}

/// Whether the module file of `node` counts as a test file by its name.
fn is_test_module(node: &syn::ItemMod) -> bool {
    let path = node.attrs.iter().find_map(|attribute| {
        if let Meta::NameValue(meta) = &attribute.meta
            && meta.path.is_ident("path")
            && let Expr::Lit(literal) = &meta.value
            && let Lit::Str(text) = &literal.lit
        {
            Some(text.value())
        } else {
            None
        }
    });
    let name = path.unwrap_or_else(|| node.ident.unraw().to_string());
    crate::files::is_test_name(Path::new(&name))
        || Path::new(&name).components().any(|part| part.as_os_str() == "tests")
}

/// Whether the `cfg` condition `meta` requires `test`.
fn is_test_only(meta: &Meta) -> bool {
    match meta {
        Meta::List(list) if list.path.is_ident("all") => list
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .is_ok_and(|conditions| conditions.iter().any(is_test_only)),
        Meta::Path(path) => path.is_ident("test"),
        Meta::List(_) | Meta::NameValue(_) => false,
    }
}
