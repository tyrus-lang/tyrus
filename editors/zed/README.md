# rsts for Zed

Zed extension that connects the editor to the `rsts lsp` language server, so diagnostics, completion, hover, go to definition, find references, rename, signature help, and semantic-token highlighting all come from the rsts compiler.

## Status

This is a **scaffold**: it wires the language server and references the Tree-sitter grammar, but is not built or tested in this repository's CI, because a Zed extension is a separate WebAssembly crate (`zed_extension_api`, target `wasm32`) built by Zed's dev-extension flow.

- `extension.toml`, `languages/rsts/config.toml`, `Cargo.toml`, and `src/lib.rs` follow Zed's documented extension pattern to register the `rsts lsp` language server.
- Syntax highlighting uses `tree-sitter-rsts` (in `editors/tree-sitter-rsts`, validated against the whole example corpus), plus the LSP semantic tokens for parameters and reserved-for-future keywords.
- **Before publishing:** set `commit` under `[grammars.rsts]` in `extension.toml` to the repository SHA that contains `editors/tree-sitter-rsts`.

## Install as a dev extension

1. Build the `rsts` compiler (`./scripts/rsts`) and make sure `rsts` is on your `PATH`.
2. In Zed: `zed: install dev extension` and select this `editors/zed` directory.
