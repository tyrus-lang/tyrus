# rsts for Zed

Zed extension that connects the editor to the `rsts lsp` language server, so diagnostics, completion, hover, go to definition, find references, rename, signature help, and semantic-token highlighting all come from the rsts compiler.

## Status

This is a **scaffold, not yet a published extension**. It is intentionally not built or tested in this repository's CI because a Zed extension is a separate WebAssembly crate (`zed_extension_api`, target `wasm32`) built by Zed's dev-extension flow.

- Provided: `extension.toml`, `languages/rsts/config.toml`, `Cargo.toml`, and `src/lib.rs`, following Zed's documented extension pattern to register the language server.
- **Missing for full highlighting:** Zed colors syntax through Tree-sitter, and there is no `tree-sitter-rsts` grammar yet. Until one exists, Zed highlighting is limited to the LSP semantic tokens the server emits (parameters and reserved-for-future keywords). Authoring `tree-sitter-rsts` is tracked as future work — see `__roadmap__/editors-plan.md`.

## Install as a dev extension

1. Build the `rsts` compiler (`./scripts/rsts`) and make sure `rsts` is on your `PATH`.
2. In Zed: `zed: install dev extension` and select this `editors/zed` directory.

Once the tree-sitter grammar lands, add `grammar = "rsts"` to `languages/rsts/config.toml` and a `[grammars.rsts]` entry to `extension.toml`.
