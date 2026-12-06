# Rust practices: clean, organised, readable code

These rules bind every change in this repository, whoever writes it, human or agent.
`AGENTS.md` and `CLAUDE.md` point here.

## The 7 base rules

1. One look at the code tells you what it does.
2. One look at a crate's module and file tree tells you exactly where to find each thing. The
   module tree is logical, hierarchical and easy to read.
3. Each crate has one specific purpose in the overall flow, or supports several other crates.
   No crate holds code whose responsibility belongs to another.
4. No loose functions in modules: every function has an owner.
5. Good object-oriented practice: each object has a single purpose, and its name says very well
   what it does, without abbreviations.
6. Too much abstraction and god methods make code dirty.
7. Well-placed abstractions simplify and support the logic. The path of the data is always
   evident.

## Code rules (mandatory)

- **No free functions, not even in tests.** Every function is a method of a type or trait that
  owns it. The owner is the type that holds the data the function reads or writes. Exceptions
  only where the language requires them: `main`, `#[test]`, `extern "C"` exports. Each exception
  is listed, with its reason.
- **Names say what things do.** Whole words, no abbreviations, object-oriented names.
  - Established domain acronyms go in an explicit glossary ([glossary.md](glossary.md)), and only
    those are allowed. The `names` guard checks every declared identifier against it.
  - A type has one purpose. If it has two, split it.
  - Files are named by their role in the system. No `utils.rs`, `helpers.rs`, `misc.rs` or
    `common.rs`, except in test support.
- **Small methods, flat control flow, no god methods.** A huge method that handles many cases
  becomes one method per family of cases, for example one per precedence level in a parser.
- **Abstraction must pay for itself.** A trait, generic or wrapper with a single implementer that
  simplifies nothing is removed. Repeated logic gets an owning type.
- **Many arguments become a parameter object.** Never `#[allow(clippy::too_many_arguments)]`.
- **No lint suppression to hide a design problem.**
  - No file-scope `#![allow]`, and no `#[allow]` to hide a problem.
  - Only where there is no other way: `#[expect(lint, reason = "…")]` at item scope, with the
    reason saying why no design avoids it. Each one is listed in a guard.
- **No macros** (`macro_rules!`, proc-macro codegen). Use data tables and methods.
- **No `unwrap`/`expect` on paths that receive user input.**
- **Fail loudly.** What is not supported yet is refused by name and with an error code. Never a
  silent `0.0`, a no-op or a fallback.
- **Isolate `unsafe`.** `unsafe` is confined to a few named files (FFI, thunks), never scattered.

## Structure and the path of the data

- Each crate's `lib.rs` opens with a doc comment (`//!`) that states:
  - the crate's purpose in the overall flow, or which crates it supports;
  - the module map, so reading `lib.rs` is enough to find any object;
  - the path of the data through the crate: input type → stages → output type.
- The crate's entry point calls those stages in that order, so the code reads in the order of
  the flow.
- An `ARCHITECTURE.md` shows the whole path of the data across crates, with the owning type of
  each stage. Tests check that every type it names exists and that the entry points it lists call
  their stages in its order.
- The dependency arrows between crates are part of the design, and a test encodes them. Leaf
  crates depend on nothing internal, and breaking an arrow is a regression.
- An `impl` lives with its type: in the file that declares the type, or below the directory that
  file opens.

## Comments

- **Every item has a doc comment (`///`), public or private.** This covers struct, enum, trait,
  type alias, method and function.
  - The comment says what the item is for. On a method it also says what it returns or changes.
  - Fields and variants whose meaning is not evident from their name and type also get a doc
    comment.
- `#![deny(missing_docs)]` in every crate. A guard catches private items without docs.
- A block whose reason is not obvious gets a comment saying **why**: an ordering constraint, the
  spec rule it implements, a numeric guard, a workaround. Cite the rule or decision when there is
  one.
- Comments say what and why, and never restate the code line by line.
- Refactored and a comment is now stale? The same commit fixes the comment.
- Never guess in a doc comment. If reading the item and its callers does not tell you what it is
  for, write only what is certain and report it.
- No ```` ``` ```` blocks inside `///`, because they become doctests. Use ```` ```text ```` or
  inline `code`.

## Lean tests

- Each test target lives in the crate it exercises and opens with a `//!` header stating its
  scope.
- Many small targets covering the same concern become a few targets, because each target is one
  link step less.
- Two tests proving the same rule: the stronger one stays. A test that pins obsolete behaviour is
  removed, or rewritten for the current rule.
- Duplicated test helpers exist once, as methods of owning types in a test fixtures crate
  (`*-fixtures`). No free functions.
- Never weaken an assertion to make a test pass. Re-pins are exact.
- Forbidden in test code: disabled code, `#[ignore]` and dead identifiers.
- Measure the suite before and after: number of targets, number of tests and test run time, both
  measured the same way on an idle machine.

## How to apply them: refactoring without changing behaviour

- **Guards first, as ratchets.** Guards are tests that scan the source: free functions, names
  against the glossary, method length, missing docs, `utils` modules.
  - Each guard starts with an allowance file per crate that lists today's violations.
  - It fails on a new violation that is not listed, and also on a listed line that no longer
    exists.
  - Each refactoring batch closes findings by deleting lines. At the end only the permanent
    exceptions remain, each with a reason, and the `closed::*` tests fail on a line without one.
  - The guards run with `cargo test -p code-rules` and in CI. Names come from `docs/glossary.md`
    and `crates/code-rules/vocabulary.txt`.
- **Every commit keeps the whole suite green.** Goldens and reference outputs stay byte-identical,
  and no numeric tolerance changes.
- **Renamed a public item?** Docs, examples and tests follow in the same commit.
- **Found a defect during the refactor?** Record it with an owner and do not fix it there, unless
  the fix is the refactor itself.
- **One atomic commit per task.**
