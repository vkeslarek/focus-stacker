# CLAUDE.md

@AGENTS.md

The project guide is `AGENTS.md` (imported above), and the code rules are in
@docs/rust-practices.md. Both bind every change.

## For Claude Code in particular

- **Keep the machine light.** The maintainer's desktop has 7.8 GB of RAM. Run one heavy job at a
  time (builds, test suites, package scripts), with `CARGO_BUILD_JOBS=1`. Prefer one task's own
  test target to the whole suite, and run the full suite once per batch of work.
- **Run the guards after every change.** `cargo test -p code-rules -- --test-threads=1` is light
  and checks the code rules, the crate headers and `ARCHITECTURE.md`. An allowance file only
  shrinks; a new violation is fixed in the code.
- **No real-image tests** (`--features real-data`, `--all-features`) unless the maintainer asks.
  Never touch `image_tests/`.
- **Commit locally only.** Push, merge or release only when the maintainer asks for that action.
- Feature work is planned with the `tlc-spec-driven` skill. Specs live in `.specs/features/`,
  which is local and git-ignored.
