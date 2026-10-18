# Contributing to Tyrus

## Architecture and project layout

The compiler pipeline processes source through lexing, parsing, semantic analysis, ownership checking, LLVM IR generation, runtime linkage, and native binary generation. The CLI and Language Server share `tyrus-core` semantic analysis; editor clients use `tyrus lsp` and must not duplicate language rules.

- `crates/tyrus-core`: lexer, parser, AST, semantic analysis, module loading, and borrow checking.
- `crates/tyrus-codegen`: LLVM IR generation and native code linkage.
- `crates/tyrus-runtime`: native runtime linked into generated binaries.
- `crates/tyrus-lsp`: Language Server implementation.
- `src`: CLI and component integration.
- `editors`: editor clients and generated syntax assets.

After changing the runtime, rebuild its canonical static library before validating generated native programs. Editor-specific syntax assets are generated from the compiler's keyword definitions; editor clients should consume shared semantics from the Language Server.

## Public compiler diagnostic codes

Public compiler diagnostics use a unique `E####` code and are registered in `crates/tyrus-core/src/diagnostics/codes.rs`.

- Add the code, concise English title, category, and documentation anchor to the canonical registry before emitting it.
- Do not reuse or change the meaning of an existing code. Mark retired codes as `Deprecated` in the registry instead.
- Keep context-dependent messages, labels, ranges, `help:`, and Quick Fixes at the diagnostic emission site.
- Use `tyrus explain <code>` to verify the public terminal reference.
- Regenerate the documentation table with `cargo run -p xtask` and verify it with `cargo run -p xtask -- --check`.

Lint rules use their rule name and remain registered in `crates/tyrus-lint/src/config.rs`. Runtime and native-module errors use their own public `ERR_<MODULE>_<REASON>` contracts. Do not assign either category an `E####` code unless it becomes a compiler language diagnostic.
