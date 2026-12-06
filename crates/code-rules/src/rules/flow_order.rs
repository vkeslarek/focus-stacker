//! The entry chains of `ARCHITECTURE.md`: each entry calls its stages in the order written there.

use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprMethodCall, ImplItemFn, ItemImpl, Type};

use super::architecture_document::ArchitectureDocument;
use crate::workspace::Workspace;

/// The check that an entry method calls its stages in flow order.
pub struct FlowOrder;

impl FlowOrder {
    /// Fails with every problem of every entry chain of the real `ARCHITECTURE.md`.
    pub fn check(workspace: &Workspace) -> Result<(), String> {
        let text = ArchitectureDocument::read(workspace)?;
        let rows = ArchitectureDocument::table(&text, ArchitectureDocument::CHAINS);
        if rows.is_empty() {
            return Err(format!(
                "{} has no entry chain table",
                ArchitectureDocument::FILE
            ));
        }
        let mut problems = Vec::new();
        for row in rows {
            let [entry, crate_name, file, calls] = &row[..] else {
                problems.push(format!(
                    "an entry chain row does not have four columns: {row:?}"
                ));
                continue;
            };
            let path = workspace.crate_named(crate_name).root().join(file);
            let Ok(source) = std::fs::read_to_string(&path) else {
                problems.push(format!("{entry}: cannot read {}", path.display()));
                continue;
            };
            let calls: Vec<String> = calls
                .split(',')
                .map(|call| call.trim().to_string())
                .collect();
            problems.extend(Self::problems(&source, entry, &calls));
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("\n"))
        }
    }

    /// Every problem of the chain `calls` of `entry` (`Type::method`) in `source`: the entry is
    /// missing, a stage is never called, or a stage is called before one the flow lists first.
    pub fn problems(source: &str, entry: &str, calls: &[String]) -> Vec<String> {
        let tree = match syn::parse_file(source) {
            Ok(tree) => tree,
            Err(error) => return vec![format!("{entry}: the file does not parse: {error}")],
        };
        let (owner, method) = entry.rsplit_once("::").unwrap_or(("", entry));
        let mut finder = EntryFinder {
            owner,
            method,
            current: None,
            found: None,
        };
        finder.visit_file(&tree);
        let Some(sequence) = finder.found else {
            return vec![format!("{entry}: no such method in the file")];
        };
        let mut problems = Vec::new();
        let mut position = 0;
        let mut previous = "";
        for call in calls {
            match sequence[position..].iter().position(|name| name == call) {
                Some(offset) => {
                    position += offset + 1;
                    previous = call;
                }
                None if sequence.contains(call) => problems.push(format!(
                    "{entry}: `{call}` is called before `{previous}`, but the flow lists it after"
                )),
                None => problems.push(format!("{entry}: `{call}` is never called in its body")),
            }
        }
        problems
    }
}

/// Finds the body of one method and records the calls in it, in the order they run.
struct EntryFinder<'a> {
    owner: &'a str,
    method: &'a str,
    current: Option<String>,
    found: Option<Vec<String>>,
}

impl<'ast> Visit<'ast> for EntryFinder<'_> {
    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        if let Type::Path(path) = &*node.self_ty {
            self.current = path.path.segments.last().map(|part| part.ident.to_string());
        }
        visit::visit_item_impl(self, node);
        self.current = None;
    }

    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) {
        if self.current.as_deref() == Some(self.owner) && node.sig.ident == self.method {
            let mut calls = CallOrder(Vec::new());
            calls.visit_block(&node.block);
            self.found = Some(calls.0);
        }
    }
}

/// The names of the calls in a body, an argument's calls before the call that takes it and a
/// receiver's before the method called on it, which is the order they run in.
struct CallOrder(Vec<String>);

impl<'ast> Visit<'ast> for CallOrder {
    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        visit::visit_expr_method_call(self, node);
        self.0.push(node.method.to_string());
    }

    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        visit::visit_expr_call(self, node);
        if let Expr::Path(path) = &*node.func
            && let Some(last) = path.path.segments.last()
        {
            self.0.push(last.ident.to_string());
        }
    }
}
