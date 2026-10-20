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

## Development toolchain

The reference toolchain is Rust 1.99.1 with LLVM 23.1.1. The LLVM version used by `rustc -vV` must match the LLVM used by Inkwell and `llvm-sys`, because the compiler and runtime rely on cross-language LTO. Install the matching LLVM release from the [official LLVM 23.1.1 release page](https://github.com/llvm/llvm-project/releases#release-llvmorg-23.1.1), then copy `.cargo/config.toml.example` to `.cargo/config.toml` and set `LLVM_SYS_231_PREFIX` to the LLVM installation directory. Do not commit `.cargo/config.toml`.

The validation scripts require Bash and a Linux development toolchain. Windows contributors can run them inside WSL 2 with the required Rust, LLVM, Node.js, and editor tools installed in the Linux distribution. Keep the checkout in the WSL Linux filesystem, such as `/home/<user>/src/tyrus`, rather than under `/mnt/c`; see Microsoft's [WSL development environment guidance](https://learn.microsoft.com/windows/wsl/setup/environment) for setup and filesystem recommendations. These scripts are not directly runnable in PowerShell or Command Prompt.

## Validation before a pull request

Before opening a pull request, run all four project validation and update scripts from the repository root, in this order:

```sh
./scripts/tyrus
./scripts/sanitizers
./scripts/wasm
./scripts/editors
```

These scripts build and install the local compiler and runtime, run the sanitizer suite, rebuild the WebAssembly runtime, and regenerate or validate editor integrations. `scripts/sanitizers` requires the Rust nightly toolchain and its `rust-src` component; the other scripts require the project toolchain and their documented platform tools. Review the output and resolve failures before submitting the pull request.

## Pull requests

Open a pull request against the `main` branch after the required validation passes. Describe the user-visible change, summarize the implementation, list the validation commands and their results, and link any related issue. Keep each pull request focused so reviewers can understand and verify it independently.

## Public compiler diagnostic codes

Public compiler diagnostics use a unique `E####` code and are registered in `crates/tyrus-core/src/diagnostics/codes.rs`.

- Add the code, concise English title, category, and documentation anchor to the canonical registry before emitting it.
- Do not reuse or change the meaning of an existing code. Mark retired codes as `Deprecated` in the registry instead.
- Keep context-dependent messages, labels, ranges, `help:`, and Quick Fixes at the diagnostic emission site.
- Use `tyrus explain <code>` to verify the public terminal reference.
- Regenerate the documentation table with `cargo run -p xtask` and verify it with `cargo run -p xtask -- --check`.

Lint rules use their rule name and remain registered in `crates/tyrus-lint/src/config.rs`. Runtime and native-module errors use their own public `ERR_<MODULE>_<REASON>` contracts. Do not assign either category an `E####` code unless it becomes a compiler language diagnostic.
