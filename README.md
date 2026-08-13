# Tyrus

**TypeScript syntax. Rust semantics.**

Tyrus is a compiled, systems programming language that combines familiar TypeScript syntax with Rust-inspired ownership and borrowing analysis, compiled to native binaries via LLVM.

---

## Motivation

TypeScript developers are productive with its expressive type system and familiar syntax, but TypeScript compiles to JavaScript, which runs on a garbage-collected runtime and is unsuitable for systems programming, embedded targets, or performance-critical applications.

Rust solves those problems with ownership and borrowing, but has a steep learning curve for developers coming from the JS/TS ecosystem.

Tyrus bridges the two worlds: write code that looks like TypeScript, get binaries that behave like Rust.

---

## Philosophy

| Principle | Detail |
|-----------|--------|
| **No tracing garbage collector** | Generated programs use native stack storage, explicit runtime allocation and compiler-inserted cleanup; complete deterministic destruction and freedom from memory leaks are not yet guaranteed |
| **No `undefined`** | Variables must be initialized before use — the compiler rejects uninitialized reads |
| **No `null` literal** | Nullable values are expressed as `T?`; absence comes from optional fields, optional parameters, and external boundaries |
| **Move by default** | Non-Copy types are moved on assignment; the original variable becomes invalid |
| **Copy for primitives** | `i32`, `i64`, `f32`, `f64`, `boolean` are implicitly copied — no move semantics |
| **Strict equality** | Uses `===` and `!==` (no implicit coercion) |
| **Type inference for initializers** | A variable's type is inferred from its initializer (`const n = 42` is `i32`); an explicit annotation is required only when there is no initializer (`let x: i32;`) or the type cannot be inferred |

---

## Development Setup

The commands below are for contributors building the compiler from source. A supported end-user installer that installs the compiler and its system dependencies is planned for v0.1.0.

### Prerequisites

- Rust toolchain (`cargo`) — https://rustup.rs
- LLVM 17 with clang

```bash
# Ubuntu / Linux Mint / Debian
sudo apt install llvm-17 llvm-17-dev clang-17 libclang-17-dev
```

The build links against LLVM 17 through `llvm-sys`. If LLVM 17 is not on the default path, set `LLVM_SYS_170_PREFIX` to your installation prefix (for example `/usr/lib/llvm-17`), either as an environment variable or in a local `.cargo/config.toml` (copy `.cargo/config.toml.example` as a starting point).

### Build from Source

```bash
git clone https://github.com/titenq/tyrus
cd tyrus
cargo build --release
sudo cp target/release/tyrus /usr/local/bin/tyrus
```

### Update the local compiler

After changing the compiler source, run the update script from any directory:

```bash
/path/to/tyrus/scripts/tyrus
```

From the repository root, the shorter form is:

```bash
./scripts/tyrus
```

The script runs the test suite, builds the release binary, and installs it at `${CARGO_HOME:-$HOME/.cargo}/bin/tyrus`.

To install in another directory, set `TYRUS_INSTALL_DIR`:

```bash
TYRUS_INSTALL_DIR=/path/to/bin ./scripts/tyrus
```

---

## Compiler Pipeline

The tyrus compiler is organized as a pipeline of stages. Each stage transforms or analyzes the program before passing it to the next. The repository is a Cargo workspace where each major stage lives in its own crate:

```text
tyrus/
├── crates/
│   ├── tyrus-core/       # lexer, parser, type checker, borrow checker, analysis
│   ├── tyrus-codegen/    # LLVM IR code generation
│   ├── tyrus-fmt/        # pretty-printer / formatter
│   ├── tyrus-lsp/        # editor-independent Language Server
│   └── tyrus-runtime/    # native runtime backed by the Rust ecosystem
├── editors/
│   └── vscode/          # TypeScript LSP client and TextMate grammar
├── src/main.rs          # tyrus CLI (build, run, fmt, lsp, new, info)
└── Cargo.toml
```

```text
source.tyr
    │
    ▼
 Lexer ──────────────────── tokens: Vec<Token>
    │
    ▼
 Parser ─────────────────── AST: Program { items, imports }
    │
    ▼
 Type Checker ───────────── typed AST + diagnostics (error codes E0308, E0425, …)
    │
    ▼
 Borrow Checker ─────────── errors or pass
    │
    ▼
 Codegen ────────────────── LLVM IR (.ll)
    │
    ▼
clang-17 ───────────────── native binary (./target/<name>)
```

---

## Documentation Site

The documentation site lives in `docs/` and is built with VitePress from the repository root.

```bash
npm run docs:dev
npm run docs:build
npm run docs:build:versions
npm run docs:preview
```

`docs:dev` starts the local documentation server, `docs:build` creates the static production build, `docs:build:versions` builds the current documentation and any configured archived releases, and `docs:preview` serves the built output locally. Version metadata lives in `docs/.vitepress/versions.ts`.

Documentation release flow:

- Update the current docs in `docs/`.
- Create the release tag after the docs for that release are final.
- When a newer release becomes the default documentation, add the previous release to `previousDocsVersions` in `docs/.vitepress/versions.ts`.
- Run `npm run docs:build:versions` to build the current docs at `/` and archived releases under `/<tag>/`.
- Publish `docs/.vitepress/dist` as the static site output.

The documentation maintenance checklist and review policy live in `docs/tooling/documentation.md`.

---

### Stage-by-stage breakdown

#### 1. Lexer (Lexical Analyzer)

**File:** `crates/tyrus-core/src/lexer.rs`

**Acronym:** *Lexical Analyzer* — breaks source text into **tokens**, the smallest meaningful units (keywords, identifiers, literals, operators).

The lexer scans the source string character by character and emits a flat list of typed tokens. Every keyword (`const`, `let`, `if`, `return`, `interface`, `enum`, `readonly`, `unknown`, `never`, …), literal (`42`, `"hello"`, `3.14`, `` `template` ``), operator (`+`, `===`, `??`, `&`, `|`, …), and symbol (`{`, `(`, `;`, …) is converted to a token. Whitespace and comments are discarded.

**Output:** `Vec<Token>` — e.g. `[Const, Ident("x"), Colon, TyI32, Eq, IntLit(42), Semicolon]`

---

#### 2. Parser (Syntactic Analyzer)

**File:** `crates/tyrus-core/src/parser.rs`

**Acronym:** *Parser* — consumes tokens and builds an **AST** (Abstract Syntax Tree).

A hand-written recursive-descent parser that follows the grammar of the language. It recognizes TypeScript-compatible syntax for interfaces, enums, functions, variables, control flow (`if`, `while`, `for`, `do...while`, `switch`, `match`), operators with correct precedence, destructuring, spread, and generics.

**Output:** `Program` (the root AST node), containing items such as `Item::FnDecl`, `Item::InterfaceDecl`, `Item::EnumDecl`, `Item::TypeAlias`, `Item::Stmt`, and `Item::Import`.

---

#### 3. AST (Abstract Syntax Tree)

**File:** `crates/tyrus-core/src/ast.rs`

**Acronym:** *Abstract Syntax Tree* — a tree data structure that represents the program's syntactic structure, omitting superficial details like parentheses, semicolons, and whitespace.

The AST is the central data structure of the compiler. Every downstream stage (type checker, borrow checker, codegen, formatter, LSP) walks or transforms it. Key nodes include `Expr` (expressions), `Stmt` (statements), `Item` (top-level declarations), `Type` (type annotations), and `Program` (root).

**Output:** The AST is consumed by the type checker and borrow checker; it is also the input for the formatter and the LSP analysis.

---

#### 4. Type Checker (Semantic Analyzer)

**File:** `crates/tyrus-core/src/type_checker.rs`

The type checker walks the AST and performs semantic analysis:

- **Scope resolution** — maps every identifier to its declaration, handles lexical shadowing and module imports
- **Type inference** — infers the type of every expression (literals, operators, function calls, field access, array indexing)
- **Type validation** — checks assignability, operator compatibility, function argument types, return types, and exhaustive return paths
- **Generic monomorphization** — substitutes concrete types for generic parameters and validates `extends` constraints
- **Structural typing** — checks object literals against interface declarations field by field, including optional properties, excess-property checks, and immutable object updates

All diagnostics carry stable error codes (e.g. `E0308` for type mismatch, `E0425` for unknown identifier) and precise source ranges. Imported signatures are resolved across module boundaries before code generation.

**Output:** A fully typed AST — every expression node is annotated with its inferred type. Diagnostics are collected in a `Vec<CheckDiagnostic>`.

---

#### 5. Borrow Checker

**File:** `crates/tyrus-core/src/borrow_checker.rs`

Walks the AST and enforces Rust-style ownership and borrowing rules at compile time:

- Each value has exactly **one owner** at any point in the program
- **Moved values** cannot be used again (the compiler tracks liveness)
- `const` variables cannot be reassigned or mutably borrowed
- You may have **N immutable borrows** (`&T`) **OR** **one mutable borrow** (`&mut T`) — never both simultaneously
- Variables of type `T?` must be handled before use with `??`, optional chaining, or an explicit unwrap
- The borrow checker validates function arguments, assignments, return values, and closure captures

##### Closure capture semantics

Closures use TypeScript arrow-function syntax with no explicit capture annotations. The compiler infers the correct capture strategy from the usage context:

| Context | Strategy | Outer binding after |
|---------|----------|---------------------|
| Stored in a variable, returned from a function (**escaping**) | Non-Copy captures are **moved** into a heap-allocated environment (`malloc`) | Invalidated — use-after-capture is a compile error |
| Direct argument to a synchronous array method — `map`, `filter`, `forEach`, `reduce`, … (**non-escaping**) | All captures are **borrowed** via a stack-allocated environment (no `malloc`) | Remains valid — capture does not transfer ownership |
| Copy types (`i32`, `f64`, `boolean`, …) in either context | Copied by value into the environment | Always valid |

```typescript
const label: string = "hello";

// Escaping: label is moved into the closure's heap environment.
const f: () => void = (): void => { console.log(label); };
// console.log(label);  // compile error: use of moved value: `label`

const prefix: string = "item";
const numbers: i32[] = [1, 2, 3];

// Non-escaping: prefix is borrowed by stack pointer — not moved.
numbers.forEach((n: i32): void => { console.log(prefix); });
console.log(prefix);  // OK: prefix was borrowed, not moved
```

**Output:** Either the AST passes (program is safe to compile) or the borrow checker emits diagnostics with stable error codes.

---

#### 6. Code Generator (Codegen)

**File:** `crates/tyrus-codegen/src/lib.rs`

**Acronym:** *Code Generator* — translates the typed AST into **LLVM IR** (Low Level Virtual Machine Intermediate Representation).

Built on safe Rust bindings to LLVM, the codegen:

- Emits LLVM functions, structs, globals, and basic blocks
- Generates native arithmetic, bitwise, comparison, and logical operations
- Manages memory allocation (`alloca`), loads and stores for variables
- Implements ownership/move semantics via LLVM `memcpy`/`memmove`
- Generates runtime checks (bounds checks for arrays, null checks for `T?` unwraps, overflow checks in debug mode, division-by-zero guards)
- Monomorphizes generic functions — one LLVM function per concrete type combination
- Emits closures as typed `{ fn_ptr, env_ptr }` structs with two environment strategies: **heap-allocated** (`malloc`) for escaping closures and **stack-allocated** (`alloca`) for non-escaping callbacks, eliminating heap pressure for the common `array.map/filter/forEach` pattern
- Calls the native runtime (`tyrus-runtime`) for console I/O, HTTP, and file operations

The LLVM IR is serialized to a `.ll` file and handed to `clang-17` for optimization and machine-code generation.

**Output:** `target/<name>.ll` (LLVM IR text) → linked by clang into a native binary.

---

#### 7. Formatter (tyrus-fmt)

**File:** `crates/tyrus-fmt/src/lib.rs`

**Acronym:** *Formatter* — pretty-prints the AST back to formatted source code.

The formatter parses the source into an AST and then prints every node back with consistent indentation, spacing, line breaks, and semicolons. It is rule-based (not an ML model) and controlled by `tyrus-fmt.json`:

- Indentation style and width
- Line width (wraps long lines)
- Brace style (same-line or next-line)
- Quote style (single or double)
- Semicolons (always or none)
- Trailing commas
- Array and object expansion thresholds
- Blank line collapse
- Function declaration style (`function` keyword or arrow `const`)

**Output:** Formatted `.tyr` source text (overwrites the file or prints to stdout in check mode).

---

#### 8. Project Loader

**File:** `crates/tyrus-core/src/project.rs`

Reads the `tyrus.json` manifest file from the project root. Provides the project name, build flags, and dependencies to the CLI and the compiler pipeline.

---

#### 9. LSP (Language Server Protocol)

**File:** `crates/tyrus-lsp/src/lib.rs`

**Acronym:** *Language Server Protocol* — a standard protocol (JSON-RPC over stdio) that enables editor features like diagnostics, hover, completion, go-to definition, and inlay hints.

The tyrus LSP runs `tyrus lsp` as a subprocess and communicates with the editor (VS Code, Neovim, Emacs, etc.) via stdin/stdout. It reuses the same semantic analysis from `tyrus-core`, re-parsing and re-analyzing the source on each edit. There is no separate LSP-specific type checker — the compiler analysis is the single source of truth.

**Features:** syntax errors, type errors, borrow-check errors, hover with symbol types, go-to-definition (within a file and across modules), completion with function-call snippets and parameter placeholders, inlay hints for callback parameter names, automatic import edits and Quick Fix actions.

---

#### 10. Native Runtime (tyrus-runtime)

**File:** `crates/tyrus-runtime/src/lib.rs`

A static library written in Rust that provides the runtime services the generated code calls into:

- **Console I/O** — `console.log`, `console.error`, `console.warn` backed by Rust's `print!`/`eprintln!`
- **HTTP routing** — `tyrus:http` module (`createRouter`, declarative `app.get` route objects, `app.listen`, etc.) with native async request handling
- **File system** — `tyrus:fs` module (`readFileSync`, `writeFileSync`) backed by `std::fs`
- **Interactive prompts** — `tyrus:cli` module (`input`, `password`, `confirm`, `select`, `multiselect`, `integer`, `number`)
- **Text utilities** — `tyrus:utils` module (`styleText`, `figlet`) with compile-time ANSI styles and font validation
- **Cryptography** — `tyrus:crypto` provides byte-safe digest, HMAC, constant-time equality for equal-length inputs, CSPRNG-backed identifiers and random values, versioned AES-256-GCM envelopes with optional AAD, asynchronous Argon2id password hashing, catchable structured errors, and allowlisted HMAC/RSA/ECDSA/EdDSA JWT operations with hardened JWK/JWKS verification
- **Algorithm** — `tyrus:algorithm` provides native algorithm data structures: `UnionFind` (disjoint set with path compression and union by rank), `BinaryHeap<T>` (binary max-heap priority queue), `BinomialHeap<T>` (binomial max-heap priority queue), `Counter<T>` (frequency counter with insertion-order preservation), `Deque<T>` (double-ended queue), `FenwickTree` (binary indexed tree for prefix sums), `SegmentTree` (segment tree for range queries and point updates), `SparseTable` (immutable RMQ table for range minimum queries), `SegmentTreeLazy` (segment tree for range queries and range additions), `BitSet` (compact bit set with set-theoretic operations), `BloomFilter` (probabilistic set membership with a configurable false-positive rate), `Trie` (prefix tree for string words), `LinkedList<T>` (singly linked list), `DoubleLinkedList<T>` (doubly linked list), `AvlTree<T>` (self-balancing AVL tree), `RedBlackTree<T>` (self-balancing red-black tree), `SplayTree<T>` (self-adjusting splay tree), `Treap<T>` (randomized treap), `SortedSet<T>` (ordered set backed by a balanced binary search tree), `SkipList<T>` (randomized skip list keeping elements sorted with expected O(log n) insert, remove and contains), and `SortedMap<K, V>` (ordered key → value map backed by a balanced binary search tree), `Graph<N, W>` (directed weighted graph with automatic node creation, neighbor/edge queries, `reverse`/`mapEdges`/`mapNodes` transformations, and Graphviz DOT rendering) backed by Rust implementations, plus the `suffixArray` free function returning the lexicographically sorted starting indices of every suffix of a string, the `suffixTreeUkkonen` constructor building a `SuffixTree` over a string with Ukkonen's linear-time algorithm and extracting the lexicographic suffix array via `getSuffixArray`, and the `lcaBinaryLifting` constructor building an `Lca` handle over an adjacency-list tree with binary lifting tables and answering lowest common ancestor queries via `query(u, v)` in O(log n), and the `heavyLightDecomposition` constructor building an `Hld` handle over an adjacency-list tree with heavy chains and answering path queries via `queryPath(u, v)` in O(log n), and the `centroidDecomposition` constructor building a `Centroid` handle over an adjacency-list tree with centroid-tree parent and depth per vertex
- **String operations** — native string methods (`length`, `slice`, `includes`, `replace`, `trim`, `repeat`, etc.) backed by Rust's `String` API

- **Array operations** — native TypeScript-style array methods (`push`, `map`, `filter`, `find`, `reduce`, `sort`, `flat`, `flatMap`, etc.) backed by Rust `Vec`

The runtime exposes a C ABI that the generated LLVM code links against at compile time. The runtime is statically linked into the final binary and does not use a tracing garbage collector. Generated code and runtime services currently combine stack allocation, explicit heap allocation and targeted cleanup; deterministic destruction for every resource type and a formal absence-of-leaks guarantee remain pending.

---

## Project Structure

```
my-project/
├── tyrus.json          # project manifest
├── .env               # typed environment variables (git-ignored)
├── .env.example       # mirror with values cleared (safe to commit)
├── .gitignore
├── src/
│   └── main.tyr      # required entry file with the main function
└── target/
    ├── my-project.ll  # generated LLVM IR (intermediate)
    └── my-project     # compiled native binary
```

---

## `tyrus.json`

```json
{
  "project": {
    "name": "my-project",
    "version": "0.1.0",
    "authors": ["Your Name"],
    "description": "My first tyrus project"
  },
  "build": {
    "optimize": false
  },
  "security": {
    "envFile": ".env",
    "envSealed": false
  },
  "dependencies": {}
}
```

Every executable project starts at `src/main.tyr`, which must declare `const main = (): void => { ... };`. The path and function signature are fixed and are not configurable in `tyrus.json`.

The optional `security.envFile` points at a `.env` file whose variables are statically typed and validated. See [Environment variables](#environment-variables).

---

## Environment variables

When `tyrus.json` sets `security.envFile`, the compiler reads that `.env` file and exposes its variables through `process.env` with full static typing — no loader code, and secrets are never embedded in the binary. The compiler and the Language Server share the same analysis, so the editor and the terminal report identical diagnostics.

```json
{
  "security": {
    "envFile": ".env",
    "envSealed": false
  }
}
```

### The `.env` file

The file keeps the standard `KEY=VALUE` format, so it remains readable by other tooling. Parsing rules:

- **Key/value split at the first `=`.** Everything after the first `=` is the value, so secrets may contain further `=` characters (`SECRET=key=with=multiple=equals` is one value).
- **A value is required.** A bare `KEY` or an empty `KEY=` is an `env-missing-value` error — declaring a type without a value has no meaning. Keep secrets in the (git-ignored) `.env`; the real environment overrides it.
- **Quotes are optional and stripped.** `KEY="value"` and `KEY='value'` both yield `value`. Double quotes process escapes (`\n`, `\t`, `\r`, `\\`, `\"`); single quotes are literal.
- **`${VAR}` interpolation.** A value may reference another variable in the same file: `URL=http://${HOST}:${PORT}/api`. References always resolve against the file's own values. Single-quoted values are not interpolated. Undefined or cyclic references are errors.
- **Comments and blank lines** (`# ...`) are ignored.
- **No inline comments.** A `#` after a value is part of the value.
- **An `export` prefix is accepted** (`export KEY=value`) for files that are also sourced by a shell. When any variable uses `export`, the whole file is meant to be shell-sourced, so **every** validator decoration must be commented (`# @type(...)`) — a raw decorator anywhere in such a file would break the shell and is an `env-export-raw-decorator` error (with a quick fix that comments them all).

Each variable is annotated with Validator Decorations: the `.env`-only `@type(T, message?)` plus any of the existing [Validator Decorations](#validator-decorations) (`@min`, `@max`, `@email`, `@regex`, ...) that are compatible with the declared type.

```dotenv
@type(string)
@in(["development", "production", "test", "staging"])
TYRUS_ENV=development

@type(u32)
@port("PORT must be a registered port between 1024 and 49151")
PORT=3000

@type(string)
SECRET=key=with=multiple=equals
```

`@port` accepts registered ports `1024..=49151` — above the privileged range (`< 1024`) and below the ephemeral range (`> 49151`).

#### `@type` is required

Every variable must declare a `@type` so the compiler can give it a concrete static type; a variable without one is an `env-missing-type` error. `@type` accepts `string`, `boolean`, `i32`, `i64`, `u32`, `u64`, `f32`, and `f64`. The optional second argument is a custom message shown when the value fails to parse; when it is omitted, tyrus uses a built-in English message.

#### Raw or commented decorators

Decorators may be written raw (`@type(u32)`) or inside a comment (`# @type(u32)`). Both forms are equivalent to tyrus. Use the **commented** form when the same `.env` is also consumed by other services — Docker, `docker-compose`, `dotenv`, and most `.env` loaders reject non-`KEY=VALUE` lines, so the leading `#` keeps the file a valid plain `.env` everywhere while tyrus still reads the decorators.

```dotenv
# @type(u32)
# @min(1024)
PORT=3000
```

### Consuming variables

`process.env.<NAME>` is typed from the declaration; destructuring works too, and each binding keeps the declared type on hover:

```typescript
const environment = process.env.TYRUS_ENV; // string
const port = process.env.PORT;             // u32

const { TYRUS_ENV, PORT } = process.env;

console.log(`[${environment}] listening on ${port}`);
```

### Diagnostics

| Code | When |
| --- | --- |
| `env-missing-type` | a variable has no `@type` declaration |
| `env-missing-value` | a variable has no value (bare `KEY` or empty `KEY=`) |
| `env-unknown-type` | `@type` names a type that is not supported |
| `env-undefined-reference` | `${VAR}` references a variable not declared in the file |
| `env-cyclic-reference` | `${VAR}` references form a cycle |
| `env-export-raw-decorator` | the file uses `export` and has a raw (non-commented) decorator |
| `env-index-access` | `process.env` is indexed (`process.env["X"]`) instead of member access |
| `env-syntax` | a malformed line, decorator, or duplicate/orphan declaration |
| `env-duplicate-variable` | the same variable is declared twice |
| `env-value-invalid` | the value in the `.env` file violates `@type` or a validator |
| `env-undeclared-variable` | `process.env.X` / destructured `X` is not declared in the `.env` file |
| `env-not-configured` | `process.env` is used but `security.envFile` is not set |
| `env-invalid-process-use` | `process` is used as anything other than `process.env` |
| `env-file-missing` | the configured `envFile` does not exist |

Undeclared-variable errors anchor on the access itself (the member or the destructuring binding), even when the same name is used again later.

### Resolution and validation at runtime

Values resolve at runtime, so the same binary works across environments without recompiling:

1. The **real process environment** wins.
2. The **`.env` file** is the fallback.

At startup the runtime validates every declared variable — presence, `@type`, and each validator — before any user code runs. A failure is written to `stderr` and aborts with a non-zero exit status:

```console
$ PORT=80 my-app
tyrus validation error: `@port("PORT must be a registered port between 1024 and 49151")` failed for `PORT`: PORT must be a registered port between 1024 and 49151
$ echo $?
1

$ PORT=9999 my-app   # overrides the .env value
```

The literal values present in the `.env` file are additionally checked at compile time (`env-value-invalid`), so a bad default is caught during the build.

A `.env` diagnostic never prints the value it rejects. It names the variable and the rule that failed, and its code frame shows the value as `<redacted>` — not a mask of the same width, which would still publish how many characters the secret has. A failing build writes its diagnostics straight into a CI log, and the code frame prints the line it points at, so a careful message alone would not be enough.

### Sealed environment files

Set `security.envSealed` to `true` to produce a deployable encrypted env artifact:

```json
{
  "security": {
    "envFile": ".env",
    "envSealed": true
  }
}
```

In sealed mode, `tyrus build` reads and validates `security.envFile`, encrypts its source with `age`, and writes `target/.env.sealed`. The generated binary no longer loads `.env` at runtime; it requires `.env.sealed` to live in the same directory as the executable. The encrypted file carries a fingerprint, and the binary embeds the expected fingerprint so runtime can reject a sealed env or private key from the wrong project.

Private seal keys are stored outside the project in the operating system's configuration directory, under `tyrus/keys/<project>.tyr.key`; the public recipient is written next to it as `<project>.tyr.pub`. Existing keys are reused automatically. Use `tyrus build --rotate-seal-key` to generate a new key pair and reseal the env. In sealed mode, real process environment variables do not override `.env.sealed`; the sealed artifact is the mandatory source of runtime values.

### The `.env.example` mirror

On build (and in the editor) tyrus keeps a `<envFile>.example` next to the env file: the same lines, order, and decorators, with values cleared after `=`. It is safe to commit. The `tyrus new` boilerplate scaffolds `.env`, `.env.example`, the `security.envFile` setting, and a `.gitignore` that ignores every env file while keeping the `.env*.example` mirrors versioned:

```gitignore
.env
.env.*
!.env*.example
```

So switching `security.envFile` to another name (e.g. `.env.test`) needs no `.gitignore` change — the file stays ignored and its mirror stays committable.

---

## CLI Commands

```bash
tyrus new <name> [--target script|cli|api]
                   # scaffold a new project for a script, CLI app, or HTTP API
tyrus info          # show name, version, description, and authors
tyrus build [--rotate-seal-key]
                   # compile the project; rotate the sealed-env key when requested
tyrus run [--rotate-seal-key]
                   # compile and immediately run the binary
tyrus fmt [--check] # format source files (use --check to verify without writing)
tyrus lsp           # start the Language Server over stdio (used by editors)
tyrus --version     # print compiler version
tyrus --help        # print usage
```

### `tyrus fmt`

Formats all `.tyr` files under `src/` using configuration from `tyrus-fmt.json` in the project root (falls back to defaults if absent):

```json
{
    "array_expand": "simple",
    "arrow_parens": "always",
    "blank_lines": "collapse",
    "blank_lines_around_blocks": true,
    "brace_spacing": true,
    "brace_style": "same-line",
    "final_newline": true,
    "indent_style": "spaces",
    "indent_width": 4,
    "line_width": 80,
    "object_expand": "simple",
    "quote_style": "double",
    "remove_unused_imports": true,
    "semicolons": "always",
    "trailing_comma": "es5"
}
```

| Option | Values | Default |
|--------|--------|---------|
| `array_expand` | `"simple"` / `"expand-all"` | `"simple"` |
| `arrow_parens` | `"always"` / `"as-needed"` | `"always"` |
| `blank_lines` | `"collapse"` / `"off"` | `"collapse"` |
| `blank_lines_around_blocks` | `true` / `false` | `true` |
| `brace_spacing` | `true` / `false` | `true` |
| `brace_style` | `"same-line"` / `"next-line"` | `"same-line"` |
| `final_newline` | `true` / `false` | `true` |
| `indent_style` | `"spaces"` / `"tab"` | `"spaces"` |
| `indent_width` | integer | `4` |
| `line_width` | integer | `80` |
| `object_expand` | `"simple"` / `"expand-all"` | `"simple"` |
| `quote_style` | `"double"` / `"single"` | `"double"` |
| `remove_unused_imports` | `true` / `false` | `true` |
| `semicolons` | `"always"` / `"none"` | `"always"` |
| `trailing_comma` | `"es5"` / `"all"` / `"none"` | `"es5"` |

See [`TYRUS-FMT.md`](TYRUS-FMT.md) for the full configuration reference.

Use `--check` to verify formatting without modifying files (exits non-zero if any file would change).

---

## Editor support

The official VS Code extension lives in `editors/vscode`. It keeps syntax highlighting in a TextMate grammar and starts `tyrus lsp` for semantic features:

- diagnostics for syntax, ownership, unknown identifiers and imports;
- hover information with symbol types;
- go to definition within a file or across imported modules;
- find all references to a symbol across the whole project;
- **Rename Symbol** (`F2`) across the project — it updates the definition, every `import` (the imported name, keeping any `as` alias), and every use in a single refactor. Selecting the name and typing over it is a plain text edit that changes only that one spot; use `F2` (or right-click → "Rename Symbol") to propagate the rename to the imports in other files;
- signature help with parameter names while filling in a call;
- completion for local symbols and exported workspace symbols, with function call snippets and Tab-selectable arguments;
- parameter name Inlay Hints at call sites;
- automatic import edits and Quick Fix actions.

Automatic imports maintain a canonical import block at the top of the file:

- imports from native `tyrus:*` modules come first and are sorted by the module name after the `tyrus:` prefix;
- a blank line separates native modules from local modules;
- local modules are sorted by path without considering leading `./` or `../`;
- symbols imported from the same module are merged into one declaration and sorted alphabetically;
- the final import is followed by a blank line before the source code.

For example, importing `sum`, `writeFileSync`, and `readFileSync` through completion produces:

```typescript
import { readFileSync, writeFileSync } from "tyrus:fs";

import { sum } from "./functions/math";

const main = (): void => {
    // ...
};
```

Completion and Quick Fix actions use the same import organization rules.

Build and test the extension with:

```bash
cd editors/vscode
npm install
npm run check
npm run build
```

To package and reinstall the VS Code extension automatically, run from the repository root:

```bash
./scripts/code
```

Compiler and editor updates are intentionally separate. To update both:

```bash
./scripts/tyrus
./scripts/code
```

For extension development, open `editors/vscode` in VS Code and press `F5`. The `tyrus` executable must be available in `PATH`; alternatively configure `tyrus.server.path` with an absolute path.

**Format on save** — open user settings (`Ctrl+Shift+P` → "Preferences: Open User Settings (JSON)") and add:

```json
"[tyrus]": {
    "editor.defaultFormatter": "tyrus.tyrus-language-support",
    "editor.formatOnSave": true
}
```

This registers the `tyrus fmt` formatter for `.tyr` files. You can disable it with `"tyrus.format.enable": false`.

The Language Server is written in Rust and reuses the compiler analysis. The VS Code-specific client is written in TypeScript. Other editors can connect directly to `tyrus lsp` without duplicating language semantics.

---

## Language Reference — v1

### Primitive types

| Type | Description | Copy? |
|------|-------------|-------|
| `i8` | 8-bit signed integer | ✅ |
| `i16` | 16-bit signed integer | ✅ |
| `i32` | 32-bit signed integer | ✅ |
| `i64` | 64-bit signed integer | ✅ |
| `i128` | 128-bit signed integer | ✅ |
| `isize` | pointer-sized signed integer | ✅ |
| `u8` | 8-bit unsigned integer | ✅ |
| `u16` | 16-bit unsigned integer | ✅ |
| `u32` | 32-bit unsigned integer | ✅ |
| `u64` | 64-bit unsigned integer | ✅ |
| `u128` | 128-bit unsigned integer | ✅ |
| `usize` | pointer-sized unsigned integer | ✅ |
| `f32` | 32-bit float | ✅ |
| `f64` | 64-bit float | ✅ |
| `f128` | 128-bit float | ✅ |
| `boolean` | boolean (`true` / `false`) | ✅ |
| `char` | a single Unicode character (a code point) | ✅ |
| `string` | UTF-8 string | ❌ (moved) |
| `unknown` | top type — accepts all values, requires narrowing to use | — |
| `never` | bottom type — no value can inhabit this type | ✅ |
| `void` | no value (function return) | — |

Fixed-width numeric types expose `MIN` and `MAX` constants through type-name property syntax:

```typescript
const lower: i64 = i64.MIN;
const byte: u8 = u8.MAX;
const upper: u128 = u128.MAX;
const largestFloat: f128 = f128.MAX;
```

`isize` and `usize` are as wide as a pointer on the machine the program is built for, so their bounds are not fixed by the language and they expose no `MIN` or `MAX`; use a fixed-width type when the limit itself matters.

A `char` holds exactly one Unicode character and is never inferred: it arrives through an annotation, and the value is written as a one-character literal. Text of any other length is a `string`.

```typescript
const letter: char = 'A';
const emoji: char = '😀';
const upper: char = letter.toUpperCase();     // 'A'
const isLetter: boolean = letter.isAlphabetic();
const code: u32 = letter as u32;              // 65
const back: char = code as char;              // checked: not every integer is a character
const maybe: char? = 55296 as char?;          // absent — a surrogate is not a character
const letters: char[] = "héllo".chars();      // 5 characters, not 6 bytes
```

The quotes carry no meaning — the annotation is what makes a value a `char` — but `tyrus fmt` writes a `char` with single quotes and a `string` with the configured quote style, so the two read differently at a glance.

"One Unicode character" means one Unicode scalar value — a single code point — not a grapheme cluster, which is what a reader perceives as one symbol. Some emoji are a single scalar value and fit in a `char`; many are written with several code points and must be a `string`:

| Emoji | Code points | Count | `char` |
|-------|-------------|-------|--------|
| 😀 | `U+1F600` | 1 | ✅ |
| 🇧🇷 | two regional indicators (`U+1F1E7` `U+1F1F7`) | 2 | ❌ |
| ❤️ | heart plus variation selector (`U+2764` `U+FE0F`) | 2 | ❌ |
| 👍🏽 | thumbs up plus skin-tone modifier | 2 | ❌ |
| 👨‍👩‍👧‍👦 | family, a ZWJ sequence | 7 | ❌ |

So `const emoji: char = '😀';` is accepted, while a composed emoji such as `'🇧🇷'` fails at compile time — `a char holds exactly one character, but 🇧🇷 has 2` — and the diagnostic points you to `string`.

`char` also carries `toLowerCase`, `isDigit`, `isAlphanumeric`, `isWhitespace` and `toString`. The case and classification methods answer with Unicode's rules, not ASCII's, so `'ç'.toUpperCase()` is `'Ç'`. Converting an integer into a `char` is checked: a value that is not a Unicode scalar aborts, and `as char?` yields absence instead.

An integer literal must fit the type it is written against. `const byte: u8 = 300;` is a compile error (`E0706`) pointing at the literal, not a value that silently wraps; the editor offers a quick fix that widens the annotation to the narrowest type holding the value.

Integer operations on unsigned types use LLVM wrapping semantics. Signed debug builds keep the existing runtime overflow checks for checked operations, while release builds emit the native LLVM arithmetic directly.

`console.log` prints `f128` values through a native formatter. Ordinary values use fixed decimal output, while very large values such as `f128.MIN` and `f128.MAX` use scientific notation without narrowing through `f64`. Current decimal float literals are still parsed through the `f64` literal path before contextual lowering, so use `f128.MIN`, `f128.MAX`, or explicit conversions when exact 128-bit literal precision matters.

### Numeric literals

tyrus supports JavaScript/TypeScript-style numeric literals with optional underscores as visual separators:

```typescript
// Hexadecimal: 0x or 0X prefix
const hex: i32 = 0xFF;         // 255
const hex2: i32 = 0xABCD;      // 43981
const hexSep: i32 = 0xFF_FF;   // 65535

// Binary: 0b or 0B prefix
const binary: i32 = 0b1010;    // 10
const binary2: i32 = 0B1111;   // 15

// Octal: 0o or 0O prefix
const octal: i32 = 0o77;       // 63
const octal2: i32 = 0O755;     // 493

// Decimal with underscore thousands separators
const big: i32 = 1_000_000;    // 1000000
// Invalid decimal separators: 1_000_, 10_00, 1_00_0_000
// Positive integer literals up to u128.MAX are accepted only in an explicit u128
// context once they exceed i128.MAX. Integer overflow beyond u128.MAX is
// rejected; the accepted signed negative boundary is:
// -170_141_183_460_469_231_731_687_303_715_884_105_728

// Scientific notation (decimal float only)
const sci: f64 = 1.5e10;       // 15000000000
const sci2: f64 = 2.5E-3;      // 0.0025
const sci3: f64 = 1e5;         // 100000
// Plain decimal float literals with very large integer parts are rejected
// instead of being widened to f128 implicitly.
```

### Literal types

A literal value can appear as a type inside a union or an object-type field, where it pins that position to one of a fixed set of values. This is how closed sets and discriminated unions are built:

```typescript
type Status = "active" | "inactive";
type Result =
    | { tag: "ok"; data: i32 }
    | { tag: "err"; code: i32 };

const status: Status = "active";
const result: Result = { tag: "ok", data: 1 };
```

A bare literal type is **not** allowed as a standalone binding or parameter annotation — `const status: "active" = "active";` is rejected with `E0316`, because it would pin the value to a single constant that it already is. Use the underlying primitive (`string`, `i32`, `boolean`) or a union. Literal types are widened to their underlying primitive for operations (e.g., `42` behaves as `i32` in arithmetic), and are most useful in discriminated unions and flow-based narrowing.

### Const assertions

Use `as const` on literal expressions to preserve literal types and make nested object fields and arrays readonly:

```typescript
interface ConstConfig {
    readonly mode: "dev";
    readonly ports: readonly i32[];
}

const config: ConstConfig = {
    mode: "dev",
    ports: [3000, 3001],
} as const;

const mode: string = config.mode;
const firstPort: i32 = config.ports[0];
```

Const assertions are compile-time-only. They can be applied to primitive literals, array literals, and object literals. Array literals become `readonly T[]`; mutating methods such as `push`, `reverse`, and `fill` are rejected on readonly arrays.

### Type assertions

`value as T` is a **conversion**, never a reinterpretation of the bits a value already holds. It is allowed between numbers — infallibly with `as T` (which aborts when the value does not fit) or fallibly with `as T?` (which yields absence instead) — and to read an enum back as the primitive it is represented by (`HttpStatus.Ok as i64`). Asserting a type the value already has is redundant but harmless. Everything else is rejected with `E0605`: a string is not a number, and one interface is not another even when their fields line up, because interfaces are nominal.

This is what keeps a validated type honest. A `User` whose `age` is declared `@min(18)` is guaranteed to satisfy that rule, and it is exactly that guarantee that lets the rest of the program skip re-checking it. A conversion into `User` that did not run its validators would make the guarantee false, so it is an error: build the value — and handle the `ValidationError` its construction may throw.

### Variables

```typescript
// immutable — cannot be reassigned or mutably borrowed
const name: string = "tyrus";

// mutable — can be reassigned and mutably borrowed
let counter: i32 = 0;
counter = counter + 1;
counter += 1;
```

### Reserved keywords

tyrus reserves its language keywords: they cannot be used as an identifier — the name of a `const`/`let` binding, function, parameter, type, interface, enum, import binding, loop variable, or catch binding. Using one as a name is a compile error (`E0003`):

```typescript
const class = 1;
//    ^^^^^ error[E0003]: `class` is reserved for future use in tyrus and cannot be used as an identifier
```

Two groups are reserved. The first is the keywords already in the language (`const`, `let`, `if`, `else`, `for`, `while`, `function`, `interface`, `type`, `enum`, `import`, `export`, `match`, `and`, `or`, `not`, the primitive type names such as `i32`/`f64`/`boolean`/`string`, and so on). The second is a set of words reserved for future language features, so that adopting them later never breaks existing code:

`abstract`, `asserts`, `await`, `class`, `constructor`, `debugger`, `declare`, `delete`, `get`, `implements`, `infer`, `instanceof`, `intrinsic`, `is`, `keyof`, `module`, `namespace`, `out`, `override`, `package`, `private`, `protected`, `public`, `require`, `satisfies`, `set`, `static`, `super`, `this`, `unique`, `var`, `with`, `yield`.

A reserved word is still valid where it names a member rather than a binding: object-literal keys (`{ type: 1 }`) and member access (`config.type`) are accepted.

TypeScript type names that tyrus does not have are **not** reserved and remain ordinary identifiers: `number`, `any`, `object`, `symbol`, `bigint`, and `undefined`. tyrus uses `i32`/`i64`/`f64` and the other sized numeric types, `unknown`, records and interfaces, and `T?` for absence instead — so `number`, for example, is free to use as a name (it is also the `tyrus:cli` numeric prompt).

### Type inference

When a `const` or `let` declaration has an initializer, the type annotation is optional for values with an unambiguous named or primitive type. Integer literals infer `i32`, widening to `i64` and then `i128` as needed, float literals infer `f64`, and common initializers take their natural type (`string`, `boolean`, arrays, call results, …). Unsigned integer types are never inferred; literals beyond `i128.MAX` require an explicit unsigned annotation such as `: u128`. Object literals are the exception: because interfaces are nominal, a literal **names the interface it builds** rather than having one guessed from its shape. An unannotated object literal is `E0310`, and the `help:` names every interface whose shape matches, which the editor offers as a Quick Fix. Guessing by shape used to make a file's meaning depend on every interface in the program — declaring a second interface with the same fields anywhere broke a file nobody had touched:

```typescript
const count = 42;          // i32
const big = 5000000000;    // i64 (out of i32 range)
const huge = 3_000_000_000_000_000_000_000; // i128 (out of i64 range)
const unsignedHuge: u128 = 170_141_183_460_469_231_731_687_303_715_884_105_728;
const ratio = 3.14;        // f64
const label = "tyrus";      // string
const active = true;       // boolean
const ids = [1, 2, 3];     // i32[]

interface User {
    id: i32;
}

const user: User = { id: 1 };  // the interface is named, not guessed
```

The editor renders the inferred type as an inlay hint (`: i32`) after the binding name, so the type stays visible without cluttering the source. An explicit annotation is required when there is no initializer (`let x: i32;`), when the type cannot be inferred (an empty array literal `[]`), and for every object literal.

### String literals

tyrus strings are UTF-8. Quoted strings support common escapes such as `\n`, `\r`, `\t`, `\\`, `\"`, `\'`, Unicode code point escapes (`\u{1F600}`), and JavaScript-style Unicode escapes (`\u00E9`, including surrogate pairs such as `\uD83D\uDE00`).

```typescript
const acute: string = "\u00E9";
const smile: string = "\uD83D\uDE00";
```

Use template literals for multiline text and interpolation:

```typescript
const name: string = "Ada";
const message: string = `Hello, ${name}
welcome to tyrus`;
```

An interpolation may carry a format specifier after `:` — `.Nf` fixes a float to exactly `N` decimal places, and `0Nd` zero-pads an integer to a total width of `N` characters:

```typescript
const pi: f64 = 3.141592;
const id: i32 = 42;
const message: string = `Valor: ${pi:.2f} | Codigo: ${id:04d}`;

console.log(message); // Valor: 3.14 | Codigo: 0042
```

`.Nf` requires a float value and `0Nd` requires an integer value; a mismatch is a compile error (`E0717`) naming the required kind.

### Comments

tyrus supports TypeScript-style line and block comments. Comments are discarded by the lexer and do not affect semantic analysis or native code generation.

```typescript
// A line comment continues to the end of the current line.
const port: i32 = 3333;

/* A block comment may span
   multiple lines. */
const host: string = "localhost";
```

Comment delimiters inside quoted strings and template literals are treated as string content rather than comments:

```typescript
const path: string = "https://example.com/api";
const marker: string = "/* not a comment */";
```

The VS Code extension provides syntax highlighting and editor commands for `//`, `/* ... */`, and documentation comments `/** ... */`. Documentation comments are parsed by the Language Server and shown in hover and completion. Supported tags include `@param`, `@returns`, `@deprecated`, and `@example`. Structured doc generation is planned for a future release.

### Ownership and move semantics

Non-Copy types (`string`) are **moved** on assignment. The original variable becomes invalid after the move.

```typescript
const a: string = "hello";
const b: string = a;   // ownership moved to b
console.log(a);        // ERROR: use of moved value `a`
console.log(b);        // OK
```

Primitive (Copy) types are **copied** — no move occurs:

```typescript
const x: i32 = 10;
const y: i32 = x;   // copy
console.log(x);     // OK — x is still valid
console.log(y);     // OK
```

Function calls use read-only argument passing by default. Passing a non-Copy value to a parameter typed as `T` does not consume the caller binding, keeping ordinary APIs close to TypeScript:

```typescript
const greet = (name: string): void => {
    console.log(name);
};

const name: string = "Ada";
greet(name);
console.log(name);  // OK — function calls do not move read-only arguments
```

Use explicit `&T` only when the API itself needs to expose a borrowed reference, for example when returning a reference tied to an input value.

### Borrowing

Borrow a value without transferring ownership:

```typescript
// Immutable borrow — multiple allowed simultaneously
const name: string = "tyrus";
const r: &string = &name;
console.log(name); // OK — name still owns the value
console.log(r); // OK — reading through the borrow

// Mutable borrow — only one allowed, no other borrows may exist
let counter: i32 = 0;
const m: &mut i32 = &mut counter;
// console.log(counter); // ERROR: cannot use while mutably borrowed
```

Temporary borrows end at the end of the statement, while borrows stored in a binding remain active until that binding leaves scope:

```typescript
let name: string = "Ada";
console.log(&name); // temporary borrow ends here
name = "Grace"; // OK

if (true) {
    const borrowed: &string = &name;
    console.log(borrowed);
}
// stored borrow ends here
name = "Linus"; // OK
```

Reference lifetimes are inferred. A reference cannot outlive the value it points to, and the compiler rejects references that escape a local scope:

```typescript
const identity = (name: &string): &string => {
    return name; // OK — returns a reference received from the caller
};

const bad = (): &string => {
    const name: string = "Ada";

    return &name; // ERROR: cannot return reference to local variable `name`
};
```

Ownership flow is merged across branches. If a non-Copy value may be moved by any branch of an `if`, `switch`, or `match`, using the original binding after the branch is rejected.

Rules enforced at compile time:

```
1. Each value has exactly one owner.
2. When the owner goes out of scope, the value is freed.
3. You may have N immutable borrows (&T) OR one mutable borrow (&mut T) — never both.
4. Borrows cannot outlive the owner.
```

### Nullable types (`T?`)

`tyrus` has no `undefined`, and the `null` keyword is rejected in user code. Nullable values use `T?`; absence is produced by optional fields, optional, parameters, and external boundaries:

```typescript
interface Profile {
    nickname?: string;
}

const profile: Profile = {};
const name: string? = profile.nickname; // absent optional field
const other: string? = "hello";         // has a value

// Nullish coalescing operator
const value: string = name ?? "default";

// Optional chaining
const size: usize? = name?.length;

if (name) {
    const present: string = name;
}
```

Forced unwrap (`name!`) is rejected. Check nullable values explicitly with `if (value)` before using them, or provide a fallback with `??`.

`let message: string;` is valid deferred initialization, but `let message = null;` is rejected. Reading a variable before it has a value is rejected at compile time.

### Deferred initialization (`let x: T;`)

A `let` may be declared without an initializer and assigned later. The compiler runs **definite-assignment analysis** (like Rust): the variable must be assigned on every path before it is read, so it can never be observed uninitialized.

```typescript
let label: string;        // declared, not yet assigned

if (score >= 90) {
    label = "A";
} else {
    label = "B";
}

console.log(label);       // OK: assigned on every path

let value: string;
console.log(value);       // error[E0381]: `value` is used before being assigned a value
```

The editor shows a use-before-assignment as a warning while you type; `tyrus build` treats it as an error. A `const` must always be initialized at its declaration (`let` is required for deferred initialization). A bare `let x;` without a type annotation is still rejected — the type is required.

### Functions

Functions are declared as arrow functions assigned to `const`:

```typescript
// Full block body
const add = (a: i32, b: i32): i32 => {
    return a + b;
};

// Expression body (implicit return)
const double = (n: i32): i32 => n * 2;

// Void function
const greet = (name: string): void => {
    console.log("hello,");
    console.log(name);
};

// Call
const result: i32 = add(10, 32);
```

Arrow functions can also be stored and called as typed function values:

```typescript
const double: (i32) => i32 = (value: i32): i32 => value * 2;
const result: i32 = double(21);
```

Function values may capture `Copy` values from an outer scope. See [Closures](#closures) for the native representation and current ownership limitations.

A function can also return a function. The returned value keeps its function type, so a binding that receives it stays callable without an annotation:

```typescript
const makeAdder = (base: i32): (value: i32) => i32 => {
    return (value: i32): i32 => base + value;
};

const add5 = makeAdder(5); // inferred as `(i32) => i32`
console.log(add5(3)); // 8
```

Parameters can be annotated as mutable:

```typescript
const increment = (mut n: i32): i32 => {
    n += 1;
    return n;
};
```

### Operators

| Category | Operators |
|----------|-----------|
| Arithmetic | `+` `-` `*` `/` `%` `**` |
| Unary | `-` `+` `++` `--` `!` `not` `~` |
| Bitwise | `&` `\|` `^` `~` `<<` `>>` `>>>` |
| Comparison | `>` `<` `>=` `<=` `===` `!==` |
| Logical | `&&` `and` `\|\|` `or` |
| Ternary | `? :` |
| Assignment | `=` `+=` `-=` `*=` `/=` `%=` `**=` `&=` `\|=` `^=` `<<=` `>>=` `>>>=` `&&=` `\|\|=` `??=` |
| Null safety | `??` `?.` `!` (postfix unwrap) |
| Borrow | `&` `&mut` |
| Membership | `in` `not in` |
| Range | `..` `..=` |

`and`, `or`, and `not` are exact written equivalents of `&&`, `||`, and `!` — the lexer maps each pair to the same token, so both spellings can be mixed freely in the same expression: `active and not suspended or isAdmin` and `active && !suspended || isAdmin` compile identically.

### Membership and Ranges

`in`/`not in` check whether a value belongs to an array, a `Range`, a `Map`, or a `Set`, replacing `.includes()`/`.has()` calls (and their negation). `a..b` is a `Range` excluding `b`; `a..=b` includes it, and every `Range` has a `.contains(x)` method:

```typescript
const permissions: string[] = ["admin", "editor", "dev"];
console.log("admin" in permissions);        // true
console.log("guest" not in permissions);    // true

const status: i32 = 204;
console.log(status in 200..299);            // true
console.log(status not in 400..=599);       // true

const httpOk = 200..299;
console.log(httpOk.contains(204));          // true
```

`in`/`not in` also keep their original meaning over a plain object or interface value: `"field" in obj` checks whether `obj`'s type declares a field named `"field"`.

### Chained Comparisons

Three or more of `<`, `<=`, `>`, `>=`, `===` chained directly (`a < b < c`) are sugar for `a < b && b < c`:

```typescript
const temp: u32 = 25;
console.log(0 < temp < 100);
// true

const obterValor = (): i32 => 25;
console.log(10 < obterValor() <= 50);
// true -- obterValor() runs once, not twice
```

Each term is evaluated exactly once, even when it takes part in two comparisons, and the chain short-circuits like `&&`. Two terms (`a < b`) stay a plain comparison; the sugar only applies at three terms or more. `!==` never chains.

### `console` methods

```typescript
console.log("message");     // stdout
console.error("message");   // stderr
console.warn("message");    // stderr
```

All accept `string`, `i32`, `i64`, `f32`, `f64`, or `boolean`.

### `fs` methods

Synchronous UTF-8 file operations use the same method names as Node.js:

```typescript
import { readFileSync, writeFileSync } from "tyrus:fs";

writeFileSync("message.txt", "hello from tyrus", "utf8");
const message: string = readFileSync("message.txt", "utf8");
console.log(message);
```

`writeFileSync` also accepts `"utf8"` or `"utf-8"` as an optional third argument. File errors terminate the program with a non-zero exit status.

Every path is resolved transparently before it reaches the operating system: separators are normalized (a backslash written the Windows way becomes a forward slash on Linux/macOS; Windows itself already accepts both natively) and `./`/`../` segments are resolved against the current working directory, so the same source runs unmodified on every platform without importing a `path` module. This is a lexical resolution — the same semantics as Node's `path.resolve` — not filesystem canonicalization: it never requires the path to already exist, so `writeFileSync` creating a brand-new file still works.

### Text styling (`styleText`)

The native `tyrus:utils` module exports `styleText`, which wraps text in ANSI escape sequences. It is polymorphic and accepts three syntaxes, all resolved by the compiler to the same result:

```typescript
import { styleText } from "tyrus:utils";

// Node.js syntax: one style as a string, or several in an array (styles first, text last).
console.log(styleText("green", "✔ Success"));
console.log(styleText(["bold", "red", "bgBlack"], "✖ Error "));

// Chalk syntax: chained style properties.
console.log(styleText.cyan.underline("Connected"));

// Pipeline syntax: the left value becomes the styled text.
const banner: string = "Ready" |> styleText.yellow.bold;
"Migrating..." |> styleText(["cyan", "italic"]) |> console.log;
```

All three produce a `string`, so the result composes with `+`, `console.log`, and any string API. The text may be dynamic (`styleText("blue", "Hello " + name)`), but the **styles must be string literals** — a style from a runtime variable is a `styletext-non-literal-style` error, and an unknown style name is `styletext-unknown-style`.

The ANSI codes are computed at compile time; at runtime a small helper applies them only when color is enabled, honoring `NO_COLOR`, `FORCE_COLOR`, and whether stdout is a terminal — so piping to a file or `NO_COLOR=1` produces plain text with no escape codes.

Supported styles mirror Node's `util.inspect.colors`: modifiers (`reset`, `bold`, `dim`, `italic`, `underline`, `doubleunderline`, `blink`, `inverse`, `hidden`, `strikethrough`), foreground colors (`black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `white`, `gray`, and the `*Bright` variants), and their `bg*` background counterparts. The pipeline form with a bare string format (`x |> styleText("green")`) is not supported — use an array (`|> styleText(["green"])`) or the chained form (`|> styleText.green`). Nesting resets with `\x1b[0m` (a follow-up may add per-attribute close codes for full nesting parity).

### FIGlet banners (`figlet`)

The native `tyrus:utils` module also exports `figlet`, which renders text into FIGlet ASCII-art banners:

```typescript
import { figlet, styleText } from "tyrus:utils";

console.log(figlet("HELLO"));
console.log(figlet("HELLO", "slant"));

const banner: string = figlet("TYRUS", "big") |> styleText.cyan.bold;
console.log(banner);
```

`figlet(text, font?)` returns a `string` and is a pure text transform, so it composes with `styleText`, pipelines, concatenation, `console.log`, and string APIs. The text may be dynamic, but the optional font must be a string literal. The supported fonts are `"standard"`, `"small"`, `"big"`, and `"slant"`; omitting the font uses `"standard"`. Unknown fonts are reported as `figlet-unknown-font`, and runtime font variables are reported as `figlet-non-literal-font`.

### Interactive prompts (`tyrus:cli`)

The native `tyrus:cli` module offers `inquirer`-style interactive terminal prompts. Each prompt takes a single **options object** typed by a native interface:

```typescript
import { input, password, confirm, select, multiselect, number, integer } from "tyrus:cli";

const name: string = input({ message: "Project name?", default: "my-app", minLength: 1, pattern: /^[a-z][a-z0-9-]*$/, patternMessage: "lowercase, start with a letter" });
const token: string = password({ message: "Access token?", confirm: true, confirmMessage: "Confirm token" });
const git: boolean = confirm({ message: "Initialize git?", default: true, yes: "Yes", no: "No" });
const target: string = select({ message: "Target?", choices: ["script", "cli", "api"], default: "cli" });
const features: string[] = multiselect({ message: "Features?", choices: ["eslint", "tests", "ci"], required: true });
const port: i64 = integer({ message: "Port?", default: 3000, min: 1, max: 65535 });
const ratio: f64 = number({ message: "Ratio?", default: 1.5 });
```

The prompts and their return types are: `input`/`password`/`select` → `string`, `confirm` → `boolean`, `multiselect` → `string[]`, `integer` → `i64`, `number` → `f64`. Every options object requires a `message`; the rest are optional (`default`, `help`, `placeholder`, `minLength`/`maxLength`, `pattern`/`patternMessage` for `input`, `choices` for `select`/`multiselect`, `pageSize`, `min`/`max` for `integer`/`number`, `confirm`/`confirmMessage` for `password`, `yes`/`no` labels for `confirm`, `required` for `multiselect`). Validation is enforced at the prompt: `integer`/`number` reject non-numeric input and out-of-range values and re-ask until valid; `input` enforces the length bounds; `pattern` (a `RegExp`) requires the answer to match, showing `patternMessage` otherwise; `multiselect` with `required: true` needs at least one selection.

`confirm` renders as an arrow-navigable Yes/No selection (relabel with `yes`/`no`, e.g. `yes: "Sim", no: "Não"`); `default: true` starts the cursor on the affirmative option. `password` masks input with `*`, and `confirm: true` asks a second time to verify (customizable with `confirmMessage`).

The prompt UI renders on **stderr** (interactive chrome, like `git`/`npm`), keeping **stdout** clean for the program's own `console.log` output — so `answer=$(program)` captures only real output, never the question text. `tyrus:cli` is importable from any target, but a prompt needs an interactive terminal: with no TTY (a pipe, a redirect, or CI) the prompt aborts with a clear message on stderr and a non-zero exit, and cancelling a prompt (Ctrl-C) does the same.

### HTTP server

The native `tyrus:http` module provides a method-aware router. Routes use declarative option objects: schemas live in ordinary tyrus interfaces, the route points at those schemas, and the native runtime handles routing and concurrent HTTP connections asynchronously.

```typescript
import { createRouter, HttpError, HttpReply, HttpStatus } from "tyrus:http";

interface HealthResponse {
    status: string;
}

const app: HttpRouter = createRouter();
app.cors({
    origin: ["http://localhost:5173"],
    methods: ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"],
    allowedHeaders: ["Content-Type", "Authorization"],
    exposedHeaders: [],
    credentials: true,
    maxAge: 86400
});
app.get("/health", {
    response: {
        200: HealthResponse
    },
    handler: (request, reply) => {
        reply.status(HttpStatus.Ok).send({ status: "ok" });
    }
});
app.listen(3333);
```

`HttpStatus` is a native enum exported by `tyrus:http`. It provides named HTTP status constants such as `HttpStatus.Ok`, `HttpStatus.Created`, `HttpStatus.NoContent`, `HttpStatus.BadRequest`, `HttpStatus.NotFound`, and `HttpStatus.InternalServerError`.

`HttpReply<T>` is the typed response helper used by controllers. HTTP route handlers may be synchronous with `(request, reply): void` or asynchronous with `(request, reply): Promise<void>`; an async inline handler may omit the return annotation and infer `Promise<void>`. The HTTP runtime waits for the returned Promise without blocking an Axum worker before finalizing the response. Controllers send responses with one reply chain such as `return reply.status(HttpStatus.X).send(value)`. `reply.status(HttpStatus.X).send(value)` validates `value` against the route response schema before sending it. `HttpStatus.NoContent` uses `send()` with no body.

Reply metadata can be prepared before the status/send pair with `reply.setCookie(name, value)` and `reply.clearCookie(name)`, for example `reply.setCookie("session", token).status(HttpStatus.Ok).send(data)`. Cookie options are not part of this phase yet.

`HttpError` is the expected HTTP error value exported by `tyrus:http`. Controllers end expected error paths with `reply.error(HttpError.NotFound("User not found"))` or `reply.error(HttpError.custom(HttpStatus.Conflict, "email_already_exists", "Email already exists"))`. The runtime sends expected errors as JSON with `statusCode`, `error`, and `message`, and `HttpError.custom` validates literal `errorCode` values as snake_case ASCII. Unexpected handler failures are logged to stderr and returned to the client as a generic `500` JSON error without internal details.

The checker verifies controller flow before and after suspension: every success path must send a response, `reply.status(...)` must be followed by `.send(...)`, and each handler can call `status()` and `send()` only once.

Custom response headers are not configurable in this API phase; HTTP responses are sent as JSON with the default JSON content type.

`HttpRouter` supports `get`, `post`, `put`, `patch`, `delete`, `head`, `options`, `connect`, `trace`, and `all`. The public route API expects `router.method(path, options)`, where `options.handler` is required and `options.response` declares the status-code response schemas. The old `router.method(path, handler)` form is no longer the public API.

Route options may declare `params`, `query`, `headers`, `cookies`, and `body` schemas. The runtime extracts those request parts before the controller runs, parses them as flat JSON-compatible objects, and returns a structured HTTP `400` response with `statusCode`, `error`, `message`, and `issues` when parsing, conversion, or Validator Decorations fail. Path params use `:name` route segments and must match the `params` schema.

Route options may also include a typed `config` object with per-route settings. Both `config` and each of its keys are optional, but a key that is present must be complete. `config.bodyLimit` is a string byte size that overrides the server default request body limit (2 MB): sizes follow the `bytesize` convention where decimal units (`kb`, `mb`, `gb`) are powers of 1000 and binary units (`kib`, `mib`, `gib`) are powers of 1024, and `"off"` disables the limit entirely (accepting any body size — a deliberate denial-of-service tradeoff, use it only for trusted internal routes). A request body over the effective limit is rejected with HTTP `413`. `config.rateLimit` declares `max` (an integer request count) and `timeWindow` (a duration string such as `"1m"`, `"30s"`, `"500ms"`, or the verbose `"10 seconds"`); both keys are required when `rateLimit` is present. The `bodyLimit` and `timeWindow` string formats are validated at compile time. `config.rateLimit` is validated but not yet enforced at runtime.

```typescript
app.post("/users/:id", {
    params: UserParams,
    body: CreateUserBody,
    response: { 201: CreatedUserResponse },
    config: {
        bodyLimit: "5mb",
        rateLimit: { max: 20, timeWindow: "1 minute" },
    },
    handler: createUserHandler,
});
```

```typescript
interface UserParams {
    id: string;
}

interface CreateUserBody {
    name: string;
}

interface UserResponse {
    id: string;
    name: string;
}

type CreateUserRequest = {
    params: UserParams;
    body: CreateUserBody;
};

const createUser = (request: CreateUserRequest, reply: HttpReply<UserResponse>): void => {
    reply.status(HttpStatus.Created).send({ id: request.params.id, name: request.body.name });
};

app.post("/users/:id", {
    params: UserParams,
    body: CreateUserBody,
    response: { 201: UserResponse },
    handler: createUser
});
```

Named handlers are recommended for controllers, tests, and reuse. Inline handlers are also supported for small routes:

```typescript
app.get("/users/:id", {
    params: UserParams,
    response: { 200: UserResponse },
    handler: (request, reply) => {
        reply.status(HttpStatus.Ok).send({ id: request.params.id, name: "Ada" });
    }
});
```

`cors` installs CORS middleware over the complete router. Origins, methods, and header names use typed string arrays. `exposedHeaders` may be empty and `maxAge` uses seconds. Wildcards are accepted as `["*"]`, but cannot be combined with `credentials: true`, in accordance with browser CORS rules. Preflight `OPTIONS` requests are handled by the middleware before route dispatch.

On successful startup, the server prints a terminal-linkable URL:

```text
Server started at http://localhost:3333
```

If the address is already occupied, startup fails with a specific message:

```text
error: http://localhost:3333 is already in use
```

Run the program and request it with:

```bash
curl -i http://127.0.0.1:3333/health
```

The generated executable links the native `tyrus-runtime` static library. The runtime validates the port and route paths, limits request bodies to 1 MiB, uses `application/json; charset=utf-8` responses, and calculates transport headers natively. `./scripts/tyrus` builds and installs the compiler and this runtime together.

#### HTTP diagnostics and API lint rules

The compiler and `tyrus-lint` share the same resolved analysis before diagnostics reach the terminal or the Language Server. HTTP handlers use stable diagnostic codes: `http-reply-required` when a route handler does not accept the required `reply` parameter, `http-missing-response` when a success path can return without sending a response, `http-missing-send` when `reply.status(...)` is not completed with `.send(...)`, `http-response-already-sent` when a handler sends more than one response, `http-status-already-set` when the status is assigned more than once, `http-no-raw-status-code` when `reply.status(200)` is used instead of `reply.status(HttpStatus.Ok)`, and `http-invalid-error-code` when `HttpError.custom` receives an invalid literal `errorCode`.

API architecture lint rules are configured through `tyrus-lint.json`. Implemented API rules include `route-no-business-logic`, `controller-no-try-catch`, `service-no-reply`, `repository-no-http-error`, `no-layer-skip`, `no-upward-imports`, `api-no-verb-in-path`, `api-prefer-resource-nouns`, `api-prefer-plural-resources`, and `http-no-raw-status-code`. Database-specific repository rules are intentionally deferred until the native database API is defined.

OpenAPI, Swagger UI, Redis, and cache integrations are not part of this HTTP phase. They remain separate roadmap items so the public HTTP contract can stabilize first.

### Cryptography (`tyrus:crypto`)

`tyrus:crypto` exposes `encodeUtf8`, `decodeUtf8`, `timingSafeEqual`, `digest`, `hmac`, `rand`, `cipher`, `argon2`, and `jwt`. Digest and HMAC accept both strings and byte arrays; incremental digest handles are released automatically at the end of their lexical scope, while `dispose()` permits deterministic early release. `timingSafeEqual` compares equal-length byte sequences without content-dependent early exit, but intentionally reveals whether lengths differ.

AES encryption uses 32-byte keys, a fresh CSPRNG nonce, authenticated optional AAD, and a versioned native envelope. Use `decryptText` only for UTF-8 plaintext and `decryptBytes` for arbitrary binary data. Authentication is completed before plaintext is returned. Inputs are limited to 64 MiB and `randomBytes` is limited to 16 MiB.

Argon2id runs asynchronously on a bounded blocking pool with default parameters (`m=65536`, `t=3`, `p=4`, 16-byte salt, 32-byte output), accepts text or binary passwords up to 1,024 bytes, limits PHC strings to 4 KiB, rejects excessive concurrency, and provides `argon2.needsRehash(hash)` for profile migration. `argon2.hash(password, options?)` accepts bounded `memoryCost`, `timeCost`, `parallelism`, `type: argon2.argon2id`, and a non-empty binary `secret` up to 1,024 bytes; `argon2.verify(hash, password, { secret })` uses the same pepper. Peppered hashes carry a non-secret authenticated marker, so omitting `secret` during verification rejects the Promise with `ERR_CRYPTO_ARGON2_PEPPER_REQUIRED` instead of silently returning `false`. Applications must store and rotate pepper separately from password hashes.

JWT signing supports typed claim objects with `string`, `boolean`, finite `f32`/`f64`, and `i32`/`i64`/`u32`/`u64` fields, HS256/384/512 with 32-to-65,536-byte secrets, and RS256/384/512, ES256/384, or EdDSA with private PEM keys. `jwt.sign` infers the claim type; `jwt.verify<T>`, `jwt.verifyWithJwks<T>`, and `jwt.decodeUnverified<T>` require an explicit claim type, parse each payload once, validate every declared field and numeric range, and report `ERR_CRYPTO_JWT_INVALID_CLAIMS` for an incompatible payload. Verification accepts symmetric secrets, public PEM keys, or asymmetric public JWK JSON and requires an explicit algorithm allowlist for every algorithm other than the HS256 default; symmetric `oct` JWK values are rejected from the public-key and JWKS paths. Options cover expiration, not-before time, timestamp, issuer, audience, subject, JWT/key identifiers, clock tolerance, and maximum age; `exp` and `nbf` are enforced when present, and configured issuer, audience, or subject constraints require the corresponding claim to be present and match. Tokens containing a JOSE `crit` header are rejected because the runtime does not implement critical header extensions. `fetchJwks` enforces HTTPS port 443, public DNS destinations pinned against rebinding, disabled proxies/redirects, time and body/key limits, asymmetric public keys with unique `kid` values, and a bounded ten-minute single-flight cache; `{ forceRefresh: true }` provides a controlled rotation refresh, and `verifyWithJwks` requires exactly one metadata-compatible asymmetric public key. `decodeUnverified` checks shape but does not authenticate a token, so its result must never be trusted for authorization.

Synchronous cryptographic failures caused by untrusted input throw a catchable `Error` whose `message` is a stable `ERR_CRYPTO_*` code, while asynchronous operations reject their `Promise`; uncaught failures still terminate with a non-zero status and write the code to stderr. Secret-bearing temporary buffers are zeroized on a best-effort basis, but callers remain responsible for key lifecycle, rotation, access control, and choosing an appropriate protocol. MD5 exists only for legacy compatibility and must not be used for signatures, passwords, or security decisions.

### Interfaces, types, and objects

tyrus uses TypeScript-style `interface` declarations as native nominal structs. Object literals and field access keep familiar TypeScript syntax, while the compiler gives each interface a stable LLVM struct layout:

```typescript
interface User {
    readonly id: i32;  // compile-time read-only field
    name: string;
    nickname?: string;
    active: boolean;
}

const user: User = {
    id: 1,
    name: 'Ada',
    active: true
};

console.log(user.name);

const renamed: User = {
    ...user,
    name: "Grace",
};
```

When a field's value is a local variable with the same name, write the name once — `{ name }` is shorthand for `{ name: name }`, and mixes freely with explicit `key: value` fields and with a spread update:

```typescript
const id: i32 = 2;
const name: string = "Grace";
const active: boolean = true;
const shorthand: User = { id, name, active };
```

Unlike TypeScript interfaces, tyrus interfaces are concrete native product types, not erased structural-only contracts. TypeScript accepts assignment or function arguments structurally when the required fields are present; tyrus treats each interface name as a distinct native struct type:

```typescript
interface SummaryUser {
    id: i32;
}

interface CompleteUser {
    id: i32;
    name: string;
}

const printId = (user: SummaryUser): void => {
    console.log(user.id);
};

const complete: CompleteUser = { id: 99, name: "TitenQ" };

// TypeScript accepts this structurally, but tyrus rejects it:
// printId(complete);

const summary: SummaryUser = { id: complete.id };
printId(summary);
```

Two patterns replace structural subtyping. To adapt a value of a wider interface to a narrower one, build the target explicitly from its fields (like `summary` above). To hold values of several shapes in one collection, use a tagged union with a literal discriminant and `match` — it keeps every variant's fields and stays exhaustive, instead of relying on a shared base type:

```typescript
type User =
    | { kind: "admin"; name: string; permissions: string }
    | { kind: "guest"; name: string; expiresAt: i64 };

const nameOf = (user: User): string => {
    match (user) {
        { kind: "admin", name } => { return name; }
        ({ kind: "guest", name }) => { return name; }
    }
    return "";
};

const users: User[] = [
    { kind: "admin", name: "Ada", permissions: "root" },
    { kind: "guest", name: "Bob", expiresAt: 999 },
];
```

Fields can be marked `readonly` to prevent reassignment after initialization or with `?` to make them optional. Reading an optional field produces `T?`, so the value must be handled with the same null-safety rules as any other optional value. Object literals are checked for missing, extra, and incorrectly typed fields, and `{ ...object, key: value }` creates an immutable update with the same interface layout as the source object. Field-level validation metadata is covered separately in [Validator Decorations](#validator-decorations).

A field can be assigned in place with `object.field = value` (and the compound forms such as `+=`), including through nested receivers like `line.start.x = 42` and indexed elements like `points[0].x = 99`. In-place assignment requires a mutable binding: a `const` binding is deeply immutable, and a `readonly` field or a value of a `readonly` type rejects the write at compile time. In-place field mutation is currently lowered for `Copy`-typed fields (numbers, booleans, chars); to replace a heap field such as a `string`, an array, or a nested object, build a new value with `{ ...object, key: value }`.

```typescript
interface Point {
    x: i64;
    y: i64;
}

let point: Point = { x: 1, y: 2 };
point.x = 10;   // in-place field assignment
point.y += 5;   // compound assignment on a Copy field
```

A named object type can also be declared with a `type` alias. The two forms are equivalent — they produce the same native struct layout and nominal type — so use whichever reads better. The formatter preserves the form you write rather than rewriting one into the other:

```typescript
// These two declarations are equivalent:
type Point = {
    x: i32;
    y: i32;
};

interface Point {
    x: i32;
    y: i32;
}
```

A `type` alias is not limited to object shapes — it can name any type, such as a union of variants:

```typescript
type Key = string | number;
```

See [Union types](#union-types) for how unions are checked and narrowed.

### Type utilities (compile-time)

The type system is structural and resolved entirely by the compiler. These are the type-level tools you can use:

| Feature | What it is for | How to use |
|---------|----------------|------------|
| Generic interfaces and aliases | Define a type parameterized by other types, so one definition serves many concrete types. | Declare `interface Container<T> { value: T; }` or `type Pair<A, B> = [A, B];`, then apply with type arguments: `Container<i32>`, `Pair<i32, string>`. |
| `interface B extends A, C` | Reuse fields — `B` includes every field of the interfaces it extends. | `interface Admin extends User, Timestamps { role: string; }`. |
| `keyof T` | Get the property names of an object type as a union of string literals. | `keyof User` is `"name" \| "age"`. |
| Literal unions (`"a" \| "b"`) | Restrict a value to a fixed set of literals. | `const c: "a" \| "b" = "a";`. |
| `Partial<T>` | Make every field of `T` optional. | `type Patch = Partial<User>;`. |
| `Required<T>` | Make every field of `T` required (remove `?`). | `type Full = Required<Patch>;`. |
| `Readonly<T>` | Make every field of `T` read-only. | `type Frozen = Readonly<User>;`. |
| `Pick<T, K>` | Keep only the chosen keys of `T`. | `Pick<User, "name">`. `K` is a key or union of literal keys. |
| `Omit<T, K>` | Drop the chosen keys of `T`. | `Omit<User, "age">`. |
| `Record<K, T>` (literal keys) | Build an object with fixed keys, each of type `T`. | `Record<"active" \| "admin", boolean>`. |
| Conditional types | Choose a type depending on whether `T` is assignable to a bound; distributes over unions. | `type IsText<T> = T extends string ? boolean : i32;`. |
| `infer R` | Capture part of a type inside the `extends` clause. | `T extends (i32) => infer R ? R : never`. |
| `ReturnType<T>` | The return type of a function type. | `ReturnType<Handler>`. |
| `Parameters<T>` | The parameter types of a function type, as a tuple. | `Parameters<Handler>`. |
| `Exclude<T, U>` | Remove from `T` the members assignable to `U`. | `Exclude<"a" \| "b" \| "c", "b">` is `"a" \| "c"`. |
| `Extract<T, U>` | Keep only the members of `T` assignable to `U`. | `Extract<Level, "low" \| "high">`. |

The types you declare yourself (like `Container<T>` or `Pair<A, B>` below) are illustrations of *how to declare* a generic — they are not built-in. `Partial`, `Pick`, `Record`, `ReturnType` and the other names in the table are provided by the language; you only apply them. For `ReturnType`/`Parameters`, give the function type through an alias (`type Handler = (i32) => string;`).

```typescript
interface Container<T> {
    value: T;
}

type Pair<A, B> = [A, B];

interface User {
    name: string;
    age: i32;
}

interface Timestamps {
    createdAt: i64;
}

interface Admin extends User, Timestamps {
    role: string;
}

const boxed: Container<i32> = { value: 7 };
const pair: Pair<i32, string> = [1, "one"];
const admin: Admin = { name: "Ada", age: 36, createdAt: 100, role: "root" };

type UserKey = keyof User; // "name" | "age"
const key: UserKey = "name";

type Patch = Partial<User>;         // every field optional
type NameOnly = Pick<User, "name">; // only the chosen keys
type WithoutAge = Omit<User, "age">;

type Handler = (i32) => string;
type Result = ReturnType<Handler>;  // string
type Args = Parameters<Handler>;    // [i32]
type Level = "low" | "medium" | "high";
type Safe = Exclude<Level, "low">;  // "medium" | "high"
type IsText<T> = T extends string ? boolean : i32; // conditional + infer engine
```

#### Dynamic maps — `Record<string, T>`

When the keys are open (`Record<string, T>` instead of a literal-key union), the value is a real runtime hash map with string keys. A lookup returns `T?`, because a key may be absent at run time. Create it with a map literal (use `let` to mutate it afterwards), read and write entries by index, and query it with `size`, `has`, `delete` and `keys`.

| Operation | What it does | Result |
|-----------|--------------|--------|
| `m["k"]` | Read the value at a key. | `T?` (`null` when absent) |
| `m["k"] = v` | Insert or overwrite an entry. | — |
| `m.size` | Number of entries. | `usize` |
| `m.has("k")` | Whether the key is present. | `boolean` |
| `m.delete("k")` | Remove the key, reporting whether it existed. | `boolean` |
| `m.keys()` | The keys, ready to iterate. | `string[]` |

```typescript
let stock: Record<string, i32> = { apples: 3, pears: 5 };
stock["bananas"] = 12; // insert

const apples: i32? = stock["apples"]; // T? — narrow before use
console.log(stock["oranges"] ?? 0);   // fallback for a missing key
console.log(stock.size);              // 3
console.log(stock.has("pears"));      // true
console.log(stock.delete("pears"));   // true

for (const item of stock.keys()) {
    const quantity: i32? = stock[item];
    
    if (quantity) {
        console.log(quantity);
    }
}
```

### Collections — `Set` and `Map`

`Set<T>` and `Map<K, V>` are runtime collections backed by native hash structures that preserve insertion order. Keys and set elements may be a string or a numeric or boolean type. Iterate a set with `for...of` over its values, and a map with `for...of` over its `[key, value]` entries.

**`Set<T>`** — a collection of unique values.

| Operation | What it does | Result |
|-----------|--------------|--------|
| `new Set<T>()` / `new Set([...])` | Create an empty set or one seeded from an array (duplicates dropped). | `Set<T>` |
| `s.add(v)` | Add a value (ignored if already present). | `Set<T>` |
| `s.has(v)` / `s.delete(v)` | Test or remove membership. | `boolean` |
| `s.size` | Number of elements. | `usize` |
| `s.values()` | The elements, in insertion order. | `T[]` |

```typescript
let seen: Set<i32> = new Set([1, 2, 2, 3]);
seen.add(4);
console.log(seen.size);       // 4
console.log(seen.has(2));     // true
for (const value of seen) {
    console.log(value);
}
```

**`Map<K, V>`** — keyed entries with the JavaScript `Map` API. (`Record<string, T>` above shares the same backend but is created from a literal and indexed with `m["k"]`.)

| Operation | What it does | Result |
|-----------|--------------|--------|
| `new Map<K, V>()` / `new Map([[k, v], ...])` | Create an empty map or one seeded from entry pairs. | `Map<K, V>` |
| `m.set(k, v)` | Insert or overwrite an entry. | `Map<K, V>` |
| `m.get(k)` | Read a value. | `V?` (`null` when absent) |
| `m.has(k)` / `m.delete(k)` | Test or remove a key. | `boolean` |
| `m.size` | Number of entries. | `usize` |
| `m.keys()` / `m.values()` / `m.entries()` | Keys, values, or `[key, value]` pairs, in insertion order. | `K[]` / `V[]` / `[K, V][]` |

```typescript
let scores: Map<string, i32> = new Map<string, i32>();
scores.set("ada", 10);
scores.set("linus", 20);

const ada: i32? = scores.get("ada"); // V? — narrow before use
console.log(scores.size);            // 2

for (const entry of scores) {
    console.log(entry[0]); // key
    console.log(entry[1]); // value
}

// Keys are not limited to strings.
let byId: Map<i32, string> = new Map<i32, string>();
byId.set(7, "seven");
console.log(byId.get(7) ?? "missing");
```

### Validator Decorations

Validator Decorations are native validation annotations for tyrus. They can be attached to `interface` fields, object type fields, and function parameters. The compiler parses them as first-class metadata and checks that each validator exists, is used on a compatible type, and receives literal arguments of the expected kind.

Validation runs in two places:

- **Compile time:** when the compiler can see a literal value, such as a typed object literal or a literal argument passed to a decorated function parameter, it validates the value during semantic analysis and emits `error[validator-decorations-failed]` on the offending literal.
- **Runtime:** when the value is dynamic, codegen emits checks for decorated parameters, object literals, and object updates. A failed check throws a `ValidationError`, so the enclosing function must either catch it or declare `throws ValidationError`.

A validator on an optional target applies to the value it carries, so it runs only when the value is present. An absent optional passes every validator except `@required`/`@notNull`, which test presence itself.

```typescript
interface UserInput {
    @minLength(3)
    name: string;

    @maxLength(80, "display name accepts at most 80 characters")
    displayName: string;

    @email()
    primaryEmail: string;

    @email("invalid e-mail")
    recoveryEmail: string;

    @min(18)
    age: i32;

    @min(18, "guardian age must be at least 18")
    guardianAge: i32;
}

const divide = (a: f64, @notEqual(0) b: f64): f64 => a / b;
const safeDivide = (a: f64, @notEqual(0, "division by zero is not allowed") b: f64): f64 => a / b;
```

Decorators can be written with no custom message, in which case tyrus uses the validator's default message, or with a final string argument that overrides that message:

```typescript
interface ContactInput {
    @email()
    primaryEmail: string;

    @email("invalid e-mail")
    recoveryEmail: string;
}
```

Default messages are stable and are used by diagnostics, hover, and runtime validation output unless a custom message is provided.

Invalid decorators produce stable diagnostics such as `validator-decorations-unknown`, `validator-decorations-invalid-target`, and `validator-decorations-invalid-argument`. Repeated or incompatible validators on the same target produce `validator-decorations-redundant` and `validator-decorations-contradictory` errors.

Compile-time validation example:

```typescript
interface ProductFilter {
    @min(5)
    limit: i32;
}

const filter: ProductFilter = {
    limit: 3, // error[validator-decorations-failed]: `@min(5)` failed for `limit`: value must be greater than or equal to 5
};
```

Runtime validation example:

```typescript
interface ProductFilter {
    @min(5)
    pageSize: i32;

    @maxLength(40)
    label?: string;
}

const buildFilter = (pageSize: i32): ProductFilter throws ValidationError => {
    return { pageSize: pageSize };
};

const divide = (a: f64, @notEqual(0) b: f64): f64 throws ValidationError => a / b;

const readPageSize = (): i32 => 3;

const main = (): void => {
    try {
        const filter: ProductFilter = buildFilter(readPageSize());
        console.log(filter.pageSize);
    } catch (error: ValidationError) {
        // Every failed validator is reported, not just the first one.
        console.log(error.issues.length);
        console.log(error.issues[0].target, error.issues[0].validator);
    }
};
```

`label` is optional, so `@maxLength(40)` applies only when a label is present; omitting it is not a validation failure.

Before codegen emits runtime checks, tyrus normalizes the decorator list. Exact duplicates are emitted once, and repeated bounds keep only the strictest useful constraint, such as `@min(5)` over `@min(1)`. Semantic facts from validators are also reused when they are objective: for example, `@notEqual(0)` on a numeric parameter lets codegen avoid a redundant integer division-by-zero check for that same parameter.

Dynamic Validator Decoration failures throw `ValidationError`. Its read-only `issues` array is always present and contains at least one `ValidationIssue`, so callers use the same handling for a single failure and for several failures detected by one validation operation. Each issue target is a deterministic logical path: nested fields use dot notation such as `profile.address.zipCode`, and array elements include their zero-based index such as `members[0].address.zipCode`. The path is rooted at the value the operation validates, so building a nested object into its own variable first makes that construction a validation operation of its own and its issues are rooted there (`zipCode`, not `members[0].address.zipCode`). Decorated functions implicitly declare `ValidationError`; intermediate functions must catch it or propagate it with `throws ValidationError`. The `main` function cannot declare `throws`, so every reachable error must be handled before the application boundary. Typed `.env` startup validation remains fatal because the application cannot start safely with invalid configuration.

One operation aggregates every failure before throwing: object creation and updates collect issues across decorated fields, while decorated calls collect issues across decorated parameters. Issues preserve declaration and evaluation order; separate operations produce separate errors.

The caught error owns its issue storage. Iteration inside `catch` releases that storage automatically afterward, while a direct move or return of `error.issues` transfers ownership to the resulting array.

```typescript
interface SignupInput {
    @minLength(3)
    username: string;

    @email()
    email: string;
}

const readUsername = (): string => "a";
const readEmail = (): string => "invalid";

const buildSignup = (): SignupInput throws ValidationError => {
    return {
        username: readUsername(),
        email: readEmail(),
    };
};

const main = (): void => {
    try {
        const input: SignupInput = buildSignup();
        console.log(input.username);
    } catch (error: ValidationError) {
        for (const issue of error.issues) {
            console.log(issue.target);
            console.log(issue.message);
        }
    }
};
```

The current runtime implementation covers numeric validators, direct string validators, `@regex`, common string format validators, array length validators, array uniqueness for primitive and string arrays, membership validators for primitive and string values, optional presence validators, and typed `.env` startup validation. HTTP payload validation remains in the HTTP roadmap.

#### Numeric validators

```typescript
interface NumericRules {
    @min(1)
    page: i32;

    @max(100)
    pageSize: i32;

    @range(1, 100)
    percentage: i32;

    @positive()
    amount: f64;

    @negative()
    debt: f64;

    @nonNegative()
    offset: i32;

    @nonPositive()
    balance: i32;

    @multipleOf(5)
    step: i32;

    @powerOfTwo()
    capacity: i32;

    @integer()
    count: f64;

    @safeInteger()
    identifier: f64;

    @port()
    port: i32;
}
```

| Validator | Target | Default message |
| --- | --- | --- |
| `@min(number, string?)` | numeric | `value must be greater than or equal to <number>` |
| `@max(number, string?)` | numeric | `value must be less than or equal to <number>` |
| `@range(number, number, string?)` | numeric | `value must be between <min> and <max>` |
| `@positive(string?)` | numeric | `value must be positive` |
| `@negative(string?)` | numeric | `value must be negative` |
| `@nonNegative(string?)` | numeric | `value must be non-negative` |
| `@nonPositive(string?)` | numeric | `value must be non-positive` |
| `@multipleOf(number, string?)` | numeric | `value must be a multiple of <number>` |
| `@powerOfTwo(string?)` | integer | `value must be a power of two` |
| `@integer(string?)` | numeric | `value must be an integer` |
| `@safeInteger(string?)` | numeric | `value must be a safe integer` |
| `@port(string?)` | integer | `value must be a registered port between 1024 and 49151` |
| `@statusCode(string?)` | integer | `value must be a valid HTTP status code between 100 and 599` |

#### String validators

```typescript
interface StringRules {
    @minLength(3)
    name: string;

    @maxLength(80, "display name accepts at most 80 characters")
    displayName: string;

    @length(2)
    state: string;

    @notEmpty()
    title: string;

    @notBlank()
    description: string;

    @isTrimmed()
    slug: string;

    @isLowercase()
    username: string;

    @isUppercase()
    code: string;

    @startsWith("SKU-")
    sku: string;

    @endsWith(".com")
    domain: string;

    @includes("@")
    account: string;

    @regex(/^[a-z0-9-]+$/)
    path: string;
}
```

| Validator | Target | Default message |
| --- | --- | --- |
| `@minLength(integer, string?)` | string | `value must contain at least <integer> characters` |
| `@maxLength(integer, string?)` | string | `value must contain at most <integer> characters` |
| `@length(integer, string?)` | string | `value must have exactly <integer> characters` |
| `@notEmpty(string?)` | string | `value must not be empty` |
| `@notBlank(string?)` | string | `value must not be blank` |
| `@isTrimmed(string?)` | string | `value must already be trimmed` |
| `@isLowercase(string?)` | string | `value must already be lowercase` |
| `@isUppercase(string?)` | string | `value must already be uppercase` |
| `@startsWith(string)` | string | `value must start with <string>` |
| `@endsWith(string)` | string | `value must end with <string>` |
| `@includes(string)` | string | `value must include <string>` |
| `@regex(RegExp, string?)` | string | `value must match <pattern>` |

`@regex(/pattern/flags)` uses a native regular expression engine with predictable performance. Regex literals are part of the tyrus language and use TypeScript-style `/pattern/flags` syntax; their type is `RegExp`. Supported flags are `i`, `m`, `s`, and `x`; unsupported JavaScript flags are rejected by the compiler. Common JavaScript-style regular expression constructs are supported, including anchors, character classes, groups, alternation, and quantifiers. Look-ahead, look-behind, and backreferences are intentionally not supported.

#### String format validators

```typescript
interface ContactRules {
    @email()
    email: string;

    @url()
    website: string;

    @uuid(7)
    id: string;

    @ip()
    ipAddress: string;

    @ipv4()
    ipv4Address: string;

    @ipv6()
    ipv6Address: string;

    @e164()
    phone: string;

    @cep()
    postalCode: string;

    @cpf()
    cpf: string;

    @cnpj()
    cnpj: string;
}
```

| Validator | Target | Default message |
| --- | --- | --- |
| `@email(string?)` | string | `value must be a valid e-mail address` |
| `@url(string?)` | string | `value must be a valid URL` |
| `@uuid(integer?, string?)` | string | `value must be a valid UUID version <integer>` when a version is provided; otherwise `value must be a valid UUID` |
| `@ip(string?)` | string | `value must be a valid IP address` |
| `@ipv4(string?)` | string | `value must be a valid IPv4 address` |
| `@ipv6(string?)` | string | `value must be a valid IPv6 address` |
| `@e164(string?)` | string | `value must be a valid E.164 phone number` |
| `@cep(string?)` | string | `value must be a valid Brazilian postal code` |
| `@cpf(string?)` | string | `value must be a valid Brazilian CPF` |
| `@cnpj(string?)` | string | `value must be a valid Brazilian CNPJ` |

`@email` validates a practical ASCII subset: one `@`, non-empty local part and domain, no whitespace or control characters, no consecutive dots, domain labels that do not start or end with `-`, and a TLD with at least two characters. `@cep` accepts `00000000` and `00000-000`. `@cpf` accepts `00000000000` and `000.000.000-00`, rejects repeated digit sequences, and validates both check digits. `@cnpj` accepts numeric and alphanumeric CNPJ values in compact (`AAAAAAAAAAAA00`) or masked (`AA.AAA.AAA/AAAA-00`) form; the first 12 characters may be ASCII alphanumeric, while the final 2 characters must be numeric check digits.

#### Arrays, equality, and presence

```typescript
interface Point {
    x: i32;
    y: i32;
}

interface SearchRules {
    @minItems(1)
    tags: string[];

    @maxItems(10)
    selectedIds: i32[];

    @lengthItems(3)
    values: f64[];

    @notEmptyItems()
    items: string[];

    @unique()
    slugs: string[];

    @unique()
    points: Point[];

    @unique()
    coordinates: [i32, i32][];

    @in(["admin", "user"])
    role: string;

    @notIn(["root"])
    username: string;

    @equal("active")
    status: string;

    @notEqual("deleted")
    state: string;

    @notNull()
    token: string?;

    @optional()
    couponCode: string?;

    @required()
    externalId: string;
}
```

| Validator | Target | Default message |
| --- | --- | --- |
| `@minItems(integer, string?)` | array | `array must contain at least <integer> items` |
| `@maxItems(integer, string?)` | array | `array must contain at most <integer> items` |
| `@lengthItems(integer, string?)` | array | `array must contain exactly <integer> items` |
| `@notEmptyItems(string?)` | array | `array must not be empty` |
| `@unique(string?)` | array | `array items must be unique` |
| `@in(array, string?)` | any | `value must be one of <array>` |
| `@notIn(array, string?)` | any | `value must not be one of <array>` |
| `@equal(primitive, string?)` | any | `value must be equal to <primitive>` |
| `@notEqual(primitive, string?)` | any | `value must be different from <primitive>` |
| `@notNull(string?)` | optional | `value must not be null` |
| `@optional()` | optional | `value is optional` |
| `@required(string?)` | any | `value is required` |

Array length validators (`@minItems`, `@maxItems`, `@lengthItems`, and `@notEmptyItems`) run both in compile-time literal validation and in runtime checks for dynamic values. Optional presence validators (`@notNull` and `@required`) also emit runtime checks when the stored value is optional. Runtime checks for `@in` and `@notIn` support primitive and string values.

A numeric validator is checked in the arithmetic of the type it decorates: an `i64` field is compared as an integer and an `f64` field as a float. A whole number past 2^53 therefore keeps its exact value, and the compile-time verdict always agrees with the check emitted for the same value. `@port`, `@powerOfTwo`, and `@statusCode` target integer types only, because their rules have no reading on a fractional value.

`@unique` compares elements by value, so it accepts arrays of numbers, strings, booleans, enums, tuples, object types, and named interfaces whose fields are themselves compared by value. An array of arrays is rejected at compile time: arrays are compared by address, so `[[1, 2], [1, 2]]` would be reported as unique.

`@in` and `@notIn` accept either an inline homogeneous array or a module-level `const` array that can be fully resolved at compile time. Enum members may be used in those arrays, which keeps the allowed values aligned with the enum without duplicating their underlying literals. Runtime variables, `let` bindings, function calls, and values loaded from an API are intentionally rejected because decoration arguments define compile-time validation metadata. Typed `.env` schemas have no tyrus import or symbol scope, so they continue to use inline arrays.

```typescript
enum Role: string {
    Admin = "admin",
    User = "user",
}

const allowedRoles: Role[] = [Role.Admin, Role.User];

const authorize = (@in(allowedRoles) role: Role): void => {
    console.log(role);
};
```

`@optional()` is metadata for nullable `T?` values at external boundaries. It is the counterpart of `@required()` and never aborts by itself; it does not make the `null` literal a valid way to populate an object field.

The Language Server offers validator autocomplete after `@` and hover documentation with each validator signature, default message, and concrete message when the decorator arguments are known.

### Enums

tyrus uses TypeScript-style `enum` declarations, but lowers them like the modern `const` + `as const` pattern: each member becomes a native constant and the enum name is a closed nominal type. There is no runtime object — members are compiled directly to their underlying value.

A nominal enum has no explicit values; members receive automatic `i32` discriminants and never convert implicitly to an integer:

```typescript
enum Status {
    Success,
    Error,
    Pending,
}

const state: Status = Status.Pending;
```

A primitive enum infers its representation from the member values — `i32` for integers, `string` for strings, and `boolean` for booleans:

```typescript
enum HttpStatus {
    Ok = 200,
    NotFound = 404,
}

enum Role {
    Admin = "admin",
    User = "user",
}

enum FeatureFlag {
    Enabled = true,
    Disabled = false,
}
```

The representation can also be declared explicitly. The allowed types are any fixed-width integer (`i8` to `i128`, `u8` to `u128`), `string`, and `boolean`; floats are not allowed, and neither are `isize`/`usize`, whose width would change with the target machine. A protocol code can therefore live in a single byte with `enum Opcode: u8`:

```typescript
enum Permission: i64 {
    Read = 1,
    Write = 2,
    Admin = 4,
}
```

Enums are validated for safety:

- Members must be homogeneous — mixing integers, strings, and booleans is an error (`E0702`).
- A primitive enum cannot mix automatic and valued members (`E0703`).
- Float values are rejected (`E0701`).
- A member value that does not fit the enum's representation is rejected (`E0705`): an inferred `i32` value suggests `i64` or `i128`, and a declared representation reports its own bounds.
- There is no implicit conversion from an enum to its underlying primitive. An enum is **not** assignable to its representation type, so `const s: string =   Role.Admin;` is an error — unwrap it with an explicit `as` cast   (`const s: string = Role.Admin as string;`).

`console.log` prints an enum directly by its underlying value, just like TypeScript, so no cast is needed for output:

```typescript
console.log(Role.Admin); // admin
const name: string = Role.Admin as string; // explicit cast to use as a string
```

### Algorithms

The `tyrus:algorithm` module provides native, opaque-handle data structures backed by Rust. Types are generic except `FenwickTree`, `SegmentTree`, `SparseTable`, `SegmentTreeLazy`, `BitSet`, `BloomFilter`, and `Trie`. Native handles are released automatically when their binding goes out of scope.

```typescript
import {
    UnionFind,
    BinaryHeap,
    BinomialHeap,
    Counter,
    Deque,
    FenwickTree,
    SegmentTree,
    SparseTable,
    SegmentTreeLazy,
    BitSet,
    BloomFilter,
    SkipList,
    Trie,
    suffixArray,
    suffixTreeUkkonen,
    lcaBinaryLifting,
    heavyLightDecomposition,
    centroidDecomposition,
    LinkedList,
    DoubleLinkedList,
} from "tyrus:algorithm";
```

#### UnionFind

`UnionFind<T>` implements a disjoint set (union-find) with path compression and union by rank. The type parameter `T` must be an unsigned integer (`u8`, `u16`, `u32`, or `u64`).

```typescript
const uf: UnionFind<u32> = UnionFind<u32>(10);
uf.union(0, 1);
uf.union(2, 3);
uf.union(0, 2);
console.log(uf.connected(0, 3)); // true
console.log(uf.setCount());      // 7
```

##### Construction

| Syntax | Description |
|--------|-------------|
| `UnionFind<u32>(n)` | Create a new disjoint set with `n` elements indexed from `0` to `n - 1` |
| `UnionFind<u8>(n)` | Same, with `u8` element type |
| `UnionFind<u16>(n)` | Same, with `u16` element type |
| `UnionFind<u64>(n)` | Same, with `u64` element type |

Only unsigned integer types are allowed as the element type. The size argument is truncated to the element type's range.

##### Methods — UnionFind

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `find` | `(T) => T` | `T` | Root representative of the set containing `x` |
| `union` | `(T, T) => boolean` | `boolean` | Merge sets; returns `true` if a merge occurred |
| `connected` | `(T, T) => boolean` | `boolean` | Whether `x` and `y` belong to the same set |
| `setCount` | `() => T` | `T` | Number of disjoint sets |

```typescript
const uf: UnionFind<u32> = UnionFind<u32>(5);

// Merge consecutive pairs
uf.union(0, 1);
uf.union(2, 3);
uf.union(3, 4);

// Union returns false when already connected
console.log(uf.union(2, 4)); // false
console.log(uf.connected(0, 2)); // false
console.log(uf.connected(2, 3)); // true

console.log(uf.setCount()); // 3
```

##### Complexity — UnionFind

| Operation | Time Complexity |
|-----------|-----------------|
| `find` | Amortized O(α(n)) — nearly constant |
| `union` | Amortized O(α(n)) — nearly constant |
| `connected` | Amortized O(α(n)) — nearly constant |
| `setCount` | O(1) |

Where α is the inverse Ackermann function, which is effectively constant for all practical inputs.

#### Counter

`Counter<T>` implements a frequency counter (multiset) for scalar values. It counts occurrences, supports positive incremental additions and removals, and preserves first-insertion order when frequencies tie.

```typescript
const c: Counter<i32> = Counter<i32>();
c.add(1);
c.add(1);
c.add(2);
console.log(c.count(1)); // 2
console.log(c.total());  // 3
```

##### Construction

| Syntax | Description |
|--------|-------------|
| `Counter<T>()` | Create a new empty counter |

The type parameter `T` determines the element type. `T` can be a scalar value type (`boolean`, `char`, integer, or float); heap-owned values such as `string` are not supported.

##### Methods — Counter

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `add` | `(T, i32?) => void` | `void` | Increment the count of an element (default count: 1) |
| `remove` | `(T, i32?) => void` | `void` | Decrement the count of an element (default count: 1) |
| `count` | `(T) => i32` | `i32` | Count of the element (0 if not present) |
| `mostCommon` | `(usize) => [T, i32][]` | `[T, i32][]` | Most frequent items in descending count order, stable on ties |
| `total` | `() => i32` | `i32` | Sum of all counts |
| `unique` | `() => usize` | `usize` | Number of distinct elements with count > 0 |
| `isEmpty` | `() => boolean` | `boolean` | Whether the counter has no entries |
| `clear` | `() => void` | `void` | Remove all entries |

```typescript
const c: Counter<i32> = Counter<i32>();

c.add(7, 5);
console.log(c.count(7)); // 5

c.add(7, 3);
console.log(c.count(7)); // 8

c.remove(7, 2);
console.log(c.count(7)); // 6

console.log(c.total());  // 6
console.log(c.unique()); // 1
```

##### Complexity — Counter

| Operation | Time Complexity |
|-----------|-----------------|
| `add` | O(1) average |
| `remove` | O(1) average |
| `count` | O(1) average |
| `total` | O(n) |
| `unique` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

#### Deque

`Deque<T>` implements a double-ended queue with amortized O(1) insertion and removal at both ends.

```typescript
const dq: Deque<i32> = Deque<i32>();
dq.pushBack(1);
dq.pushBack(2);
dq.pushFront(0);
console.log(dq.popFront()); // 0
console.log(dq.popBack());  // 2
console.log(dq.len());      // 1
```

##### Construction

| Syntax | Description |
|--------|-------------|
| `Deque<T>()` | Create a new empty deque |

The type parameter `T` determines the element type. `T` can be a scalar value type (`boolean`, `char`, integer, or float); heap-owned values such as `string` are not supported.

##### Methods — Deque

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `pushFront` | `(T) => void` | `void` | Add an element to the front |
| `pushBack` | `(T) => void` | `void` | Add an element to the back |
| `popFront` | `() => T?` | `T?` | Remove and return the front element, or empty if empty |
| `popBack` | `() => T?` | `T?` | Remove and return the back element, or empty if empty |
| `peekFront` | `() => T?` | `T?` | Return the front element without removing, or empty if empty |
| `peekBack` | `() => T?` | `T?` | Return the back element without removing, or empty if empty |
| `len` | `() => usize` | `usize` | Number of elements |
| `isEmpty` | `() => boolean` | `boolean` | Whether the deque has no elements |
| `clear` | `() => void` | `void` | Remove all elements |

`popFront`, `popBack`, `peekFront`, and `peekBack` return `T?` — call with a presence check or default value:

```typescript
const dq: Deque<i32> = Deque<i32>();
dq.pushBack(10);
dq.pushBack(20);

const front: i32? = dq.peekFront();
if (front) {
    console.log(front); // 10
}

const val: i32? = dq.popBack();
if (val) {
    console.log(val); // 20
}

const empty: i32? = dq.popBack();
console.log(empty ?? -1); // -1
```

##### Complexity — Deque

| Operation | Time Complexity |
|-----------|-----------------|
| `pushFront` | O(1) |
| `pushBack` | Amortized O(1) |
| `popFront` | O(1) |
| `popBack` | O(1) |
| `peekFront` | O(1) |
| `peekBack` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(1) |

#### BinaryHeap

`BinaryHeap<T>` implements a binary **max-heap** priority queue. Elements are ordered by value using a native comparator generated per element type; the largest element is always at the top.

```typescript
const bh: BinaryHeap<i32> = BinaryHeap<i32>();
bh.push(3);
bh.push(1);
bh.push(4);
console.log(bh.peek()); // 4
console.log(bh.pop());  // 4
console.log(bh.pop());  // 3
console.log(bh.len());  // 1
```

##### Construction

| Syntax | Description |
|--------|-------------|
| `BinaryHeap<T>()` | Create a new empty heap with default capacity |

The type parameter `T` determines the element type. `T` can be an ordered numeric type (`i8`–`i128`, `u8`–`u128`, `f32`, `f64`, or `f128`).

##### Methods — BinaryHeap

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `push` | `(T) => void` | `void` | Insert an element |
| `pop` | `() => T?` | `T?` | Remove and return the largest element, or empty if empty |
| `peek` | `() => T?` | `T?` | Return the largest element without removing it, or empty if empty |
| `len` | `() => usize` | `usize` | Number of elements |
| `isEmpty` | `() => boolean` | `boolean` | Whether the heap has no elements |
| `clear` | `() => void` | `void` | Remove all elements |

`pop()` and `peek()` return `T?` — call with a presence check or default value:

```typescript
const bh: BinaryHeap<i32> = BinaryHeap<i32>();
bh.push(10);
bh.push(20);

const top: i32? = bh.peek();
if (top) {
    console.log(top); // 20
}

const val: i32? = bh.pop();
if (val) {
    console.log(val); // 20
}

const empty: i32? = bh.pop();
console.log(empty ?? -1); // -1
```

##### Complexity — BinaryHeap

| Operation | Time Complexity |
|-----------|-----------------|
| `push` | O(log n) |
| `pop` | O(log n) |
| `peek` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

#### BinomialHeap

`BinomialHeap<T>` implements a **max-heap** priority queue as a forest of binomial trees, with the largest element always at the top. Unlike a binary heap, its merge operation is O(log n), which makes it a natural building block for larger priority-queue compositions.

```typescript
const bh: BinomialHeap<i32> = BinomialHeap<i32>();
bh.push(3);
bh.push(1);
bh.push(4);

const top: i32? = bh.peek();
if (top) {
    console.log(top); // 4
}

const val: i32? = bh.pop();
if (val) {
    console.log(val); // 4
}

const val2: i32? = bh.pop();
if (val2) {
    console.log(val2); // 3
}

console.log(bh.len()); // 1
```

##### Construction

| Syntax | Description |
|--------|-------------|
| `BinomialHeap<T>()` | Create a new empty heap |

The type parameter `T` determines the element type. `T` can be an ordered numeric type (`i8`–`i128`, `u8`–`u128`, `f32`, `f64`, or `f128`).

##### Methods — BinomialHeap

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `push` | `(T) => void` | `void` | Insert an element |
| `pop` | `() => T?` | `T?` | Remove and return the largest element, or empty if empty |
| `peek` | `() => T?` | `T?` | Return the largest element without removing it, or empty if empty |
| `len` | `() => usize` | `usize` | Number of elements |
| `isEmpty` | `() => boolean` | `boolean` | Whether the heap has no elements |
| `clear` | `() => void` | `void` | Remove all elements |

`pop()` and `peek()` return `T?` — call with a presence check or default value:

```typescript
const bh: BinomialHeap<i32> = BinomialHeap<i32>();
bh.push(10);
bh.push(20);

const top: i32? = bh.peek();
if (top) {
    console.log(top); // 20
}

const val: i32? = bh.pop();
if (val) {
    console.log(val); // 20
}

const empty: i32? = bh.pop();
console.log(empty ?? -1); // -1
```

##### Complexity — BinomialHeap

| Operation | Time Complexity |
|-----------|-----------------|
| `push` | Amortized O(1), worst-case O(log n) |
| `pop` | O(log n) |
| `peek` | O(log n) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

#### FenwickTree

`FenwickTree` implements a Fenwick tree (binary indexed tree) over a fixed-size array of 32-bit integers, supporting prefix sums and point updates in O(log n).

```typescript
const bit = FenwickTree(6);

bit.add(0, 1);
bit.add(1, 2);
bit.add(2, 3);
bit.add(3, 4);
bit.add(4, 5);
bit.add(5, 6);

console.log(bit.sum(3)); // 1 + 2 + 3
console.log(bit.sum(6)); // 1 + 2 + 3 + 4 + 5 + 6
```

##### Construction

| Syntax | Description |
|--------|-------------|
| `FenwickTree(n)` | Create a tree over `n` zero-initialized positions |

Positions are zero-indexed from `0` to `n - 1`. The length `n` may be zero.

##### Methods — FenwickTree

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `add` | `(index: usize, delta: i32) => void` | `void` | Add `delta` to the element at `index` |
| `sum` | `(index: usize) => i32` | `i32` | Sum of the first `index` elements, that is the range `[0, index)` |
| `len` | `() => usize` | `usize` | Number of positions |
| `isEmpty` | `() => boolean` | `boolean` | Whether the tree has no positions |

`sum(index)` uses an exclusive upper bound: `sum(0)` is `0` and `sum(n)` is the total over all positions. `add` aborts with a runtime error when `index >= n`; `sum` aborts when `index > n`.

```typescript
const bit = FenwickTree(4);

bit.add(0, 10);
bit.add(1, 20);
bit.add(2, 30);
bit.add(3, 40);

console.log(bit.sum(2)); // 10 + 20
console.log(bit.sum(4)); // 10 + 20 + 30 + 40

bit.add(1, -5);

console.log(bit.sum(2)); // 10 + 15
```

##### Complexity — FenwickTree

| Operation | Time Complexity |
|-----------|-----------------|
| `add` | O(log n) |
| `sum` | O(log n) |
| `len` | O(1) |
| `isEmpty` | O(1) |

#### SegmentTree

`SegmentTree` implements a segment tree over a fixed-size array of 32-bit integers, supporting range queries and point updates in O(log n).

```typescript
const st = SegmentTree([1, 3, 5, 7, 9, 11]);

console.log(st.query(0, 6)); // 1 + 3 + 5 + 7 + 9 + 11
console.log(st.query(2, 5)); // 5 + 7 + 9

st.update(2, 0);

console.log(st.query(0, 6)); // 1 + 3 + 0 + 7 + 9 + 11
```

##### Construction

| Syntax | Description |
|--------|-------------|
| `SegmentTree(data)` | Create a tree over the values in `data` |

The tree is built from a non-generic array of `i32` values. Positions are zero-indexed from `0` to `len - 1`. The length may be zero.

##### Methods — SegmentTree

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `update` | `(index: usize, value: i32) => void` | `void` | Replace the element at `index` with `value` |
| `query` | `(from: usize, to: usize) => i32` | `i32` | Sum of the range `[from, to)` |
| `len` | `() => usize` | `usize` | Number of positions |
| `isEmpty` | `() => boolean` | `boolean` | Whether the tree has no positions |

Ranges use an exclusive upper bound: `query(from, to)` sums the elements at positions `from` through `to - 1`, so `query(0, len)` is the total over all positions and `query(k, k)` is `0`. `update` aborts with a runtime error when `index >= len`; `query` aborts when `from > to` or `to > len`.

```typescript
const st = SegmentTree([10, 20, 30]);

st.update(1, -5);

console.log(st.query(0, 2)); // 10 + (-5)
console.log(st.query(0, 3)); // 10 + (-5) + 30
```

##### Complexity — SegmentTree

| Operation | Time Complexity |
|-----------|-----------------|
| `update` | O(log n) |
| `query` | O(log n) |
| `len` | O(1) |
| `isEmpty` | O(1) |

#### SparseTable

`SparseTable` precomputes an immutable range-minimum table over a fixed-size array of 32-bit integers, answering minimum queries in O(1) time after O(n log n) preprocessing.

```typescript
const st = SparseTable([7, 2, 9, 1, 5, 8, 3]);

console.log(st.query(0, 7)); // minimum of all seven values
console.log(st.query(2, 5)); // min(9, 1, 5)

st.query(1, 2); // 2
```

##### Construction

| Syntax | Description |
|--------|-------------|
| `SparseTable(data)` | Build an RMQ table over the values in `data` |

The table is built from a non-generic array of `i32` values. Positions are zero-indexed from `0` to `len - 1`. The length may be zero. Once constructed the table is immutable: use `SegmentTree` when you need point updates.

##### Methods — SparseTable

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `query` | `(from: usize, to: usize) => i32` | `i32` | Minimum of the range `[from, to)` |
| `len` | `() => usize` | `usize` | Number of positions |
| `isEmpty` | `() => boolean` | `boolean` | Whether the table has no positions |

Ranges use an exclusive upper bound: `query(from, to)` returns the minimum of the elements at positions `from` through `to - 1`, so `query(0, len)` is the minimum over all positions. `query` aborts with a runtime error when `from >= to` or `to > len`.

##### Complexity — SparseTable

| Operation | Time Complexity |
|-----------|-----------------|
| `query` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |

#### SegmentTreeLazy

`SegmentTreeLazy` implements a segment tree over a fixed-size array of 32-bit integers, supporting range queries and range additions in O(log n) through lazy propagation.

```typescript
const st = SegmentTreeLazy([1, 3, 5, 7, 9, 11]);

st.updateRange(1, 4, 10);

console.log(st.query(0, 6)); // 66
console.log(st.query(1, 4)); // 45
```

##### Construction

| Syntax | Description |
|--------|-------------|
| `SegmentTreeLazy(data)` | Create a tree over the values in `data` |

The tree is built from a non-generic array of `i32` values. Positions are zero-indexed from `0` to `len - 1`. The length may be zero.

##### Methods — SegmentTreeLazy

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `updateRange` | `(from: usize, to: usize, delta: i32) => void` | `void` | Add `delta` to every element in `[from, to)` |
| `query` | `(from: usize, to: usize) => i32` | `i32` | Sum of the range `[from, to)` |
| `len` | `() => usize` | `usize` | Number of positions |
| `isEmpty` | `() => boolean` | `boolean` | Whether the tree has no positions |

Ranges use an exclusive upper bound: `query(from, to)` sums the elements at positions `from` through `to - 1`, and `updateRange(from, to, delta)` adds `delta` to those same positions. `query(k, k)` returns `0` and `updateRange(k, k, delta)` has no effect. Both range methods abort with a runtime error when `from > to` or `to > len`.

##### Complexity — SegmentTreeLazy

| Operation | Time Complexity |
|-----------|-----------------|
| `updateRange` | O(log n) |
| `query` | O(log n) |
| `len` | O(1) |
| `isEmpty` | O(1) |

#### BitSet

`BitSet` implements a compact set of bits with set-theoretic operations, backed by an array of 64-bit words. It is non-generic: `BitSet(size)` allocates capacity for `size` bits, all initially cleared.

```typescript
const bs = BitSet(100);

bs.set(5);
bs.set(10, true);
bs.set(3, false);

console.log(bs.get(5));  // true
console.log(bs.count()); // 2

bs.flip(3);

console.log(bs.get(3)); // true

const other = BitSet(100);
other.set(3);
other.set(5);
other.set(7);

console.log(bs.union(other).count());        // 4
console.log(bs.intersection(other).count()); // 2
console.log(bs.difference(other).count());   // 1
console.log(other.complement().count());     // 97
```

##### Construction — BitSet

| Syntax | Description |
|--------|-------------|
| `BitSet(n)` | Create a bit set with capacity for `n` bits, all cleared |
| `BitSet.fromArray(arr)` | Create a bit set with the bits at the positions in `arr` set |

`fromArray` requires a `usize[]` argument. Bit positions are zero-indexed from `0` to `n - 1`.

##### Methods — BitSet

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `set` | `(index: usize, value?: boolean) => void` | `void` | Set, clear, or conditionally set the bit at `index` (default: `true`) |
| `flip` | `(index: usize) => void` | `void` | Toggle the bit at `index` |
| `get` | `(index: usize) => boolean` | `boolean` | Whether the bit at `index` is set |
| `count` | `() => usize` | `usize` | Number of set bits |
| `isEmpty` | `() => boolean` | `boolean` | Whether no bits are set |
| `isSubset` | `(other: BitSet) => boolean` | `boolean` | Whether every set bit is also set in `other` |
| `isSuperset` | `(other: BitSet) => boolean` | `boolean` | Whether every set bit in `other` is also set |
| `union` | `(other: BitSet) => BitSet` | `BitSet` | Bit set with all bits from both sets |
| `intersection` | `(other: BitSet) => BitSet` | `BitSet` | Bit set with bits set in both sets |
| `difference` | `(other: BitSet) => BitSet` | `BitSet` | Bit set with bits set here but not in `other` |
| `complement` | `() => BitSet` | `BitSet` | Bit set with every bit flipped over the capacity |
| `clear` | `() => void` | `void` | Clear all bits |

`union`, `intersection`, `difference`, and `complement` return a fresh `BitSet` owned by the caller.

```typescript
const indexes: usize[] = [3, 5, 10];
const bs = BitSet.fromArray(indexes);

console.log(bs.count());  // 3
console.log(bs.get(10));  // true
console.log(bs.get(4));   // false
```

##### Complexity — BitSet

| Operation | Time Complexity |
|-----------|-----------------|
| `set` | O(1) |
| `flip` | O(1) |
| `get` | O(1) |
| `count` | O(n) — number of machine words |
| `isEmpty` | O(n) — number of machine words |
| `isSubset` | O(n) — number of machine words |
| `isSuperset` | O(n) — number of machine words |
| `union` | O(n) — number of machine words |
| `intersection` | O(n) — number of machine words |
| `difference` | O(n) — number of machine words |
| `complement` | O(n) — number of machine words |
| `clear` | O(n) — number of machine words |

#### Trie

`Trie` implements a prefix tree for string words with O(m) search, prefix, insertion, and lookup, where m is the length of the word. It is non-generic: `Trie()` creates an empty trie storing arbitrary-length strings.

```typescript
const t = Trie();

t.insert("apple");
t.insert("app");
t.insert("banana");

console.log(t.search("apple"));     // true
console.log(t.search("apricot"));   // false
console.log(t.startsWith("app"));   // true
console.log(t.len());               // 3

t.clear();
console.log(t.isEmpty());           // true
```

##### Construction — Trie

| Syntax | Description |
|--------|-------------|
| `Trie()` | Create a new empty trie |

##### Methods — Trie

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `insert` | `(word: string) => void` | `void` | Insert a copy of `word`; duplicate insertions are ignored |
| `search` | `(word: string) => boolean` | `boolean` | Whether `word` is stored as a complete word |
| `startsWith` | `(prefix: string) => boolean` | `boolean` | Whether any stored word has the given prefix |
| `len` | `() => usize` | `usize` | Number of distinct stored words |
| `isEmpty` | `() => boolean` | `boolean` | Whether the trie stores no words |
| `clear` | `() => void` | `void` | Remove all words |

##### Complexity — Trie

| Operation | Time Complexity |
|-----------|-----------------|
| `insert` | O(m) — word length |
| `search` | O(m) — word length |
| `startsWith` | O(m) — prefix length |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) — number of stored nodes |

#### BloomFilter

`BloomFilter` implements a probabilistic set-membership structure for `string` keys. A `BloomFilter(k, m)` stores keys across `m` bits using `k` independent hash functions: `contains` never reports a false negative, but may report a false positive with a probability that shrinks as the number of bits per key grows. It is non-generic: both constructor arguments are `usize`.

```typescript
const bf = BloomFilter(3, 256);

bf.insert("apple");
bf.insert("banana");
bf.insert("cherry");
bf.insert("date");

console.log(bf.contains("apple"));  // true
console.log(bf.contains("banana")); // true
console.log(bf.contains("egg"));    // false
console.log(bf.contains("fig"));    // false
```

The hashing is deterministic, so the misses above are guaranteed, not probabilistic. `contains` still allows false positives in general: once the filter is dense, an absent key may share all `k` bit positions with inserted keys.

##### Construction — BloomFilter

| Syntax | Description |
|--------|-------------|
| `BloomFilter(k, m)` | Create a new empty filter with `k` hash functions over `m` bits |

##### Methods — BloomFilter

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `insert` | `(key: string) => void` | `void` | Add `key` to the filter |
| `contains` | `(key: string) => boolean` | `boolean` | Whether `key` may have been inserted; never a false negative |

##### Complexity — BloomFilter

| Operation | Time Complexity |
|-----------|-----------------|
| `insert` | O(k) |
| `contains` | O(k) |
| `BloomFilter(k, m)` | O(m / 64 + k) |

#### SkipList

`SkipList<T>` implements an ordered set as a randomized skip list: a linked list of nodes threaded with express lanes whose levels are drawn at random up to 16. It keeps every element in sorted order, ignores duplicate inserts, and needs no rebalancing, so search, insertion and removal are O(log n) expected. The type parameter `T` can be any integer type, any float type, `boolean`, or `string`.

```typescript
const s = SkipList<i32>();
s.insert(3);
s.insert(1);
s.insert(2);
s.insert(2);
console.log(s.len());        // 3 (duplicates are ignored)
console.log(s.contains(2));  // true
console.log(s.min() ?? 0);   // 1
console.log(s.max() ?? 0);   // 3

s.remove(2);
console.log(s.contains(2));  // false
console.log(s.isEmpty());    // false

s.clear();
console.log(s.isEmpty());    // true
console.log(s.len());        // 0
```

##### Construction — SkipList

| Syntax | Description |
|--------|-------------|
| `SkipList<T>()` | Create a new empty skip list |

##### Methods — SkipList

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `insert` | `(T) => boolean` | `boolean` | Add an element; returns `true` when it was not present |
| `remove` | `(T) => boolean` | `boolean` | Remove an element; returns `true` when it was present |
| `contains` | `(T) => boolean` | `boolean` | Whether the element is in the list |
| `min` | `() => T?` | `T?` | Smallest element, or no value when empty |
| `max` | `() => T?` | `T?` | Largest element, or no value when empty |
| `len` | `() => usize` | `usize` | Number of elements |
| `isEmpty` | `() => boolean` | `boolean` | Whether the list is empty |
| `clear` | `() => void` | — | Remove all elements |

##### Complexity — SkipList

| Operation | Time Complexity |
|-----------|-----------------|
| `insert` | O(log n) expected |
| `remove` | O(log n) expected |
| `contains` | O(log n) expected |
| `min` | O(1) |
| `max` | O(n) |
| `len` / `isEmpty` | O(1) |
| `clear` | O(n) |

#### suffixArray

`suffixArray(text: string): usize[]` returns the starting index of every suffix of `text`, sorted lexicographically by comparing the suffix bytes. It is a free function, not a type: import it like any other name from `tyrus:algorithm`. The result is a fresh array owned by the caller, with one entry per input character.

```typescript
const indices = suffixArray("banana");
console.log(indices);  // [5, 3, 1, 0, 4, 2]
```

| Signature | Returns | Description |
|-----------|---------|-------------|
| `suffixArray(text: string)` | `usize[]` | Starting index of every suffix, sorted lexicographically |

##### Complexity — suffixArray

| Operation | Time Complexity |
|-----------|-----------------|
| construction | O(n² log n) — direct suffix sorting |
| memory | O(n) |

#### suffixTreeUkkonen

`suffixTreeUkkonen(text: string): SuffixTree` builds a suffix tree over `text` using Ukkonen's linear-time algorithm. The returned `SuffixTree` is an owned handle; its `getSuffixArray(): usize[]` yields the starting index of every suffix of `text`, sorted lexicographically, as a fresh array owned by the caller with one entry per input character.

```typescript
const tree = suffixTreeUkkonen("banana");
const indices = tree.getSuffixArray();
console.log(indices);  // [5, 3, 1, 0, 4, 2]
```

| Signature | Returns | Description |
|-----------|---------|-------------|
| `suffixTreeUkkonen(text: string)` | `SuffixTree` | Suffix tree over `text`, built with Ukkonen's algorithm |
| `SuffixTree.getSuffixArray()` | `usize[]` | Starting index of every suffix, sorted lexicographically |

##### Complexity — suffixTreeUkkonen

| Operation | Time Complexity |
|-----------|-----------------|
| construction | O(n) — Ukkonen's algorithm |
| `getSuffixArray` | O(n) — single traversal of the tree |
| memory | O(n) |

#### lcaBinaryLifting

`lcaBinaryLifting(adj: usize[][], root: usize): Lca` builds binary lifting tables over the undirected tree described by the adjacency list `adj` (where `adj[v]` holds the neighbors of vertex `v`) anchored at `root`. The returned `Lca` is an owned handle; its `query(u: usize, v: usize): usize` answers lowest common ancestor queries in O(log n).

```typescript
const adj: usize[][] = [[1, 2], [0, 3, 4], [0, 5, 6], [1], [1], [2], [2]];
const lca = lcaBinaryLifting(adj, 0);
console.log(lca.query(3, 4));  // 1
console.log(lca.query(5, 6));  // 2
console.log(lca.query(3, 6));  // 0
```

| Signature | Returns | Description |
|-----------|---------|-------------|
| `lcaBinaryLifting(adj: usize[][], root: usize)` | `Lca` | LCA tables over the tree `adj`, rooted at `root` |
| `Lca.query(u: usize, v: usize)` | `usize` | Lowest common ancestor of vertices `u` and `v` |

##### Complexity — lcaBinaryLifting

| Operation | Time Complexity |
|-----------|-----------------|
| construction | O(n log n) — binary lifting tables |
| `query` | O(log n) |
| memory | O(n log n) |

#### heavyLightDecomposition

`heavyLightDecomposition(adj: usize[][], root: usize): Hld` builds a heavy-light decomposition over the undirected tree described by the adjacency list `adj` (where `adj[v]` holds the neighbors of vertex `v`) anchored at `root`. The returned `Hld` is an owned handle; its `queryPath(u: usize, v: usize): [usize, usize][]` returns the contiguous chain ranges whose union covers the tree path `u → v` in O(log n), and its `position(v: usize): usize` and `head(v: usize): usize` expose the chain-linear position and chain head of any vertex.

```typescript
const adj: usize[][] = [[1, 2], [0, 3, 4], [0, 5, 6], [1], [1], [2], [2]];
const hld = heavyLightDecomposition(adj, 0);
console.log(hld.queryPath(3, 4));  // [[3, 3], [1, 2]]
console.log(hld.position(3));  // 2
console.log(hld.head(3));  // 0
```

| Signature | Returns | Description |
|-----------|---------|-------------|
| `heavyLightDecomposition(adj: usize[][], root: usize)` | `Hld` | Heavy-light decomposition over the tree `adj`, rooted at `root` |
| `Hld.queryPath(u: usize, v: usize)` | `[usize, usize][]` | Chain ranges whose union covers the tree path `u → v` |
| `Hld.position(v: usize)` | `usize` | Chain-linear position of vertex `v` |
| `Hld.head(v: usize)` | `usize` | Topmost vertex of the heavy chain containing `v` |

##### Complexity — heavyLightDecomposition

| Operation | Time Complexity |
|-----------|-----------------|
| construction | O(n) — one DFS plus chain assignment |
| `queryPath` | O(log n) — at most O(log n) chain ranges |
| `position`, `head` | O(1) |
| memory | O(n) |

#### centroidDecomposition

`centroidDecomposition(adj: usize[][]): Centroid` builds the centroid decomposition over the undirected tree described by the adjacency list `adj` (where `adj[v]` holds the neighbors of vertex `v`). The returned `Centroid` is an owned handle; its `parentOf(v: usize): usize?` returns the centroid-tree parent of `v` as an optional value (the global centroid root has none), and its `depth(v: usize): usize` returns the depth of `v` in the centroid tree (root depth 0), which is O(log n) for any tree.

```typescript
const adj: usize[][] = [[1, 2], [0, 3, 4], [0, 5, 6], [1], [1], [2], [2]];
const ct = centroidDecomposition(adj);
console.log(ct.parentOf(0) ?? 0);  // 0 (no parent — global centroid)
console.log(ct.depth(0));  // 0
console.log(ct.parentOf(3) ?? 0);  // 1
console.log(ct.depth(3));  // 2
```

| Signature | Returns | Description |
|-----------|---------|-------------|
| `centroidDecomposition(adj: usize[][])` | `Centroid` | Centroid decomposition over the tree `adj` |
| `Centroid.parentOf(v: usize)` | `usize?` | Centroid-tree parent of `v`; absent for the global centroid root |
| `Centroid.depth(v: usize)` | `usize` | Depth of `v` in the centroid tree (root depth 0) |

##### Complexity — centroidDecomposition

| Operation | Time Complexity |
|-----------|-----------------|
| construction | O(n) — iterative per-component subtree sizing and centroid search |
| `parentOf`, `depth` | O(1) |
| memory | O(n) |

#### LinkedList

`LinkedList<T>` implements a singly linked list with O(1) insertion and removal at the front and O(n) traversal to the back.

```typescript
const ll: LinkedList<i32> = LinkedList<i32>();

ll.pushFront(10);
ll.pushBack(20);
ll.pushBack(30);

console.log(ll.len());  // 3

const front: i32? = ll.popFront();
if (front) {
    console.log(front); // 10
}

console.log(ll.len()); // 2
```

##### Construction — LinkedList

| Syntax | Description |
|--------|-------------|
| `LinkedList<T>()` | Create a new empty linked list |
| `LinkedList.fromArray(arr)` | Create a linked list with the elements of `arr` in order |

The type parameter `T` determines the element type. `T` can be a scalar value type (`boolean`, `char`, integer, or float); heap-owned values such as `string` are not supported.

##### Methods — LinkedList

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `pushFront` | `(T) => void` | `void` | Add an element to the front |
| `pushBack` | `(T) => void` | `void` | Add an element to the back |
| `popFront` | `() => T?` | `T?` | Remove and return the front element, or empty if empty |
| `popBack` | `() => T?` | `T?` | Remove and return the back element, or empty if empty |
| `front` | `() => T?` | `T?` | Return the front element without removing it, or empty if empty |
| `back` | `() => T?` | `T?` | Return the back element without removing it, or empty if empty |
| `len` | `() => usize` | `usize` | Number of elements |
| `isEmpty` | `() => boolean` | `boolean` | Whether the list has no elements |
| `clear` | `() => void` | `void` | Remove all elements |

`popFront`, `popBack`, `front`, and `back` return `T?` — call with a presence check or default value:

```typescript
const ll: LinkedList<i32> = LinkedList<i32>();

ll.pushBack(7);
ll.pushBack(8);
ll.pushBack(9);

const first: i32? = ll.front();
if (first) {
    console.log(first); // 7
}

const last: i32? = ll.back();
if (last) {
    console.log(last); // 9
}
```

##### Complexity — LinkedList

| Operation | Time Complexity |
|-----------|-----------------|
| `pushFront` | O(1) |
| `pushBack` | O(n) |
| `popFront` | O(1) |
| `popBack` | O(n) |
| `front` | O(1) |
| `back` | O(n) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

#### DoubleLinkedList

`DoubleLinkedList<T>` implements a doubly linked list with O(1) insertion and removal at both ends.

```typescript
const dll: DoubleLinkedList<u8> = DoubleLinkedList<u8>();

dll.pushBack(1);
dll.pushFront(0);
dll.pushBack(2);

console.log(dll.len()); // 3

const first: u8? = dll.front();
if (first) {
    console.log(first); // 0
}

const last: u8? = dll.back();
if (last) {
    console.log(last); // 2
}
```

##### Construction — DoubleLinkedList

| Syntax | Description |
|--------|-------------|
| `DoubleLinkedList<T>()` | Create a new empty doubly linked list |
| `DoubleLinkedList.fromArray(arr)` | Create a doubly linked list with the elements of `arr` in order |

The type parameter `T` determines the element type. `T` can be a scalar value type (`boolean`, `char`, integer, or float); heap-owned values such as `string` are not supported.

##### Methods — DoubleLinkedList

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `pushFront` | `(T) => void` | `void` | Add an element to the front |
| `pushBack` | `(T) => void` | `void` | Add an element to the back |
| `popFront` | `() => T?` | `T?` | Remove and return the front element, or empty if empty |
| `popBack` | `() => T?` | `T?` | Remove and return the back element, or empty if empty |
| `front` | `() => T?` | `T?` | Return the front element without removing it, or empty if empty |
| `back` | `() => T?` | `T?` | Return the back element without removing it, or empty if empty |
| `len` | `() => usize` | `usize` | Number of elements |
| `isEmpty` | `() => boolean` | `boolean` | Whether the list has no elements |
| `clear` | `() => void` | `void` | Remove all elements |

`popFront`, `popBack`, `front`, and `back` return `T?` — call with a presence check or default value:

```typescript
const dll: DoubleLinkedList<u8> = DoubleLinkedList<u8>();

dll.pushFront(3);
dll.pushBack(4);

const first: u8? = dll.front();
if (first) {
    console.log(first); // 3
}

const last: u8? = dll.back();
if (last) {
    console.log(last); // 4
}
```

##### Complexity — DoubleLinkedList

| Operation | Time Complexity |
|-----------|-----------------|
| `pushFront` | O(1) |
| `pushBack` | O(1) |
| `popFront` | O(1) |
| `popBack` | O(1) |
| `front` | O(1) |
| `back` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

#### Graph

`Graph<N, W>` represents a directed weighted graph. Nodes are identified by values of type `N` and edges carry a weight of type `W`; nodes are created automatically when an edge is added. Supported node and weight types are `string`, `bool`, and the numeric types `i8`–`i64`, `u8`–`u64`, `f32`, and `f64`.

```typescript
import { Graph } from "tyrus:algorithm";

const g = Graph<string, i32>();
g.addEdge("a", "b", 1);
g.addEdge("b", "c", 2);
g.addEdge("a", "c", 3);
console.log(g.nodeCount());         // 3
console.log(g.edge("a", "c") ?? 0); // 3
console.log(g.neighbors("a"));      // ["b", "c"]

const reversed = g.reverse();
console.log(reversed.hasEdge("c", "b")); // true

const doubled = g.mapEdges((w: i32): i32 => w * 2);
console.log(doubled.edge("a", "b") ?? 0); // 2

console.log(g.toDot());
// digraph {
//     "a" -> "b" [label="1"];
//     "a" -> "c" [label="3"];
//     "b" -> "c" [label="2"];
// }
```

`addNode(node)` adds an isolated node; `removeNode(node)` removes a node and all its incident edges; `removeEdge(source, target)` removes an edge while keeping both nodes. Queries include `hasNode`, `hasEdge`, `edge(source, target): W?`, `degree(node)` (out-degree), `nodeCount`, `edgeCount`, and `isEmpty`. `nodes()` returns all nodes in insertion order; `neighbors(node)` returns out-neighbors; `edges()` returns `[N, N, W][]` tuples; `mapNodes((n: N) => N')` builds a `Graph<N', W>`. `toString()` renders a compact one-line adjacency representation.

### RegExp

`RegExp` is a native tyrus type for regular expressions. It keeps the familiar TypeScript syntax while using a native regular expression engine in the runtime, so matching is native, deterministic, and does not depend on JavaScript or Node.js.

```typescript
const regex: RegExp = /hello world/i;
const literal: RegExp = /^[a-z0-9-]+$/;
const dynamic: RegExp = new RegExp("^[a-z0-9-]+$", "i");
```

#### Construction

| Syntax | Description |
|--------|-------------|
| `/pattern/flags` | RegExp literal with compile-time pattern and flags |
| `new RegExp(pattern: string)` | Runtime constructor with no flags |
| `new RegExp(pattern: string, flags: string)` | Runtime constructor with flags |

`new RegExp(...)` accepts string expressions only. Literal constructor arguments are validated during type checking; dynamic values are validated by the native runtime before use.

```typescript
const slugLiteral: RegExp = /^[a-z0-9-]+$/i;

const source: string = "^[a-z0-9-]+$";
const flags: string = "i";
const slugDynamic: RegExp = new RegExp(source, flags);
```

#### Flags

| Flag | Property | Description |
|------|----------|-------------|
| `i` | `ignoreCase` | Case-insensitive matching |
| `m` | `multiline` | `^` and `$` match line boundaries |
| `s` | `dotAll` | `.` also matches newlines |
| `x` | none | Extended/free-spacing mode |

Unsupported flags are compile-time errors when written literally and runtime errors when supplied dynamically:

```typescript
const invalidLiteral: RegExp = /test/g;          // error E0309
const invalidDynamic: RegExp = new RegExp("test", "g"); // error E0309
```

The `g`, `u`, `y`, and `d` flags are intentionally not supported. Global matching is explicit through `execAll()` and `matchAll()` instead of implicit stateful `lastIndex` mutation.

#### Properties

| Property | Type | Description |
|----------|------|-------------|
| `source` | `string` | The pattern text |
| `flags` | `string` | The active flags string |
| `ignoreCase` | `boolean` | `i` flag is set |
| `multiline` | `boolean` | `m` flag is set |
| `dotAll` | `boolean` | `s` flag is set |
| `global` | `boolean` | Always `false` (g is not supported) |
| `sticky` | `boolean` | Always `false` |
| `unicode` | `boolean` | Always `false` |
| `hasIndices` | `boolean` | Always `false` |
| `lastIndex` | `i32` | Always `0` (immutable — no global state) |

```typescript
const email: RegExp = /^([a-z]+)@([a-z]+)\.([a-z]{2,})$/i;

console.log(email.source);
console.log(email.flags);
console.log(email.ignoreCase);
console.log(email.lastIndex); // 0
```

#### Methods — `RegExp`

| Signature | Returns | Description |
|-----------|---------|-------------|
| `test(str: string)` | `boolean` | Whether the pattern matches anywhere in `str` |
| `exec(str: string)` | `string[]?` | First match as `[fullMatch, ...captures]`, or `null` if none |
| `execAll(str: string)` | `string[][]?` | All non-overlapping matches as an array of match arrays, or `null` if none |
| `toString()` | `string` | String representation of the regex pattern |

`exec()` returns `string[]?` because matching can fail. The returned array contains the full match at index `0`, followed by capture groups.

```typescript
const email: RegExp = /^([a-z]+)@([a-z]+)\.([a-z]{2,})$/;
const result: string[]? = email.exec("hello@example.com");

if (result) {
    console.log(result[0]); // hello@example.com
    console.log(result[1]); // hello
    console.log(result[2]); // example
    console.log(result[3]); // com
}
```

For regex literals, tyrus tracks the capture count. After an explicit presence check, a constant out-of-range index is rejected at compile time:

```typescript
const result: string[]? = /^([a-z]+)$/.exec("hello");

if (result) {
    console.log(result[2]); // error E0606: index out of bounds
}
```

`execAll()` returns every non-overlapping match:

```typescript
const words: string[][]? = /\w+/.execAll("hello world");

if (words) {
    console.log(words[0][0]); // hello
    console.log(words[1][0]); // world
}
```

#### Methods — `String` with `RegExp`

| Signature | Returns | Description |
|-----------|---------|-------------|
| `.match(re: RegExp)` | `string[]?` | First match (same as `re.exec(str)`) |
| `.matchAll(re: RegExp)` | `string[][]?` | All non-overlapping matches (same as `re.execAll(str)`) |
| `.search(re: RegExp)` | `i32` | Start position of the first match, or `-1` if none |
| `.replace(re: RegExp, replacement: string)` | `string` | Replace first occurrence only (no `g` flag) |
| `.split(re: RegExp)` | `string[]` | Split the string at every match |

`replace` and `split` also accept a `string` as the first argument (falling back to the literal string runtime).

```typescript
const input: string = "hello@example.com";
const matched: string[]? = input.match(/^([a-z]+)@([a-z]+)\.([a-z]{2,})$/);
const index: i32 = input.search(/@/);
const masked: string = input.replace(/@.+$/, "@example.test");
const parts: string[] = input.split(/@/);

if (matched) {
    console.log(matched[0]);
}

console.log(index);     // 5
console.log(masked);    // hello@example.test
console.log(parts[0]);  // hello
```

#### Validators

Validator decorations can use `RegExp` literals through `@regex`:

```typescript
interface UserInput {
    @regex(/^[a-z0-9-]+$/)
    slug: string;
}
```

The validator runs for compile-time literal validation and for emitted runtime checks where required.

#### Diagnostics and Safety

- Unsupported literal flags are reported as `E0309` at the offending flag range.
- Constructor argument type errors are reported as `E0308`.
- Invalid literal patterns are reported during type checking.
- Dynamic constructor inputs are checked by the runtime before the regex is used.
- `match()` and `exec()` return `string[]?`, so direct indexed access requires narrowing with `if (result)`.
- Force unwrap (`result!`) is an error-prone escape hatch and is diagnosed by the language tooling; prefer presence checks.

#### Limitations

tyrus does not aim to be a byte-for-byte clone of JavaScript `RegExp`. Current intentional differences:

- No mutable `lastIndex`.
- No `g`, `u`, `y`, or `d` flags.
- No well-known symbol hooks such as `[Symbol.match]`.
- No `RegExpExecArray` object with `.index`, `.input`, or `.groups`; matches are represented as arrays of strings.
- Look-around assertions and backreferences are not supported because the runtime uses Rust `regex`.

### Arrays

Arrays use TypeScript syntax with a native `{ data, length, capacity }` layout:

```typescript
const names: string[] = ["Ada", "Linus"];
const first: string = names[0];
const count: usize = names.length;
const reserved: usize = names.capacity;

let statuses: Array<i32> = [200, 201];
statuses[1] = 204;
statuses.push(202);

const successful: boolean = statuses.includes(200);
const page: i32[] = statuses.slice(0, 2);
const immutableReverse: i32[] = statuses.toReversed();

const words: string[] = ["native", "Rust", "arrays"];
console.log(words.join(" "));
```

Both `T[]` and `Array<T>` are accepted. Elements are checked against the declared type, empty literals require contextual typing, and every indexed read or write performs a runtime bounds check. Element writes require a `let` array.

Indexing with a `Range` is sugar for `.slice()`: `statuses[0..2]` is `statuses.slice(0, 2)`, `statuses[0..=1]` is inclusive of index `1`, and every open-ended form works too — `statuses[1..]`, `statuses[..1]`, `statuses[..=1]`, and the full-range `statuses[..]`. Like `.slice()` itself, this always copies into a new array — tyrus arrays have no zero-copy borrowed-slice representation yet.

The native backend implements the static `Array.isArray(value)`, `Array.of(...)` and `Array.from(array)` builtins and the instance methods `at`, `push`, `pop`, `shift`, `splice`, `unshift`, `reverse`, `includes`, `indexOf`, `lastIndexOf`, `slice`, `splitAt`, `concat`, `fill`, `copyWithin`, `toReversed`, `with`, `join`, `keys`, `values`, `entries`, `map`, `filter`, `some`, `every`, `find`, `findLast`, `findIndex`, `findLastIndex`, `forEach`, `reduce`, `reduceRight`, `sort`, `toSorted`, `flat`, and `flatMap`. Mutating methods require a `let` receiver. Because tyrus values have static types, `Array.isArray(value)` evaluates `value` once and returns `true` for array values and `false` for non-array values.

`splitAt(index)` splits an array into `[T[], T[]]` at `index`: the roadmap describes it in terms of a fixed-size `[T; N]` array type, which tyrus does not have, so it always returns two ordinary, dynamically-sized arrays instead. `index` may equal the array's length (yielding an empty second half), but a larger index is a compile error when the array's length is statically known, and a runtime abort otherwise.

```typescript
const letters: string[] = ["a", "b", "c", "d", "e"];
const parts: [string[], string[]] = letters.splitAt(2);
console.log(parts[0]); // ["a", "b"]
console.log(parts[1]); // ["c", "d", "e"]
```

`at`, `keys`, `values`, and `entries` complete the read/iteration surface: `at` supports negative indices and returns `T?`; `keys()` yields the `usize` indices; `values()` copies the elements; and `entries()` yields `[usize, T]` index/value pairs (all as arrays, iterable with `for...of`).

```typescript
const a: i32[] = [10, 20, 30];
const last: i32? = a.at(-1);       // 30
const indices: usize[] = a.keys(); // [0, 1, 2]
for (const entry of a.entries()) {
    console.log(entry[0]);         // index
    console.log(entry[1]);         // value
}
const built: i32[] = Array.of(1, 2, 3); // [1, 2, 3]
const copy: i32[] = Array.from(a);      // shallow copy
```

`for...of` also iterates a `Range` directly, binding each of its numeric values — no array is materialized:

```typescript
let sum: i32 = 0;
for (const i of 0..5) {
    sum += i; // 0 + 1 + 2 + 3 + 4
}
console.log(sum); // 10 -- 0..5 excludes 5
```

**Array compatibility matrix** (relative to JavaScript):

| Category | Supported | Divergent / not planned |
|----------|-----------|-------------------------|
| Access | `at`, indexing (bounds-checked), `length`, `capacity` | — |
| Mutation | `push`, `pop`, `shift`, `splice`, `unshift`, `reverse`, `fill`, `copyWithin`, `sort` (require `let`) | — |
| Copying | `slice`, `splitAt`, `concat`, `toReversed`, `toSorted`, `with`, `Array.of`, `Array.from` | `splitAt` returns `[T[], T[]]`, never a fixed-size `[T; N]` pair |
| Search | `includes`, `indexOf`, `lastIndexOf`, `find`, `findLast`, `findIndex`, `findLastIndex` | — |
| Iteration | `keys`, `values`, `entries`, `forEach`, `map`, `filter`, `some`, `every`, `reduce`, `reduceRight`, `flat`, `flatMap` | `flat` depth is a literal (static result type) |
| Joining | `join` (string arrays) | — |

Functional methods contextually infer callback parameter and return types. A callback may consume any prefix of the `(value, index, array)` parameter list:

```typescript
const values: i32[] = [1, 2, 3, 4];
const doubled: i32[] = values.map(value => value * 2);
const selected: i32[] = doubled.filter((value, index) => value > (index as i32));
const total: i32 = selected.reduce((sum, value) => sum + value, 0);
const found: i32? = selected.find(value => value === 8);
const expanded: i32[] = values.flatMap(value => [value, value * 10]);
```

Callbacks execute synchronously through a typed native closure ABI. Callback indexes are `usize`. Temporary callback environments are released when the method finishes, while closure values supplied through variables retain ownership of their environments. `reduce` and `reduceRight` reject an empty array without an initial value at runtime. `find` and `findLast` return `T?`; index variants return `-1` as `i64` when no element matches.

`sort` mutates a `let` array, while `toSorted` returns a copy. Default sorting supports native numeric, boolean, and string arrays; other element types require a comparator. `flat` accepts a non-negative integer literal depth so its native result type is known at compile time. This is an intentional difference from JavaScript's dynamically typed depth expressions.

`length` follows the TypeScript API. `capacity` is a read-only tyrus extension that exposes the reserved native storage used by the Rust-backed array. The internal data pointer is deliberately not accessible from safe tyrus code.

Array capacity cannot currently be assigned or reserved explicitly. A literal starts with capacity equal to its element count, so `[10, 20, 30]` has length and capacity `3`; an empty literal starts with capacity `0`. Mutating operations grow capacity automatically when length would exceed it. The growth factor is an implementation detail and programs must not depend on its exact value.

### Conversions and parsing

Primitives convert to strings explicitly, and strings parse to numbers. `x.toString()` and `String(x)` render any numeric type, `boolean`, or `string`; parsing returns `T?` (`null` when the text does not parse), keeping tyrus null-safe instead of producing `NaN`.

| Function | What it does | Result |
|----------|--------------|--------|
| `x.toString()` / `String(x)` | Render a primitive to a string. | `string` |
| `parseInt(s)` | Leading base-10 integer of `s`. | `i64?` by default |
| `parseFloat(s)` | Leading floating-point number of `s`. | `f64?` by default |
| `Number(s)` | The whole trimmed string as a float. | `f64?` by default |

```typescript
const label: string = (42).toString();     // "42"
const flag: string = String(true);         // "true"
const port: i64? = parseInt("8080/tcp");    // 8080 (leading integer)
const ratio: f64? = parseFloat("3.5e2!");   // 350.0
const strict: f64? = Number("2.5abc");      // null — whole string must parse
console.log(port ?? -1);
```

The annotation picks the parse width, mirroring Rust's `str::parse::<T>()`. `parseInt` narrows to any integer type and `parseFloat`/`Number` to `f32` or `f64`; with no annotation they stay `i64?` and `f64?`. Text whose value does not fit the target simply does not parse as that type, so the result is absence rather than a truncated value — the same reason `"-5".parse::<u32>()` fails in Rust.

```typescript
const port: i32? = parseInt("8080");         // 8080, parsed as i32
const overflowed: i32? = parseInt("9999999999"); // empty — does not fit an i32
const wide: i64? = parseInt("9999999999");   // 9999999999
const count: u32? = parseInt("-5");          // empty — u32 has no negatives
const single: f32? = parseFloat("3.5");      // 3.5, parsed as f32
```

A plain `as T` preserves the value or aborts; it never wraps around. What fits depends on the bounds of both types rather than on their widths, so a `u32` holds a value above `i32::MAX` while a negative number never fits a `u32`, not even one of the same width.

```typescript
const large: i64 = 3000000000;
const port = large as u32;                      // 3000000000 — fits a u32
const negative: i32 = -5;
const invalid = negative as u32;                // aborts — a u32 has no negatives
```

`as T?` is a fallible cast and follows the same rule, except that a value outside the range of `T` becomes absence instead of aborting, which is how a program recovers from one. A cast from a float to an integer truncates toward zero, and `NaN` yields absence.

```typescript
const wide: i64 = 9999999999;
const narrowed = wide as i32?;                  // empty — does not fit an i32
const fits = 7 as i32?;                         // 7
const truncated = parseFloat("2.9") as i32?;    // 2
const unbounded = parseFloat("1e30") as i32?;   // empty
```

### Command-line arguments

`process.argv` is the process arguments as a `string[]`. A tyrus program *is* the executable, so index `0` is the program's own path and the user's arguments start at index `1` — the C and Rust convention.

```typescript
const main = (): void => {
    const args: string[] = process.argv.slice(1);
    const target: string = args.at(0) ?? "world";
    console.log(`hello ${target}`);
};
```

```bash
$ tyrus run -- tyrus
hello tyrus
```

Arguments after `--` are passed to the compiled program instead of to `tyrus` itself, matching `cargo run`. Reading an argument that may not be there stays explicit: `at()` returns `string?`, so the absent case has to be handled with `??`, `?.` or narrowing.

> **Divergence from Node.js.** In Node, `argv[0]` is the interpreter and `argv[1]` is the script, so ported code says `slice(2)`. A compiled tyrus binary has no interpreter, so the equivalent is `slice(1)`.

### Process exit and uncaught errors

`process.exit(code)` ends the program immediately with an explicit exit code (an `i32`); its type is `never`, so statements after it are unreachable. A program that returns normally exits with `0`. An uncaught `throw` prints `uncaught exception: …` to stderr and exits with a non-zero code, so failures never pass silently.

```typescript
const main = (): void => {
    const config: string? = readConfig();

    if (!config) {
        console.error("missing config");
        process.exit(1);
    }

    console.log("starting");
};
```

### Checking and testing

`tyrus check` runs the full semantic analysis — types, ownership and borrows — across every module without generating a binary, so it is the fastest way to validate a change. Any error is reported with a `rustc`-style code frame (`^^^^`), related information, and a concrete `help:` line for the common cases, and the command exits non-zero.

Tests are functions annotated with `@test`. `tyrus test` runs each one in isolation and reports `ok`/`FAIL` per test, exiting non-zero if any assertion fails (`tyrus run` runs `main` and ignores tests). The built-in `assert(condition, message?)` and `assertEqual(a, b)` (for scalar values) throw on failure — the message becomes the reported reason.

```typescript
const double = (n: i32): i32 => n * 2;

@test
const testDouble = (): void => {
    assert(double(0) === 0, "doubling zero stays zero");
    assertEqual(double(21), 42);
    assertEqual((255).toString(), "255");
};
```

`assertThrows(fn)` asserts the error path: it calls `fn` and fails the test if the call returns without throwing. `assertThrows(fn, expectedMessage)` additionally compares the thrown `string`.

```typescript
const alwaysRejects = (): void throws string => {
    throw "insufficient funds";
};

@test
const testThrows = (): void => {
    assertThrows(alwaysRejects);
    assertThrows(alwaysRejects, "insufficient funds");
};
```

`fn` must declare what it throws and take no arguments. A function without a `throws` clause is rejected at compile time (`E0277`): there would be no type to catch, and the assertion would pass for a function that can never throw. A message can only be compared when the value thrown is a `string`, since no other type has a defined textual form. Internally the assertion lowers to an ordinary `try`/`catch`, so it uses the same error path as the rest of the language rather than a second mechanism.

```
$ tyrus test
ok testDouble
failures: 0
```

### Tuples

Tuples use TypeScript-style `[T, U]` type syntax and fixed-length array literal syntax. They compile to native LLVM structs (`{ T, U, … }`) and support heterogeneous elements, constant index access, destructuring, nesting, and use as function parameters and return types:

```typescript
const point: [f64, f64] = [3.0, 4.0];
const x: f64 = point[0];
const y: f64 = point[1];

const [left, right] = point;

const pair: [i32, string] = [1, "one"];
const nested: [[i32, i32], boolean] = [[3, 4], true];

const lengthSquared = (point: [f64, f64]): f64 => {
    return point[0] * point[0] + point[1] * point[1];
};
```

Tuple indexes must be integer literals so the compiler can prove the access is within bounds at compile time; an out-of-range index is a compile error (`E2493`), and a non-literal index is rejected because each position has its own type.

A wildcard `_` in an array or tuple destructuring position discards that element: it is still extracted and released like any other local, but declares no name the rest of the scope can read back, so a later `_` in the same pattern or scope never collides with an earlier one. Reading `_` afterward is an ordinary undeclared-identifier error (`E0425`), the same as any other name that was never declared:

```typescript
const parseStatus = (): [i32, string] => [200, "ok"];
const [statusCode, _] = parseStatus();
console.log(statusCode); // 200

const [_, statusMessage] = parseStatus();
console.log(statusMessage); // "ok"

const [_, _] = parseStatus(); // both elements discarded, no collision
```

`console.log` prints a tuple as `[1, "one"]`:

```typescript
console.log(pair); // [1, "one"]
```

#### Ownership, mutation, and borrowing

Tuples follow the same Rust-inspired ownership rules as the rest of the language:

- A tuple is **Copy when all of its elements are Copy** (e.g. `[i32, i32]`), mirroring Rust's `(i32, i32)`. A tuple that contains a non-Copy type such as   `string` **moves** on assignment and cannot be used afterwards.
- Declare the tuple with `let` to assign into a position by index. The element type is checked (`E0308`); assigning into a `const` tuple is rejected   (`E0384`).
- A Copy tuple is passed to a function by value (copied), so no borrow is needed. A tuple can still be borrowed with `&` and indexed through the   reference (auto-deref, like Rust) — useful to avoid moving a non-Copy tuple.

```typescript
let pair: [i32, string] = [1, "a"];
pair[0] = 5;     // ok: `let` allows in-place element writes
pair[1] = "b";

const sum = (p: [i32, i32]): i32 => p[0] + p[1];
const coords: [i32, i32] = [3, 4];
console.log(sum(coords)); // 7 — passed by value (Copy)
```

#### Differences from TypeScript

| Aspect | TypeScript | tyrus |
|--------|-----------|------|
| Runtime representation | JavaScript array | native struct `{ T, U, … }`, no boxing |
| Index | any expression, runtime bounds | **integer literal only**, bounds checked at compile time |
| Out-of-range index | `undefined` at runtime | compile error `E2493` |
| Assignment semantics | reference shared | **move** (non-Copy) or **copy** (all-Copy elements) |
| `const` element write | allowed (`t[0] = x`) | rejected (`E0384`); use `let` |
| Optional/variadic/labeled elements (`[a?, ...b]`, `[x: T]`) | supported | not in v1 |

### Closures

Function values use a native closure representation containing a function pointer and an environment pointer. Copy values referenced from an outer scope are captured by value:

```typescript
const factor: i32 = 3;
const offset: i32 = 2;
const transform: (i32) => i32 =
    (value: i32): i32 => value * factor + offset;

console.log(transform(10)); // 32
```

The compiler analyzes referenced names, allocates a typed native environment, emits an environment-aware LLVM function, and passes the environment through indirect calls. Synchronous functional-array callbacks may capture lexical values without transferring ownership of the captured resource. Capture ownership for escaping non-Copy closures and escaping-borrow lifetime validation remain prerequisites for unrestricted closures.

A function returned by a call can be called directly, without a binding in between:

```typescript
const makeAdder = (base: i32): (i32) => i32 => {
    return (value: i32): i32 => base + value;
};

console.log(makeAdder(5)(3)); // 8
console.log(makeUserFactory()().id);
```

The callee is then an expression rather than a name, so it carries no signature to look up: its type is the whole contract, and calling something that is not a function value is `E0618` with the range on the callee. A known limitation: a closure that captures a binding from two levels out (`a` in `(a) => (b) => (c) => a + b + c`) is not yet supported by closure conversion and fails to compile.

### Generics

Named functions support TypeScript-style type parameters, explicit type arguments, local inference from arguments, and `extends` constraints:

```typescript
interface Named { name: string; }

const identity = <T>(value: T): T => value;
const first = <T extends string>(value: T): T => value;
const greet = <T extends Named>(value: T): string => value.name; // constraint members are accessible

const number: i32 = identity<i32>(42);
const message: string = identity("tyrus");
const constrained: string = first("native");
const person: Named = { name: "Ada" };
const label: string = greet(person);
```

Generics use native monomorphization. The compiler infers or validates each concrete type combination and emits one LLVM function specialization per unique combination; no runtime type metadata or dynamic dispatch is added. Generic substitution is recursive through arrays, references, optionals, and function types.

Generic function values and trait-style bounds remain pending. Contextual callback inference and generic collection methods are supported by native arrays. The remaining gaps prevent the current subset from being described as full TypeScript generic compatibility.

### Async and Promise

tyrus recognizes `async` functions, `await` expressions, and the native `Promise<T>` type. An `async` function must declare or infer a `Promise<T>` return type, `return value` inside that function is checked against the payload `T`, and `await expr` is only valid inside an async function when `expr` has type `Promise<T>`. `Promise` is reserved for the native async result type: importing, aliasing, or redeclaring it in user code is rejected with `promise-native-shadow`.

```tyrus
async function load(): Promise<void> {
    console.log("loaded");
}

async function main(): Promise<void> {
    await load();
    console.log("done");
    try {
        const failure: Error = { message: "async failure" };
        await Promise.reject(failure);
    } catch (error: Error) {
        console.log(error.message);
    } finally {
        console.log("cleanup");
    }
}
```

An async function may return either its payload or a native `Promise` for that payload. Direct Promise returns are adopted without an additional suspension while preserving fulfillment, rejection, cancellation, and payload ownership; `no-unnecessary-await` reports and safely fixes redundant `return await expr`. Rejections use the native `Error` type with a readonly `message`; arbitrary rejection values are rejected. `AggregateError` adds a stable message and an ordered readonly `errors: Error[]` list. Supported async `try`/`catch`/`finally` paths recover rejected awaits and execute `finally` once. The LSP provides native hover, completion, and signature metadata for these types and the Promise method surface. The executable subset supports named async functions returning `Promise<void>` or supported payloads, top-level suspension points, awaited payload bindings, explicit value returns, direct Promise delegation, `return await`, required Copy parameters, owned string parameters, native `Promise<T>` handles, optional parameters with supported Copy or owned payloads, arrays with Copy or string elements, Copy and string `rest` arrays, Copy and string array destructuring, Copy object destructuring, objects whose stored fields are Copy, string, or string arrays, defaulted and validated Copy parameters, supported locals, immutable or mutable strings preserved across suspensions when every value comes from a string literal or a string method that guarantees a newly allocated buffer, immutable array literals whose elements are Copy values or string literals, fresh Copy-element results from non-mutating array methods, owned `string.split` results, mutable Copy-element arrays reassigned only from fresh owned forms, mutable string arrays reassigned between string-literal arrays and owned `string.split` results, immutable object literals whose required fields contain Copy values, string literals, or string-literal arrays, and mutable object literals with recursively supported fields, including whole-object and individual owned-field replacement. A promise may be started first and awaited later through a local binding, an `async` closure stored in a local may suspend inside its own body while capturing supported values from the enclosing scope, a suspension inside a `try` block may be discarded, bound, or assigned to an existing binding, a `try` body that is a single `if` with one suspending branch reuses the if-branch lowering while routing a rejection to the local `catch` and running the `finally` once on every path, an `if` outside a `try` may suspend in either or both branches, and when both suspend a frame discriminator resumes the selected branch so direct awaits may be discarded, assigned to the same existing binding, or bound under distinct branch-local names used by following statements, and an awaited payload widens into an optional binding such as `const value: T? = await operation`. A `throw` that no `catch` of the async function itself handles rejects the `Promise` the function returns, carrying the `message` of a thrown `Error` or the thrown `string`, and `throw await promise` follows the same path. An `if` condition may be a direct `await` or contain one nested suspension evaluated first, as in `if ((await score()) > 0)`, before selecting exactly one branch. Loop conditions support the same direct or first nested suspension and are re-evaluated on every resumption; nested condition payloads must be Copy. Mutable string frame slots carry an ownership bit: reassignment releases the previous owned buffer before replacing it, and frame destruction releases the final owned value exactly once without freeing static literals. Mutable Copy-array frame slots release the previous buffer before replacement and release the final buffer during frame destruction; mutable string-array slots carry a cleanup mode that selects shallow buffer cleanup for static elements or deep cleanup for owned `string.split` elements; indexed assignment and `push`/`unshift` first normalize shallow arrays to deep ownership and clone inserted elements, while `pop`/`shift` transfer removed elements into owned optionals, `reverse` and `sort` reorder unique owned pointers in place, `fill` and `copyWithin` replace destinations with independent clones, and `splice` transactionally transfers removed elements while cloning insertions. Other Copy-array slots release their data buffer once, immutable `string.split` frame slots deeply release every allocated element and the buffer, and supported object locals release each nested string-array buffer once while retaining static string fields. Recursively owned frame locals carry initialization bits, and async frames are zero-initialized and use generated cleanup callbacks for retained dependencies, owned string locals, owned array buffers, supported object locals, and owned parameter storage, including deep clone/drop of string arrays, direct string fields, and string-array fields in supported object parameters. Temporary widening boxes for optional async arguments are released after the callee clones them into its frame; expression-aware recursive cleanup releases owned fields produced for the argument without freeing static literals or borrowed bindings. A Promise cannot be discarded as a bare expression: `async-unused-promise` requires callers to await it, return it, or keep it for an explicit later await. Arbitrary function-returned strings without a proven ownership contract, arrays returned by arbitrary functions, mutable Copy-array assignments without a proven fresh buffer, mutable string-array assignments outside string-literal arrays or `string.split`, owned types without native representation or recursive clone/drop glue are rejected semantically by `async-owned-local-unsupported`, with the primary range on the declaration, related information on the suspension, and actionable help. Capturing async closures use the equivalent `async-unsupported-capture` diagnostic; unsupported control-flow suspension positions and the remaining owned parameter patterns also use stable analyzer diagnostics.

A `switch` in an async function may await its subject, arbitrarily composed case expressions with one or more suspensions, and multiple direct suspensions across its cases and `default`. Case expressions preserve left-to-right evaluation and short-circuiting, run sequentially, and stop after the first match; the subject is consumed once before dispatch, unselected cases bypass their suspensions, and each resumption preserves case-local bindings, fallthrough, `break`, rejection, and supported payload ownership. A clause may contain a suspending `if` or a suspending `while`, `do...while`, `for`, or Copy-element `for...of`; loop state survives every suspension and `break`/`continue` retain their normal targets. One suspending `switch` may also appear directly inside those control-flow forms or a `try` whose handlers are synchronous.

Synchronous Tyrus functions that return a supported owned value use a caller-owned return ABI. Strings, Copy arrays, string arrays, and recursively supported objects returned this way may be stored in async frames, reassigned from another owned return where the local form permits it, and destroyed exactly once.

When the `try` itself suspends, `catch` and `finally` may contain repeated direct `await` statements, awaited bindings, and awaited assignments. A `catch` may also suspend after a synchronous `try` throws. A single `if` may suspend in either or both branches; when both suspend, each direct await may be discarded, assigned to the same existing binding, or bound under a distinct branch-local name used by its following statements. Inside a `try`, rejected dependencies route to the local `catch`; both `catch` and `finally` may suspend before all paths converge. An asynchronous `finally` runs exactly once; successful cleanup preserves a pending rejection, and a rejection from `finally` replaces the pending rejection.

Suspensions may cross arbitrarily nested blocks, `if` branches, and loops. The native state machine preserves common enclosing loop instances and lexical scopes between sibling suspension paths, including nested `if` statements whose two branches suspend, so `break`, `continue`, branch-local bindings, and surrounding statements retain their normal behavior.

A suspending `finally` persists its pending completion explicitly in the async frame. Normal flow, rejection, `return`, `break`, `continue`, and `throw` resume only after every cleanup suspension finishes; a completion produced by `finally` overrides the pending completion, and rejection from an awaited cleanup operation takes precedence. The cleanup body runs exactly once.

Loop conditions may place a short-circuiting guard before a nested suspension, as in `while (active && await next(index) < limit)`. The guard is evaluated before creating the dependency on every iteration; when false, the loop exits without calling or awaiting that dependency. The awaited payload must currently be Copy.

Owned async payloads currently include strings, Copy arrays, string arrays, and objects recursively composed of Copy, string, string-array, or other supported object fields. Fulfillment clones deeply when ownership is not transferred, `return await` transfers once, and generated type-specific destructors release nested object payloads. Async object parameters use the same recursive clone/drop rules.

The borrow checker treats `await` as a suspension point. Stored references and reference parameters that are still live across `await` are rejected with `async-borrow-across-await`; owned values and `Copy` values may cross a supported suspension point.

Promise operations can settle across threads, and supported `await` expressions suspend without busy-wait until the awaited operation completes. Payload ownership transfers once, and supported owned payloads receive deep cleanup when discarded without consumption. Aggregate runtime operations preserve input order, retain losing inputs until settlement, enforce checked allocation limits, and select the first observed settlement for races. Continuation callbacks are scheduled instead of running inline, and returned Promises are flattened.

The executable v0.1.0 Promise library includes `Promise.resolve`, `Promise.reject`, `Promise.all`, `Promise.race`, `Promise.allSettled`, `Promise.any`, `Promise.withResolvers`, `then`, `catch`, and `finally`. Method calls accept explicit generic arguments when inference is unavailable, including `Promise.reject<T>(error)` and `Promise.withResolvers<T>()`. Only native `Promise<T>` values are awaitable, rejections use `Error` or `AggregateError`, and tyrus does not claim JavaScript microtask ordering. Top-level `await` and Node.js interoperability remain outside v0.1.0.

The native `tyrus:tasks` module provides `sleep(ms: u64): Promise<void>` and cooperative `cancel<T>(promise: Promise<T>, reason: string): boolean`. `await sleep(ms)` suspends the current async function without blocking an executor thread. Cancelling a pending Promise settles it once with the supplied reason, which propagates through `await` and can be handled with `try`/`catch`; the blocking global `sleep` form is intentionally not supported.

### Modules

Local modules use named imports and declaration exports. Relative imports may include the `.tyr` extension or omit it:

```typescript
// math.tyr
export const add = (left: i32, right: i32): i32 => left + right;
export const factor: i32 = 2;
```

```typescript
// main.tyr
import { add, factor as multiplier } from "./math";

const result: i32 = add(40, multiplier);
console.log(result);
```

A module may also publish a binding after declaring it, rename it on the way out, and declare one default export:

```typescript
// math.tyr
export const add = (left: i32, right: i32): i32 => left + right;

const subtract = (left: i32, right: i32): i32 => left - right;
export { subtract as minus };

export default add;
```

The import side has the matching forms. A default import binds the source module's default export under any local name, a namespace import binds every export at once, and both may be combined with named imports in one statement:

```typescript
import sum from "./math";                    // default
import { add, minus as sub } from "./math";  // named, with an alias
import sum, { minus } from "./math";         // default plus named
import * as math from "./math";              // namespace
import { default as plus } from "./math";    // the explicit spelling of a default import
```

A namespace is resolved at compile time: `math.add(1, 2)` becomes a direct call to that module's function, and no namespace value exists at runtime. Reaching for a name the module does not export is a compile error that names both the module and the member.

A module can forward another module's exports without binding them locally:

```typescript
export { minus as difference } from "./math";  // forward one name, renamed
export * from "./extra";                       // forward every named export
```

`export *` forwards named exports only — it never forwards the source's `default`, matching ECMAScript. Two exports publishing the same public name are a compile error rather than a silent last-one-wins.

`export default` accepts a named declaration (`export default function name() { ... }`), a reference to an existing binding (`export default name;`), or an anonymous function. It rejects other anonymous expressions such as `export default 42;`: an unnamed binding publishes a type importers cannot observe, so the compiler asks for a name first.

Imports are resolved recursively at compile time. Circular imports, duplicate names and imports of non-exported symbols are compilation errors. Native standard-library modules use the `tyrus:` prefix. External packages are not supported yet.

### Error handling

tyrus uses TypeScript's `throw` / `try` / `catch` / `finally` syntax. Error propagation is **stack-unwinding-free**: the compiler converts each `try` block into a stack-allocated flag and value slot checked after the body exits, so the happy path carries zero overhead.

#### `throw`

`throw` accepts any typed value. The thrown type is inferred from the expression and verified against the enclosing `catch` clause at compile time.

```typescript
const divide = (a: f64, b: f64): f64 => {
    if (b === 0.0) {
        throw "division by zero";
    }
    return a / b;
};
```

#### `try / catch`

The catch clause must declare an explicit type annotation. The compiler emits a type error (`E0308`) when the thrown type is not assignable to the catch type.

```typescript
try {
    const result: f64 = divide(10.0, 0.0);
    console.log(result);
} catch (e: string) {
    console.log(e);
}
```

#### `try / catch / finally`

The `finally` block runs unconditionally after the try body exits. It is emitted into both exit paths (error and success) at the LLVM level.

```typescript
try {
    throw "problem";
} catch (e: string) {
    console.log(e);
} finally {
    console.log("cleanup always runs");
}
```

#### Nested `try` blocks

Inner `throw` statements are caught by the innermost enclosing `catch`. Each try block maintains its own independent catch frame on the stack.

```typescript
try {
    try {
        throw "inner error";
    } catch (inner: string) {
        console.log(inner);
    }
    console.log("outer try continues");
} catch (outer: string) {
    console.log(outer);
}
```

#### Limitations (v1)

- `finally` executes before control leaves `try` or `catch` through `return`, `throw`, `break`, or `continue`. A control-flow statement inside `finally` can replace the pending exit and is reported by `no-unsafe-finally`.

### Control flow

```typescript
// if / else if / else
if (x > 10) {
    console.log("greater");
} else if (x === 10) {
    console.log("exactly ten");
} else {
    console.log("less");
}

// while
let i: i32 = 0;

while (i < 10) {
    i += 1;
}

// for (TypeScript-style)
for (let j: i32 = 0; j < 10; j += 1) {
    if (j === 5) {
        break;
    }

    console.log(j);
}

// do … while
// (pending)
```

### Unary operators

Numeric negation and identity, with `++`/`--` in both prefix and postfix forms:

```typescript
const value: i32 = -42;
const neg: i32 = -value;  // numeric negation
const pos: i32 = +value;  // numeric identity (no-op)

let counter: i32 = 0;
counter++;       // postfix increment → 1
++counter;       // prefix increment → 2
counter--;       // postfix decrement → 1
--counter;       // prefix decrement → 0

const pre: i32 = ++counter;  // pre: 1, counter: 1
const post: i32 = counter++; // post: 1, counter: 2
```

`++` and `--` require a mutable numeric target and work with both integers and floats.

### Bitwise operators

Bitwise operators require integer operands (`i32` or `i64`) and produce an integer result of the same type:

```typescript
const a: i32 = 5;   // 0101
const b: i32 = 3;   // 0011

const bitAnd: i32 = a & b;   // 0001 → 1
const bitOr: i32  = a | b;   // 0111 → 7
const bitXor: i32 = a ^ b;   // 0110 → 6
const bitNot: i32 = ~a;      // ...11111010 → -6

const shl: i32 = a << 1;  // 1010 → 10

const negative: i32 = -16;
const shr: i32 = negative >> 2;   // -4 (sign-extending)
const ushr: i32 = negative >>> 2; // 1073741820 (zero-fill)
```

Compound assignment forms are supported for mutable variables:

```typescript
let value: i32 = 5;
value &= 3;    // value = value & 3
value |= 2;    // value = value | 2
value ^= 1;    // value = value ^ 1
value <<= 1;   // value = value << 1
value >>= 2;   // value = value >> 2
value >>>= 2;  // value = value >>> 2
```

`&` is also used for borrow expressions (`&T`, `&mut T`). The parser disambiguates by position: prefix `&` is a borrow, infix `&` is bitwise AND.

### Ternary operator

Conditional expression `condition ? whenTrue : whenFalse`:

```typescript
const value: i64 = 42;
const label: string = value > 0 ? "positive" : "non-positive";
const grade: string = score >= 90 ? "A" : score >= 80 ? "B" : "C";
```

The condition must evaluate to `boolean` and both branches must have the same type. Ternary associates right-to-left for chaining.

### Pipeline operator (`|>`)

The pipeline operator composes functions top-to-bottom. Without a topic token, `left |> right` injects the value on the left as the **first argument** of the call on the right. With the topic token `%`, the value on the left is inserted exactly where `%` appears. Both forms are pure compile-time sugar, so there is no runtime pipeline object or dispatch cost.

```typescript
const double = (n: i64): i64 => n * 2;
const increment = (n: i64): i64 => n + 1;

// Reads top-to-bottom: double(5) -> increment -> double
const result: i64 = 5 |> double |> increment |> double; // 22
```

The right side can be a bare function, a method, or an existing call; when it already has arguments, the piped value is inserted first:

```typescript
const clamp = (n: i64, max: i64): i64 => (n > max ? max : n);

const bounded: i64 = 100 |> clamp(50); // clamp(100, 50) => 50
const explicit: i64 = 100 |> clamp(%, 50);
"hello" |> console.log;                // console.log("hello")
```

Pipe chains may mix implicit and topic-token steps:

```typescript
const value: i64 = 5
    |> double
    |> clamp(%, 50)
    |> increment;
```

The operator is left-associative and binds looser than arithmetic, so `a + b |> f` is `(a + b) |> f`. In implicit mode, the right side must be callable; a non-callable target (e.g. `x |> 5`) is a `pipe-not-callable` error. In topic mode, `%` is only valid on the right side of a pipe, and nested pipeline topics do not leak into the outer pipe. The type checker verifies the piped value at the effective argument position and the whole expression takes the right side's return type. The formatter preserves `|>` verbatim and prints chains with more than one pipe line-by-line.

### Scoping

Variables are scoped to their enclosing block `{ }`. Accessing a variable outside its scope is a compile-time error:

```typescript
const enabled: boolean = true;

if (enabled) {
    const x: i32 = 10;
    console.log(x);
}

console.log(x);  // ERROR: x is out of scope
```

### `do...while` loop

Executes the body once before checking the condition:

```typescript
let i: i32 = 0;
do {
    console.log(i);  // prints 0, 1, 2
    i = i + 1;
} while (i < 3);
```

### `switch` statement

Matches an expression against literal cases. Each case body must be wrapped in `{ }` (or be a single statement):

```typescript
const x: i32 = 2;
switch (x) {
    case 1: { console.log("one"); break; }
    case 2: { console.log("two"); break; } // prints "two"
    default: { console.log("other"); }
}

const name: string = "bob";
switch (name) {
    case "alice": { console.log("alice"); break; }
    case "bob":   { console.log("bob"); break; } // prints "bob"
    default:      { console.log("unknown"); }
}
```

Like TypeScript, a matched case falls through to each following body until a `break`, `return`, `throw`, or the end of the `switch`. `break` exits the nearest loop or `switch`. `continue` still targets the nearest enclosing loop, including when written inside a nested `switch` or `match`. `match` arms never fall through and reject `break` that could ambiguously target an outer construct (`E0269`). A `break` outside every loop and `switch`, or a `continue` outside every loop, is an error (`E0268`).

### Spread operator `...`

Spreads an array into another array literal:

```typescript
const a: i32[] = [1, 2, 3];
const b: i32[] = [...a, 4, 5];  // [1, 2, 3, 4, 5]
```

### Union types

`tyrus` supports **union types** via `type` aliases with `|` syntax. Each variant is an inline object. All variants are merged into a flat LLVM struct at compile time; fields not present in a given variant default to zero values:

```typescript
type ID =
    | { kind: string; value: i32 }
    | { kind: string; label: string };

const userID: ID = { kind: "numeric", value: 42 };
const productID: ID = { kind: "sku", label: "TYRUS-001" };
```

Union types are checked at compile time: assignment succeeds if the provided fields are a subset of the merged variant fields. Unused fields are filled with zero values (empty/absent storage for pointer-backed values, 0 for numbers, false for booleans).

Tagged unions narrow through literal discriminant checks. The compiler tracks both positive and negative branches, including unions with more than two variants, so each branch exposes the fields that remain valid for the narrowed variant set:

```typescript
type Shape =
    | { kind: "circle"; radius: f64 }
    | { kind: "square"; size: f64 }
    | { kind: "rect"; width: f64; height: f64 };

const printShape = (shape: Shape): void => {
    if (shape.kind === "circle") {
        console.log(shape.radius);
    } else if (shape.kind === "square") {
        console.log(shape.size);
    } else {
        console.log(shape.width);
        console.log(shape.height);
    }
};
```

### Pattern Match (`match`)

> ⚠️ **TypeScript divergence**: `match` and `when` are reserved keywords in tyrus, although `when` has no active syntax. TypeScript has no native pattern matching syntax.

Pattern matching destructures and matches values using `pattern =>` arms. Combined with union types, it mirrors the expressiveness of Rust enums:

```typescript
// Discriminated union (equivalent to a Rust enum)
type Result =
    | { tag: string; data: string }
    | { tag: string; code: i32; message: string };

const createExample = (): Result => {
    return { tag: "error", code: 404, message: "Not Found" };
};

const res: Result = createExample();

match (res) {
    // Match variant by discriminant + capture data
    { tag: "success", data } => {
        console.log(`Data: ${data}`);
    }
    // Guard on a captured binding
    ({ tag: "error", code, message }) if (code === 404) => {
        console.log(`Error specific 404: ${message}`);
    }
    // Match same discriminant without the guard
    { tag: "error", message } => {
        console.log(`Other error: ${message}`);
    }
    // Wildcard (default)
    _ => {
        console.log("Unknown result");
    }
}
```

Supported patterns:

Parentheses around the pattern are always optional. For example, `"ready" =>` and `("ready") =>`, or `{ tag: "ok" } =>` and `({ tag: "ok" }) =>`, have identical meaning.
- `<literal> =>` — matches a specific literal value (integers, floats, strings, booleans)
- `_ =>` — wildcard, matches any value (acts as default)
- `<name> =>` — captures the value in a new binding
- `<pattern> if (<cond>) =>` — guarded arm (both pattern and guard must match)
- `({ key: "literal", key2 }) =>` — object destructure with literal field matching and bindings
- `[a, b, ...rest] =>` — parsed, but currently rejected with a semantic diagnostic until array-pattern codegen is implemented
- `a..b =>` / `a..=b =>` / `..b =>` / `a.. =>` — range pattern over a numeric or `char` subject; `a..b` excludes `b`, `a..=b` includes it, and either bound may be omitted for an open range

The compiler narrows the matched variant and exposes only the fields present in that variant as typed bindings in the arm body and guard. For union subjects, `match` must cover every variant unless it has a wildcard or default arm. Arms that cannot be reached are reported as warnings.

A range pattern's bounds must be assignable to the subject's own type, and an empty or inverted range (`10..5`) is a warning, not an error — it simply never matches:

```typescript
const letterGrade = (score: i32): string => {
    match (score) {
        90..=100 => { return "A"; }
        80..89   => { return "B"; }
        ..60     => { return "F"; }
        100..    => { return "F"; }
    }
    return "?";
};

console.log(letterGrade(95)); // "A"
console.log(letterGrade(150)); // "F"
```

### Type Assertions (`as`)

Type assertions use the `as` keyword to explicitly tell the compiler that a value should be treated as a different type. This is a compile-time-only construct — no runtime check is performed in release builds, though debug builds may validate the conversion.

```typescript
const value: i32 = 42;
const converted: f64 = value as f64;

const truncated: u32 = 256 as u32;
const promoted: i128 = truncated as i128;
```

A numeric conversion between `i32`, `i64`, `i128`, `isize`, `u32`, `u64`, `u128`, `usize`, `f32`, `f64`, and `f128` **preserves the value or aborts**. It never wraps:

- **Widening**: always succeeds; sign is preserved.
- **Narrowing**: succeeds when the value fits the target's bounds, aborts otherwise. What fits depends on the bounds of both types rather than on their widths, so a `u32` holds a value above `i32.MAX` while a negative number never fits a `u32`, not even one of the same width.
- **Integer to float**: converts to the nearest representable float.
- **Float to integer**: truncates toward zero; the fractional part is discarded, which is a conversion and not a loss of magnitude.

```typescript
const big: i64 = i32.MAX as i64;       // widening: always fits
const back: i32 = big as i32;          // fits, so it converts
const float: f64 = 42 as f64;          // integer to float
const whole: i32 = 3.99 as f64 as i32; // 3 — truncates toward zero

const lost: u32 = u64.MAX as u32;      // aborts: the value does not fit
const negative: u32 = (-1) as u32;     // aborts: a u32 has no negatives
```

Use `as T?` when a value that does not fit is an expected case: it yields absence instead of aborting, so the program recovers with `??`, `?.` or narrowing.

```typescript
const maybe: u32? = u64.MAX as u32?;   // empty, no abort
console.log(maybe ?? 0);
```

**Every profile emits these checks.** Signed arithmetic overflow and narrowing conversions are verified in release exactly as in debug, so a debug run predicts what the shipped binary does. Skipping them in release used to make `i32.MAX + 1` abort under test and silently produce `i32.MIN` in production; that difference is gone. Unsigned *arithmetic* still wraps by definition (`u8` `255 + 1` is `0`) — that is modular arithmetic on the type, not a lost conversion.

Non-primitive assertions (object types, arrays) pass through as identity. This is equivalent to TypeScript's `value as Type` syntax.

### `typeof` Operator

The `typeof` operator returns a string describing the tyrus type of a value. Primitive numeric types keep their native names, so `i32`, `u64`, and `f128` are distinct results instead of collapsing to JavaScript's `"number"`:

```typescript
const t1: string = typeof 42;       // "i32"
const t2: string = typeof "hello";  // "string"
const t3: string = typeof true;     // "boolean"
const t4: string = typeof [1, 2];   // "object"
```

**Type query** — captures the compile-time type of an expression in a type alias:

```typescript
type T = typeof 42;
const x: T = 100;   // T is i32
```

**Narrowing** — `typeof` comparisons in `if` conditions narrow the flow type of the variable:

```typescript
const value: string | i32 = 42;
if (typeof value === "i32") {
    console.log(typeof value);  // typeof narrows to "i32" here
}
```

At runtime, `typeof` on a union reads the union tag and returns the native type name of the active variant.

---

## What is NOT in v1 (planned for v2+)

| Feature | Target version |
|---------|---------------|
| Borrowed slices | v2 |
| Structs | v2 |
| Explicit lifetimes (`'a`) | v2 |
| Exhaustive pattern checking | v2 |
| Generic function values and trait-style bounds | v3 |
| Traits | v3 |
| Non-`Copy` and borrowed closure captures | v3 |

---

## Known Divergences from TypeScript

These are intentional differences where tyrus chose a different path from TypeScript:

| Feature | TypeScript | tyrus | Reason |
|---------|-----------|------|--------|
| Pattern match | ❌ (no native syntax) | `match (expr) { pattern => body }` | Exhaustive checking and destructuring without `if`/`switch` boilerplate |
| `match` / `when` as keywords | free identifiers | reserved keywords | `match` enables pattern matching; `when` remains reserved without active syntax |
| Tuple indexing | any expression, runtime bounds | integer literal only, bounds checked at compile time | Each position has a fixed type; compile-time safety |
| Tuple assignment | shared reference | move, or copy when all elements are Copy | Ownership and value semantics inspired by Rust |

---

## Comparison with TypeScript and Rust

| Feature | TypeScript | Rust | tyrus |
|---------|-----------|------|------|
| Syntax | TS | Rust | **TS** |
| Runtime | JS (V8/Node) | native | **native** |
| Garbage collector | ✅ (V8 GC) | ❌ | ❌ |
| Null safety | partial (`strictNullChecks`) | `Option<T>` | **`T?`** |
| `undefined` | ✅ | ❌ | **❌** |
| Move semantics | ❌ | ✅ | **✅** |
| Borrow checker | ❌ | ✅ | **✅** |
| Compiled via | tsc → JS | LLVM | **LLVM** |
| Type annotations | optional | required | **required** |

---

## License

MIT
