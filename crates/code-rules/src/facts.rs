//! The walk over a syntax tree that collects the facts the rules read.

use crate::signature::AssertionSignature;
use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::visit::{self, Visit};
use syn::{Attribute, Fields, Lit, Meta, Signature, Visibility};

/// Where a function is declared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionParent {
    /// A module, or the file itself.
    Module,
    /// An inherent `impl` block.
    InherentImpl,
    /// An `impl Trait for Type` block.
    TraitImpl,
    /// A trait definition.
    Trait,
    /// The body of another function.
    Function,
    /// An `extern` block.
    Foreign,
}

/// A function, method or foreign declaration.
#[derive(Clone, Debug)]
pub struct FunctionFact {
    /// The owner path, for example `align::chain::solve_chain` or `Session::pump`.
    pub path: String,
    /// Where it is declared.
    pub parent: FunctionParent,
    /// Whether it carries a test attribute (`#[test]`, `#[gpui_kit::test]`, ...).
    pub test_attribute: bool,
    /// Whether it sits in test code (a test file or a `#[cfg(test)]` scope).
    pub in_test_code: bool,
    /// The line of its `fn` keyword.
    pub first_line: usize,
    /// The line of its closing brace; equal to `first_line` when it has no body.
    pub last_line: usize,
    /// Whether it has a body.
    pub has_body: bool,
}

impl FunctionFact {
    /// The length in lines, from the `fn` line to the closing brace.
    pub fn length(&self) -> usize {
        self.last_line - self.first_line + 1
    }

    /// The last name of the path.
    pub fn name(&self) -> &str {
        self.path.rsplit("::").next().unwrap_or(&self.path)
    }
}

/// The kind of a documentable item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    /// A `struct`.
    Struct,
    /// An `enum`.
    Enum,
    /// A `union`.
    Union,
    /// A `trait`.
    Trait,
    /// A `type` alias or associated type.
    Alias,
    /// A `const`.
    Constant,
    /// A `static`.
    Static,
    /// A function outside any `impl` or trait.
    Function,
    /// A method, or an associated function.
    Method,
    /// A field of a struct with named fields.
    Field,
    /// A variant of an enum.
    Variant,
}

/// An item that may need a doc comment.
#[derive(Clone, Debug)]
pub struct ItemFact {
    /// The owner path.
    pub path: String,
    /// What it is.
    pub kind: ItemKind,
    /// Whether it carries a `///` doc comment.
    pub has_doc: bool,
    /// Whether it is `pub` in any form (always true for variants).
    pub public: bool,
    /// Whether it is declared inside an `impl Trait for Type` block.
    pub in_trait_impl: bool,
    /// Whether it is declared inside a function body.
    pub in_function: bool,
}

/// A `#[allow]`, `#![allow]` or `#[expect]` attribute.
#[derive(Clone, Debug)]
pub struct Suppression {
    /// The owner path of what the attribute sits on; `(file)` at the top of a file.
    pub owner: String,
    /// The lint names, in order.
    pub lints: Vec<String>,
    /// Whether the attribute is an inner one (`#![...]`), which covers a whole scope.
    pub inner: bool,
    /// Whether it is `#[expect]`.
    pub expecting: bool,
}

/// One line of a doc comment and the owner path it documents.
#[derive(Clone, Debug)]
pub struct DocLine {
    /// The owner path of the documented item.
    pub owner: String,
    /// The text of the line, without the comment marker.
    pub text: String,
}

/// A place where the code can panic or uses `unsafe`: a call, a macro or a block.
#[derive(Clone, Debug)]
pub struct SiteFact {
    /// The owner path of the function or item that holds the site.
    pub owner: String,
    /// What the site is: `unwrap`, `expect`, `panic`, `unsafe_block`, `unsafe_fn`,
    /// `unsafe_impl`, `unsafe_trait` or `extern_block`.
    pub what: String,
    /// Whether the site sits in test code.
    pub in_test_code: bool,
}

/// An `impl` block.
#[derive(Clone, Debug)]
pub struct ImplFact {
    /// The owner path of the block: the module path and the name of the type.
    pub path: String,
    /// The last name of the type the block is for.
    pub type_name: String,
    /// The last name of the trait for a trait `impl`; `None` for an inherent one.
    pub trait_name: Option<String>,
}

/// A name the code declares: an item, a field, a variant, a parameter or a local binding.
#[derive(Clone, Debug)]
pub struct IdentifierFact {
    /// The owner path of the declaration, ending in the name.
    pub path: String,
    /// The name as written.
    pub name: String,
}

/// Everything the rules read from one file.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// Every function, method and foreign declaration.
    pub functions: Vec<FunctionFact>,
    /// Every item that may need a doc comment.
    pub items: Vec<ItemFact>,
    /// Every lint suppression attribute.
    pub suppressions: Vec<Suppression>,
    /// Every doc comment line.
    pub doc_lines: Vec<DocLine>,
    /// The owner path of every `macro_rules!` definition.
    pub macro_definitions: Vec<String>,
    /// The owner path of every module declared in the file.
    pub modules: Vec<String>,
    /// The signature of every assertion in test code: an `assert*` macro, a call to an `assert*`
    /// function or method, and each `should_panic` test.
    pub assertions: Vec<String>,
    /// `<type> <value>` of every constant and static declared in test code.
    pub test_constants: Vec<String>,
    /// Every `#[ignore]`, empty `#[cfg(any())]`, and `todo!` or `unimplemented!` in test code.
    pub disabled: Vec<SiteFact>,
    /// Every `cfg` condition on a test function, a test module or a test file; `what` is the
    /// condition without spaces.
    pub gates: Vec<SiteFact>,
    /// Every declared name, except the names a trait `impl` takes from its trait.
    pub identifiers: Vec<IdentifierFact>,
    /// Every `impl` block.
    pub impls: Vec<ImplFact>,
    /// The owner path of every struct, enum, union and type alias declared in the file.
    pub type_declarations: Vec<String>,
    /// The owner path of every trait declared in the file.
    pub trait_declarations: Vec<String>,
    /// Every `.unwrap()`, `.expect(..)` and `panic!` call.
    pub panics: Vec<SiteFact>,
    /// Every `unsafe` block, function, impl or trait, and every `extern` block.
    pub unsafe_sites: Vec<SiteFact>,
}

/// The kind of an open scope.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ScopeKind {
    /// A module, or the file.
    Module,
    /// An inherent `impl` block.
    InherentImpl,
    /// An `impl Trait for Type` block.
    TraitImpl,
    /// A trait definition.
    Trait,
    /// A function body.
    Function,
    /// An `extern` block.
    Foreign,
    /// Any other named item.
    Other,
}

/// One open scope of the walk.
struct Scope {
    name: String,
    kind: ScopeKind,
    cfg_test: bool,
}

/// Walks one syntax tree and fills `Facts`.
pub(crate) struct Collector {
    scopes: Vec<Scope>,
    file_is_test: bool,
    /// How many function bodies the walk is inside.
    block_depth: usize,
    facts: Facts,
}

impl Collector {
    /// The facts of `tree`; `file_is_test` marks a file that is test code as a whole.
    pub(crate) fn collect(tree: &syn::File, file_is_test: bool) -> Facts {
        let mut collector = Collector {
            scopes: Vec::new(),
            file_is_test,
            block_depth: 0,
            facts: Facts::default(),
        };
        collector.visit_file(tree);
        collector.facts
    }

    /// The owner path of the scope being walked; `(file)` outside any scope.
    fn owner(&self) -> String {
        if self.scopes.is_empty() {
            return "(file)".to_string();
        }
        let names: Vec<&str> = self
            .scopes
            .iter()
            .map(|scope| scope.name.as_str())
            .collect();
        names.join("::")
    }

    /// The owner path of an item called `name` in the current scope.
    fn path_of(&self, name: &str) -> String {
        if self.scopes.is_empty() {
            return name.to_string();
        }
        format!("{}::{}", self.owner(), name)
    }

    /// The kind of the innermost scope; a module at the top of the file.
    fn parent_kind(&self) -> ScopeKind {
        self.scopes
            .last()
            .map_or(ScopeKind::Module, |scope| scope.kind)
    }

    /// Whether the walk is inside a function body.
    fn in_function(&self) -> bool {
        self.scopes
            .iter()
            .any(|scope| scope.kind == ScopeKind::Function)
    }

    /// Whether an item with `attributes` sits in test code.
    fn in_test_code(&self, attributes: &[Attribute]) -> bool {
        self.file_is_test
            || self.scopes.iter().any(|scope| scope.cfg_test)
            || Self::has_cfg_test(attributes)
    }

    /// Opens a scope called `name`.
    fn enter(&mut self, name: String, kind: ScopeKind, attributes: &[Attribute]) {
        self.scopes.push(Scope {
            name,
            kind,
            cfg_test: Self::has_cfg_test(attributes) || Self::has_test_attribute(attributes),
        });
    }

    /// Closes the innermost scope.
    fn leave(&mut self) {
        self.scopes.pop();
    }

    /// Whether `attributes` hold a `#[cfg(...)]` that names `test`.
    fn has_cfg_test(attributes: &[Attribute]) -> bool {
        attributes.iter().any(|attribute| {
            if !attribute.path().is_ident("cfg") {
                return false;
            }
            let Meta::List(list) = &attribute.meta else {
                return false;
            };
            list.tokens
                .to_string()
                .split(|character: char| !character.is_alphanumeric() && character != '_')
                .any(|word| word == "test")
        })
    }

    /// Whether `attributes` hold a test attribute such as `#[test]` or `#[gpui_kit::test]`.
    fn has_test_attribute(attributes: &[Attribute]) -> bool {
        attributes.iter().any(|attribute| {
            attribute
                .path()
                .segments
                .last()
                .is_some_and(|segment| segment.ident == "test")
        })
    }

    /// Whether `attributes` hold a doc comment.
    fn has_doc(attributes: &[Attribute]) -> bool {
        attributes.iter().any(|attribute| {
            attribute.path().is_ident("doc") && Self::doc_text(attribute).is_some()
        })
    }

    /// The text of a `#[doc = "..."]` attribute.
    fn doc_text(attribute: &Attribute) -> Option<String> {
        let Meta::NameValue(pair) = &attribute.meta else {
            return None;
        };
        let syn::Expr::Lit(literal) = &pair.value else {
            return None;
        };
        match &literal.lit {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        }
    }

    /// Whether `visibility` is any form of `pub`.
    fn is_public(visibility: &Visibility) -> bool {
        !matches!(visibility, Visibility::Inherited)
    }

    /// Records a panic or `unsafe` site of kind `what` in the current scope.
    fn site(&self, what: &str) -> SiteFact {
        SiteFact {
            owner: self.owner(),
            what: what.to_string(),
            in_test_code: self.in_test_code(&[]),
        }
    }

    /// Records the declaration of `name` in the current scope.
    fn declare(&mut self, name: &str) {
        let fact = IdentifierFact {
            path: self.path_of(name),
            name: name.to_string(),
        };
        self.facts.identifiers.push(fact);
    }

    /// Records an item that may need a doc comment.
    fn record_item(&mut self, name: &str, kind: ItemKind, attributes: &[Attribute], public: bool) {
        if self.parent_kind() != ScopeKind::TraitImpl {
            self.declare(name);
        }
        let item = ItemFact {
            path: self.path_of(name),
            kind,
            has_doc: Self::has_doc(attributes),
            public,
            in_trait_impl: self.parent_kind() == ScopeKind::TraitImpl,
            in_function: self.in_function(),
        };
        self.facts.items.push(item);
    }

    /// Records a function, method or foreign declaration.
    fn record_function(
        &mut self,
        signature: &Signature,
        attributes: &[Attribute],
        body: Option<&syn::Block>,
        public: bool,
    ) {
        let name = signature.ident.to_string();
        let parent = match self.parent_kind() {
            ScopeKind::InherentImpl => FunctionParent::InherentImpl,
            ScopeKind::TraitImpl => FunctionParent::TraitImpl,
            ScopeKind::Trait => FunctionParent::Trait,
            ScopeKind::Function => FunctionParent::Function,
            ScopeKind::Foreign => FunctionParent::Foreign,
            ScopeKind::Module | ScopeKind::Other => FunctionParent::Module,
        };
        let first_line = signature.fn_token.span.start().line;
        let last_line = body.map_or(first_line, |block| {
            block.brace_token.span.close().end().line
        });
        let kind = match parent {
            FunctionParent::Module | FunctionParent::Function | FunctionParent::Foreign => {
                ItemKind::Function
            }
            _ => ItemKind::Method,
        };
        self.record_item(&name, kind, attributes, public);
        self.record_should_panic(&name, attributes);
        if signature.unsafety.is_some() {
            let mut site = self.site("unsafe_fn");
            site.owner = self.path_of(&name);
            site.in_test_code = self.in_test_code(attributes);
            self.facts.unsafe_sites.push(site);
        }
        let fact = FunctionFact {
            path: self.path_of(&name),
            parent,
            test_attribute: Self::has_test_attribute(attributes),
            in_test_code: self.in_test_code(attributes),
            first_line,
            last_line,
            has_body: body.is_some(),
        };
        self.facts.functions.push(fact);
    }

    /// The last name of the type an `impl` is for.
    fn type_name(self_type: &syn::Type) -> String {
        match self_type {
            syn::Type::Path(path) => path
                .path
                .segments
                .last()
                .map_or_else(|| "_".to_string(), |segment| segment.ident.to_string()),
            syn::Type::Reference(reference) => Self::type_name(&reference.elem),
            syn::Type::Paren(inner) => Self::type_name(&inner.elem),
            syn::Type::Group(inner) => Self::type_name(&inner.elem),
            _ => "_".to_string(),
        }
    }

    /// Records `attribute` when it is an `allow` or `expect`, also when a `cfg_attr` wraps it.
    fn record_lints(&mut self, attribute: &Attribute) {
        let inner = matches!(attribute.style, syn::AttrStyle::Inner(_));
        if attribute.path().is_ident("cfg_attr") {
            let parsed = attribute.parse_args_with(
                syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated,
            );
            if let Ok(list) = parsed {
                // The first entry is the condition; the others are the attributes it applies.
                for candidate in list.iter().skip(1) {
                    self.record_suppression(candidate, inner);
                }
            }
            return;
        }
        self.record_suppression(&attribute.meta, inner);
    }

    /// Records `attribute` when it switches a test off: `#[ignore]` or `#[cfg(any())]`, also
    /// when `cfg_attr` applies it, at any depth.
    fn record_disabled_attribute(&mut self, attribute: &Attribute) {
        let applied = Self::applied_attributes(&attribute.meta);
        let what = if applied.iter().any(|entry| entry.path().is_ident("ignore")) {
            "ignore"
        } else if applied.iter().any(Self::is_cfg_any) {
            "cfg_any"
        } else {
            return;
        };
        let site = self.site(what);
        self.facts.disabled.push(site);
    }

    /// Whether `entry` is `cfg(any())`: a condition that is never true.
    fn is_cfg_any(entry: &Meta) -> bool {
        entry.path().is_ident("cfg")
            && entry
                .require_list()
                .is_ok_and(|list| list.tokens.to_string().replace(' ', "") == "any()")
    }

    /// The attributes `entry` stands for: itself, or, for `cfg_attr(condition, a, b, ..)`, the
    /// attributes it applies, looking through nested `cfg_attr`s.
    fn applied_attributes(entry: &Meta) -> Vec<Meta> {
        let Some((_, applied)) = Self::conditional_attribute_parts(entry) else {
            return vec![entry.clone()];
        };
        applied.iter().flat_map(Self::applied_attributes).collect()
    }

    /// The gates `entry` is gated by: the `cfg` condition itself, and for `cfg_attr` its
    /// condition, then the gates of every attribute it applies.
    fn gates_of(entry: &Meta) -> Vec<String> {
        let text = |tokens: String| tokens.replace(' ', "");
        if entry.path().is_ident("cfg") {
            return entry
                .require_list()
                .map(|list| vec![text(list.tokens.to_string())])
                .unwrap_or_default();
        }
        let Some((condition, applied)) = Self::conditional_attribute_parts(entry) else {
            return Vec::new();
        };
        let mut gates = vec![text(condition.to_token_stream().to_string())];
        gates.extend(applied.iter().flat_map(Self::gates_of));
        gates
    }

    /// The condition and the applied attributes of a `cfg_attr(condition, applied, ..)`.
    fn conditional_attribute_parts(entry: &Meta) -> Option<(Meta, Vec<Meta>)> {
        if !entry.path().is_ident("cfg_attr") {
            return None;
        }
        let Meta::List(list) = entry else {
            return None;
        };
        let parsed = list
            .parse_args_with(syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated)
            .ok()?;
        let mut entries = parsed.into_iter();
        let condition = entries.next()?;
        Some((condition, entries.collect()))
    }

    /// Records an assertion, `todo!`, `unimplemented!` or `cfg!` that sits in test code.
    fn record_test_macro(&mut self, node: &syn::Macro) {
        if !self.in_test_code(&[]) {
            return;
        }
        let Some(segment) = node.path.segments.last() else {
            return;
        };
        let name = segment.ident.to_string();
        if name.starts_with("assert") || name.starts_with("debug_assert") {
            let signature = AssertionSignature::of(&name, node.tokens.clone());
            self.facts.assertions.push(signature);
        } else if name == "todo" || name == "unimplemented" {
            let site = self.site(&name);
            self.facts.disabled.push(site);
        } else if name == "cfg" {
            // `cfg!(..)` in test code is a gate on a statement or expression.
            let mut site = self.site(&node.tokens.to_string().replace(' ', ""));
            site.in_test_code = true;
            self.facts.gates.push(site);
        }
    }

    /// Records a call to a function or method called `name` when it is an `assert*` helper in
    /// test code, with the tokens of its `arguments`.
    fn record_assertion_call(&mut self, name: &str, arguments: TokenStream) {
        if name.starts_with("assert") && self.in_test_code(&[]) {
            let signature = AssertionSignature::of(name, arguments);
            self.facts.assertions.push(signature);
        }
    }

    /// Records the `should_panic` attribute of the test function `name`, with its expected text.
    fn record_should_panic(&mut self, name: &str, attributes: &[Attribute]) {
        if !self.in_test_code(attributes) {
            return;
        }
        for attribute in attributes {
            if attribute.path().is_ident("should_panic") {
                let text = attribute
                    .meta
                    .to_token_stream()
                    .to_string()
                    .replace(' ', "");
                let signature = format!(
                    "should_panic|{name}|{}",
                    AssertionSignature::single_line(&text)
                );
                self.facts.assertions.push(signature);
            }
        }
    }

    /// Records every `cfg` condition of `attributes`, also inside `cfg_attr` at any depth, when
    /// they sit on a test function, a test module, a test file or a statement or expression of
    /// test code (`gated`). `name` is the item they sit on; empty for a file.
    fn record_gates(&mut self, attributes: &[Attribute], gated: bool, name: &str) {
        if !gated {
            return;
        }
        for attribute in attributes {
            for condition in Self::gates_of(&attribute.meta) {
                let mut site = self.site(&condition);
                if !name.is_empty() {
                    site.owner = self.path_of(name);
                }
                site.in_test_code = true;
                self.facts.gates.push(site);
            }
        }
    }

    /// Records a constant or static declared in test code, as `<type> <value>`.
    fn record_test_constant(
        &mut self,
        attributes: &[Attribute],
        kind: &syn::Type,
        value: &syn::Expr,
    ) {
        if self.in_test_code(attributes) {
            let type_text = kind
                .to_token_stream()
                .to_string()
                .replace(' ', "")
                .replace("&'static", "&");
            let value_text = value.to_token_stream().to_string().replace(' ', "");
            let line = format!("{type_text} {value_text}");
            self.facts
                .test_constants
                .push(AssertionSignature::single_line(&line));
        }
    }

    /// Records `candidate` when it is an `allow(..)` or `expect(..)` list.
    fn record_suppression(&mut self, candidate: &Meta, inner: bool) {
        let Meta::List(list) = candidate else {
            return;
        };
        let expecting = list.path.is_ident("expect");
        if !(list.path.is_ident("allow") || expecting) {
            return;
        }
        let parsed = list
            .parse_args_with(syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated);
        let mut lints = Vec::new();
        if let Ok(entries) = parsed {
            for entry in entries {
                if let Meta::Path(path) = entry {
                    let names: Vec<String> = path
                        .segments
                        .iter()
                        .map(|segment| segment.ident.to_string())
                        .collect();
                    lints.push(names.join("::"));
                }
            }
        }
        self.facts.suppressions.push(Suppression {
            owner: self.owner(),
            lints,
            inner,
            expecting,
        });
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_block(&mut self, node: &'ast syn::Block) {
        self.block_depth += 1;
        visit::visit_block(self, node);
        self.block_depth -= 1;
    }

    fn visit_file(&mut self, node: &'ast syn::File) {
        self.record_gates(&node.attrs, self.file_is_test, "");
        visit::visit_file(self, node);
    }

    fn visit_attribute(&mut self, node: &'ast Attribute) {
        if node.path().is_ident("doc")
            && let Some(text) = Self::doc_text(node)
        {
            for line in text.split('\n') {
                self.facts.doc_lines.push(DocLine {
                    owner: self.owner(),
                    text: line.to_string(),
                });
            }
        }
        self.record_lints(node);
        self.record_disabled_attribute(node);
        // A `cfg` inside a function body sits on a statement or an expression of test code.
        if self.block_depth > 0 {
            let in_test_code = self.in_test_code(&[]);
            self.record_gates(std::slice::from_ref(node), in_test_code, "");
        }
        visit::visit_attribute(self, node);
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        let name = node.ident.to_string();
        let test_module = self.in_test_code(&node.attrs) || name == "tests" || name == "testkit";
        self.record_gates(&node.attrs, test_module, &name);
        self.declare(&name);
        if node.content.is_some() {
            self.facts.modules.push(self.path_of(&name));
        }
        self.enter(name, ScopeKind::Module, &node.attrs);
        visit::visit_item_mod(self, node);
        self.leave();
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.record_gates(
            &node.attrs,
            Self::has_test_attribute(&node.attrs),
            &node.sig.ident.to_string(),
        );
        self.record_function(
            &node.sig,
            &node.attrs,
            Some(&node.block),
            Self::is_public(&node.vis),
        );
        self.enter(node.sig.ident.to_string(), ScopeKind::Function, &node.attrs);
        visit::visit_item_fn(self, node);
        self.leave();
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.record_gates(
            &node.attrs,
            Self::has_test_attribute(&node.attrs),
            &node.sig.ident.to_string(),
        );
        self.record_function(
            &node.sig,
            &node.attrs,
            Some(&node.block),
            Self::is_public(&node.vis),
        );
        self.enter(node.sig.ident.to_string(), ScopeKind::Function, &node.attrs);
        visit::visit_impl_item_fn(self, node);
        self.leave();
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.record_function(&node.sig, &node.attrs, node.default.as_ref(), true);
        self.enter(node.sig.ident.to_string(), ScopeKind::Function, &node.attrs);
        visit::visit_trait_item_fn(self, node);
        self.leave();
    }

    fn visit_foreign_item_fn(&mut self, node: &'ast syn::ForeignItemFn) {
        self.record_function(&node.sig, &node.attrs, None, Self::is_public(&node.vis));
        self.enter(node.sig.ident.to_string(), ScopeKind::Function, &node.attrs);
        visit::visit_foreign_item_fn(self, node);
        self.leave();
    }

    fn visit_item_foreign_mod(&mut self, node: &'ast syn::ItemForeignMod) {
        let site = self.site("extern_block");
        self.facts.unsafe_sites.push(site);
        self.enter("extern".to_string(), ScopeKind::Foreign, &node.attrs);
        visit::visit_item_foreign_mod(self, node);
        self.leave();
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if node.unsafety.is_some() {
            let mut site = self.site("unsafe_impl");
            site.owner = self.path_of(&Self::type_name(&node.self_ty));
            self.facts.unsafe_sites.push(site);
        }
        let type_name = Self::type_name(&node.self_ty);
        let trait_name = node
            .trait_
            .as_ref()
            .and_then(|(_, path, _)| path.segments.last())
            .map(|segment| segment.ident.to_string());
        self.facts.impls.push(ImplFact {
            path: self.path_of(&type_name),
            type_name,
            trait_name,
        });
        let kind = if node.trait_.is_some() {
            ScopeKind::TraitImpl
        } else {
            ScopeKind::InherentImpl
        };
        self.enter(Self::type_name(&node.self_ty), kind, &node.attrs);
        visit::visit_item_impl(self, node);
        self.leave();
    }

    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        let name = node.ident.to_string();
        if node.unsafety.is_some() {
            let mut site = self.site("unsafe_trait");
            site.owner = self.path_of(&name);
            self.facts.unsafe_sites.push(site);
        }
        let declared = self.path_of(&name);
        self.facts.trait_declarations.push(declared);
        self.record_item(
            &name,
            ItemKind::Trait,
            &node.attrs,
            Self::is_public(&node.vis),
        );
        self.enter(name, ScopeKind::Trait, &node.attrs);
        visit::visit_item_trait(self, node);
        self.leave();
    }

    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        let name = node.ident.to_string();
        let declared = self.path_of(&name);
        self.facts.type_declarations.push(declared);
        self.record_item(
            &name,
            ItemKind::Struct,
            &node.attrs,
            Self::is_public(&node.vis),
        );
        self.enter(name, ScopeKind::Other, &node.attrs);
        if let Fields::Named(named) = &node.fields {
            for field in &named.named {
                if let Some(field_name) = &field.ident {
                    self.record_item(
                        &field_name.to_string(),
                        ItemKind::Field,
                        &field.attrs,
                        Self::is_public(&field.vis),
                    );
                }
            }
        }
        visit::visit_item_struct(self, node);
        self.leave();
    }

    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        let name = node.ident.to_string();
        let declared = self.path_of(&name);
        self.facts.type_declarations.push(declared);
        self.record_item(
            &name,
            ItemKind::Enum,
            &node.attrs,
            Self::is_public(&node.vis),
        );
        self.enter(name, ScopeKind::Other, &node.attrs);
        for variant in &node.variants {
            let variant_name = variant.ident.to_string();
            self.record_item(&variant_name, ItemKind::Variant, &variant.attrs, true);
            if let Fields::Named(named) = &variant.fields {
                self.enter(variant_name, ScopeKind::Other, &variant.attrs);
                for field in &named.named {
                    if let Some(field_name) = &field.ident {
                        self.record_item(
                            &field_name.to_string(),
                            ItemKind::Field,
                            &field.attrs,
                            true,
                        );
                    }
                }
                self.leave();
            }
        }
        visit::visit_item_enum(self, node);
        self.leave();
    }

    fn visit_item_union(&mut self, node: &'ast syn::ItemUnion) {
        let name = node.ident.to_string();
        let declared = self.path_of(&name);
        self.facts.type_declarations.push(declared);
        self.record_item(
            &name,
            ItemKind::Union,
            &node.attrs,
            Self::is_public(&node.vis),
        );
        self.enter(name, ScopeKind::Other, &node.attrs);
        visit::visit_item_union(self, node);
        self.leave();
    }

    fn visit_item_type(&mut self, node: &'ast syn::ItemType) {
        let name = node.ident.to_string();
        let declared = self.path_of(&name);
        self.facts.type_declarations.push(declared);
        self.record_item(
            &name,
            ItemKind::Alias,
            &node.attrs,
            Self::is_public(&node.vis),
        );
        self.enter(name, ScopeKind::Other, &node.attrs);
        visit::visit_item_type(self, node);
        self.leave();
    }

    fn visit_item_const(&mut self, node: &'ast syn::ItemConst) {
        self.record_test_constant(&node.attrs, &node.ty, &node.expr);
        let name = node.ident.to_string();
        self.record_item(
            &name,
            ItemKind::Constant,
            &node.attrs,
            Self::is_public(&node.vis),
        );
        self.enter(name, ScopeKind::Other, &node.attrs);
        visit::visit_item_const(self, node);
        self.leave();
    }

    fn visit_item_static(&mut self, node: &'ast syn::ItemStatic) {
        self.record_test_constant(&node.attrs, &node.ty, &node.expr);
        let name = node.ident.to_string();
        self.record_item(
            &name,
            ItemKind::Static,
            &node.attrs,
            Self::is_public(&node.vis),
        );
        self.enter(name, ScopeKind::Other, &node.attrs);
        visit::visit_item_static(self, node);
        self.leave();
    }

    fn visit_impl_item_const(&mut self, node: &'ast syn::ImplItemConst) {
        self.record_test_constant(&node.attrs, &node.ty, &node.expr);
        let name = node.ident.to_string();
        self.record_item(
            &name,
            ItemKind::Constant,
            &node.attrs,
            Self::is_public(&node.vis),
        );
        self.enter(name, ScopeKind::Other, &node.attrs);
        visit::visit_impl_item_const(self, node);
        self.leave();
    }

    fn visit_impl_item_type(&mut self, node: &'ast syn::ImplItemType) {
        let name = node.ident.to_string();
        self.record_item(
            &name,
            ItemKind::Alias,
            &node.attrs,
            Self::is_public(&node.vis),
        );
        self.enter(name, ScopeKind::Other, &node.attrs);
        visit::visit_impl_item_type(self, node);
        self.leave();
    }

    fn visit_trait_item_const(&mut self, node: &'ast syn::TraitItemConst) {
        if let Some((_, value)) = &node.default {
            self.record_test_constant(&node.attrs, &node.ty, value);
        }
        let name = node.ident.to_string();
        self.record_item(&name, ItemKind::Constant, &node.attrs, true);
        self.enter(name, ScopeKind::Other, &node.attrs);
        visit::visit_trait_item_const(self, node);
        self.leave();
    }

    fn visit_trait_item_type(&mut self, node: &'ast syn::TraitItemType) {
        let name = node.ident.to_string();
        self.record_item(&name, ItemKind::Alias, &node.attrs, true);
        self.enter(name, ScopeKind::Other, &node.attrs);
        visit::visit_trait_item_type(self, node);
        self.leave();
    }

    fn visit_item_macro(&mut self, node: &'ast syn::ItemMacro) {
        if node.mac.path.is_ident("macro_rules")
            && let Some(macro_name) = &node.ident
        {
            self.facts
                .macro_definitions
                .push(self.path_of(&macro_name.to_string()));
        }
        visit::visit_item_macro(self, node);
    }

    fn visit_expr_unsafe(&mut self, node: &'ast syn::ExprUnsafe) {
        let site = self.site("unsafe_block");
        self.facts.unsafe_sites.push(site);
        visit::visit_expr_unsafe(self, node);
    }

    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        if let syn::Expr::Path(path) = &*node.func
            && let Some(segment) = path.path.segments.last()
        {
            let arguments = node.args.to_token_stream();
            self.record_assertion_call(&segment.ident.to_string(), arguments);
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        let method = node.method.to_string();
        self.record_assertion_call(&method, node.args.to_token_stream());
        if method == "unwrap" || method == "expect" {
            let site = self.site(&method);
            self.facts.panics.push(site);
        }
        visit::visit_expr_method_call(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        if node.path.is_ident("panic") {
            let site = self.site("panic");
            self.facts.panics.push(site);
        }
        self.record_test_macro(node);
        // The arguments of `format!`-like macros are expressions the walk would otherwise skip.
        let parsed = node.parse_body_with(
            syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated,
        );
        if let Ok(arguments) = parsed {
            for argument in &arguments {
                self.visit_expr(argument);
            }
        }
        visit::visit_macro(self, node);
    }

    fn visit_pat_ident(&mut self, node: &'ast syn::PatIdent) {
        let name = node.ident.to_string();
        // A capitalised identifier in a pattern is a unit struct, variant or constant, not a binding.
        if !name.starts_with(char::is_uppercase) {
            self.declare(&name);
        }
        visit::visit_pat_ident(self, node);
    }
}
