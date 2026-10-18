# Tyrus

**TypeScript syntax. Rust semantics.**

Tyrus is a native programming language with TypeScript-inspired syntax, ownership and borrowing checks, and LLVM code generation.

## Getting Started

Download a release from [GitHub Releases](https://github.com/titenq/tyrus/releases) or build Tyrus from source. Building requires Rust and LLVM 22 with Clang.

```sh
cargo build --release
```

The compiler is created at `target/release/tyrus`. Create and run a starter project with:

```sh
target/release/tyrus new hello
cd hello
../target/release/tyrus run
```

Install [Tyrus Language Support for VS Code](https://marketplace.visualstudio.com/items?itemName=tyrus.tyrus-language-support) for editor support.

## Learn More

- [Documentation](https://tyruslang.org/)
- [Examples](https://github.com/titenq/hello-tyrus)
- [Source code](https://github.com/titenq/tyrus)
- [Report an issue](https://github.com/titenq/tyrus/issues)
