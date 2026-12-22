# Agent guide

This repository is a Cargo workspace with three members:

- `x2bib/` — the core library. Turns a source (crates.io, PyPI, Julia, DOI, ISBN, archive.org)
  into one or more BibLaTeX entries.
- `x2bib-cli/` — a thin CLI wrapper exposing each source as a subcommand (`x2bib` binary).
- `x2bib-app/` — the Dioxus/WASM web app.

## Keep the search tree in sync

The core of the library is a **tree**: an initial `x2bib::Query` resolves a primary entry and may
point at further areas to scan (a source repository → citation files → a DOI). This tree is
traversed lazily and exposed as a `futures::Stream` via `x2bib::search`. It is visualized as a
Mermaid diagram under the **"Search tree"** section of [`README.md`](./README.md).

**That diagram is documentation of real behavior, not decoration.** Whenever you make a
substantial change that could alter the shape of the tree, update the diagram in `README.md` in
the same change. Changes that impact the tree include, but are not limited to:

- adding, removing or renaming a `Query` variant or a `BibLaTeX` variant (`x2bib/src/search.rs`,
  `x2bib/src/types.rs`);
- changing which sources discover a source repository, or what gets scanned there
  (`x2bib/src/githost.rs`, `x2bib/src/search.rs`);
- adding a new citation-file type or a new downstream expansion (e.g. resolving another identifier
  from a scanned file);
- adding support for a new git host.

When in doubt, re-read `x2bib/src/search.rs` and make the diagram match the code.

## Keep the webapp's source table in sync

`x2bib-app` lists every dropdown entry (`Source::ALL` in `x2bib-app/src/components/source.rs`)
in a table on the home page, one row per source. Whenever you add, remove or rename a `Source`
variant, add a matching row by filling in `Source::description()` — no other change is needed,
since the table is built by iterating over `Source::ALL`.

## Conventions

- Every source/host is treated as an equal variant of an enum — add a variant and fill in the
  match arms rather than special-casing.
- Run `cargo build` and `cargo test -p x2bib` before committing; keep every commit building.
- Match the surrounding style: `#![deny(missing_docs)]` is set on the library, so document new
  public items.
