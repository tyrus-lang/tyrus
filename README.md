# Tyrus

**TypeScript syntax. Rust semantics.**

![Tyrus](docs/public/tyrus-1200x630-compress.png)

Tyrus is a native programming language with concise syntax and ownership and borrowing checks.

## Getting Started

Install Tyrus on macOS, Linux, or WSL:

```sh
curl -fsSL https://tyruslang.org/install.sh | sh
```

On Windows, run this in PowerShell:

```powershell
irm https://tyruslang.org/install.ps1 | iex
```

Create a project with the interactive CLI:

```sh
tyrus new
```

The CLI asks for the project name and target, then scaffolds the project from your answers.

Build artifacts go to `target/debug/` by default and `target/release/` with `tyrus build --release`. `tyrus dev` uses `target/debug/`.

The tag-triggered native release workflow is configured for Linux x86_64, macOS Apple Silicon, and Windows x86_64. It packages the CLI, native runtime, and matching LLVM tools after each platform's build and smoke checks pass.

Visit the [LSP editor support guide](https://tyruslang.org/docs/tooling/lsp) to choose support for VS Code, Neovim, Zed, IntelliJ, or Kate.

## Documentation

- [https://tyruslang.org](https://tyruslang.org)

## Native APIs

The `tyrus:fs` module provides cross-platform filesystem operations. Recoverable failures return `Result<T, FsError>`; `atomicWrite` replaces an existing file atomically on Linux, macOS, and Windows, `stat` reports `ERR_FS_INVALID_PATH` or `ERR_FS_STAT_FAILED` instead of returning zeroed metadata, and `readlink` reports `ERR_FS_READLINK_FAILED` instead of disguising an error as an empty path. The `tyrus:os` module's `clipboardRead` returns `Result<string?, OsError>` so an empty clipboard stays distinct from an unavailable service or read failure, and `revealInFolder` returns `Result<void, OsError>` when the system cannot open a file manager for a path. See the [filesystem API reference](https://tyruslang.org/docs/modules/fs/) and the [operating system API reference](https://tyruslang.org/docs/modules/os/).

## Playground

- [https://playground.tyruslang.org](https://playground.tyruslang.org)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

## License

See [LICENSE](LICENSE) for the license terms.
