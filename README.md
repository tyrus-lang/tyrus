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
| **No `undefined`** | Variables must be initialized before use, the compiler rejects uninitialized reads |
| **No `null` literal** | Optional values are expressed as `T?`/`Optional<T>`; absence comes from `None`, optional fields, optional parameters, and external boundaries |
| **Move by default** | Non-Copy types are moved on assignment; the original variable becomes invalid |
| **Copy for primitives** | `i32`, `i64`, `f32`, `f64`, `boolean` are implicitly copied, no move semantics |
| **Strict equality** | Uses `===` and `!==` (no implicit coercion) |
| **Type inference for initializers** | A variable's type is inferred from its initializer (`const n = 42` is `i32`); an explicit annotation is required only when there is no initializer (`let x: i32;`) or the type cannot be inferred |

---

## Development Setup

The commands below are for contributors building the compiler from source. A supported end-user installer that installs the compiler and its system dependencies is planned for v0.1.0.

### Prerequisites

- Rust toolchain (`cargo`), https://rustup.rs
- LLVM 22 with clang

```bash
# Ubuntu / Linux Mint / Debian
sudo apt install llvm-22 llvm-22-dev clang-22 libclang-22-dev
```

The build links against LLVM 22 through `llvm-sys`. If LLVM 22 is not on the default path, which is the case for an official release tarball, and for any installation outside the distribution's own, set `LLVM_SYS_221_PREFIX` to your installation prefix (for example `/usr/lib/llvm-22`, or wherever you extracted the tarball). Prefer a local `.cargo/config.toml` over an environment variable (copy `.cargo/config.toml.example` as a starting point): it travels with the checkout and also applies to builds an editor or IDE starts, which do not read an interactive shell's profile.

The compiler records the `clang` that sits beside the LLVM it was built against and prefers it when linking your program, so the binary is linked by a version that matches the IR the compiler emits. Set `TYRUS_CLANG` to override that choice.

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
clang ──────────────────── native binary (./target/<name>)
```

### Array push fusion

A local array grown by a straight run of `push` is compiled as the array literal it is equivalent to, which lets the escape analysis keep it on the stack instead of the heap:

```typescript
let values: i32[] = [];      // compiled as
values.push(seed);           // let values: i32[] = [seed, seed + 1, seed + 2];
values.push(seed + 1);
values.push(seed + 2);
```

This matters because growing an array goes through a runtime call the optimizer cannot see through, so the allocation survives `--release` on its own. On a loop of 2 million iterations building a four-element array, the two forms measured **53.5 ms against 3.3 ms**.

The rewrite is exact: same elements, same order, same length, and the array still grows afterwards. The run stops at the first statement that is not a `push` onto that array, and an element that reads the array being built is never moved ahead of it. Element types are limited to `Copy`.

### Release link-time optimization

`tyrus build --release` optimizes across the boundary between your program and the runtime: the runtime staticlib carries bitcode, so the linker inlines runtime calls into the generated code and drops what is left unreachable. Development builds are untouched, the whole-program optimization takes the link from a fifth of a second to about eight, which does not belong in an edit-run loop.

Two halves, measured separately because they behave differently:

- **Size** shrinks about 3.3x for a program that uses the runtime, and barely moves for one that hardly touches it. This is dead code that section collection alone cannot reach.
- **Speed** depends on the shape of the program. A loop making many small runtime calls measured 1.12x faster; one making few heavy calls, filling, sorting and mapping a 400-element array, gained nothing, because its time is spent inside the runtime rather than reaching it.

This is on whenever the compiler knows an `ld.lld` from the LLVM it was built against, which is the case for a source build. A staticlib built without `-Clinker-plugin-lto` links exactly as before, without the cross-boundary optimization, so nothing breaks if the two are built separately.

### Runtime build profile

`tyrus build --release` optimizes your program with `-O3` and links a runtime staticlib built with the matching profile. An installed compiler carries one staticlib next to it and always uses that one; in a development checkout of this repository the compiler is `target/debug/tyrus`, so a release build reaches for `target/release/libtyrus_runtime.a` and falls back to the debug one only when it is missing, printing a `note:` on stderr when it does.

`-O3` guesses which branches are taken; a profile knows. `tyrus build --release --pgo-generate` produces an instrumented binary, running it writes profiles into `target/pgo/`, `tyrus pgo-merge` fuses them, and `tyrus build --release --pgo-use` compiles against the result, the optimizer then puts hot blocks together and moves cold ones out of the way. Measured at **1.20x** on a validation loop with five skewed branches and cold error paths, and **1.03x** on a plain arithmetic loop: the gain is layout, so it appears where there are branches to predict rather than arithmetic to do.

The note is worth acting on before measuring anything: an unoptimized runtime keeps `debug_assert`s and overflow checks, and it is not a small difference. On a loop of 300,000 awaited async calls the same program took **4.63 s against 0.40 s**, about **11.6×**, from that one choice. Run `cargo build --release -p tyrus-runtime` first.

### Memory allocator

Every tyrus binary, the compiler itself included, allocates through [mimalloc](https://github.com/microsoft/mimalloc) rather than the system allocator. The dependency carries mimalloc's `override` feature, which is required rather than optional: without it only the runtime's own Rust allocations would be covered, while the raw `malloc` calls the generated LLVM IR makes for `string` and array values would still go to libc. The `#[global_allocator]` is declared once in `crates/tyrus-runtime/src/lib.rs`, and both the compiler and every program it produces link that same staticlib, so neither has to opt in.

The gain is real but concentrated in allocation-heavy work. Measured on an HTTP endpoint that concatenates strings in a loop, with `ab -n 20000 -c 50` over three rounds per binary: a small response (~330 bytes, ~20 concatenations per request) showed no significant difference, the allocator is not the bottleneck at that size. A large response (~7.9 KB, ~500 concatenations per request) went from ~12.1k to ~16.8k requests per second, about **39% more throughput**, with tail latency down ~30–37%.

Two consequences worth knowing about:

- **Valgrind cannot see through mimalloc.** It serves allocations from an `mmap` arena memcheck never registers, while `free` still lands on the interposed symbol, every release is reported as an `Invalid free()`, which makes the run blind rather than merely noisy. There is no honest suppression for that, so `crates/tyrus-runtime` carries an additive `system-allocator` feature that skips the `#[global_allocator]` declaration, and `scripts/leak-check` always rebuilds with it. The leak corpus therefore validates ownership logic, not the allocator itself.
- **Only Linux has been measured.** mimalloc's `override` feature has uneven maturity across platforms; macOS and Windows have not been benchmarked or validated here yet.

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

**File:** `crates/tyrus-core/src/lexer/lexer.rs`

**Acronym:** *Lexical Analyzer*, breaks source text into **tokens**, the smallest meaningful units (keywords, identifiers, literals, operators).

The lexer scans the source string character by character and emits a flat list of typed tokens. Every keyword (`const`, `let`, `if`, `return`, `interface`, `enum`, `readonly`, `unknown`, `never`, …), literal (`42`, `"hello"`, `3.14`, `` `template` ``), operator (`+`, `===`, `??`, `&`, `|`, …), and symbol (`{`, `(`, `;`, …) is converted to a token. Whitespace and comments are discarded.

**Output:** `Vec<Token>`, e.g. `[Const, Ident("x"), Colon, TyI32, Eq, IntLit(42), Semicolon]`

---

#### 2. Parser (Syntactic Analyzer)

**File:** `crates/tyrus-core/src/parser/parser.rs`

**Acronym:** *Parser*, consumes tokens and builds an **AST** (Abstract Syntax Tree).

A hand-written recursive-descent parser that follows the grammar of the language. It recognizes TypeScript-compatible syntax for interfaces, enums, functions, variables, control flow (`if`, `while`, `for`, `do...while`, `switch`, `match`), operators with correct precedence, destructuring, spread, and generics.

**Output:** `Program` (the root AST node), containing items such as `Item::FnDecl`, `Item::InterfaceDecl`, `Item::EnumDecl`, `Item::TypeAlias`, `Item::Stmt`, and `Item::Import`.

---

#### 3. AST (Abstract Syntax Tree)

**File:** `crates/tyrus-core/src/ast/ast.rs`

**Acronym:** *Abstract Syntax Tree*, a tree data structure that represents the program's syntactic structure, omitting superficial details like parentheses, semicolons, and whitespace.

The AST is the central data structure of the compiler. Every downstream stage (type checker, borrow checker, codegen, formatter, LSP) walks or transforms it. Key nodes include `Expr` (expressions), `Stmt` (statements), `Item` (top-level declarations), `Type` (type annotations), and `Program` (root).

**Output:** The AST is consumed by the type checker and borrow checker; it is also the input for the formatter and the LSP analysis.

---

#### 4. Type Checker (Semantic Analyzer)

**File:** `crates/tyrus-core/src/type_checker/type_checker.rs`

The type checker walks the AST and performs semantic analysis:

- **Scope resolution**, maps every identifier to its declaration, handles lexical shadowing and module imports
- **Type inference**, infers the type of every expression (literals, operators, function calls, field access, array indexing)
- **Type validation**, checks assignability, operator compatibility, function argument types, return types, and exhaustive return paths
- **Generic monomorphization**, substitutes concrete types for generic parameters and validates `extends` constraints
- **Structural typing**, checks object literals against interface declarations field by field, including optional properties, excess-property checks, and immutable object updates

All diagnostics carry stable error codes (e.g. `E0308` for type mismatch, `E0425` for unknown identifier) and precise source ranges. Imported signatures are resolved across module boundaries before code generation.

**Output:** A fully typed AST, every expression node is annotated with its inferred type. Diagnostics are collected in a `Vec<CheckDiagnostic>`.

---

#### 5. Borrow Checker

**File:** `crates/tyrus-core/src/borrow_checker/borrow_checker.rs`

Walks the AST and enforces Rust-style ownership and borrowing rules at compile time:

- Each value has exactly **one owner** at any point in the program
- **Moved values** cannot be used again (the compiler tracks liveness)
- Borrows are **non-lexical**: a stored borrow ends at its binding's last mention, not at the end of the block
- `const` variables cannot be reassigned or mutably borrowed
- You may have **N immutable borrows** (`&T`) **OR** **one mutable borrow** (`&mut T`), never both simultaneously
- Variables of type `T?` must be handled before use with `??`, optional chaining, or an explicit unwrap
- The borrow checker validates function arguments, assignments, return values, and closure captures

##### Closure capture semantics

Closures use TypeScript arrow-function syntax with no explicit capture annotations. The compiler infers the correct capture strategy from the usage context:

What decides the strategy is whether the closure's value can outlive the function that built it, not whether it was given a name. A closure whose every mention is a call stays inside that function and captures the bindings themselves; one that is returned, passed as an argument, aliased, or stored anywhere may be run after the frame is gone, so it has to carry copies.

| Context | Strategy | Captured binding seen from inside |
|---------|----------|-----------------------------------|
| Every mention of the closure is a call (**confined**) | Stack-allocated environment of pointers into the enclosing frame (no `malloc`) | The binding itself, reads see the current value, writes reach the outside, state accumulates across calls |
| Direct argument to a synchronous array method, `map`, `filter`, `forEach`, `reduce`, … (**non-escaping**) | Same stack-allocated environment | The binding itself; the outer binding stays valid because nothing was moved |
| Returned, passed as an argument, aliased, or stored (**escaping**) | Non-Copy captures are **moved** into a heap-allocated environment (`malloc`) | A copy taken when the closure was built; assigning to it is `E0436`, and the outer binding is invalidated for non-Copy captures |

```typescript
function main(): void {
    // Confined: `bump` is only ever called, so it points at `counter` itself.
    let counter: i32 = 0;
    const bump = (): i32 => {
        counter = counter + 1;
        return counter;
    };
    console.log(bump());   // 1
    console.log(bump());   // 2
    console.log(counter);  // 2, the write reached the binding out here

    const prefix: string = "item";
    const numbers: i32[] = [1, 2, 3];

    // Non-escaping: prefix is borrowed by stack pointer, not moved.
    numbers.forEach((n: i32): void => { console.log(prefix); });
    console.log(prefix);  // OK: prefix was borrowed, not moved
}

function make(): () => i32 {
    let counter: i32 = 0;
    // Escaping by return: the environment outlives this frame, so it carries a
    // copy of `counter` and the write below could never be observed.
    return (): i32 => {
        counter = counter + 1;  // compile error E0436
        return counter;
    };
}
```

The same rule is what keeps a task started with `spawn` from sharing mutable state with the code that started it: a spawned closure always escapes, so a write to anything it captured is rejected, and only a `Mutex` or `RwLock` both sides hold can carry state across.

> **Known limitation.** The borrow checker still treats a non-Copy capture as a move even when the closure is confined and code generation borrows it. The outer binding is therefore invalidated in a case where it need not be, stricter than necessary, never unsound.

**Output:** Either the AST passes (program is safe to compile) or the borrow checker emits diagnostics with stable error codes.

---

#### 6. Code Generator (Codegen)

**File:** `crates/tyrus-codegen/src/lib.rs`

**Acronym:** *Code Generator*, translates the typed AST into **LLVM IR** (Low Level Virtual Machine Intermediate Representation).

Built on safe Rust bindings to LLVM, the codegen:

- Emits LLVM functions, structs, globals, and basic blocks
- Generates native arithmetic, bitwise, comparison, and logical operations
- Manages memory allocation (`alloca`), loads and stores for variables
- Implements ownership/move semantics via LLVM `memcpy`/`memmove`
- Generates runtime checks (bounds checks for arrays, null checks for `T?` unwraps, overflow checks in debug mode, division-by-zero guards)
- Monomorphizes generic functions, one LLVM function per concrete type combination
- Emits closures as typed `{ fn_ptr, env_ptr }` structs with two environment strategies: **heap-allocated** (`malloc`) for closures whose value escapes the function that built them, and **stack-allocated** (`alloca`) for those confined to it, which covers both the common `array.map/filter/forEach` callback and any closure that is only ever called, eliminating the heap allocation and giving the closure the captured bindings themselves rather than copies
- Accepts parentheses as type grouping, so an array of function type is written inline (`((n: i32) => i32)[]`) instead of only through an alias
- Calls the native runtime (`tyrus-runtime`) for console I/O, HTTP, and file operations

The LLVM IR is serialized to a `.ll` file and handed to `clang` for optimization and machine-code generation.

**Output:** `target/<name>.ll` (LLVM IR text) → linked by clang into a native binary.

---

#### 7. Formatter (tyrus-fmt)

**File:** `crates/tyrus-fmt/src/lib.rs`

**Acronym:** *Formatter*, pretty-prints the AST back to formatted source code.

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

**File:** `crates/tyrus-core/src/project/project.rs`

Reads the `tyrus.json` manifest file from the project root. Provides the project name, build flags, and dependencies to the CLI and the compiler pipeline.

---

#### 9. LSP (Language Server Protocol)

**File:** `crates/tyrus-lsp/src/lib.rs`

**Acronym:** *Language Server Protocol*, a standard protocol (JSON-RPC over stdio) that enables editor features like diagnostics, hover, completion, go-to definition, and inlay hints.

The tyrus LSP runs `tyrus lsp` as a subprocess and communicates with the editor (VS Code, Neovim, Emacs, etc.) via stdin/stdout. It reuses the same semantic analysis from `tyrus-core`, re-parsing and re-analyzing the source on each edit. There is no separate LSP-specific type checker, the compiler analysis is the single source of truth.

**Features:** syntax errors, type errors, borrow-check errors, hover with symbol types, go-to-definition (within a file and across modules), completion with function-call snippets and parameter placeholders, inlay hints for callback parameter names, automatic import edits and Quick Fix actions.

---

#### 10. Native Runtime (tyrus-runtime)

**File:** `crates/tyrus-runtime/src/lib.rs`

A static library written in Rust that provides the runtime services the generated code calls into:

- **Console I/O**, `print`, `printError`, `printWarn`, `printRaw`, `console.log`, `console.error`, `console.warn` share the same codegen emission path: a string-literal argument is written straight to a static buffer at compile time (no runtime string concatenation), and every argument is printed through direct `printf`/`dprintf` calls
- **HTTP routing**, `tyrus:http` module (`createRouter`, declarative `app.get` route objects, `app.listen`, per-identity token-bucket rate limits with optional shared `globalMax` and temporary `ban`, etc.) with native async request handling
- **Database tooling**, `tyrus:db` currently supports SQLite, PostgreSQL, MySQL, and MongoDB for runtime SQL or document operations through a shared Model API, and exposes `import { db } from "tyrus:db"`, parameterized `db.query` for snapshot-validated relational `SELECT`, `INSERT`, `UPDATE`, and `DELETE` with at most 999 bound parameters per statement (diagnosed during compilation and checked again by the runtime), and Model-based `findOne`, `findMany`, `count`, `insertOne`, `insertMany`, `updateOne`, `updateMany`, `deleteOne`, and `deleteMany` operations through imported `@model` interfaces; SQLite, MySQL, and PostgreSQL add a readonly `id: i64` using rowid, `auto_increment`, and `identity` by default, while MongoDB adds `_id: ObjectId`; declare `@id` only for a non-default MySQL or PostgreSQL strategy; `Model.count(filter)` returns `Promise<Result<u64, DbError>>` and uses the same checked filter rules as `findMany`; `Model.findOne(filter)` returns `Result<Optional<Model, void>, DbError>`; SQLite is bundled into native applications and needs no separate installation; model mutations bind values, reject omitted required insert fields unless the database column is nullable, has a default, or is the model primary key, restrict batch inserts to 500 rows and the conservative Tyrus cap of 999 parameters (the effective row limit is `min(500, floor(999 / inserted fields))`), reject empty mutation filters, and require `@id` or `@unique` equality for single-row updates and deletes; PostgreSQL and MySQL servers remain external to the application and are provisioned by the developer; server database URLs are read from `database.connectionEnv` through the process environment or `security.envFile`; MongoDB exports `ObjectId` from `tyrus:db`, generates `_id` when an insert omits it, includes `_id` in Model read results, and converts typed `ObjectId`/`ObjectId[]` fields and filters to validated BSON ObjectId values; runtime reads support `count`, `findOne`, and numbered or cursor-paginated `findMany` through structured document filters, while Model mutations support all six insert, update, and delete methods; all database methods are asynchronous and return `Promise<Result<..., DbError>>`, so every call must be awaited; SQL transaction handles are available through `db.beginTransaction`, the `{ transaction }` option to `db.query` and non-paginated Model operations, `db.commitTransaction`, and `db.rollbackTransaction` for SQLite, PostgreSQL, and MySQL, and successful commit or rollback resolves to `true`; a failed query or Model operation rolls back the transaction and invalidates its handle automatically, while application-detected failures require an explicit `db.rollbackTransaction`; paginated `findMany` manages its own read transaction; numbered `findMany` pagination returns `Page<T>` with `items`, `total`, `pageSize`, `page`, and `totalPages`, while cursor pagination returns `items`, `total`, `pageSize`, and `hasMore`, with `nextCursor` containing the serialized last-row identifier when more results are available; SQL must be a literal, `SELECT *` is narrowed to requested interface fields when each field maps to a unique column, model reads expand physical columns with aliases for logical field names, `findMany` validates equality, comparison, membership, text matching, and OR-group filters against model metadata and the schema snapshot, inner and outer joins with equality conditions resolve qualified columns and require optional result fields for sides that may be absent, `COUNT`, `SUM`, `AVG`, `MIN`, and `MAX` require `AS` aliases and expose their checked result types, `GROUP BY` validates all plain projections and `HAVING` filters groups using grouped columns or aggregate aliases, `@model`, `@column`, `@id`, `@unique`, `@default(value)`, and `@foreignKey` declare relational Model mappings and constraints checked against the snapshot; SQLite synthesizes a readonly `id: i64` and an integer primary key without requiring a declared ID field, and MongoDB synthesizes `_id: ObjectId`; MySQL requires `@id({ strategy: "auto_increment" })` with a signed integer, `@id({ strategy: "uuid" })` with imported `Uuid`, or `@id({ strategy: "uuid_short" })` with `u64` (including the full unsigned 64-bit range), while PostgreSQL defaults to `identity` for signed integers and supports native UUIDv4 (`Uuid`) and UUIDv7 (`Uuid7`, PostgreSQL 18 or later); insert methods return the created Model or Model array, including generated IDs for integer, UUID, and `uuid_short` strategies; single-row updates and deletes return an optional Model, and multi-row mutations return the affected-row count; `@belongsTo`, `@hasOne`, `@hasMany`, and `@manyToMany` declare optional Model relationships loaded explicitly through `findMany` `include` in one SQL statement, with one-level depth and no lazy loading; relation includes can select scalar fields and return the corresponding projected type, `hasMany` and `manyToMany` includes require a literal `relationLimit` from 1 through 500 for each collection, and related collections are ordered by their `@id`; `@model` creates synthetic `createdAt` and `updatedAt` fields of type `Instant` by default, `{ timestamps: false }` disables them, and `{ snakeCase: true }` changes only their physical column names; SQLite stores them as UTC text, PostgreSQL as `TIMESTAMPTZ`, and MySQL as `DATETIME(3)`, rejecting values with precision those backends cannot preserve; PostgreSQL and MySQL generate initial schemas and safe incremental migrations for new tables, additive columns, literal defaults, unique constraints, and optional foreign keys when the live schema and snapshot prove the change safe; and `tyrus db introspect`, `tyrus db check`, and `tyrus db explain-sql` manage schema snapshots and inspect SQL without exposing values.
- **MongoDB ODM safeguards**, filter values and insert/update values are checked against declared Model field types during compilation and validated as BSON at runtime, required fields are checked on inserts, typed `ObjectId` and `ObjectId[]` values are converted without treating ordinary strings as identifiers, and unsupported relational metadata (`@unique`, `@default`, `@foreignKey`, or relationships) is rejected; automatic Model timestamps are supported; Tyrus creates a missing MongoDB collection with a server-side validator on the first Model insert and leaves existing collections unchanged, so external writes to existing collections remain outside runtime validation; BSON documents and filters above 16 MiB are rejected with `ERR_DB_DOCUMENT_TOO_LARGE`.
- **File system**, `tyrus:fs` module (`readFile`, `readFileStream`, `readFileSync`, `writeFile`, `writeFileStream`, `writeFileSync`, `exists`, `appendFile`, `readdir`, `mkdir`, `rm`, `cp`, `mv`, `removeAll`, `stat`, `metadata`, `diskUsage`, `mime`, `chmod`, `chown`, `readlink`, `symlink`, `hardLink`, `canonicalize`, `glob`, `search`, `diff`, `atomicWrite`, `tempDir`, `tempFile`, `watch`) with recoverable `FsError`, bounded binary streams, async variants, and cross-platform path resolution
- **Archives**, `tyrus:archive` module (`pack`, `list`, `unpack`, `packStream`, `unpackStream`) creates ZIP, TAR, and TAR.GZ archives with the format taken from the lowercase destination extension, detects the format of existing archives from their content, streams data through bounded buffers on a blocking pool, and extracts safely by default: entries confined to the destination even past pre-existing links, links and special files refused, case and Unicode collisions rejected, entry, size, compression-ratio (per ZIP entry and across a whole TAR.GZ stream), free-space, and time limits enforced, and rollback of everything the call created; every function resolves with `Result<T, ArchiveError>` (`code`, `message`, and the offending `entry`) instead of rejecting
- **Compression**, `tyrus:compress` module (`compress`, `decompress`, `compressionStream`, `decompressionStream`) compresses and decompresses byte buffers and byte streams with constant memory as Gzip, Deflate (zlib), raw Deflate, and Brotli on a blocking pool, detects Gzip and zlib from their signatures, reads multi-member Gzip, verifies checksums, and stops decompression bombs with output and ratio limits enforced while producing; every function resolves with `Result<u8[], CompressError>` instead of rejecting
- **Operating system**, `tyrus:os` module: system/user identification (`platform`, `arch`, `EOL`, `hostname`, `userInfo`, standard directories), hardware (`cpus`, `totalMem`, `battery`, `cpuTemp`), networking (`networkInterfaces`), notifications and desktop interaction (`notify`, `openUrl`, `trash`, clipboard), screen/session state and sleep prevention (`isDarkMode`, `terminalSize`, `preventSleep`), fonts and accessibility (`systemFonts`, `accessibleColorContrast`), and capability detection (`hasCapability`)
- **Networking**, `tyrus:net` module: validated IP and socket addresses; `resolve`, `reverseLookup`, `ping`, `traceroute`, and all TCP and UDP operations that can fail recoverably return `Promise<Result<T, NetError>>`; asynchronous TCP and UDP sockets with broadcast and TTL options; Linux ICMP probes; and capability-gated errors for unavailable platforms or denied socket access
- **Interactive prompts**, `tyrus:cli` module (`input`, `password`, `confirm`, `select`, `multiselect`, `integer`, `number`)
- **Text utilities**, `tyrus:utils` module (`styleText`, `figlet`) with compile-time ANSI styles and font validation
- **Cryptography**, `tyrus:crypto` provides byte-safe digest, HMAC, constant-time equality for equal-length inputs, CSPRNG-backed identifiers and random values, versioned AES-256-GCM envelopes with optional AAD, asynchronous Argon2id password hashing, structured `Result` errors, and allowlisted HMAC/RSA/ECDSA/EdDSA JWT operations with hardened JWK/JWKS verification
- **Encoding**, `tyrus:encoding` provides explicit UTF-8, UTF-16, canonical lowercase hexadecimal, Base64, URL-safe Base64, Base32, and radix-in-bases-2/8/10/16 conversion without changing the native UTF-8 representation of `string`
- **Temporal values**, `tyrus:temporal` provides a checked-in IANA `TimeZone` enum, `Instant`, `PlainDate`, `PlainTime`, `PlainDateTime`, `PlainYearMonth`, `PlainMonthDay`, `ZonedDateTime`, and `Duration` with native parsing, formatting, comparison, signed calendar arithmetic, field construction, immutable replacement, duration application and subtraction, fixed-length instant arithmetic, zoned conversion, configurable date/time differences, duration rounding with explicit calendar references, nanosecond clock arithmetic, calendar queries, fixed-unit totals, epoch conversion, ISO 8601 UTC JSON serialization for `Instant`, and typed `TemporalError` failures; every fallible native API returns `Result` for recoverable errors
- **String operations**, native string methods (`length`, `slice`, `includes`, `replace`, `trim`, `repeat`, etc.) backed by Rust's `String` API

- **SIMD array operations**, `tyrus:simd` provides `simdAdd`, `simdSub`, `simdMul`, and `simdDiv` for equal-length `i8[]`, `i16[]`, `i32[]`, `i64[]`, `u8[]`, `u16[]`, `u32[]`, `u64[]`, `f32[]`, and `f64[]`; it returns `Result<T[], SimdError>`, uses wrapping arithmetic by default for integer add/subtract/multiply lanes (so `i8` `120 + 120` is `-16` and `u8` `255 + 1` is `0`), checks integer literals against their declared element types at compile time, and reports dynamic length mismatches or allocation failure without panicking; accepts dynamic arrays and fixed-size arrays such as `[i32; 8]` directly, with a compile-time error for unequal fixed lengths; integer division by zero and signed minimum divided by `-1` return `SimdError`, while floating-point division follows IEEE behavior
- **Array operations**, native TypeScript-style array methods (`push`, `map`, `filter`, `find`, `reduce`, `sort`, `flat`, `flatMap`, etc.) backed by Rust `Vec`
- **Sorting algorithms**, `tyrus:algorithm` exposes `mergeSort`, `quickSort`, `heapSort`, `countingSort`, `radixSort`, `bucketSort`, `timSort`, `insertionSort`, `shellSort`, `selectionSort`, `bubbleSort`, and `shakerSort` for ascending `i32[]` copies; the matching `*SortInfo` functions return independent original/sorted `i32[]` snapshots and comparison/swap metrics through explicitly imported `SortInfo`, while `bubbleSortInfo` also reports pass counts through `BubbleSortInfo`
- **Search and selection algorithms**, `tyrus:algorithm` exposes `quickselect`, `binarySearch`, `interpolationSearch`, and `exponentialSearch` for integer selection and ordered `i32[]` lookup
- **Search and selection study results**, `binarySearchInfo`, `interpolationSearchInfo`, `exponentialSearchInfo`, and `quickselectInfo` return imported result interfaces with input snapshots and deterministic search, probe, range, partition, comparison, and swap metrics
- **Graph traversal study results**, `bfsInfo`, `dfsInfo`, and `iddfsInfo` accept adjacency arrays or `Graph` and return explicitly imported `TraversalInfo`/`IddfsInfo` values with visit order, edge, frontier, depth, and iteration metrics
- **Shortest-path study results**, `dijkstraInfo`, `aStarInfo`, `bellmanFordInfo`, `spfaInfo`, `johnsonInfo`, and `floydWarshallInfo` accept the same array or `Graph` inputs as their direct counterparts and return explicitly imported result interfaces with distances, predecessors, relaxations, queue/heuristic/pass metrics, all-pairs execution counts, and negative-cycle evidence where available
- **Shortest-path errors**, `bellmanFord`, `spfa`, `spfaInfo`, `johnson`, and `johnsonInfo` return `Result<..., AlgorithmError>` for reachable negative cycles, which callers can propagate with `?` or inspect with `match`
- **Spanning-tree study results**, `kruskalInfo`, `primInfo`, `boruvkaInfo`, and `steinerTreeInfo` accept weighted arrays or `Graph` and return explicitly imported result interfaces with selected edges, weights, component, examination, union, heap, phase, terminal, and dynamic-programming metrics
- **Flow study results**, `edmondsKarpInfo`, `dinicInfo`, `pushRelabelInfo`, `minCutInfo`, and `minCostMaxFlowInfo` return explicitly imported snapshots of flow, cuts, partitions, costs, augmentations, and algorithm-specific construction metrics
- **Eulerian study results**, `fleuryEulerianInfo` and `hierholzerEulerianInfo` accept undirected adjacency arrays or `Graph` and return explicitly imported result interfaces with the optional path, edge counts, circuit status, bridge decisions, and stack metrics
- **String algorithms**, `tyrus:algorithm` exposes `kmpSearch`, `zAlgorithm`, `rabinKarp`, `boyerMoore`, `ahoCorasick`, and `levenshtein` for substring matching, multi-pattern search, prefix preprocessing, and edit distance
- **String algorithm study results**, `kmpSearchInfo`, `zAlgorithmInfo`, `rabinKarpInfo`, `boyerMooreInfo`, `ahoCorasickInfo`, `levenshteinInfo`, and `suffixArrayInfo` return explicitly imported result interfaces with input snapshots and deterministic preprocessing, comparison, transition, failure, edit-distance, and suffix-sorting metrics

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
  "scripts": {
    "fmt": "tyrus fmt",
    "lint": "tyrus lint",
    "example": "tyrus run example.tyr"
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

Run a configured script by name with `tyrus run <name>`, for example `tyrus run example`. `tyrus --init` adds missing default values and preserves custom scripts. `tyrus --default` resets the manifest to generated project defaults, removing custom scripts and settings.

Every executable project starts at `src/main.tyr`, which must declare `const main = (): void => { ... };`. The path and function signature are fixed and are not configurable in `tyrus.json`.

The optional `security.envFile` points at a `.env` file whose variables are statically typed and validated. See [Environment variables](#environment-variables).

---

## Environment variables

When `tyrus.json` sets `security.envFile`, the compiler reads that `.env` file and exposes its variables through `process.env` with full static typing, no loader code, and secrets are never embedded in the binary. The compiler and the Language Server share the same analysis, so the editor and the terminal report identical diagnostics.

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
- **A value is required.** A bare `KEY` or an empty `KEY=` is an `E3148` error, declaring a type without a value has no meaning. Keep secrets in the (git-ignored) `.env`; the real environment overrides it.
- **Quotes are optional and stripped.** `KEY="value"` and `KEY='value'` both yield `value`. Double quotes process escapes (`\n`, `\t`, `\r`, `\\`, `\"`); single quotes are literal.
- **`${VAR}` interpolation.** A value may reference another variable in the same file: `URL=http://${HOST}:${PORT}/api`. References always resolve against the file's own values. Single-quoted values are not interpolated. Undefined or cyclic references are errors.
- **Comments and blank lines** (`# ...`) are ignored.
- **No inline comments.** A `#` after a value is part of the value.
- **An `export` prefix is accepted** (`export KEY=value`) for files that are also sourced by a shell. When any variable uses `export`, the whole file is meant to be shell-sourced, so **every** validator decoration must be commented (`# @type(...)`), a raw decorator anywhere in such a file would break the shell and is an `E3152` error (with a quick fix that comments them all).

Each variable is annotated with Validator Decorations: the `.env`-only `@type(T, message?)` plus any of the existing [Validator Decorators](#validator-decorators) (`@min`, `@max`, `@email`, `@regex`, ...) that are compatible with the declared type.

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

`@port` accepts registered ports `1024..=49151`, above the privileged range (`< 1024`) and below the ephemeral range (`> 49151`).

#### `@type` is required

Every variable must declare a `@type` so the compiler can give it a concrete static type; a variable without one is an `E3147` error. `@type` accepts `string`, `boolean`, `i32`, `i64`, `u32`, `u64`, `f32`, and `f64`. The optional second argument is a custom message shown when the value fails to parse; when it is omitted, tyrus uses a built-in English message.

#### Raw or commented decorators

Decorators may be written raw (`@type(u32)`) or inside a comment (`# @type(u32)`). Both forms are equivalent to tyrus. Use the **commented** form when the same `.env` is also consumed by other services, Docker, `docker-compose`, `dotenv`, and most `.env` loaders reject non-`KEY=VALUE` lines, so the leading `#` keeps the file a valid plain `.env` everywhere while tyrus still reads the decorators.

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
| `E3147` | a variable has no `@type` declaration |
| `E3148` | a variable has no value (bare `KEY` or empty `KEY=`) |
| `E3149` | `@type` names a type that is not supported |
| `E3150` | `${VAR}` references a variable not declared in the file |
| `E3151` | `${VAR}` references form a cycle |
| `E3152` | the file uses `export` and has a raw (non-commented) decorator |
| `E3144` | `process.env` is indexed (`process.env["X"]`) instead of member access |
| `E3146` | a malformed line, decorator, or duplicate/orphan declaration |
| `E3142` | the same variable is declared twice |
| `E3143` | the value in the `.env` file violates `@type` or a validator |
| `E3141` | `process.env.X` / destructured `X` is not declared in the `.env` file |
| `E3140` | `process.env` is used but `security.envFile` is not set |
| `E3145` | `process` is used as anything other than `process.env` |
| `E3083` | the configured `envFile` does not exist |

Undeclared-variable errors anchor on the access itself (the member or the destructuring binding), even when the same name is used again later.

### Resolution and validation at runtime

Values resolve at runtime, so the same binary works across environments without recompiling:

1. The **real process environment** wins.
2. The **`.env` file** is the fallback.

At startup the runtime validates every declared variable, presence, `@type`, and each validator, before any user code runs. A failure is written to `stderr` and aborts with a non-zero exit status:

```console
$ PORT=80 my-app
tyrus validation error: `@port("PORT must be a registered port between 1024 and 49151")` failed for `PORT`: PORT must be a registered port between 1024 and 49151
$ echo $?
1

$ PORT=9999 my-app   # overrides the .env value
```

The literal values present in the `.env` file are additionally checked at compile time (`E3143`), so a bad default is caught during the build.

A `.env` diagnostic never prints the value it rejects. It names the variable and the rule that failed, and its code frame shows the value as `<redacted>`, not a mask of the same width, which would still publish how many characters the secret has. A failing build writes its diagnostics straight into a CI log, and the code frame prints the line it points at, so a careful message alone would not be enough.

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

On build (and in the editor) tyrus keeps a `<envFile>.example` next to the env file: the same lines, order, and decorators, with values cleared after `=`. It is safe to commit. The `tyrus new` boilerplate scaffolds `.env`, `.env.example`, the `security.envFile` setting, and a `.gitignore` that ignores every env file while keeping the `.env*.example` mirrors versioned. API projects can select no database, SQLite, PostgreSQL, MySQL, or MongoDB; server selections add `DATABASE_URL` to the existing env files, and SQLite scaffolds WAL, FULL synchronous mode, a 5-second busy timeout, and the `data/` directory. WAL requires a local filesystem with compatible locking and shared-memory support; FULL synchronizes each commit, while NORMAL can lose recent commits after power loss, and an open database should be backed up with a consistent SQLite backup operation rather than copying only its main file:

```gitignore
.env
.env.*
!.env*.example
```

So switching `security.envFile` to another name (e.g. `.env.test`) needs no `.gitignore` change, the file stays ignored and its mirror stays committable.

---

## CLI Commands

```bash
tyrus new <name> [--target script|cli|api] [--database none|sqlite|postgresql|mysql|mongodb]
                   # scaffold a project; API projects prompt for a database in interactive mode
tyrus info          # show name, version, description, and authors
tyrus clean [--cache] [--dry-run] [--force]
                   # remove project build output; --cache also removes the shared cache
tyrus db introspect # write a versioned snapshot of the configured SQL database schema
tyrus db check      # compare the live SQL schema with the snapshot, read-only
tyrus db diff       # compare the live database with its snapshot without writing
tyrus db migrate create add_users # create a numbered SQL migration for the configured backend
# Replace initial_schema with a descriptive migration name.
tyrus db migrate generate initial_schema # generate CREATE TABLE statements from @model declarations
tyrus db migrate status        # list applied and pending SQL backend migrations
tyrus db migrate apply         # apply pending SQL backend migrations safely
tyrus db seed status [name]        # list applied and pending Tyrus seeds
tyrus db apply default_roles.tyr   # run one manually created file from db/seeds/
tyrus build [--rotate-seal-key]
                   # compile the project; rotate the sealed-env key when requested
tyrus run [<path>|<script>] [--rotate-seal-key] [-- <args>...]
                   # run a named tyrus.json script, or compile and run a Tyrus entry
tyrus --init        # add missing tyrus.json defaults and preserve custom values
tyrus --default     # reset tyrus.json to project defaults
tyrus watch [--run | --test | --command <cmd>] [--debounce <ms>] [--clear]
                   # rebuild whenever a .tyr file or tyrus.json changes; --run restarts
                   # the program, --test reruns the tests, .tyrusignore lists skipped paths
tyrus dev [--debounce <ms>] [--clear]
                   # rebuild and restart the project after every source change
tyrus fmt [--check] # format source files (use --check to verify without writing)
tyrus explain <error-code>
                   # explain a public compiler diagnostic, such as E0308
tyrus lsp           # start the Language Server over stdio (used by editors)
tyrus mcp install   # download Tyrus docs and automatically configure detected MCP clients
tyrus mcp update    # refresh the MCP documentation cache and managed client entries
tyrus mcp status    # show MCP cache and client configuration status
tyrus mcp uninstall # remove unchanged Tyrus MCP entries and the local documentation cache
tyrus --version     # print compiler version
tyrus --help        # print usage
```

After `tyrus mcp install`, restart detected clients and ask your AI assistant about Tyrus. The client starts `tyrus mcp serve` in the background; see the [MCP setup guide](docs/tooling/mcp.md) for supported clients, tools, and manual configuration.

### Database schema commands

For SQLite, set a project-relative database path in `tyrus.json`; for PostgreSQL and MySQL, select the backend and refer to a connection URL stored in the environment. Database configuration contains no credentials, and SQLite paths are confined to the project directory:

```json
{
  "database": {
    "backend": "sqlite",
    "path": "./data/app.db"
  }
}
```

For PostgreSQL or MySQL runtime operations, use `"backend": "postgresql"` or `"backend": "mysql"` and set `"connectionEnv": "DATABASE_URL"`. `connectionEnv` accepts only the environment variable name; `urlEnv` is not an alias. Put the URL in the environment or the file configured by `security.envFile`; Tyrus reads it at runtime and does not embed it in the generated program. The optional `database.pool` block configures `maxConnections` (1–100), `connectTimeoutMs`, `acquireTimeoutMs` and `queryTimeoutMs` (1–120,000 ms each), and `idleTimeoutMs` and `maxLifetimeMs` (1–86,400,000 ms each); defaults are 10 connections, 10,000 ms, 5,000 ms, 30,000 ms, 30,000 ms and 1,800,000 ms, respectively. Connection, pool acquisition and query timeouts return `ERR_DB_CONNECTION_TIMEOUT`, `ERR_DB_POOL_TIMEOUT` and `ERR_DB_QUERY_TIMEOUT`. The runtime processes at most 32 database requests concurrently, bounds its pending queue at 128 requests, and returns `ERR_DB_BUSY` when full. The block is rejected for SQLite. MongoDB accepts `maxConnections` (1–100), `connectTimeoutMs`, `acquireTimeoutMs` and `queryTimeoutMs` (1–120,000 ms), and `idleTimeoutMs` (1–86,400,000 ms); unsupported `maxLifetimeMs` is rejected instead of ignored. Database TLS is optional for PostgreSQL, MySQL, and MongoDB. Without TLS files in `database.tls`, Tyrus preserves the connection URL and driver behavior, so local servers can use plaintext and production URLs can opt into TLS. Configure `database.tls.caFile` for a project-relative private CA, or both `database.tls.certFile` and `database.tls.keyFile` for mutual TLS; when these files are configured, Tyrus requires certificate and hostname verification and confines the paths to the project. SQLite is embedded and local, so it does not use network TLS. PostgreSQL currently supports booleans, signed integers, floating-point numbers, text, bytes, and native UUID Model identifier fields. MySQL supports `SMALLINT`, `INT`, `BIGINT`, floating-point numbers, text, bytes, UUID Model identifier fields stored as `CHAR(36)`, and full-range `u64` Model fields; MySQL `TINYINT` and `BOOLEAN` result columns are not supported yet. Relation includes remain SQLite-only, are rejected during compilation with `E3307` on other configured backends, and retain an `ERR_DB_FEATURE_UNSUPPORTED` runtime guard. PostgreSQL cannot bind `u64` values above the signed 64-bit range, while MySQL supports the full range through decimal binds and typed projection decoding; backend-native types outside these mappings return `DbError`. Schema introspection, drift checks, and read-only Model-to-snapshot comparison support SQLite, PostgreSQL, and MySQL. SQLite supports safe incremental Model migrations, including reviewed table rebuilds. PostgreSQL/MySQL generate initial schemas and safe incremental migrations for new Model tables, additive columns, literal defaults, unique constraints, and optional foreign keys after verifying the live schema against the snapshot; destructive, definition-changing, or ambiguous transformations require manually authored SQL migrations. MongoDB supports Model `count`, `findOne`, and numbered or cursor-paginated `findMany` reads using BSON filters; its generated `_id` provides stable ordering and cursor comparison, while page count and items are read separately and may reflect concurrent writes. Model mutations use the same API as relational backends.

SQL uses `?` parameters on every backend; PostgreSQL receives numbered `$1`, `$2`, and subsequent placeholders. Tyrus maps binary values to `u8[]`, supports `i64`, `u64`, and `f64` numeric values, and does not promise native date/time or exact decimal mappings. MySQL identifier quotes are rewritten from double quotes to backticks. Model mutations return created or affected resources and counts according to the method; see the [database backend capability matrix](docs/modules/db/index.md#backend-capability-matrix) for batch limits, mutation results, pagination, transaction support, relation includes, and migration availability.

`tyrus db introspect` reads the configured SQLite, PostgreSQL, or MySQL database in read-only mode and atomically writes a deterministic, versioned schema snapshot. PostgreSQL and MySQL snapshots include visible base tables, columns, keys, indexes, foreign keys, and triggers; the snapshot stores a hashed target identifier without connection credentials. `tyrus db check` compares the current schema with that snapshot and reports missing or stale metadata without changing the database. Pass one quoted SQL statement to `tyrus db explain-sql` or pipe it through stdin to inspect its normalized form, inferred parameter types, and result fields; literal values are redacted and no database connection is opened. Builds and the Language Server also remain offline. Inside `db.query` SQL string literals, the Language Server completes snapshot tables, columns, aggregate expressions, and SQL clauses; hover shows table and column metadata plus aggregate signatures, and the **Explain SQL query** Code Action analyzes SQL strings up to 64 KiB.

```sh
tyrus db explain-sql "SELECT COUNT(*) AS total FROM db_examples WHERE id >= ?"
```

`tyrus db diff` prints differences between the live database and its snapshot for SQLite, PostgreSQL, or MySQL. All three SQL backends also compare project Models with the snapshot. It reports table, column, logical/native type, nullability, default expression, storage engine, key, foreign key, unique constraint, index, and trigger changes without writing; use `tyrus db check` when CI should fail on drift.

`tyrus db migrate create <name>` creates a numbered SQL file under `db/migrations/` with a starter comment for SQLite, PostgreSQL, or MySQL. For SQLite, `tyrus db migrate generate <name>` creates an initial migration from Models or a reviewed incremental migration after checking the database and its snapshot. For PostgreSQL and MySQL, initial schema generation is offline; later generation connects to the configured server, verifies that the live schema matches its snapshot, creates new Model tables, and adds safe columns to existing Models. New columns must be nullable or have a literal default; new unique columns must also be optional and have no default, while nullable outgoing foreign keys are supported on PostgreSQL and MySQL when the target table, unique key, and compatible type are present in the snapshot; MySQL also requires InnoDB on both tables and matching signed integer types recorded by introspection. Incremental generation supports changing or removing literal defaults on existing non-identity columns, adding `@unique` to an existing column, and adding an outgoing `@foreignKey` to an existing optional column after validating the target key and exact native types; MySQL also requires InnoDB on both tables. Duplicate or orphan values can make a constraint migration fail without changing those rows. It can also widen numeric types supported by each server when native type metadata confirms the source and the column has no key, index, or relationship dependency, and make existing required columns optional, requiring MySQL native type metadata because `MODIFY COLUMN` restates the full definition. It continues to reject primary-key changes, removals, narrowing or other type changes, tightening nullability, expression defaults, removal of unique constraints, changes to existing foreign keys, and changes to the `timestamps` option on existing Models; author and review SQL manually for those changes. Refresh older snapshots with `tyrus db introspect` when native type metadata is missing. Initial migrations support signed integers, floating-point values, text and bytes, plus native Model ID generation: PostgreSQL identity integers and UUIDv4/UUIDv7 (`Uuid`/`Uuid7`, UUIDv7 requires PostgreSQL 18), and MySQL `auto_increment`, `UUID()` (`Uuid`) and `UUID_SHORT()` (`u64`); nullability, literal defaults, primary keys, unique constraints and validated `@foreignKey` relationships are also supported. PostgreSQL integer primary keys use identity generation; MySQL integer primary keys use `AUTO_INCREMENT` and generated tables use InnoDB. Generation rejects unsupported types and MySQL text/binary keys or defaults. SQLite incremental generation verifies the schema snapshot, creates tables for new Models, generates safe additive `ALTER TABLE ... ADD COLUMN` statements for new nullable fields or fields with literal defaults, and can rebuild a table when a Model removes columns or changes its primary key, `@unique`, or outgoing foreign-key constraints by copying retained data. Rebuilds restore custom indexes, table triggers, and views. Before saving generated SQLite SQL, the CLI replays it against an in-memory copy of the schema and validates the resulting views and triggers; unrelated views and triggers no longer block a column removal, while dependencies that break or reference a removed trigger field require a manually authored migration. Generation is also refused when a removed column is used by an index, another table references the table being rebuilt, or simultaneous additions prevent safe preservation. Applying a changed key or foreign-key constraint can fail if existing rows violate it; SQLite rolls back the transaction. Other schema drift and changes to existing column definitions need a manually authored migration. Review generated SQL before applying it; generation never applies a migration. The server migration validator recognizes PostgreSQL dollar-quoted bodies, escaped `E'...'` strings and nested block comments, plus MySQL `#` comments, before checking transaction control; PostgreSQL function bodies can contain procedural semicolons and `BEGIN`/`END` without confusing managed transaction checks. `tyrus db migrate status` and `tyrus db migrate apply` support SQLite, PostgreSQL, and MySQL. PostgreSQL applies the pending batch in one transaction under an advisory lock. MySQL uses a named lock and records a `started` recovery state before each migration because DDL may commit implicitly; inspect the database and migration file after a failure before retrying. Both server backends verify file checksums and block changed, removed, or incomplete migrations. SQLite retains atomic batch application and checksum history. Introspection and drift checks are available for SQLite, PostgreSQL, and MySQL. Run `tyrus db introspect` after a schema migration to refresh the snapshot.

Create seed programs manually as `.tyr` files under `db/seeds/`. A seed can use the Model API or `db.query`; run one file with `tyrus db apply default_roles.tyr`, then check it with `tyrus db seed status`. The CLI records SHA-256 checksums in `_tyrus_seeds` (a table for SQLite, PostgreSQL, and MySQL, and a collection for MongoDB) and refuses to run an applied file again or accept changed or missing applied files. MongoDB seed history is managed by the same commands, but MongoDB schema migrations are not available. The seed program runs as a separate Tyrus process, so the CLI cannot wrap its arbitrary operations in one database transaction; use the database transaction API when several changes must be atomic. A failed or interrupted program remains marked `started` and blocks retries. Inspect the database, repair or undo partial changes, then remove that seed's `_tyrus_seeds` row or document before retrying; create a new seed file for later data changes.

Public compiler diagnostics use stable `E####` codes. Run `tyrus explain <error-code>` for a terminal reference, or see [Errors and Diagnostics](docs/language/errors.md#error-codes) for the complete generated table.

### `tyrus fmt`

Formats all `.tyr` files under `src/` using configuration from `tyrus-fmt.json` in the project root (falls back to defaults if absent):

```json
{
    "array_expand": "simple",
    "blank_lines": "collapse",
    "blank_lines_around_blocks": true,
    "blank_lines_around_decorations": true,
    "brace_spacing": true,
    "brace_style": "same-line",
    "final_newline": true,
    "imports_sort": true,
    "indent_style": "spaces",
    "indent_width": 4,
    "line_width": 90,
    "object_expand": "simple",
    "pipeline_chain_layout": "line-by-line",
    "prefer_arrow_function": false,
    "quote_style": "double",
    "remove_unused_imports": true,
    "trailing_comma": "es5"
}
```

| Option | Values | Default |
|--------|--------|---------|
| `array_expand` | `"simple"` / `"expand-all"` | `"simple"` |
| `blank_lines` | `"collapse"` / `"off"` | `"collapse"` |
| `blank_lines_around_blocks` | `true` / `false` | `true` |
| `blank_lines_around_decorations` | `true` / `false` | `true` |
| `brace_spacing` | `true` / `false` | `true` |
| `brace_style` | `"same-line"` / `"next-line"` | `"same-line"` |
| `final_newline` | `true` / `false` | `true` |
| `imports_sort` | `true` / `false` | `true` |
| `indent_style` | `"spaces"` / `"tab"` | `"spaces"` |
| `indent_width` | integer | `4` |
| `line_width` | integer | `90` |
| `object_expand` | `"simple"` / `"expand-all"` | `"simple"` |
| `pipeline_chain_layout` | `"line-by-line"` / `"inline"` / `"off"` | `"line-by-line"` |
| `prefer_arrow_function` | `true` / `false` | `false` |
| `quote_style` | `"double"` / `"single"` | `"double"` |
| `remove_unused_imports` | `true` / `false` | `true` |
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
- **Rename Symbol** (`F2`) across the project, it updates the definition, every `import` (the imported name, keeping any `as` alias), and every use in a single refactor. Selecting the name and typing over it is a plain text edit that changes only that one spot; use `F2` (or right-click → "Rename Symbol") to propagate the rename to the imports in other files;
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

**Format on save**, open user settings (`Ctrl+Shift+P` → "Preferences: Open User Settings (JSON)") and add:

```json
"[tyrus]": {
    "editor.defaultFormatter": "tyrus.tyrus-language-support",
    "editor.formatOnSave": true
}
```

This registers the `tyrus fmt` formatter for `.tyr` files. You can disable it with `"tyrus.format.enable": false`.

The Language Server is written in Rust and reuses the compiler analysis. The VS Code-specific client is written in TypeScript. Other editors can connect directly to `tyrus lsp` without duplicating language semantics.

---

## Language Reference, v1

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
| `unknown` | a scalar value (`string`, `boolean`, `char`, numeric or `decimal`) whose type is known only at run time; requires `typeof` narrowing to use | ❌ (moved) |
| `never` | bottom type, no value can inhabit this type | ✅ |
| `void` | no value (function return) | ❌ |

Fixed-width numeric types and `decimal` expose `MIN` and `MAX` constants through type-name property syntax:

```typescript
const lower: i64 = i64.MIN;
const byte: u8 = u8.MAX;
const upper: u128 = u128.MAX;
const largestFloat: f128 = f128.MAX;
const largestDecimal: decimal = decimal.MAX;
```

`f32` and `f64` also expose `algebraicAdd`, `algebraicSub`, `algebraicMul`, `algebraicDiv`, and `algebraicRem`. They explicitly permit LLVM to reassociate the selected operation; results may vary between builds and targets, including for `NaN`, infinities, and signed zero. Ordinary arithmetic operators remain strict.

### Special floating-point values

`Infinity` and `NaN` are reserved floating-point literals available without an import. `-Infinity` is the unary negation of `Infinity`. They infer `f64` and can be contextually typed as `f32`, `f64`, or `f128`. Floating-point arithmetic follows IEEE 754, including non-finite results; integer division by zero remains a runtime error.

```tyrus
const positive: f64 = Infinity;
const negative: f32 = -Infinity;
const invalid: f128 = NaN;

print(isNaN(invalid)); // true
print(NaN === NaN); // false
print(NaN !== NaN); // true
```

`isNaN(value)` accepts one floating-point value and returns `boolean`. Direct equality cannot identify `NaN`: every equality comparison with it is false, while every inequality comparison with it is true.

`parseDecimal(text)` parses a complete base-ten decimal string and returns `decimal?`; invalid text, a `d`/`D` suffix, malformed separators, or a value outside the decimal range yield absence. Integer-to-decimal casts are exact, and a decimal cast to an integer requires an integral value that fits the destination.

`isize` and `usize` are as wide as a pointer on the machine the program is built for, so their bounds are not fixed by the language and they expose no `MIN` or `MAX`; use a fixed-width type when the limit itself matters.

### Result values

`Result<T, E>` represents either a success payload of exactly `T` or an error payload of exactly `E`. Every value returned from a `Result` function must be wrapped in `Ok(value)` or `Err(value)`, so the selected variant is explicit even when `T` and `E` differ. The `?` postfix extracts the success payload and returns the error from the current function when needed.

```tyrus
function loadUser(): Result<User, string> {
    return Ok(fetchUser());
}

function render(): Result<void, string> {
    const user = loadUser()?;
    console.log(user.name);
    return Ok();
}

function validate(active: boolean): Result<string, boolean> {
    if (active) { return Ok("ready"); }
    return Err(false);
}

function printValidation(result: Result<string, boolean>): void {
    match (result) {
        Ok(value) => console.log(value);
        Err(error) => console.log(error);
    }
}
```

In an `async` function, `await` covers its operand up to the first `?`, so `const user = await loadUser(id)?;` waits for the promise and then propagates the `Result`, and `return Ok(await load()? + 1);` adds to the success value. Parentheses keep their meaning: `await (load()?)` applies `?` to the promise itself and is rejected with a help pointing to `await load()?`. An `await` may also be the subject of a `match` or an `if`, or an argument of a call, including inside a loop; the compiler moves it into a hidden `const` right before the statement when nothing with an observable effect is evaluated before it.

Payload types must be exact, optional payloads such as `Result<User?, string>` are rejected. `Result<void, E>` returns success with `Ok()`. A bare return is rejected with a Quick Fix to use `Ok()`; a bare `return value;` is rejected with a Quick Fix that wraps the value in the only matching constructor, or offers both constructors when both payload types match. `match` uses explicit `Ok(binding)` and `Err(binding)` patterns, and requires both variants unless an explicit `_` arm covers the remaining case. `Ok()` is available when the success payload is `void`. The `?` operator is the explicit alternative when the error should be propagated to the caller. `if (result)` and `if (!result)` narrow those payloads in their respective branches.

`?` is a postfix operator, so the value it unwraps can take part in any expression: `load()? + 1`, `load()? === 40`, or a ternary arm such as `wanted ? load()? : 0`. It shares its token with the ternary, and the two are told apart by what follows: a `?` whose next expression is followed by `:` opens a ternary, so `flag ? -1 : 2` stays a ternary while `load()? - 1` propagates.

### Inline failure handling

`onfail` is a terminal guard attached to a simple `const` or `let` initializer. It handles `Result<T, E>`, an awaited `Promise<Result<T, E>>`, a direct call with one declared `throws E` effect, or an awaited rejection. The declared name is the error inside the handler and the success value after it. A handler never continues with a replacement value: it leaves with `return`, `throw`, `continue` or `break`, and reaching its end leaves for it, returning from a `void` function, returning `Err(name)` from a function that returns `Result<U, E>` with the same error type, or propagating the allowed exception. In a function that returns anything else, the handler must leave explicitly (`E0277`). Over an awaited `Result` the `Err` is separated after the `await`, so `const summary = await pack("./data", "./backup.zip") onfail { printError(summary.code); };` handles a native module failure inside `main`; the handler runs without suspending, and an `await` inside it is refused (`E3002`).

```tyrus
function render(): Result<void, string> {
    const result = loadUser() onfail {
        console.error(result);
    };

    console.log(result.name);
    return Ok();
}
```

Use `try`/`catch` for multiple protected operations, recovery with a replacement value, or a `finally` block. An enclosing `finally` still runs exactly once when an `onfail` handler exits.

A `char` holds exactly one Unicode character and is never inferred: it arrives through an annotation, and the value is written as a one-character literal. Text of any other length is a `string`.

```typescript
const letter: char = 'A';
const emoji: char = '😀';
const upper: char = letter.toUpperCase();     // 'A'
const isLetter: boolean = letter.isAlphabetic();
const code: u32 = letter as u32;              // 65
const back: char = code as char;              // checked: not every integer is a character
const maybe: char? = 55296 as char?;          // absent, a surrogate is not a character
const letters: char[] = "héllo".chars();      // 5 characters, not 6 bytes
```

The quotes carry no meaning, the annotation is what makes a value a `char`, but `tyrus fmt` writes a `char` with single quotes and a `string` with the configured quote style, so the two read differently at a glance.

"One Unicode character" means one Unicode scalar value, a single code point, not a grapheme cluster, which is what a reader perceives as one symbol. Some emoji are a single scalar value and fit in a `char`; many are written with several code points and must be a `string`:

| Emoji | Code points | Count | `char` |
|-------|-------------|-------|--------|
| 😀 | `U+1F600` | 1 | ✅ |
| 🇧🇷 | two regional indicators (`U+1F1E7` `U+1F1F7`) | 2 | ❌ |
| ❤️ | heart plus variation selector (`U+2764` `U+FE0F`) | 2 | ❌ |
| 👍🏽 | thumbs up plus skin-tone modifier | 2 | ❌ |
| 👨‍👩‍👧‍👦 | family, a ZWJ sequence | 7 | ❌ |

So `const emoji: char = '😀';` is accepted, while a composed emoji such as `'🇧🇷'` fails at compile time, `a char holds exactly one character, but 🇧🇷 has 2`, and the diagnostic points you to `string`.

`char` also carries `toLowerCase`, `isDigit`, `isAlphanumeric`, `isWhitespace` and `toString`. The case and classification methods answer with Unicode's rules, not ASCII's, so `'ç'.toUpperCase()` is `'Ç'`. Converting an integer into a `char` is checked: a value that is not a Unicode scalar aborts, and `as char?` yields absence instead.

An integer literal must fit the type it is written against. `const byte: u8 = 300;` is a compile error (`E0706`) pointing at the literal, not a value that silently wraps; the editor offers a quick fix that widens the annotation to the narrowest type holding the value.

Integer operations on unsigned types use LLVM wrapping semantics. Signed debug builds keep the existing runtime overflow checks for checked operations, while release builds emit the native LLVM arithmetic directly.

`console.log` prints `f128` values through a native formatter. Ordinary values use fixed decimal output, while very large values such as `f128.MIN` and `f128.MAX` use scientific notation without narrowing through `f64`. Bare decimal float literals are still parsed through the `f64` literal path before contextual lowering; use an `f128` suffix when exact 128-bit literal precision matters.

### Numeric literals

Tyrus supports JavaScript/TypeScript-style numeric literals with optional underscores as visual separators:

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

A bare literal type is **not** allowed as a standalone binding or parameter annotation, `const status: "active" = "active";` is rejected with `E0316`, because it would pin the value to a single constant that it already is. Use the underlying primitive (`string`, `i32`, `boolean`) or a union. Literal types are widened to their underlying primitive for operations (e.g., `42` behaves as `i32` in arithmetic), and are most useful in discriminated unions and flow-based narrowing.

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

Const assertions are compile-time-only. They can be applied to primitive literals, array literals, and object literals. Array literals become `readonly T[]`; mutating methods such as `push`, `reverse`, and `fill` are rejected on readonly arrays. `as const` works without an annotation as well: `const ports = [3000, 3001] as const;` declares a `readonly [3000, 3001]`.

### Readonly bindings

`readonly const` is the declaration form of the keyword: the binding is never rebound, because it is a `const`, and nothing behind it can be written, because the declared type is `readonly`.

```typescript
readonly const PRIMES: i32[] = [2, 3, 5, 7, 11];

export function main(): void {
    console.log(PRIMES[3]);
    console.log(PRIMES.length);
}
```

The annotation is required, there is nothing else for the qualifier to attach to, and the keyword goes before `const`; `const readonly` is rejected with the order as the fix. `readonly const x: T` and `const x: readonly T` are the same declaration, and the formatter settles on the first spelling, except in a `for` initializer, where the grammar admits only `const` and `let`. A global `readonly const` whose initializer is a literal table is emitted into read-only memory, with no allocation, no element stores and nothing to release.

### Type assertions

`value as T` is a **conversion**, never a reinterpretation of the bits a value already holds. It is allowed between numbers, infallibly with `as T` (which aborts when the value does not fit) or fallibly with `as T?` (which yields absence instead), and to read an enum back as the primitive it is represented by (`HttpStatus.Ok as i64`). Asserting a type the value already has is redundant but harmless. Everything else is rejected with `E0605`: a string is not a number, and one interface is not another even when their fields line up, because interfaces are nominal.

This is what keeps a validated type honest. A `User` whose `age` is declared `@min(18)` is guaranteed to satisfy that rule, and it is exactly that guarantee that lets the rest of the program skip re-checking it. A conversion into `User` that did not run its validators would make the guarantee false, so it is an error: build the value, and handle the `ValidationError` its construction may throw.

### Variables

```typescript
// immutable, cannot be reassigned or mutably borrowed
const name: string = "tyrus";

// mutable, can be reassigned and mutably borrowed
let counter: i32 = 0;
counter = counter + 1;
counter += 1;
```

### Reserved keywords

tyrus reserves its language keywords: they cannot be used as an identifier, the name of a `const`/`let` binding, function, parameter, type, interface, enum, import binding, loop variable, or catch binding. Using one as a name is a compile error (`E0003`):

```typescript
const class = 1;
//    ^^^^^ error[E0003]: `class` is reserved for future use in tyrus and cannot be used as an identifier
```

Three groups are reserved. The first is the keywords already in the language (`const`, `let`, `if`, `else`, `for`, `while`, `loop`, `function`, `validator`, `interface`, `type`, `enum`, `import`, `export`, `match`, `and`, `or`, `not`, the primitive type names such as `i32`/`f64`/`boolean`/`string`, and so on). The second is a set of words reserved for future language features, so that adopting them later never breaks existing code:

`abstract`, `asserts`, `await`, `class`, `constructor`, `debugger`, `declare`, `delete`, `get`, `implements`, `infer`, `instanceof`, `intrinsic`, `is`, `keyof`, `module`, `namespace`, `out`, `override`, `package`, `private`, `protected`, `public`, `require`, `satisfies`, `set`, `static`, `super`, `this`, `unique`, `var`, `with`, `yield`.

The third is the set of ambient builtin functions, `console`, `print`, `printRaw`, `printCR`, `assert`, `assertEqual`, `assertThrows`, `panic`, always callable without an import, but never given a dedicated token or keyword coloring: they lex as ordinary identifiers and a declaration can never redefine one, so the same call always means the same thing everywhere.

A reserved word is still valid where it names a **member** rather than a binding, because a member position is unambiguous. Five places accept one: an interface field declaration (`interface Event { type: string; }`), a field of an inline object type (`type Inline = { type: string; };`), an object-literal key (`{ type: "user" }`), member access (`event.type`), and a key in an object `match` pattern (`({ type: "user" }) => ...`). This matters in practice, since a payload as ordinary as `{ "type": "user" }` needs a declarable type.

`readonly` is disambiguated by what follows it: in `readonly const: string` it is the modifier and `const` is the field name, while in `readonly: string` it is the field name.

Every position that introduces a **binding** stays reserved and reports `E0003`: a variable, constant, function, parameter, interface, type alias, enum, enum member, catch binding, import alias, and a destructured name (`const { type } = shape;` is refused, since the shorthand would create a variable called `type`).

TypeScript type names that tyrus does not have are **not** reserved and remain ordinary identifiers: `number`, `any`, `object`, `symbol`, `bigint`, and `undefined`. tyrus uses `i32`/`i64`/`f64` and the other sized numeric types, `unknown`, records and interfaces, and `T?` for absence instead, so `number`, for example, is free to use as a name (it is also the `tyrus:cli` numeric prompt).

### Type inference

When a `const` or `let` declaration has an initializer, the type annotation is optional for values with an unambiguous named or primitive type. Integer literals infer `i32`, widening to `i64` and then `i128` as needed, float literals infer `f64`, and common initializers take their natural type (`string`, `boolean`, arrays, call results, …). Unsigned integer types are never inferred; literals beyond `i128.MAX` require an explicit unsigned annotation such as `: u128`. Object literals are the exception: because interfaces are nominal, a literal **names the interface it builds** rather than having one guessed from its shape. An unannotated object literal is `E0310`, and the `help:` names every interface whose shape matches, which the editor offers as a Quick Fix. Guessing by shape used to make a file's meaning depend on every interface in the program, declaring a second interface with the same fields anywhere broke a file nobody had touched:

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

A `for` counter is the one integer literal that does not simply infer `i32`: it takes its type from the bound in the loop condition, so `for (let i = 0; i < items.length; i++)` gives `i` the `usize` that `length` yields and indexes the array with no annotation at all. The bound decides rather than one type being forced on every counter, because a counter is not always an index, one measured against a signed bound stays `i32`, so `takes(i)` against `takes(n: i32)` and an intermediate `i - 5` remain valid. An explicit annotation still wins over the bound.

```typescript
const items = [10, 20, 30];

for (let i = 0; i < items.length; i++) {  // i: usize, from `length`
    console.log(items[i]);
}

for (let i = 0; i < 3; i++) {             // i: i32, as any integer literal
    console.log(i - 5);
}
```

The editor renders the inferred type as an inlay hint (`: i32`) after the binding name, so the type stays visible without cluttering the source. An explicit annotation is required when there is no initializer (`let x: i32;`), when the type cannot be inferred (an empty array literal `[]`), and for every object literal.

### String literals

tyrus strings are UTF-8. Quoted strings support common escapes such as `\n`, `\r`, `\t`, `\\`, `\"`, `\'`, Unicode code point escapes (`\u{1F600}`), and JavaScript-style Unicode escapes (`\u00E9`, including surrogate pairs such as `\uD83D\uDE00`).

A `string` carries its own byte length and character count, so U+0000 is an ordinary character in one: the text is delimited by that recorded length rather than by a terminator. `"a\u{0}b".length` is `3`, and the whole of it survives comparison, interpolation and printing. `length` is therefore a field read rather than a scan, which is what makes it cost the same on a three-character string and a three-million-character one.

Keeping a `string` beyond the value it was read from, pushing it into an array, capturing it in a closure, storing it in a field, no longer copies the text. The two share one buffer and each holds a reference to it, which is sound precisely because a `string` is immutable: two readers of one buffer can never disagree.

A chain of `+` costs one allocation, not one per operator: `a + b + c + d` measures every operand first, each `string` carries its own length, so measuring reads nothing, and then fills a single buffer.

UTF-8 is the storage format, not the addressing unit: `length` and every string position, `charAt`, `charCodeAt`, `slice`, `substring`, `indexOf`, `lastIndexOf`, `padStart`, `padEnd`, count characters (Unicode scalar values), never bytes. So `"héllo".length` is `5`, `"a🚀b".charAt(1)` is `🚀`, and `text.charAt(text.length - 1)` is the last character of any string.

`graphemes()` answers the other question: the user-perceived characters, where `"👨‍🚀"` is one cluster and `chars()` sees the three scalar values it is written with. It returns `string[]`, because a cluster can hold more than one scalar value, the addressing unit stays the scalar value, so every position above keeps meaning what it meant.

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

An interpolation may carry a format specifier after `:`, `.Nf` fixes a float to exactly `N` decimal places, and `0Nd` zero-pads an integer to a total width of `N` characters:

```typescript
const pi: f64 = 3.141592;
const id: i32 = 42;
const message: string = `Valor: ${pi:.2f} | Codigo: ${id:04d}`;

console.log(message); // Valor: 3.14 | Codigo: 0042
```

`.Nf` requires a float value and `0Nd` requires an integer value; a mismatch is a compile error (`E0717`) naming the required kind.

### Multiline strings

A string delimited by `"""` can span multiple lines while staying aligned with the surrounding code. The compiler dedents it at compile time: from every line, it strips as many leading spaces as the closing `"""` itself is indented with, and it drops a first line left blank right after the opening `"""`. The result is an ordinary `string` literal, so there is no runtime cost to writing an aligned query or template instead of one flush against the left margin.

```typescript
const query: string = """
    SELECT id, name
    FROM users
    WHERE active = true
    """;
```

The dedent margin only counts spaces; a `"""` closed on a tab-indented line measures a margin of zero, so use spaces for the indentation you want stripped.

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

Primitive (Copy) types are **copied**, no move occurs:

```typescript
const x: i32 = 10;
const y: i32 = x;   // copy
console.log(x);     // OK, x is still valid
console.log(y);     // OK
```

Function calls use read-only argument passing by default. Passing a non-Copy value to a parameter typed as `T` does not consume the caller binding, keeping ordinary APIs close to TypeScript:

```typescript
const greet = (name: string): void => {
    console.log(name);
};

const name: string = "Ada";
greet(name);
console.log(name);  // OK, function calls do not move read-only arguments
```

Use explicit `&T` only when the API itself needs to expose a borrowed reference, for example when returning a reference tied to an input value.

### Borrowing

Borrow a value without transferring ownership:

```typescript
// Immutable borrow, multiple allowed simultaneously
const name: string = "tyrus";
const r: &string = &name;
console.log(name); // OK, name still owns the value
console.log(r); // OK, reading through the borrow

// Mutable borrow, only one allowed, no other borrows may exist
let counter: i32 = 0;
const m: &mut i32 = &mut counter;
// console.log(counter); // ERROR: cannot use while mutably borrowed
```

Temporary borrows end at the end of the statement. A borrow stored in a binding ends at the last point that binding is mentioned, not at the closing brace, so the borrowed value becomes assignable again as soon as nothing can read the reference:

```typescript
let name: string = "Ada";
console.log(&name); // temporary borrow ends here
name = "Grace"; // OK

const borrowed: &string = &name;
console.log(borrowed); // last mention of `borrowed`, so its borrow ends here
name = "Linus"; // OK: the binding is still in scope, but nothing reads it again
```

A mention inside a loop body or captured by a closure keeps the borrow alive for as long as that construct can run, because the reference can still be read there:

```typescript
let title: string = "Ada";
const held: &string = &title;

const show = (): void => {
    console.log(held); // still reads through the borrow
};

// title = "Grace"; // ERROR: cannot assign to `title` while it is borrowed
show();
```

Reference lifetimes are inferred. A reference cannot outlive the value it points to, and the compiler rejects references that escape a local scope:

```typescript
const identity = (name: &string): &string => {
    return name; // OK, returns a reference received from the caller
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
3. You may have N immutable borrows (&T) OR one mutable borrow (&mut T), never both.
4. Borrows cannot outlive the owner.
```

Inside an `async` function a borrow may be taken and used like anywhere else, but it may not still be live at an `await`: holding one across a suspension is rejected with "borrow `b` of `a` crosses `await`". That rule is what makes borrows cheap to compile there, the state machine keeps the borrowed bytes in its frame and releases none of them, because the borrow is written and read inside a single resumption and can never outlive the value it points at.

### Nullable types (`T?`)

`tyrus` has no `undefined`, and the `null` keyword is rejected in user code. Optional values use `T?` or the equivalent `Optional<T>`; write `None` for explicit absence. Absence is also produced by optional fields, optional parameters, and external boundaries:

```typescript
interface Profile {
    nickname?: string;
}

const profile: Profile = {};
const name: string? = profile.nickname; // absent optional field
const other: string? = "hello";         // has a value
const missing: string? = None;          // explicit absence

// Nullish coalescing operator
const value: string = name ?? "default";

// Optional chaining
const size: usize? = name?.length;

if (name) {
    const present: string = name;
}

match (name) {
    None => { console.log("missing"); }
    present => { console.log(present); }
}
```

Forced unwrap (`name!`) is rejected. Check nullable values explicitly with `if (value)` before using them, or provide a fallback with `??`.

`let message: string;` is valid deferred initialization, but `let message = None;` is rejected without an optional type annotation. Reading a variable before it has a value is rejected at compile time.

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

The editor shows a use-before-assignment as a warning while you type; `tyrus build` treats it as an error. A `const` must always be initialized at its declaration (`let` is required for deferred initialization). A bare `let x;` without a type annotation is still rejected, the type is required.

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

Functions that return `Result<T, E>` are covered in the type reference above.

### Compile-time evaluation

`comptime(expression)` evaluates a deterministic expression during compilation and materializes its result as an ordinary scalar or structural literal. A called function must be declared explicitly with `comptime function`, or as a `comptime const` arrow; qualified functions remain callable at runtime, and only calls wrapped in `comptime(...)` are removed from runtime execution.

```tyrus
comptime function fibonacci(index: i32): i64 {
    let previous: i64 = 0;
    let current: i64 = 1;

    for (let position: i32 = 0; position < index; position++) {
        const next: i64 = previous + current;
        previous = current;
        current = next;
    }

    return previous;
}

const fibonacci50: i64 = comptime(fibonacci(50));

const main = (): void => {
    console.log(fibonacci50); // 12586269025, with no runtime Fibonacci calculation
};
```

Eligible code may use local mutation, conditionals, loops, recursion, `break`, `continue`, deterministic arithmetic, strings, arrays, tuples, records and enums. It cannot observe mutable external state, call ordinary or native functions, perform I/O, read time or randomness, throw or catch, use `async`/`await`, or produce closures, references, promises, regexes, `Map`, `Set` or native resources. A `comptime const` arrow may capture only compile-time constants.

Each wrapper has deterministic limits of 1,000,000 steps, 256 nested calls, 65,536 structural elements and 16 MiB of temporary/materialized values. Diagnostics use stable `comptime-*` codes, preserve the wrapper and call trace as related information, and offer `Evaluate this expression at runtime` when removing the wrapper is a safe correction. Hovering the `comptime` keyword shows the evaluated type and a bounded value summary.

A function can also return a function. The returned value keeps its function type, so a binding that receives it stays callable without an annotation:

```typescript
const makeAdder = (base: i32): (value: i32) => i32 => {
    return (value: i32): i32 => base + value;
};

const add5 = makeAdder(5); // inferred as `(i32) => i32`
console.log(add5(3)); // 8
```

A function type can declare what the function may throw: `(string) => i32 throws string`. A call through a value of that type has to catch or propagate those errors, like a direct call, and a function that throws cannot be passed where the function type does not declare it (`E3298`). An `async` function reports its errors as a rejection instead, so it fits a function type without `throws`.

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
| Type check | `is` `not is` |
| Range | `..` `..=` |

`and`, `or`, and `not` are exact written equivalents of `&&`, `||`, and `!`, the lexer maps each pair to the same token, so both spellings can be mixed freely in the same expression: `active and not suspended or isAdmin` and `active && !suspended || isAdmin` compile identically.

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

In a terminal, `console.warn` colors its whole line yellow and `console.error` colors it red, opened before the first argument and reset after the last, so inter-argument spaces stay colored too. The decision to colorize is made once per process from `stderr`'s own terminal detection, respecting `NO_COLOR` (wins if non-empty) and `FORCE_COLOR`, the same precedence [`styleText`](#text-styling-styletext) already documents. `console.log` never colorizes.

### `print`, `printRaw`, `printCR`

`print`, `printRaw`, and `printCR` are ambient global functions, no import needed, just like `assert`. `print(...)` is `console.log(...)`'s sibling: identical space-joined arguments, identical trailing `\n`, identical accepted argument types. `printRaw(...)` is `print(...)` without the trailing `\n`, useful for building output on a single line across several calls (progress indicators, prompts). Because `printRaw` doesn't end in `\n`, tyrus flushes stdout explicitly after it, without a `\n`, the OS's own line buffering never gets a chance to flush it on its own, which would otherwise leave the text sitting in the buffer, invisible, until something else happened to flush it later:

```typescript
print("Year:", 2026);        // stdout, same as console.log("Year:", 2026)
printRaw("Loading");
printRaw(".");
printRaw(".");
printRaw(".\n");              // "Loading...\n" on one line, no gaps between calls
```

`printCR(...)` is `printRaw(...)` that also erases whatever the previous `printCR` call left on the current line first, `\r` (return to column 0) followed by the ANSI "clear to end of line" escape (`\x1B[K`), then the new text, then the same explicit flush as `printRaw`:

```typescript
printCR("=====>");  // prints "=====>"
printCR("=>");       // erases it in place, prints "=>"
```

The `\r\x1B[K` clearing sequence is skipped entirely when stdout is not a real terminal, a pipe, a CI log, since it would not clear anything there, only corrupt the log with raw escape bytes; `printCR` degrades to writing its text plainly, like `printRaw`, in that case.

`console`, `print`, `printRaw`, `printCR`, `assert`, `assertEqual`, `assertThrows`, and `panic` are reserved: they lex as ordinary identifiers (not language keywords), but a declaration reusing one of these names, a function, variable, type, parameter, catch binding, import alias, or destructured name, is rejected with `E0003`, exactly like a real reserved keyword such as `const` or `throw`. This guarantees the same call always means the same thing, in every file.

### `panic`

`panic(message: string)` is an ambient global function, no import needed, just like `assert`. It unconditionally aborts the process: `message` is written to stderr and the process exits with a non-zero status, immediately, without running anything after it.

```typescript
function validate(age: i32): void {
    if (age < 0) {
        panic("age cannot be negative");
    }
    console.log("valid age");
}
```

`panic` is recognized only as a bare statement (`panic("message");`), not as a value, `const x: i32 = panic("...")` or passing its result to a function is rejected with `E0425` (`panic` can only be used as a statement), because propagating the diverging call correctly through arbitrary expression positions (variable initializers, call arguments, binary operands, ...) is not implemented yet. `panic` is for irrecoverable failures; it does not replace `Result<T, E>`, which remains the way to signal a recoverable error. It is a terminal abort, so it does not run `defer` or `errdefer` finalizers.

### `defer` and `errdefer`

`defer` and `errdefer` are ambient language keywords and require no import. They accept either one expression or a block. `defer` runs on every structured exit from its lexical scope: natural completion, `return`, `?`, `break`, or `continue`. `errdefer` runs only for an explicit error return or error propagation through `?`, and is valid only in a `Result<T, E>` or `T?` function.

```typescript
function save(ok: boolean): Result<void, i32> {
    defer console.log("close");
    errdefer { console.log("rollback"); }
    if (!ok) { return Err(1); }
    return Ok();
}
```

Finalizers of the same kind run in LIFO order. On an error exit, `errdefer` finalizers run before `defer` finalizers for each scope; inner lexical scopes finish before outer ones. A finalizer cannot use `return`, `break`, `continue`, `throw`, `await`, or `?`, which keeps the pending result or error intact. They are currently supported in synchronous functions only. `panic()` is not a structured exit and runs neither form.

### `fs` methods

UTF-8 file operations use the same method names as Node.js, with both synchronous and asynchronous variants:

```typescript
import { FsError, readFile, readFileStream, readFileSync, writeFile, writeFileStream, writeFileSync, exists, appendFile } from "tyrus:fs";

const written = writeFileSync("message.txt", "hello from tyrus");
match (written) {
    Ok(_) => { print("file written"); // file written
    }
    Err(error) => { printError(error.code); // ERR_FS_WRITE_FAILED
    }
}
match (readFileSync("message.txt")) {
    Ok(message) => { print(message); // hello from tyrus
    }
    Err(error) => { printError(error.code); // ERR_FS_READ_FAILED
    }
}

const ok: boolean = exists("message.txt");
match (await appendFile("message.txt", "\nappended text")) {
    Ok(_) => { print("text appended"); // text appended
    }
    Err(error) => { printError(error.code); // ERR_FS_APPEND_FAILED
    }
}

match (await writeFile("output.txt", "hello from tyrus")) {
    Ok(_) => { print("file written"); // file written
    }
    Err(error) => { printError(error.code); // ERR_FS_WRITE_FAILED
    }
}
match (await readFile("output.txt")) {
    Ok(data) => { print(data); // hello from tyrus
    }
    Err(error) => { printError(error.code); // ERR_FS_READ_FAILED
    }
}
```

Directory and path manipulation:

```typescript
import { FsError, mkdir, readdir, rm, cp, mv, removeAll } from "tyrus:fs";

match (mkdir("./test-dir")) {
    Ok(_) => { print("directory created"); // directory created
    }
    Err(error) => { printError(error.code); // ERR_FS_MKDIR_FAILED
    }
}
match (readdir("./")) {
    Ok(entries) => { print(entries.length); // 4
    }
    Err(error) => { printError(error.code); // ERR_FS_READ_FAILED
    }
}
match (rm("./test.txt")) {
    Ok(_) => {}
    Err(error) => { printError(error.code); // ERR_FS_RM_FAILED
    }
}
match (cp("./a.txt", "./b.txt", { recursive: true, force: true })) {
    Ok(_) => {}
    Err(error) => { printError(error.code); // ERR_FS_CP_FAILED
    }
}
match (mv("./a.txt", "./b.txt")) {
    Ok(_) => {}
    Err(error) => { printError(error.code); // ERR_FS_MV_FAILED
    }
}
match (removeAll("./test-dir")) {
    Ok(_) => {}
    Err(error) => { printError(error.code); // ERR_FS_REMOVE_FAILED
    }
}
```

Every recoverable `tyrus:fs` operation returns `Result<T, FsError>`. Asynchronous file operations return `Promise<Result<T, FsError>>`, and opening a file stream returns `Result<ReadableStream<u8[]>, FsError>` or `Result<WritableStream<u8[]>, FsError>`. Errors have stable codes and readable messages; inspect them with `match` or propagate them with `?`.

```typescript
import { FsError, readFileSync } from "tyrus:fs";

function loadConfig(path: string): Result<string, FsError> {
    return readFileSync(path);
}
```

`exists` returns `boolean` and never throws. Every path is resolved transparently before it reaches the operating system: separators are normalized (a backslash written the Windows way becomes a forward slash on Linux/macOS; Windows itself already accepts both natively) and `./`/`../` segments are resolved against the current working directory, so the same source runs unmodified on every platform without importing a `path` module. This is a lexical resolution, the same semantics as Node's `path.resolve`, not filesystem canonicalization: it never requires the path to already exist, so `writeFileSync` creating a brand-new file still works.

### `os` methods

`tyrus:os` exposes cross-platform information about the operating system the compiled binary is running on. `platform()` and `arch()` return native enums; everything else returns `string`:

```typescript
import {
    BatteryInfo, CpuInfo, EOL, NetworkInterface, OsArch, OsPlatform, UserInfo,
    appDataDir, arch, battery, cacheDir, configDir, cpuTemp, cpus, dataDir,
    desktopDir, documentsDir, freeMem, homeDir, hostname, language, loadAvg,
    locale, networkInterfaces, platform, release, systemName, tempDir,
    totalMem, uptime, userInfo, userName, whoami,
} from "tyrus:os";

const currentPlatform: OsPlatform = platform();     // OsPlatform.Linux, .MacOS, .Windows, or .Other
const currentArch: OsArch = arch();                 // OsArch.X86_64, .Aarch64, .X86, .Arm, or .Other
console.log(`${systemName()} ${release()} (${hostname()})${EOL}locale ${locale()} (${language()})`);

const info: UserInfo = userInfo(); // { username, homedir, shell }
console.log(`${userName()} at ${homeDir()}`);

const realName: string? = whoami(); // e.g. "Ada Lovelace", the GECOS real name, not the login
const desktop: string? = desktopDir(); // absent on headless systems

console.log(`cache: ${cacheDir()}, config: ${configDir()}, data: ${dataDir()}, temp: ${tempDir()}`);
console.log(appDataDir("my-app"));

const cores: CpuInfo[] = cpus(); // one entry per logical core: { model, speed }
console.log(`${cores.length} cores, ${cores[0].model}`);

console.log(`${freeMem()} of ${totalMem()} bytes free, up for ${uptime()}s`);

const load: f64[] = loadAvg(); // [one, five, fifteen], [0.0, 0.0, 0.0] on Windows
const batteryInfo: BatteryInfo? = battery(); // absent on desktops/servers
const celsius: f32? = cpuTemp(); // defaults to "celsius"; or cpuTemp("fahrenheit")

const interfaces: NetworkInterface[] = networkInterfaces(); // one entry per local IP address
console.log(`${interfaces[0].name}: ${interfaces[0].address} (${interfaces[0].family})`);
```

`platform()`/`arch()` reflect the target the binary was compiled for. `systemName()` is the POSIX-style (`uname -s`) name, `"Linux"`, `"Darwin"`, or `"Windows"`, deliberately not the Linux distribution name. `release()` is the kernel release/build version. `hostname()`, `release()`, and `systemName()` fall back to `"unknown"` if the operating system does not report a value. `locale()` returns the full locale tag (e.g. `"en-US"`); `language()` returns just its leading language subtag (e.g. `"en"`); both fall back to `"und"` (the standard "undetermined locale" subtag) if the OS-reported locale cannot be read. `EOL` is a native constant, `"\r\n"` on Windows, `"\n"` elsewhere, resolved when the compiler itself was built, not a function call.

`userName()`/`userInfo().username` return the login name; `whoami()` returns the real name (the user database's GECOS field) as `string?`, since not every account has one set. `homeDir()`/`cacheDir()`/`configDir()`/`dataDir()` are the platform's standard per-user directories; `tempDir()` is the system temporary directory. `desktopDir()`/`documentsDir()` return `string?` because not every platform (e.g. a headless server) has them. `appDataDir(app)` returns an application-specific subdirectory of the data directory.

`cpus()` returns one `CpuInfo` (`model: string`, `speed: u32` in MHz) per logical core. `totalMem()`/`freeMem()` are in bytes; `uptime()` is the seconds since the system itself booted (not the current process's own uptime, see [`process.uptime()`](#process-information)). `loadAvg()` always returns exactly 3 values (1/5/15-minute averages). `battery()` returns `BatteryInfo?` (`level: f32` from `0.0` to `1.0`, `charging: boolean`, `timeToFull`/`timeToEmpty: u32?` in seconds), absent on desktops and most servers. `cpuTemp(unit?: "celsius" | "fahrenheit")` returns the highest reported sensor temperature as `f32?`, an approximation of the CPU package temperature, since sensors are not labeled consistently across platforms; `unit` defaults to `"celsius"` when omitted, and any other value is a compile-time type error. `networkInterfaces()` returns one `NetworkInterface` (`name: string`, `address: string`, `netmask: string`, `family: string`, `"IPv4"` or `"IPv6"`) per local IP address; an adapter with both an IPv4 and an IPv6 address contributes two entries.

All native interfaces above (`UserInfo`, `CpuInfo`, `BatteryInfo`, `NetworkInterface`) must be imported by name to use their fields, importing only the function that returns one (e.g. `cpus` without `CpuInfo`) is not enough, even when the type is never spelled out in an annotation.

`tyrus:os` also exposes notifications and desktop interaction:

```typescript
import { NotifyOptions, NotifyUrgency, OsError, notify, openUrl, requestAttention, revealInFolder, trash } from "tyrus:os";

notify("Build complete", "All 42 tests passed.");
const options: NotifyOptions = { urgency: NotifyUrgency.Critical, timeout: 5000 };
notify("Build failed", "3 tests failed.", options);

requestAttention(false); // rings the terminal bell, Tyrus has no GUI window of its own
revealInFolder("./report.txt"); // opens the file manager at the containing directory

match (openUrl("https://example.com")) {
  Ok() => print("URL opened"); // URL opened
  Err(error) => printError(`${error.code}: ${error.message}`); // ERR_OS_SLEEP_ALLOW_FAILED: platform sleep prevention could not be released // ERR_OS_SLEEP_INHIBIT_FAILED: platform sleep prevention is unavailable // ERR_OS_TRASH_FAILED: path does not exist, or the trash service is unavailable // ERR_OS_NO_HANDLER: no application is registered to open this URL
}
match (trash("./stale-report.txt")) { // moves to the trash/recycle bin, not a permanent delete
  Ok() => print("File moved to trash"); // File moved to trash
  Err(error) => console.error(`${error.code}: ${error.message}`);
}
```

`notify(title, body, options?)` shows a native desktop notification; `options` defaults to the platform's own defaults for every field (`icon?: string`, `urgency?: NotifyUrgency`, `Low`/`Normal`/`Critical`, `timeout?: u32` in milliseconds), a silent no-op on a headless machine with no notification daemon. `requestAttention(critical)` rings the terminal bell (`BEL`) on stderr, since Tyrus programs have no GUI window of their own to flash a taskbar icon on; `critical` rings it three times instead of once. `revealInFolder(path)` opens the platform's file manager at `path`'s containing directory, best effort, since no cross-platform crate can guarantee `path` itself ends up pre-selected. `openUrl(url)`/`trash(path)` return `Result<void, OsError>` (`code: string`, `message: string`); match `Ok()` or `Err(error)` to handle them, with `openUrl` returning `ERR_OS_NO_HANDLER` when no application is registered for `url` and `trash` returning `ERR_OS_TRASH_FAILED` when `path` does not exist or cannot be moved.

`tyrus:os` also exposes the system clipboard:

```typescript
import { clipboardRead, clipboardWrite } from "tyrus:os";

clipboardWrite("Copied from a tyrus program!");
const clipboard: string? = clipboardRead();
if (clipboard) {
  console.log(clipboard);
}
```

`clipboardWrite(text)` writes to the system clipboard; `clipboardRead()` reads its current text as `string?`, absent, not an error, if the clipboard is empty, holds non-text content, or cannot be reached (e.g. a headless machine). On Linux under X11, unlike Wayland/macOS/Windows, the clipboard is not centrally stored by the OS: the writing program keeps serving its content on request, handing that duty to a short-lived background process once it exits, so reading it back immediately afterward in the same program can transiently see it as absent before that handoff finishes, a real human paste a moment later is never fast enough to hit this.

`tyrus:os` also exposes screen/session state and sleep prevention:

```typescript
import { OsError, allowSleep, isDarkMode, isScreenLocked, isSessionLocked, preventSleep, terminalSize } from "tyrus:os";

const dark: boolean = isDarkMode();
const size: [u16, u16]? = terminalSize(); // absent when stdout is not a real terminal
if (size) {
  console.log(`${size[0]} columns x ${size[1]} rows`);
}

const locked: boolean = isScreenLocked() || isSessionLocked();

match (preventSleep()) { // e.g. during a long build
  Ok() => print("Sleep prevention enabled"); // Sleep prevention enabled
  Err(error) => console.error(`${error.code}: ${error.message}`);
}
// ... long-running work ...
match (allowSleep()) {
  Ok() => print("Sleep prevention disabled"); // Sleep prevention disabled
  Err(error) => console.error(`${error.code}: ${error.message}`);
}
```

`isDarkMode()` returns whether the desktop is in dark mode, best effort, `false` when no queryable setting is reachable (headless, unsupported desktop). `terminalSize()` returns `[columns, rows]` as `[u16, u16]?`, absent when stdout is not attached to a terminal. `isScreenLocked()`/`isSessionLocked()` report the screensaver/lock-screen and session-lock state respectively; both are Linux-only for now (via the freedesktop screensaver D-Bus interface and `systemd-logind`'s session state) and fall back to `false` on other platforms or when the underlying service cannot be reached. `preventSleep()`/`allowSleep()` inhibit and re-allow automatic system/display sleep, idempotent (calling either again while already in that state is a no-op success) and implemented per platform (`systemd-inhibit` on Linux, `caffeinate` on macOS, `SetThreadExecutionState` on Windows); both return `Result<void, OsError>` and report an unavailable platform mechanism as `Err`.

`tyrus:os` also exposes system fonts and a color-contrast check:

```typescript
import { Color, FontInfo, accessibleColorContrast, systemFonts } from "tyrus:os";

const fonts: FontInfo[] = systemFonts(); // one entry per font face
console.log(`${fonts.length} faces, first: ${fonts[0].name} (${fonts[0].style})`);

const black: Color = { r: 0, g: 0, b: 0 };
const white: Color = { r: 255, g: 255, b: 255 };
console.log(accessibleColorContrast(black, white)); // true, 21:1, the maximum possible ratio
```

`systemFonts()` returns one `FontInfo` (`name: string`, `style: string`, `"normal"`, `"italic"`, or `"oblique"`, `path: string`, empty for a font embedded in memory rather than backed by a file) per font face installed on the system; a family with regular/bold/italic/bold-italic variants contributes one entry per variant. `accessibleColorContrast(fg, bg)` returns whether the pair clears the WCAG 2.x AA contrast ratio (`4.5:1`) for normal-size text, computed from each color's relative luminance; `Color` (`r`/`g`/`b: u8`, each `0`-`255`) is built as a plain object literal, the same way `NotifyOptions` is.

`tyrus:os` also exposes a capability check:

```typescript
import { SystemCapability, hasCapability } from "tyrus:os";

if (hasCapability(SystemCapability.Notification)) {
  // safe to call notify(), the notification service is reachable
}
```

`hasCapability(cap)` answers "can I find out?"/"would this work?" for a `SystemCapability` (`Notification`, `Clipboard`, `Battery`, `DarkMode`, `ScreenLock`, `SessionLock`, `SleepPrevention`, `Fonts`) without triggering the real effect, checking `Notification` does not pop up a notification, checking `SleepPrevention` does not spawn an inhibitor process.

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

All three produce a `string`, so the result composes with `+`, `console.log`, and any string API. The text may be dynamic (`styleText("blue", "Hello " + name)`), but the **styles must be string literals**, a style from a runtime variable is a `E3272` error, and an unknown style name is `E3273`.

The ANSI codes are computed at compile time; at runtime a small helper applies them only when color is enabled, honoring `NO_COLOR`, `FORCE_COLOR`, and whether stdout is a terminal, so piping to a file or `NO_COLOR=1` produces plain text with no escape codes.

Supported styles mirror Node's `util.inspect.colors`: modifiers (`reset`, `bold`, `dim`, `italic`, `underline`, `doubleunderline`, `blink`, `inverse`, `hidden`, `strikethrough`), foreground colors (`black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `white`, `gray`, and the `*Bright` variants), and their `bg*` background counterparts. The pipeline form with a bare string format (`x |> styleText("green")`) is not supported, use an array (`|> styleText(["green"])`) or the chained form (`|> styleText.green`). Nesting resets with `\x1b[0m` (a follow-up may add per-attribute close codes for full nesting parity).

### FIGlet banners (`figlet`)

The native `tyrus:utils` module also exports `figlet`, which renders text into FIGlet ASCII-art banners:

```typescript
import { figlet, styleText } from "tyrus:utils";

console.log(figlet("HELLO"));
console.log(figlet("HELLO", "slant"));

const banner: string = figlet("TYRUS", "big") |> styleText.cyan.bold;
console.log(banner);
```

`figlet(text, font?)` returns a `string` and is a pure text transform, so it composes with `styleText`, pipelines, concatenation, `console.log`, and string APIs. The text may be dynamic, but the optional font must be a string literal. The supported fonts are `"standard"`, `"small"`, `"big"`, and `"slant"`; omitting the font uses `"standard"`. Unknown fonts are reported as `E3277`, and runtime font variables are reported as `E3276`.

### Interactive prompts (`tyrus:cli`)

The native `tyrus:cli` module offers `inquirer`-style interactive terminal prompts. Each prompt takes a single **options object** typed by a native interface:

```typescript
import { input, password, confirm, select, multiselect, number, integer, isTTY } from "tyrus:cli";

const name: string = input({ message: "Project name?", default: "my-app", minLength: 1, pattern: /^[a-z][a-z0-9-]*$/, patternMessage: "lowercase, start with a letter" });
const token: string = password({ message: "Access token?", confirm: true, confirmMessage: "Confirm token" });
const git: boolean = confirm({ message: "Initialize git?", default: true, yes: "Yes", no: "No" });
const target: string = select({ message: "Target?", choices: ["script", "cli", "api"], default: "cli" });
const features: string[] = multiselect({ message: "Features?", choices: ["eslint", "tests", "ci"], required: true });
const port: i64 = integer({ message: "Port?", default: 3000, min: 1, max: 65535 });
const ratio: f64 = number({ message: "Ratio?", default: 1.5 });
```

The prompts and their return types are: `input`/`password`/`select` → `string`, `confirm` → `boolean`, `multiselect` → `string[]`, `integer` → `i64`, `number` → `f64`. Every options object requires a `message`; the rest are optional (`default`, `help`, `placeholder`, `minLength`/`maxLength`, `pattern`/`patternMessage` for `input`, `choices` for `select`/`multiselect`, `pageSize`, `min`/`max` for `integer`/`number`, `confirm`/`confirmMessage` for `password`, `yes`/`no` labels for `confirm`, `required` for `multiselect`). Validation is enforced at the prompt: `integer`/`number` reject non-numeric input and out-of-range values and re-ask until valid; `input` enforces the length bounds; `pattern` (a `Regex`) requires the answer to match, showing `patternMessage` otherwise; `multiselect` with `required: true` needs at least one selection.

`confirm` renders as an arrow-navigable Yes/No selection (relabel with `yes`/`no`, e.g. `yes: "Sim", no: "Não"`); `default: true` starts the cursor on the affirmative option. `password` masks input with `*`, and `confirm: true` asks a second time to verify (customizable with `confirmMessage`).

The prompt UI renders on **stderr** (interactive chrome, like `git`/`npm`), keeping **stdout** clean for the program's own `console.log` output, so `answer=$(program)` captures only real output, never the question text. `tyrus:cli` is importable from any target, but a prompt needs an interactive terminal: with no TTY (a pipe, a redirect, or CI) the prompt aborts with a clear message on stderr and a non-zero exit, and cancelling a prompt (Ctrl-C) does the same. `isTTY()` reports whether stdout is attached to an interactive terminal, so a program can detect that situation and branch to a non-interactive fallback before calling any prompt.

### HTTP server

The native `tyrus:http` module provides a method-aware router. Routes use declarative option objects: schemas live in ordinary tyrus interfaces, the route points at those schemas, and the native runtime handles routing and concurrent HTTP connections asynchronously.

```typescript
import { CorsOptions, createRouter, HttpError, HttpReply, HttpRouter, HttpServer, HttpStatus } from "tyrus:http";

interface HealthResponse {
    status: string;
}

const app: HttpRouter = createRouter();
const cors: CorsOptions = {
    origin: ["http://localhost:5173"],
    methods: ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "QUERY"],
    allowedHeaders: ["Content-Type", "Authorization"],
    exposedHeaders: [],
    credentials: true,
    maxAge: 86400
};
app.cors(cors);
app.get("/health", {
    response: {
        200: HealthResponse
    },
    handler: (request, reply) => {
        reply.status(HttpStatus.Ok).send({ status: "ok" });
    }
});
const main = (): void => {
    const server = app.listen(3333) onfail {
        printError(`${server.code}: ${server.message}`);
    };
    print(`Server listening on port ${server.port()}`);
};
```

API entrypoints automatically discover route modules under `src/routes/`, including nested directories. Each route module may export one or more synchronous `(router: HttpRouter) => void` plugins; Tyrus calls them when `createRouter()` runs, so `main.tyr` needs no route imports or `index.tyr`. A default export remains supported. A module without a matching exported route function is available as a helper and is not invoked, a mismatched default export in `src/routes/` is rejected, and exports elsewhere are never auto-registered. Files ending in `.test.tyr` are excluded. See [Automatic Route Registration](docs/modules/http/automatic-routes.md) for the full example.

`app.listen(port)` returns `Result<HttpServer, HttpError>` after it binds successfully. Use `onfail` to handle a bind or TLS startup failure with the stable `HttpError.code` and readable `HttpError.message`; the failure branch exits its enclosing `void` function. A successful call returns the running handle, and `server.port()` reports the actual port, including when the requested port was `0`. The runtime keeps the listener alive after `main` returns and waits for SIGINT or SIGTERM, while `server.close()` stops it explicitly after active requests finish. The operational codes include `ERR_HTTP_LISTEN`, `ERR_HTTP_TLS`, `ERR_HTTP_CONNECTION`, `ERR_HTTP_SHUTDOWN` and `ERR_HTTP_SHUTDOWN_TIMEOUT`. A rejected `app.cors(...)` configuration still ends the process, because serving with no CORS layer is not a state the caller can choose.

`app.listen(port, options)` takes a `ServerOptions` literal. `host` is the address to bind, defaulting to every interface; `"127.0.0.1"` is how a program that should only answer locally says so. `requestTimeout` is a duration string bounding one request end to end, covering the body read and the handler, after which the client receives `503` and the handler is abandoned. `maxConcurrentRequests` bounds how many requests run at once; an arriving request waits for a permit, and `requestTimeout` is what keeps that wait finite. `maxConnections` bounds how many connections are open at once, which is a different number: a connection costs a descriptor, a read buffer and a task from the moment it is accepted, before it has sent anything a request limit could count, and past the limit the server stops accepting, leaving the waiting connections in the operating system's backlog rather than in the server. It is unset by default, unlike the header clock and cap, because the number that is generous on one machine exhausts the descriptor limit on another. `shutdownTimeout` bounds how long a close waits for the requests still running. `headerTimeout` and `maxHeaderSize` bound the connection rather than the request, and both are already on without being written (10 seconds and 64 KiB): a client that opens a connection and sends its headers one byte at a time never produces a request, so nothing a route or `requestTimeout` can see ever runs while the connection slot stays occupied, and a few hundred of those exhaust a server that answers real traffic in milliseconds. The clock covers only the header block, because a slow body is already bounded by `requestTimeout`; the size cap covers the request line and the headers together. Neither accepts a value that turns it off, because the disabled state of each is the attack it exists to stop, and `maxHeaderSize` has a floor of `"8kib"`, the smallest header block the parser will run with. `keepAlive` decides whether a connection may carry more than one request and is on without being written; turning it off answers every request with `Connection: close`, which is worth doing behind a proxy that pools its own connections. There is no separate idle timeout, because `headerTimeout` covers every request on a connection rather than only the first and so already bounds an idle one. `tls` serves HTTPS from a certificate chain and private key given as paths, both read when the server starts, so a missing file, an unreadable one, or a key that does not belong to its certificate stops the server with `ERR_HTTP_TLS` before the port is bound rather than after clients start failing to connect; the protocol floor is TLS 1.2 by construction, since the versions below it are not implemented at all. When `tyrus.json` sets `"development": { "https": true }` and the program runs with `TYRUS_ENV=development`, a server started without `tls` serves HTTPS with a `localhost` certificate signed by a local development certificate authority, created once in the user configuration directory (`tyrus/dev-https`, or `TYRUS_DEV_HTTPS_DIR`), announced on stderr and reused, so it only has to be trusted once; installing it as trusted is left to the developer, and in any other environment the setting does nothing. The options are written inline because the duration format is parsed during compilation, next to `bodyLimit` and the route's own `rateLimit.timeWindow`.

`fetch` is the client half of `tyrus:http`. It sends one request and reads the answer, and a status is not a failure: `404` and `500` arrive as an ordinary response with `ok` false, because the request reached a server and got an answer, and collapsing that into the same rejection a DNS failure produces would leave a program unable to tell "the server said no" from "there was no server". A transport failure returns `Err(HttpError)` when no answer arrives, with a `code` that identifies the cause: `ERR_HTTP_FETCH_DNS` when the name does not resolve, `ERR_HTTP_FETCH_CONNECT` when the host refuses, `ERR_HTTP_FETCH_TLS` when the handshake fails, `ERR_HTTP_FETCH_TIMEOUT`, `ERR_HTTP_FETCH_REDIRECT`, `ERR_HTTP_FETCH_BODY_TOO_LARGE` and `ERR_HTTP_FETCH_URL`. The first three are separate because they call for different things: a name that does not resolve is usually a typo or a stale configuration, a refused connection is often transient and worth retrying, and a handshake that fails will not be fixed by retrying. Connections are reused across requests to one host. The response carries `status()`, `ok()`, `header(name)` as a `string?`, `text()` and `bytes()`; the body is read into memory when the request finishes, bounded by `maxBodySize` before a byte of it is kept (8 MB by default), so the two body views are two readings of one body rather than two copies of it. `close()` releases it. `json<T>()` reads that body through the decoder a `T.fromJson(text)` uses, so a response and a string carrying the same document cannot disagree about what it says, nor about which field is wrong when it is: the failure is the same `Result<T, JsonError>`, with the same code and the same path. Options are written at the call, because `timeout` and `maxBodySize` are read during compilation, the same rule `listen` options and `bodyLimit` follow.

`fetch.stream(url, options?)` is the explicit progressive alternative. It returns `Ok(HttpClientStreamResponse)` after the status and headers arrive or `Err(HttpError)` if the request fails before then; `await response.stream()` returns a bounded `ReadableStream<u8[]>`, so a slow reader applies backpressure rather than collecting the transfer in memory. Once that reader exists, `response.close()` releases only the response head and the reader can finish the transfer; closing the reader abandons it. Closing a response before obtaining a reader cancels the transfer. `fetch(...)` remains buffered and continues to return `HttpClientResponse`.

`FetchOptions.bodyStream` sends a `ReadableStream<u8[]>` progressively. It remains separate from textual `body`, and the transport pulls its source only as the connection can accept each chunk, carrying backpressure to the original producer. Uploading this way does not change the response contract: `fetch(...)` and every verb return `Promise<Result<HttpClientResponse, HttpError>>`.

A streamed request body is one-shot and cannot be replayed. If `fetch.stream(...)` or `FetchOptions.bodyStream` receives a redirect, the client preserves the 3xx response and does not issue a second request; inspect `status()` and `header("location")` if the program wants to decide what to do next.

`fetch` decodes compressed responses transparently: unless the program sets `accept-encoding`, each request offers `gzip, deflate, br`, and a body in one of those codings arrives decoded from `fetch(...)` and `fetch.stream(...)` alike, without its `content-encoding` and `content-length` headers. The decoder is the one `tyrus:compress` uses, so `maxBodySize` bounds the decoded body, expansion past 200 times the compressed size (after the first 1 MiB) is `ERR_HTTP_FETCH_RATIO_LIMIT`, and a body that does not match its `Content-Encoding` is `ERR_HTTP_FETCH_DECODE`. `decompress: false` in the options hands over the bytes exactly as they arrived.

`app.ws(path, { handler, origins?, subprotocols?, maxMessageBytes? })` turns a route into a WebSocket, and `connectWebSocket(url, protocols?)` returns `Promise<Result<WebSocket, HttpError>>` for a `ws://` or `wss://` server. Both ends get the same `WebSocket`: `receive()` returns `Promise<Result<WebSocketMessage?, HttpError>>` with one whole `WebSocketMessage` (its `binary` flag and its `text` or `bytes`) or no message once the peer closed, and `closeCode()` then returns the code sent by that peer or no value for an unclean end. `sendText(text)`, `sendBytes(data)` and `close(code?, reason?)` return `Promise<Result<void, HttpError>>`; successful sends resolve once the connection took the message, while recoverable send and close failures are returned as `Err(HttpError)`. A fast sender waits for a slow peer, and close uses code `1000` by default or a code between `3000` and `4999`. `stream()` returns `Promise<Result<DuplexStream<u8[], u8[]>, HttpError>>` and hands binary message I/O to `DuplexStream<u8[], u8[]>`: every chunk is exactly one complete binary message, `receive()`, `sendText()` and `sendBytes()` then return `Err(HttpError)` with `ERR_HTTP_WS_STREAMED`, and closing its writable side leaves its readable side open through the peer's close handshake. `server.close()` closes open sockets with `1001` and waits for their handlers within `shutdownTimeout`. The handler is `(socket: WebSocket) => Promise<void>` and the connection closes when its Promise settles. `preHandler` runs the same named `(request: HttpRequest) => HttpResponse | true` functions an HTTP route takes against the upgrade request, so cookies and headers can refuse a connection before it is accepted, and upgrades count against the server's `rateLimit`. Without `origins` only the server's own browser origin may connect; the runtime answers pings and sends a heartbeat ping every 30 seconds, ending a peer that misses the following probe. A message above `maxMessageBytes` (1 MB by default) returns `Err(HttpError)` from `receive`; fallible WebSocket methods use stable codes such as `ERR_HTTP_WS_CLOSED` and `ERR_HTTP_WS_MESSAGE_TOO_LARGE`, and the client resolves destinations through `app.fetchPolicy(...)` exactly as `fetch` does.

`app.docs({ path?, title?, version?, description?, auth?, css?, preHandler? })` publishes an OpenAPI 3.2 document at `<path>/openapi.json` and a Swagger UI page at `<path>` (`/docs` by default). These are all supported options. The options object is checked inline by the compiler; there is no named, importable options interface. `auth` declares the authorization schemes shown by Swagger UI, `css` adds page styles, and `preHandler` protects the page and its assets. The document is built during compilation from each route's declared contract: path parameters, the `params`, `query`, `headers` and `cookies` schemas, the body by content type, and the type of every status in `response`, with interfaces and enums as named schemas. Pass `tags` in a route's options object to group it into a named Swagger UI section; routes without tags appear under `default`. `QUERY` routes and their request bodies are described as first-class operations. `Instant` fields are described as `type: "string"` with `format: "date-time"`, matching their UTC ISO 8601 JSON representation. Nothing is published until a program calls it, a route registered after the call still appears, and the Swagger UI files are served by the program itself, so the page works offline.

```typescript
import { fetch } from "tyrus:http";

const main = async (): Promise<void> => {
    const result = await fetch.post("https://example.com/users", {
        headers: [{ name: "content-type", value: "application/json" }],
        body: "{\"name\": \"Ada\"}",
        timeout: "10s",
    });
    match result {
        Ok(answer) => {
            console.log(answer.status(), answer.ok());
            console.log(answer.text());
            answer.close();
        }
        Err(error) => { printError(error.code); } // ERR_HTTP_FETCH_CONNECT
    }
};
```

The verbs hang off `fetch` itself: `fetch.get(url)`, `fetch.post(url, options)`, and the same for `put`, `patch`, `delete`, `head`, `options`, `connect`, `query` and `trace`. They are not exported on their own, because `import { get, post }` would put those names in the scope of every file that wanted one, and `get` is a name a program has its own uses for. The verb is the only way to name a method: `FetchOptions` has no `method` field, so a plain `fetch(url, options)` sends `GET` and everything else is a verb. Writing `method` anyway is refused with a message that names the verb to use. A program is free to name its own value `fetch`, and then the methods are its own.

```typescript
const getResult = await fetch.get(url);
const postResult = await fetch.post(url, { body: payload });
const deleteResult = await fetch.delete(url);
```

`app.fetchPolicy(options)` says where `fetch` is allowed to go. Nothing is refused until a program writes it: talking to `10.0.0.5` or to `localhost` is ordinary, and a runtime that refused it by default would teach its author to switch the protection off entirely. `denyPrivate` refuses destinations only reachable from inside (loopback, the private ranges, link-local, and the rest of the space no host on the public internet answers on), and `allow` is an exemption list rather than an allowlist: it names hosts that may be reached even though their address would be refused, so adding an entry can only widen what a program reaches. The policy exists for one shape of program, a route that hands `fetch` a URL the client chose: the request then leaves from inside the network, so it reaches whatever the network was protecting, and `169.254.169.254` is the cloud metadata service, which answers credentials to anyone who can reach it. A destination is judged by the address it resolves to rather than by how it is spelled, because nothing stops a public name from resolving to a private address and a policy that trusted the spelling would approve the metadata service the moment someone pointed a domain at it; for the same reason every hop of a redirect is checked like the first, since a redirect names a destination the program never wrote. A refused destination rejects with `ERR_HTTP_FETCH_BLOCKED`, its own code rather than the one an unresolvable name produces.

```typescript
const app: HttpRouter = createRouter();
app.fetchPolicy({ allow: ["internal.example.com"], denyPrivate: true });
```

The server-wide rate limit is not one of these options. It is a policy of the server rather than of the connection, so it is set on the router with `app.rateLimit({ max: 100, timeWindow: "1 minute" })`, beside `app.cors(...)` and `app.trustedProxies(...)`: a reader of the router sees everything the server enforces in one place, while `listen` keeps to the address and the connection. A limit that has to be repeated on every route is one some route will end up missing, so the router is where a limit belongs by default; a route that declares `config.rateLimit` still counts against its own.

```typescript
app.listen(3000, {
    host: "127.0.0.1",
    requestTimeout: "30s",
    maxConcurrentRequests: 1024,
    maxConnections: 4096,
    headerTimeout: "10s",
    maxHeaderSize: "32kib",
    keepAlive: true,
    tls: { cert: "certs/server.crt", key: "certs/server.key" },
});
```

Security headers are written the way every other response header is, with `reply.header(name, value)`. There is no preset that adds them, so what a browser receives is what the handler wrote. The four worth knowing are `x-content-type-options: nosniff`, which stops a browser from second-guessing the content type and so from treating a JSON response as script; `referrer-policy: no-referrer`, which keeps request paths, and the identifiers an API puts in them, out of the `Referer` sent to whatever the response links to; `x-frame-options: DENY`, which refuses framing so the response cannot be the invisible layer of a clickjacking page; and `cross-origin-resource-policy: same-origin`, which refuses embedding by another origin. The editor offers all four by name, with their values, inside `reply.header("`. Two more are offered but left to the application: `content-security-policy`, because a policy generic enough for every application either protects nothing or breaks the page, and `strict-transport-security`, because it is a promise about TLS and sending it over plain HTTP asks a browser to refuse the connection that works. None of this makes an application safe from cross-site scripting: these headers reduce what a browser does with a response, not what the application puts in one. A response the router produced on its own, such as a `404` for an unmatched path, ran no handler and so carries none of them.

`server.close()` returns a promise that settles after active requests finish. `shutdownTimeout` bounds that wait; past the deadline, connections still open are ended and close reports `ERR_HTTP_SHUTDOWN_TIMEOUT`. Without the option, the wait is unbounded. A running server closes this way on SIGINT or SIGTERM, then the process exits with `0` when requests drain or `1` when the deadline cuts some; a second signal ends it immediately with `130` or `143`.

`HttpStatus` is a native enum exported by `tyrus:http`. It provides named HTTP status constants such as `HttpStatus.Ok`, `HttpStatus.Created`, `HttpStatus.NoContent`, `HttpStatus.BadRequest`, `HttpStatus.NotFound`, and `HttpStatus.InternalServerError`.

`HttpReply<T>` is the typed response helper used by controllers. HTTP route handlers may be synchronous with `(request, reply): void` or asynchronous with `(request, reply): Promise<void>`; an async inline handler may omit the return annotation and infer `Promise<void>`. The HTTP runtime waits for the returned Promise without blocking an Axum worker before finalizing the response. Controllers send responses with one reply chain such as `return reply.status(HttpStatus.X).send(value)`. `reply.status(HttpStatus.X).send(value)` validates `value` against the route response schema before sending it. A status declared as `StreamBody` may instead call `reply.status(HttpStatus.X).stream()`, which opens a `WritableStream<u8[]>` and starts sending bytes before the async handler settles. Statuses that cannot carry a body (`1xx`, `204`, `205`, and `304`) must declare `void` in the route response map and use `send()` with no body; clients receive the HTTP status and an empty body, never a serialized `void` value.

Reply metadata can be prepared before the status/send pair with `reply.header(name, value)`, `reply.appendHeader(name, value)`, `reply.removeHeader(name)`, `reply.type(value)`, `reply.setCookie(name, value, options?)`, `reply.clearCookie(name)`, `reply.setCookies(cookies)`, and `reply.clearCookies()`. `setCookies` takes an `HttpCookie[]` (`name`, `value`, `options?`) and writes every cookie or none, and `clearCookies` expires every cookie the request sent. `header` replaces a value and `appendHeader` adds one. Pass `{ cache: { etag, weak?, lastModified?, control? } }` as the optional second argument of `send` to attach a validated ETag, an HTTP date from an `Instant`, and `Cache-Control`; the runtime supplies ETag quotes, and `weak: true` is only for an intentional weak validator. Header and cookie names and values are validated: a name written as a literal is checked at compile time, with the error pointing at the literal, and a name built at run time is checked at the native boundary, where a rejection is reported to stderr and the header or cookie is not sent. Framing headers (`connection`, `content-length`, and `transfer-encoding`) and `set-cookie` are protected and cannot be set or removed by a handler. Use the cookie methods for cookies. `CookieOptions` can set `domain`, `path`, `maxAge`, `secure`, `httpOnly`, and `sameSite`; `sameSite` is restricted to `"lax" | "strict" | "none"`, and `"none"` requires `secure: true`. Responses default to `application/json; charset=utf-8` unless `type(...)` sets another content type.

Error response schemas belong to the application. Declare required `code: string` and `message: string` fields on an error body, and send both from the handler. Tyrus does not derive or overwrite `code` from the HTTP status. A service returns domain data or throws a domain error without depending on HTTP; a controller maps that outcome to a declared response schema and `reply.status(HttpStatus.X).send(...)`. Clients receive the HTTP status separately from the JSON body. Unexpected handler failures are logged to stderr and returned to the client as a generic `500` JSON error without internal details.

The checker verifies controller flow before and after suspension: every success path must send a response, `reply.status(...)` must be followed by `.send(...)`, `.send(...)` must be preceded by `reply.status(HttpStatus.X)`, and each handler can call `status()` and `send()` only once. The status is not optional: the response slot starts at `500`, so a `send` without a status would serve the success body under a failure status.

An imported controller may omit both handler parameter annotations: the route supplies the `req` shape from its request schemas and the `res` type from its response statuses, so the controller does not repeat schema imports or the `HttpReply<A | B>` response union. Controllers may still import values they use, such as `HttpStatus`, and explicit parameter annotations remain supported. An inferred controller has one route contract; use separate controllers or an explicit shared signature when routes have different schemas.

`HttpRouter` supports `get`, `post`, `put`, `patch`, `delete`, `head`, `options`, `connect`, `query`, and `trace`. The public route API expects `router.method(path, options)`, where `options.handler` is required and `options.response` declares the status-code response schemas. `HEAD` answers what the equivalent `GET` would: the same status, the same headers including a `Content-Length` describing the body that was built and withheld, and no body. The old `router.method(path, handler)` form is no longer the public API.

Route options may declare `params`, `query`, `headers`, `cookies`, and `body` schemas. The runtime extracts those request parts before the controller runs and returns an HTTP `400` response with `statusCode`, `code`, `message`, and an `issues` array when parsing, conversion, or Validator Decorations fail. The rejection names the channel that failed, such as `Invalid request query`, and each entry in `issues` carries the `field`, the `validator` that rejected it, and a `message`: a `@minLength(2)` failure on `name` reports `{ "field": "name", "validator": "@minLength(2)", "message": "value must contain at least 2 characters" }`. A request rejected before any decoration ran, such as one whose body is not JSON, has an empty `issues`. Path params use `:name` route segments and must match the `params` schema.

An unexpected field is refused only in `body`, which is written by the sender for this route. The other channels always carry more than a schema names: every request has `host`, `user-agent` and `accept`, and a browser adds cookies of its own, so `params`, `query`, `headers` and `cookies` read the fields they declare and ignore the rest.

A route that declares `body` reads JSON, so a request whose `Content-Type` is another media type is refused with `415` and an `Accept: application/json` header. A vendor type that still carries JSON, such as `application/vnd.api+json`, is read. A request that declares no content type is read as before, and a route with no `body` schema does not inspect the media type at all.

Testing a field proves it present for the rest of that branch, so `if (request.body.nickname)` reads it as a `string` where the schema declares `string?`. This holds for any path over an immutable binding, in HTTP or not: a mutable root could be reassigned between the test and the read, so it stays optional there.

A request schema field may be optional. `nickname?: string` reads as three outcomes rather than two: present, absent, and wrong. An absent field yields the empty value, which `??` and `?.` read as usual, while a field of the wrong type is still a `400`. Optional request fields hold scalars today, because absence is told apart by the value reader and the nested and array readers have no equivalent yet; a response schema may leave out a field of any supported type, since writing one only has to omit it. Narrowing an optional field gives the value it holds, with everything that value has: inside `if (request.query.tag)` the field is a `string`, so `request.query.tag.length` and `request.query.tag.toUpperCase()` read as they would on any other string.

A schema field may be an enum, and the value that crosses the wire is the value the member declares: `Role.Admin = "admin"` is the JSON string `"admin"`, `Level.High = 9` is the number `9`. Nothing maps a number to its member name on the way out, because then the value in the program and the value on the wire would be two different things. Reading is where this earns its keep: a value of the right type that is not a declared member is refused with `400`, so the wire cannot hand the program a `Level` holding `5` that no `switch` over it would match. An enum whose members carry payloads is not accepted, having no single value to be, and the refusal names the field and says why. A schema field may also be a discriminated union, in both directions: it goes out as the object its live variant is, and comes back with the discriminant choosing the variant. A body whose discriminant names no declared variant is refused with `400`, exactly like a value of the wrong type, because the wire cannot hand the program a variant it never declared.

A route may answer with text instead of a JSON object by declaring `TextBody` as its response, imported from `tyrus:http` like any other type the module exports. `send` then takes a `string`, and the body is that string as it was written, with `content-type: text/plain; charset=utf-8` unless `reply.type(...)` says otherwise. The declaration decides, not the value: a `TextBody` route refuses an object and an object route refuses a string, so what a route answers with stays readable from the route rather than from the handler's last line.

A route may answer with bytes instead of text or JSON by declaring `BytesBody`, and it may read them the same way with `body: BytesBody`. `send` then takes a `u8[]`, `request.body` is a `u8[]`, and the bytes cross the wire exactly as they are: no encoding, no replacement characters for what is not text, and `content-type: application/octet-stream` unless `reply.type(...)` names the format. `body: TextBody` is the same for text, handing the handler the body as a `string` rather than an object. `StreamBody` is the explicit progressive alternative: `body: StreamBody` exposes `request.body` as a bounded `ReadableStream<u8[]>`, while `response: { 200: StreamBody }` accepts one in `reply.send` or opens a bounded `WritableStream<u8[]>` with `reply.stream()`. The writer starts the response immediately and preserves backpressure from the socket while an asynchronous handler keeps producing chunks. A response never buffers or synthesizes a content length; when its content type is compressible, negotiated Brotli or gzip runs through one continuous encoder while chunks leave the response. All three are declared in the route rather than inferred from a content type the sender chose, and are refused anywhere other than `body` and `response`: they describe a body, and `params`, `query`, `headers` and `cookies` are name-value pairs with no single text or byte string to be. A route reading a shapeless body accepts any content type, since there is no format for the sender to disagree with.

A route reads a `multipart/form-data` body by declaring `body: MultipartBody`, and `request.body` is then a `MultipartPart[]`. Each part carries `name`, the optional `fileName` and `contentType`, and `bytes`. The optionals are optional because absence is a real state: a plain text field of a form has no file name, and a sender is allowed not to say what a part contains. A file name is reduced to its last segment before the program sees it, so a sender cannot make one escape a directory the program chooses. A body that is not multipart, or one whose content type is missing entirely, is refused with `415`, since the boundary lives in that header; one that does not parse is `400`; and one carrying more parts, or a larger part, than the route accepts is `413`. Parts are held in memory and bounded by `bodyLimit` before a byte is read, so `MultipartBody` is a request-only type: it never appears in a `response`.

Only `body` is JSON written by the sender. Path params, query, headers and cookies carry text: `?limit=25` is two characters on the wire, and `/users/123` says nothing about whether `123` is an identifier or a count. The declared schema decides how that text is read, so `id: string` accepts `/users/123` and `limit: i32` reads `?limit=25` as a number, while `?limit=abc` is rejected. A JSON body stays strict: `{"limit": "25"}` does not satisfy `limit: i32`.

Route options may declare `preHandler` as an array literal of named synchronous functions. Import `HttpRequest` and `HttpResponse` when declaring one. Each pre-handler receives the raw `HttpRequest` and returns `HttpResponse | true`: return `true` to continue to the next pre-handler or controller, or return an `HttpResponse` to stop the chain and send it immediately. The callback table is fixed at compile time, and applies to both named routes and `fallback`.

Every request has an immutable `request.id`, encoded as compact unpadded Base64URL. The server returns that same value in `x-request-id`. `app.listen(port, { logger: true })` additionally writes one structured access event to stderr containing only the request ID, method, path, status, and duration; logging is disabled by default, so a server that does not enable it does no logging work. A server setup may independently opt into `app.onResponse(namedHook)`: each named synchronous hook receives immutable `HttpAccessLog` metadata (`requestId`, `method`, `path`, `status`, and `duration: Duration`) once the response body finishes or is discarded, including a streamed body, and cannot alter the response.

When a handler produces a response that does not satisfy the schema its route declared, the client receives a generic `500` with `code: "internal_server_error"` and nothing else: it did not cause the failure, cannot act on it, and the field names involved describe the server's own schema rather than anything the client sent. The field and the rule that failed are written to stderr instead, where the operator who can fix it will see them. This is deliberately not the `400` contract, whose body does name the field and the rule, because there the failure is the client's to correct.

Route options may also include a typed `config` object with per-route settings. Both `config` and each of its keys are optional, but a key that is present must be complete. `config.bodyLimit` is a string byte size that overrides the server default request body limit (2 MB): sizes follow the `bytesize` convention where decimal units (`kb`, `mb`, `gb`) are powers of 1000 and binary units (`kib`, `mib`, `gib`) are powers of 1024, and `"off"` disables the limit entirely (accepting any body size, a deliberate denial-of-service tradeoff, use it only for trusted internal routes). A request body over the effective limit is rejected with HTTP `413`. A request whose body cannot be framed is refused before that body is read: carrying both `content-length` and `transfer-encoding` gives the message two possible ends, and every hop is free to believe a different one, which is what request smuggling exploits, so it is answered `400` with `ambiguous_framing` rather than resolved by guessing. A body that is framed but unreadable, such as chunked data that does not parse, is `400` with `malformed_body`; only a body past the size limit is `413`. `config.rateLimit` declares `max` (an integer request count) and `timeWindow` (a duration string such as `"1m"`, `"30s"`, `"500ms"`, or the verbose `"10 seconds"`); both keys are required when `rateLimit` is present. `globalMax` optionally caps all identities together. `ban` optionally counts consecutive requests that exceed an identity's own limit, returning `403` with `rate_limit_banned` after the configured count; `ban: 0` bans on the first exceeded request, and `banWindow` defaults to `timeWindow`. Global exhaustion never adds a ban strike. It replaces `app.rateLimit(...)` for this route rather than adding to it, so a route can be looser as easily as stricter than the server-wide default. The `bodyLimit`, `timeWindow`, and `banWindow` string formats are validated at compile time. The runtime enforces `rateLimit` with a token bucket per route and client address before it reads the request body, bounds its in-memory bucket set, and returns `429` with `Retry-After` when the limit is exhausted. A full bucket table evicts its oldest inactive buckets rather than refusing a client it has not seen, so filling the table from many addresses cannot turn the limiter into a denial of service; a bucket serving a ban is kept whatever its age, since a banned request never reaches the clock and would otherwise be evicted first.

The client address is the connection's peer. `app.trustedProxies([...], identityHeader?)` lists the peers whose forwarding headers the server believes, as addresses (`10.0.0.1`) or networks in CIDR form (`10.0.0.0/8`). Behind a listed proxy the server reads the forwarding headers instead, walking each from the right and skipping hops that are themselves trusted: the first address that is not is the closest one the trusted chain vouched for. `Forwarded` and `X-Forwarded-For` are both read and both have to name the same client, because a proxy usually writes one and does not strip the other, so believing either alone would let a caller send the spare header and choose its own identity; when they disagree the request counts against the peer. Pass `identityHeader` when that proxy uses another address header, such as `"x-client-ip"`; it replaces the standard headers, is then the only one read, accepts a comma-separated address chain, and remains ignored until the connection peer is trusted. From any other peer those headers are ignored, because a client can write them, and believing them would let one caller present a new address per request and never reach a limit. One malformed entry rejects the whole list rather than silently dropping a network. `app.csrf({ cookie, header })` adds an opt-in double-submit CSRF check for cookie-authenticated requests: unsafe methods require the named cookie and header to match, otherwise the server responds with `403` and `csrf_invalid`. It does not issue or bind tokens, so the authentication boundary must generate an unpredictable token, keep it in a secure host-only cookie, and send it in the configured header; bearer-token APIs should leave the policy off.

```typescript
app.trustedProxies(["10.0.0.0/8", "::1/128"], "x-client-ip");
```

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

`cors` installs CORS middleware over the complete router. Origins and header names use typed string arrays; `methods` is restricted to the standard uppercase HTTP method literals, so a misspelling is a type error. `allowedHeaders` intentionally remains `string[]` so applications can authorize custom request headers. `exposedHeaders` may be empty and `maxAge` uses seconds. Preflight `OPTIONS` requests are handled by the middleware before route dispatch. Wildcards are accepted as `["*"]` in `origin` and `allowedHeaders`, but not beside `credentials: true`: a browser refuses that pair outright rather than narrowing it, so every credentialed request would fail, and the compiler reports it at the `"*"` that caused it. Origins are checked while they are still literals, whether written inline or through a named `CorsOptions` value: a browser sends `Origin: <scheme>://<host>[:<port>]` and nothing else, so an entry with a path, a query, a trailing slash or no scheme is compared against a value that can never contain one and silently matches nothing. An entry that carries a path gets a Quick Fix that cuts it; a missing scheme does not, because `http` and `https` are different origins and a guess would produce a rule that looks right and matches nothing. An empty `origin` list is refused for the same reason it would be useless. The runtime enforces the same rules again for values that are not literals.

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

The compiler and `tyrus-lint` share the same resolved analysis before diagnostics reach the terminal or the Language Server. HTTP handlers use stable diagnostic codes: `E3108` when a route handler does not accept the required `reply` parameter, `E3100` when a success path can return without sending a response, `E3102` when `reply.status(...)` is not completed with `.send(...)`, `E3104` when a handler sends more than one response, `E3103` when the status is assigned more than once, and `http-no-raw-status-code` when `reply.status(200)` is used instead of `reply.status(HttpStatus.Ok)`.

API architecture lint rules are configured through `tyrus-lint.json`. Implemented API rules include `route-no-business-logic`, `controller-no-try-catch`, `service-no-reply`, `repository-no-http-error`, `no-layer-skip`, `no-upward-imports`, `api-no-verb-in-path`, `api-prefer-resource-nouns`, and `http-no-raw-status-code`. The `db-explicit-select-columns` rule highlights `SELECT *` in typed database queries and offers an editor fix that expands the local result interface into explicit columns; `db-no-extra-select-columns` warns when a typed query selects output columns that its result interface does not use. Database repository architecture rules remain pending.

Redis and cache integrations remain separate roadmap items so the public HTTP contract can stabilize first.

### Archives (`tyrus:archive`)

`pack(source, destination, options?)` writes a file or directory as `.zip`, `.tar`, `.tar.gz`, or `.tgz`; the lowercase extension decides the format and any other extension fails with `ERR_ARCHIVE_UNSUPPORTED_EXTENSION` (a literal destination is already reported by the compiler as `E3311`, and a literal `level` the format cannot use as `E3312`). `list(archive, options?)` reads entries without extracting them, and `unpack(archive, destination, options?)` extracts them. Both identify ZIP, TAR, and TAR.GZ from the content, never from the file name. All three resolve with `Result<T, ArchiveError>` and never reject, so `await pack(...)?` propagates a failure and `match` handles it.

```typescript
import { ArchiveError, ArchiveSummary, PackOptions, UnpackOptions, pack, unpack } from "tyrus:archive";

async function release(): Promise<Result<void, ArchiveError>> {
    const packed: ArchiveSummary = await pack("./release", "./release.tar.gz", { exclude: ["**/*.map"] })?;
    print(packed.entries); // 42
    await unpack("./release.tar.gz", "./preview", { stripComponents: 0 })?;
    return Ok();
}

const main = async (): Promise<void> => {
    match (await release()) {
        Ok() => { print("released"); } // released
        Err(error) => { printError(error.code, error.entry ?? ""); } // ERR_ARCHIVE_DESTINATION_EXISTS
    }
};
```

`PackOptions` accepts `level` (`0` to `9`, default `6`), `overwrite`, `exclude` globs, a `prefix` directory, `reproducible` output with fixed timestamps and normalized permissions, and `timeoutMs` (default 10 minutes). `UnpackOptions` accepts `overwrite`, `stripComponents`, and the limits `maxEntries` (default 100,000), `maxBytes` (default 4 GiB), `maxRatio` (default 200, per ZIP entry and across the whole TAR.GZ stream), and `timeoutMs` (default 10 minutes, also honored by `list`); limits can be raised but not disabled. A ZIP archive whose declared contents do not fit in the destination's free space is refused before anything is written, and a disk that fills up mid-extraction fails with `ERR_ARCHIVE_NO_SPACE`; archives nested inside an archive are written as plain files, and nothing extracted is ever executed. Extraction validates every entry name, never writes through a link, refuses links, special files, encrypted entries, and colliding names, verifies checksums, keeps only the owner execute bit, and on failure removes what the call created. `ArchiveError` carries a stable `code`, a readable `message`, and `entry`, the offending entry or source path when there is one. `packStream(source, format, options?)` writes the archive into a `ReadableStream<u8[]>` as the source is read, in the `ArchiveFormat` you name (`Zip` with data descriptors, `Tar`, or `TarGz`), and fails the stream with the `ArchiveError` rather than ending it early; `unpackStream(stream, destination, options?)` extracts a TAR or TAR.GZ from a stream with the same safety as `unpack`, and refuses ZIP with `ERR_ARCHIVE_ZIP_NOT_STREAMABLE`, since its entry table is at the end.

### Compression (`tyrus:compress`)

`compress(data, format, options?)` compresses a `u8[]`, or the UTF-8 bytes of a `string`, as `CompressFormat.Gzip`, `Deflate` (zlib), `DeflateRaw`, or `Brotli`, and `decompress(data, options?)` restores it, detecting Gzip (including concatenated members) and zlib from their signatures and requiring `format` for Brotli and raw Deflate, which have none. Both resolve with `Result<u8[], CompressError>` and never reject; they run on a blocking pool, and the same input, format, and level always produce the same bytes. Decompression checks `maxOutputBytes` (default 256 MiB) and `maxRatio` (default 200, applied after the first 1 MiB) while it produces output, so a decompression bomb stops at the limit; limits can be raised but not disabled. Malformed or truncated data, trailing bytes, and a wrong format are `ERR_COMPRESS_INVALID_DATA`, and a Gzip or zlib checksum that does not match is `ERR_COMPRESS_CHECKSUM_MISMATCH`. `CompressOptions.level` ranges over `0` to `9` (`0` to `11` for Brotli, default `6`), and a literal level outside the range of a literal format is reported by the compiler as `E3312`. `compressionStream(format, options?)` and `decompressionStream(options?)` return a `TransformStream<u8[], u8[]>` that compresses or restores a byte stream of any size with constant memory: output leaves in pieces of at most 64 KiB under the stream's backpressure, the decoder's limits apply to the whole stream (default `maxOutputBytes` 4 GiB), and a failure rejects `read()`, `write()`, and `close()` with the `CompressError`.

```typescript
import { CompressError, CompressFormat, compress, decompress } from "tyrus:compress";
import { utf8 } from "tyrus:encoding";

const main = async (): Promise<void> => {
    const packed = await compress("Hello, Tyrus!", CompressFormat.Gzip) onfail {
        printError(packed.code);
    };
    const restored = await decompress(packed) onfail {
        printError(restored.code);
    };
    print(utf8.decodeLossy(restored)); // Hello, Tyrus!
};
```

```typescript
import { CompressError, CompressFormat, compressionStream } from "tyrus:compress";
import { FsError, readFileStream, writeFileStream } from "tyrus:fs";
import { StreamError, TransformStream } from "tyrus:stream";

const main = async (): Promise<void> => {
    try {
        const gzip: TransformStream<u8[], u8[]> = compressionStream(CompressFormat.Gzip);
        match (readFileStream("./app.log")) {
            Ok(source) => {
                match (writeFileStream("./app.log.gz")) {
                    Ok(destination) => {
                        await source.pipeTo(gzip.writable);
                        await gzip.readable.pipeTo(destination);
                        print("compressed"); // compressed
                    }
                    Err(error) => { printError(error.code); // ERR_FS_WRITE_FAILED
                    }
                }
            }
            Err(error) => { printError(error.code); // ERR_FS_READ_FAILED
            }
        }
    } catch (error: StreamError | CompressError) {
        printError(error.code);
    }
};
```

### Cryptography (`tyrus:crypto`)

`tyrus:crypto` exposes `timingSafeEqual`, `digest`, `hmac`, `rand`, `cipher`, `argon2`, and `jwt`. One-shot digest and HMAC methods return `Result<u8[], CryptoError>` for recoverable input failures; `digest.create` and the fallible `DigestStream` methods `update`, `digest`, and `reset` also return typed `Result` values. Handle results with `match` or propagate them with `?`. Digest and HMAC accept both strings and byte arrays; incremental digest handles are released automatically at the end of their lexical scope, while `dispose()` permits deterministic early release. `timingSafeEqual` compares equal-length byte sequences without content-dependent early exit, but intentionally reveals whether lengths differ.

### Encoding (`tyrus:encoding`)

`string` remains UTF-8. Import `utf8` to encode or decode UTF-8 bytes, `utf16` to convert Unicode text to UTF-16 code units or explicitly little-endian and big-endian byte sequences, `hex` to encode byte arrays as canonical lowercase hexadecimal or decode complete hex digit pairs back to bytes, `base64` and `base64Url` for standard or URL-safe base64 byte encoding with canonical strict decoders, `base32` for canonical uppercase base32, and `radix` to format or parse integers in bases 2, 8, 10, and 16. Strict decoders and radix parsing return `Result<..., EncodingError>`, which callers inspect with `match` or propagate with `?`; encoders, lossy variants, and `radix.format` (whose `base` is typed `2 | 8 | 10 | 16`) are infallible, and lossy variants replace malformed input with U+FFFD.

### Memory (`tyrus:memory`)

`drop` releases a local `string`, array, collection, or native handle before scope exit. `swap` exchanges two distinct mutable bindings of the same `Copy` type or `string`. `replace` stores a new `Copy` value or moves a `string` from a mutable source binding, then returns the previous value. `sizeOf<T>()` and `alignOf<T>()` provide compile-time layout information for primitive types. `zeroize` consumes an exclusively owned dynamic `string` or `u8[]`, overwrites its allocation with non-elidable zero writes, and releases it. It returns `Result<void, MemoryError>` for static, borrowed, shared, or invalid values, and the consumed binding cannot be used afterwards.

AES encryption uses 32-byte keys, a fresh CSPRNG nonce, authenticated optional AAD, and a versioned native envelope. All six `cipher.aes` operations return `Result<T, CryptoError>` for recoverable failures; inspect them with `match` or propagate with `?`. Use `decryptText` only for UTF-8 plaintext and `decryptBytes` for arbitrary binary data. Authentication is completed before plaintext is returned. Inputs are limited to 64 MiB and `randomBytes` is limited to 16 MiB. `rand.randomBytes`, `rand.randomInt`, and `rand.ulid` return `Result<..., CryptoError>` for recoverable failures; inspect them with `match` or propagate them with `?`.

Argon2id runs asynchronously on a bounded blocking pool with default parameters (`m=65536`, `t=3`, `p=4`, 16-byte salt, 32-byte output), accepts text or binary passwords up to 1,024 bytes, limits PHC strings to 4 KiB, returns `Err(CryptoError)` when its four worker slots are busy, and provides `argon2.needsRehash(hash): Result<boolean, CryptoError>` for profile migration. `argon2.hash(password, options?)` returns `Promise<Result<string, CryptoError>>` and accepts bounded `memoryCost`, `timeCost`, `parallelism`, `type: argon2.argon2id`, and a non-empty binary `secret` up to 1,024 bytes; `argon2.verify(hash, password, { secret })` returns `Promise<Result<boolean, CryptoError>>` and uses the same pepper. Peppered hashes carry a non-secret authenticated marker, so omitting `secret` during verification fulfills with `Err(CryptoError)` using code `ERR_CRYPTO_ARGON2_PEPPER_REQUIRED`; a supplied but incorrect pepper fulfills with `Ok(false)`. Applications must store and rotate pepper separately from password hashes.

JWT signing supports typed claim objects with `string`, `boolean`, finite `f32`/`f64`, and `i32`/`i64`/`u32`/`u64` fields, HS256/384/512 with 32-to-65,536-byte secrets, and RS256/384/512, ES256/384, or EdDSA with private PEM keys. `jwt.sign` infers the claim type and returns `Result<string, CryptoError>` for recoverable failures, which callers handle with `match` or propagate with `?`; `jwt.verify<T>`, `jwt.verifyWithJwks<T>`, and `jwt.decodeUnverified<T>` require an explicit claim type, parse each payload once, validate every declared field and numeric range, and return `Err(CryptoError)` with `ERR_CRYPTO_JWT_INVALID_CLAIMS` for an incompatible payload. Handle the `Result` with `match` or propagate it with `?`. Verification accepts symmetric secrets, public PEM keys, or asymmetric public JWK JSON and requires an explicit algorithm allowlist for every algorithm other than the HS256 default; symmetric `oct` JWK values are rejected from the public-key and JWKS paths. Options cover expiration, not-before time, timestamp, issuer, audience, subject, JWT/key identifiers, clock tolerance, and maximum age; `exp` and `nbf` are enforced when present, and configured issuer, audience, or subject constraints require the corresponding claim to be present and match. Tokens containing a JOSE `crit` header are rejected because the runtime does not implement critical header extensions. `fetchJwks` returns `Promise<Result<string, CryptoError>>`, fulfilling with `Err` for recoverable URL, DNS, network, HTTP, size, document, and cache failures; it enforces HTTPS port 443, public DNS destinations pinned against rebinding, disabled proxies/redirects, time and body/key limits, asymmetric public keys with unique `kid` values, and a bounded ten-minute single-flight cache; `{ forceRefresh: true }` provides a controlled rotation refresh, and `verifyWithJwks` requires exactly one metadata-compatible asymmetric public key. `decodeUnverified` checks shape but does not authenticate a token, so its result must never be trusted for authorization.

All recoverable failures from `tyrus:crypto` APIs return `Result<T, CryptoError>` or, for asynchronous operations, fulfill `Promise<Result<T, CryptoError>>`; they do not throw or reject for these failures. User code may still use `throws` independently. Uncaught user throws terminate with a non-zero status and write the code to stderr. Secret-bearing temporary buffers are zeroized on a best-effort basis, but callers remain responsible for key lifecycle, rotation, access control, and choosing an appropriate protocol. MD5 exists only for legacy compatibility and must not be used for signatures, passwords, or security decisions.

### Interfaces, types, and objects

tyrus uses TypeScript-style `interface` declarations as native nominal structs. Object literals and field access keep familiar TypeScript syntax, while the compiler gives each interface a stable LLVM struct layout. The fields are stored widest-alignment-first rather than in the order they are written, so the padding a narrow field would force in front of a wide one disappears, `{ ok: boolean; id: i64; scale: u8; value: f64; stale: boolean; sequence: i32 }` is 40 bytes as written and 24 as stored. The order is a storage decision and is never observable: fields are used by name, an object literal evaluates its fields in the order it lists them, and printing a value shows them in the order the interface declares them. Interfaces that a `tyrus:*` module shares with the runtime keep the order they declare, because there the field order is a contract with native code:

Named data interfaces also receive automatic data methods without annotations: `copy(): Type`, `equals(other: Type): boolean`, `toString(): string`, `toJson(options?: { pretty: boolean }): string`, and `Type.fromJson(text: string): Result<Type, JsonError>`. `copy()` creates an independent structural copy; `equals()` compares eligible fields structurally, including optional fields; `toString()` preserves declared field order, renders absent optional fields as `None`, and renders nested values recursively; and the JSON methods encode or validate and reconstruct data using stable `JsonError` codes. `toJson()` uses compact JSON with a space after each colon, while `pretty: true` uses four-space indentation. Keys are written in sorted order, not declaration order, so the same data always produces the same text, and a `decimal` is written in plain notation, the same text it prints as (`12.50d` writes as `12.5`), with every digit preserved. A field holding a discriminated union is written as the object its live variant already is, with no envelope, because the discriminant field is what tells a reader which variant it got; `fromJson` reads one back by that discriminant, and refuses a discriminant naming no declared variant with `ERR_JSON_UNKNOWN_VARIANT`. A behavior method with the same instance name takes precedence. `copy()` is not limited to named interfaces: it exists on every value that owns a buffer, which is every type that is not `Copy` (`string`, arrays, tuples, and the optionals, results and unions built from them). A `Copy` scalar such as `i32` has no `copy()`, because `let a = b` already duplicates one. The result is a plain value of its own type, and a decoration on the field a value was read from does not follow the copy. It is also what the compiler suggests when a field cannot be moved out: `order.items.copy()` names the cost instead of hiding it.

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

When a field's value is a local variable with the same name, write the name once, `{ name }` is shorthand for `{ name: name }`, and mixes freely with explicit `key: value` fields and with a spread update:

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

Two patterns replace structural subtyping. To adapt a value of a wider interface to a narrower one, build the target explicitly from its fields (like `summary` above). To hold values of several shapes in one collection, use a tagged union with a literal discriminant and `match`, it keeps every variant's fields and stays exhaustive, instead of relying on a shared base type:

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

Behavior interfaces attach executable methods to named interfaces or primitive receivers with `at`. The receiver is an explicit first parameter, and the method is called with ordinary member syntax. An inferred receiver in a behavior with multiple `at` targets is specialized and checked separately for each target. Shorthand bindings can reference a local or imported function, and their signatures remain available across module boundaries:

```typescript
interface AgedUser {
    id: i32;
    name: string;
    age: u32;
    active: boolean;
}

interface UserMethods at AgedUser {
    isAdult(user: AgedUser): boolean {
        return user.age >= 18;
    }
}

const ageText = (user: AgedUser): string => user.age.toString();
interface UserText at AgedUser { ageText }

const user: AgedUser = { id: 1, name: "Ada", age: 21, active: true };
console.log(user.isAdult()); // true
console.log(user.ageText()); // "21"
```

Fields can be marked `readonly` to prevent reassignment after initialization or with `?` to make them optional. Reading an optional field produces `T?`, so the value must be handled with the same null-safety rules as any other optional value. Object literals are checked for missing, extra, and incorrectly typed fields, and `{ ...object, key: value }` creates an immutable update with the same interface layout as the source object. Field-level validation metadata is covered separately in [Validator Decorators](#validator-decorators).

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

A named object type can also be declared with a `type` alias. The two forms are equivalent, they produce the same native struct layout and nominal type, so use whichever reads better. The formatter preserves the form you write rather than rewriting one into the other:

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

A `type` alias is not limited to object shapes, it can name any type, such as a union of variants:

```typescript
type Key = string | number;
```

See [Union types](#union-types) for how unions are checked and narrowed.

### Type utilities (compile-time)

The type system is structural and resolved entirely by the compiler. These are the type-level tools you can use:

| Feature | What it is for | How to use |
|---------|----------------|------------|
| Generic interfaces and aliases | Define a type parameterized by other types, so one definition serves many concrete types. | Declare `interface Container<T> { value: T; }` or `type Pair<A, B> = [A, B];`, then apply with type arguments: `Container<i32>`, `Pair<i32, string>`. |
| `interface B extends A, C` | Reuse fields, `B` includes every field of the interfaces it extends. | `interface Admin extends User, Timestamps { role: string; }`. |
| `type C = A & B` | Combine object types, `C` includes every field of every operand. `&` is the `type` counterpart of `extend`, and each operand is a named interface or an inline object. | `type Employee = { title: string; } & User & Timestamps;`. |
| `keyof T` | Get the property names of an object type as a union of string literals. | `keyof User` is `"name" \| "age"`. |
| Literal unions (`"a" \| "b"`) | Restrict a value to a fixed set of literals. | `const c: "a" \| "b" = "a";`. |
| `Partial<T>` | Make every field of `T` optional. | `type Patch = Partial<User>;`. |
| `Optional<T, K>` | Make only the selected fields optional. `Optional<T>` remains equivalent to `T?`. | `type Update = Optional<User, "name" \| "email">;`. |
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

The types you declare yourself (like `Container<T>` or `Pair<A, B>` below) are illustrations of *how to declare* a generic, they are not built-in. `Partial`, `Pick`, `Record`, `ReturnType` and the other names in the table are provided by the language; you only apply them. For `ReturnType`/`Parameters`, give the function type through an alias (`type Handler = (i32) => string;`).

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
type Update = Optional<User, "name">; // only `name` optional
type NameOnly = Pick<User, "name">; // only the chosen keys
type WithoutAge = Omit<User, "age">;

type Handler = (i32) => string;
type Result = ReturnType<Handler>;  // string
type Args = Parameters<Handler>;    // [i32]
type Level = "low" | "medium" | "high";
type Safe = Exclude<Level, "low">;  // "medium" | "high"
type IsText<T> = T extends string ? boolean : i32; // conditional + infer engine

type Employee = { title: string; } & User & Timestamps; // intersection: every field of every operand
const employee: Employee = { title: "Engineer", name: "Grace", age: 45, createdAt: 200 };
```

`pick()` and `omit()` are the value-level counterparts of `Pick` and `Omit`. They accept only statically known keys, return a new structural object, and never mutate the receiver. Use an array literal or a variable whose type is a finite union of literal keys; the projected field order remains the source type's declaration order and no runtime key lookup is performed:

```tyrus
interface User {
    id: i32;
    name: string;
    email?: string;
    password: string;
}

type PublicKey = "id" | "name";
const user: User = { id: 1, name: "Ada", password: "secret" };
const keys: PublicKey[] = ["id", "name"];
const publicUser = user.pick(keys);
const storedUser = user.omit(["password"]);

console.log(publicUser.name);
console.log(storedUser.id);
```

#### Dynamic maps, `Record<string, T>`

When the keys are open (`Record<string, T>` instead of a literal-key union), the value is a real runtime hash map with string keys. A lookup returns `T?`, because a key may be absent at run time. Create it with a map literal (use `let` to mutate it afterwards), read and write entries by index, and query it with `size`, `has`, `delete` and `keys`.

| Operation | What it does | Result |
|-----------|--------------|--------|
| `m["k"]` | Read the value at a key. | `T?` (`None` when absent) |
| `m["k"] = v` | Insert or overwrite an entry. | `void` |
| `m.size` | Number of entries. | `usize` |
| `m.has("k")` | Whether the key is present. | `boolean` |
| `m.delete("k")` | Remove the key, reporting whether it existed. | `boolean` |
| `m.keys()` | The keys, ready to iterate. | `string[]` |

```typescript
let stock: Record<string, i32> = { apples: 3, pears: 5 };
stock["bananas"] = 12; // insert

const apples: i32? = stock["apples"]; // T?, narrow before use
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

### Collections, `Set` and `Map`

`Set<T>` and `Map<K, V>` are runtime collections backed by native hash structures that preserve insertion order. Keys and set elements may be a string or a numeric or boolean type. Iterate a set with `for...of` over its values, and a map with `for...of` over its `[key, value]` entries.

**`Set<T>`**, a collection of unique values.

| Operation | What it does | Result |
|-----------|--------------|--------|
| `let s: Set<T>;` | Declare an empty set, the annotation is the construction, so no initializer is needed. | `Set<T>` |
| `Set<T>()` / `Set([...])` | Create an empty set, or one seeded from an array (duplicates dropped). The type argument may be omitted whenever the annotation or the elements supply the type. | `Set<T>` |
| `s.add(v)` | Add a value (ignored if already present). | `Set<T>` |
| `s.has(v)` / `s.delete(v)` | Test or remove membership. | `boolean` |
| `s.size` | Number of elements. | `usize` |
| `s.values()` | The elements, in insertion order. | `T[]` |

```typescript
let seen: Set<i32> = Set([1, 2, 2, 3]);
seen.add(4);
console.log(seen.size);       // 4
console.log(seen.has(2));     // true
for (const value of seen) {
    console.log(value);
}
```

**`Map<K, V>`**, keyed entries with the JavaScript `Map` API. (`Record<string, T>` above shares the same backend but is created from a literal and indexed with `m["k"]`.)

| Operation | What it does | Result |
|-----------|--------------|--------|
| `let m: Map<K, V>;` | Declare an empty map, the annotation is the construction, so no initializer is needed. | `Map<K, V>` |
| `Map<K, V>()` / `Map([[k, v], ...])` | Create an empty map, or one seeded from entry pairs. The type arguments may be omitted whenever the annotation or the entries supply the types. | `Map<K, V>` |
| `m.set(k, v)` | Insert or overwrite an entry. | `Map<K, V>` |
| `m.get(k)` | Read a value. | `V?` (`None` when absent) |
| `m.getOrInsert(k, v)` | Return a mutable reference to the value, inserting `v` only when the key is absent. The fallback is lazy. | `&mut V` |
| `m.has(k)` / `m.delete(k)` | Test or remove a key. | `boolean` |
| `m.size` | Number of entries. | `usize` |
| `m.keys()` / `m.values()` / `m.entries()` | Keys, values, or `[key, value]` pairs, in insertion order. | `K[]` / `V[]` / `[K, V][]` |

```typescript
let scores: Map<string, i32> = Map();
scores.set("ada", 10);
scores.set("linus", 20);

const ada: i32? = scores.get("ada"); // V?, narrow before use
console.log(scores.size);            // 2

for (const entry of scores) {
    console.log(entry[0]); // key
    console.log(entry[1]); // value
}

// Keys are not limited to strings.
let byId: Map<i32, string> = Map<i32, string>();
byId.set(7, "seven");
console.log(byId.get(7) ?? "missing");

const visits = byId.getOrInsert(8, "new");
// The fallback expression is evaluated only when key 8 is absent.
```

### Validator Decorators

Validator Decorations are native validation annotations for tyrus. They can be attached to `interface` fields, object type fields, and function parameters. The compiler parses them as first-class metadata and checks that each validator exists, is used on a compatible type, and receives literal arguments of the expected kind.

User-defined validators can be declared with `validator function name(value: T): Validator` or `validator const name = (value: T): Validator => ...` and applied to `interface` fields and function parameters. They receive the decorated value, run synchronously, and return `{ isValid: true }` or `{ isValid: false, message: string }`. Configuration parameters may follow `value`; decorator arguments fill them in order, as in `@hasPrefix("user_")`. The returned message is stored in the `ValidationIssue`, and validation continues with the next rule.

Validation runs in two places:

- **Compile time:** built-in validators check literal values during semantic analysis and emit `error[E3165]` on the offending literal.
- **Runtime:** custom validators run when an interface field is initialized, including from a literal value, and before a decorated function parameter enters its function body. Built-in validators also run at runtime for dynamic values in decorated parameters, object literals, and object updates. A failed runtime check throws `ValidationError`, so the enclosing function must either catch it or declare `throws ValidationError`.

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

Invalid decorators produce stable diagnostics such as `E3160`, `E3161`, and `E3162`. Repeated or incompatible validators on the same target produce `E3164` and `E3163` errors.

Compile-time validation example:

```typescript
interface ProductFilter {
    @min(5)
    limit: i32;
}

const filter: ProductFilter = {
    limit: 3, // error[E3165]: `@min(5)` failed for `limit`: value must be greater than or equal to 5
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
| `@regex(Regex, string?)` | string | `value must match <pattern>` |

`@regex(/pattern/flags)` uses a native regular expression engine with predictable performance. Regex literals are part of the tyrus language and use `/pattern/flags` syntax; their type is `Regex`. Supported flags are `i`, `m`, `s`, and `x`; unsupported flags are rejected by the compiler. Common regular expression constructs are supported, including anchors, character classes, groups, alternation, and quantifiers. Look-ahead, look-behind, and backreferences are intentionally not supported.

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

tyrus uses TypeScript-style `enum` declarations, but lowers them like the modern `const` + `as const` pattern: each member becomes a native constant and the enum name is a closed nominal type. There is no runtime object, members are compiled directly to their underlying value.

A nominal enum has no explicit values; members receive automatic `i32` discriminants and never convert implicitly to an integer:

```typescript
enum Status {
    Success,
    Error,
    Pending,
}

const state: Status = Status.Pending;
```

A primitive enum infers its representation from the member values, `i32` for integers, `string` for strings, and `boolean` for booleans:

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

An algebraic enum combines unit variants with tuple and named payload variants. Match expressions over an algebraic enum must handle every variant or include `_`, and payload fields are bound directly by the selected pattern:

```typescript
enum Command {
    Quit,
    Move(i32, i32),
    ChangeColor { r: u8, g: u8, b: u8 },
}

const main = (): void => {
    const describe = (command: Command): i32 => {
        match (command) {
            Command.Quit => { return 0; }
            Command.Move(x, y) => { return x + y; }
            Command.ChangeColor { r, g, b } => { return (r + g + b) as i32; }
        }
    };

    const result = describe(Command.ChangeColor({ r: 10u8, g: 20u8, b: 30u8 }));

    print(result); // 60
};
```

Enum behavior remains separate from its data. Use `interface Name at Enum` to add methods, with the enum value declared as the first explicit parameter.

Enums are validated for safety:

- Members must be homogeneous, mixing integers, strings, and booleans is an error (`E0702`).
- A primitive enum cannot mix automatic and valued members (`E0703`).
- Float values are rejected (`E0701`).
- A variant pattern binds one name per payload field (`E3292`): a two-field variant needs two bindings, and a variant without a payload takes none.
- A member value that does not fit the enum's representation is rejected (`E0705`): an inferred `i32` value suggests `i64` or `i128`, and a declared representation reports its own bounds.
- There is no implicit conversion from an enum to its underlying primitive. An enum is **not** assignable to its representation type, so `const s: string =   Role.Admin;` is an error, unwrap it with an explicit `as` cast   (`const s: string = Role.Admin as string;`).

`console.log` prints an enum directly by its underlying value, just like TypeScript, so no cast is needed for output:

```typescript
console.log(Role.Admin); // admin
const name: string = Role.Admin as string; // explicit cast to use as a string
```

### Regex

`Regex` is a native tyrus type for regular expressions. It uses `/pattern/flags` literals and native, deterministic matching.

```typescript
const regex: Regex = /hello world/i;
const literal: Regex = /^[a-z0-9-]+$/;
```

#### Construction

| Syntax | Description |
|--------|-------------|
| `/pattern/flags` | Regex literal with compile-time pattern and flags |

Patterns and flags are validated during type checking. `new` is not part of Regex construction.

```typescript
const slugLiteral: Regex = /^[a-z0-9-]+$/i;
```

#### Flags

| Flag | Property | Description |
|------|----------|-------------|
| `i` | `ignoreCase` | Case-insensitive matching |
| `m` | `multiline` | `^` and `$` match line boundaries |
| `s` | `dotAll` | `.` also matches newlines |
| `x` | none | Extended/free-spacing mode |

Unsupported flags are compile-time errors:

```typescript
const invalidLiteral: Regex = /test/g; // error E0309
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
| `lastIndex` | `i32` | Always `0` (immutable, no global state) |

```typescript
const email: Regex = /^([a-z]+)@([a-z]+)\.([a-z]{2,})$/i;

console.log(email.source);
console.log(email.flags);
console.log(email.ignoreCase);
console.log(email.lastIndex); // 0
```

#### Methods, `Regex`

| Signature | Returns | Description |
|-----------|---------|-------------|
| `test(str: string)` | `boolean` | Whether the pattern matches anywhere in `str` |
| `exec(str: string)` | `string[]?` | First match as `[fullMatch, ...captures]`, or `None` if none |
| `execAll(str: string)` | `string[][]?` | All non-overlapping matches as an array of match arrays, or `None` if none |
| `toString()` | `string` | String representation of the regex pattern |

`exec()` returns `string[]?` because matching can fail. The returned array contains the full match at index `0`, followed by capture groups.

```typescript
const email: Regex = /^([a-z]+)@([a-z]+)\.([a-z]{2,})$/;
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

#### Methods, `String` with `Regex`

| Signature | Returns | Description |
|-----------|---------|-------------|
| `.match(re: Regex)` | `string[]?` | First match (same as `re.exec(str)`) |
| `.matchAll(re: Regex)` | `string[][]?` | All non-overlapping matches (same as `re.execAll(str)`) |
| `.search(re: Regex)` | `i32` | Start position of the first match, or `-1` if none |
| `.replace(re: Regex, replacement: string)` | `string` | Replace first occurrence only (no `g` flag) |
| `.split(re: Regex)` | `string[]` | Split the string at every match |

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

Validator decorations can use `Regex` literals through `@regex`:

```typescript
interface UserInput {
    @regex(/^[a-z0-9-]+$/)
    slug: string;
}
```

The validator runs for compile-time literal validation and for emitted runtime checks where required.

#### Diagnostics and Safety

- Unsupported literal flags are reported as `E0309` at the offending flag range.
- Invalid literal patterns are reported during type checking.
- `match()` and `exec()` return `string[]?`, so direct indexed access requires narrowing with `if (result)`.
- Force unwrap (`result!`) is an error-prone escape hatch and is diagnosed by the language tooling; prefer presence checks.

#### Limitations

Regex values are immutable. Current intentional differences:

- No mutable `lastIndex`.
- No `g`, `u`, `y`, or `d` flags.
- No well-known symbol hooks such as `[Symbol.match]`.
- No match-result object with `.index`, `.input`, or `.groups`; matches are represented as arrays of strings.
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
const selected: i32? = statuses.random();
const shuffled: i32[] = statuses.shuffle();
const sample: i32[] = statuses.sample(2, { repeat: true });

const words: string[] = ["native", "Rust", "arrays"];
console.log(words.join(" "));
```

#### Fixed-size array types: `[T; N]`

A fixed-size array type contains exactly the declared number of elements. Initialize it with a list of that length or repeat one value with `[value; count]`:

```typescript
const zeros: [i32; 5] = [0; 5];
const values: [i32; 5] = [1, 2, 3, 4, 5];
```

The initializer length must match the type length. Arrays declared as `T[]` or `Array<T>` remain dynamically sized.

#### Array repeat: `[value; count]`

Create an array where every element is the same value. The count must be a positive constant integer expression from 1 through 65,536:

```typescript
const zeros: i32[] = [0; 5];           // [0, 0, 0, 0, 0]
const flags: boolean[] = [false; 8];   // [false, false, ..., false]
const xs: i32[] = [1 + 2; 3];         // [3, 3, 3]
const greetings: string[] = ["hi"; 4]; // ["hi", "hi", "hi", "hi"]

// Works with nested arrays too:
const matrix: i32[][] = [[0; 3]; 3];   // 3x3 grid of zeros
```

#### Array.withCapacity: pre-allocated arrays

Create an empty array with pre-allocated buffer space to avoid repeated reallocations during `push`. The element type comes from the variable annotation:

```typescript
let xs: i32[] = Array.withCapacity(100);
// xs.length == 0, xs.capacity == 100

xs.push(1);
// xs.length == 1, xs.capacity == 100 (no reallocation)
```

Works with any element type, including strings and nested arrays:

```typescript
let names: string[] = Array.withCapacity(50);
let grid: i32[][] = Array.withCapacity(10);
```

A field is read and written with the dot form and with a string literal in brackets, the two are the same access, compiled to the same fixed offset:

```typescript
let person: Person = { name: "Ada", age: 36 };
console.log(person["name"]);
person["age"] = 42;
```

Only a literal qualifies. `person[key]`, with `key` a variable, is `E0608`: an interface has a fixed set of fields and no run-time lookup to fall back on, and a literal naming no field is `E0609` reported by name. For keys decided at run time use `Record<string, T>`, a real hash map whose `lookup["a"]` can miss and so yields `T?`.

Both `T[]` and `Array<T>` are accepted. Elements are checked against the declared type, empty literals require contextual typing, and every indexed read or write performs a runtime bounds check. Element writes require a `let` array.

Array patterns destructure `Array<T>` and `readonly Array<T>` in `match`: `[]` matches an empty array, `[first, second]` matches exactly two elements, and `[head, ...tail]` matches at least one. Element bindings have type `T`; `tail` is an owned `Array<T>` copy of the remaining elements, equivalent to `values.slice(1)`. A pattern has at most one rest element, which must be final and be a binding or `_`. Literal elements must be assignable to `T`; nested array patterns and length-based exhaustiveness are not yet available because ordinary arrays have no static length type.

```typescript
function inspect(values: i32[]): void {
    match (values) {
        [] => { console.log("empty"); }
        [value] => { console.log(value); }
        [head, ...tail] => { console.log(head, tail.length); }
    }
}
```

The bounds check is skipped where a surrounding loop already proved it cannot fail. In the counting shape below, the body is only reached when `i < values.length`, and neither the counter nor the length can change before the element access, so the comparison the access would emit is the loop condition written a second time:

```typescript
for (let i: usize = 0; i < values.length; i += 1) {
    sum += values[i];
}
```

The proof is deliberately narrow, the counter has to be declared by the loop's own `init` from a non-negative literal, the condition has to be exactly `counter < array.length`, the update may only increase the counter by a constant, the array has to be a local, a parameter, or a `const` global nothing can grow, and inside the body the array may only be indexed or asked for its length while the counter may not be written at all. Anything else keeps its check: `values.push(...)` in the body, an index other than the counter, a rebinding of either name, or a mention of either from inside a closure. A check that is kept behaves exactly as before, reporting the offending index and the array's length on stderr before exiting non-zero.

A second rule settles a literal index with no loop involved. When a binding is declared `const` from an array literal, its element count is written in the source, so an index below that count is in range:

```typescript
readonly const PRIMES: i32[] = [2, 3, 5, 7, 11, 13, 17, 19];

function third(): i32 {
    return PRIMES[2];
}
```

The check for `PRIMES[2]` is dropped, and an index past the end is a compile error rather than a runtime one, `PRIMES[8]` is rejected with `E0606`. What fixes the length is `const`, not the annotation: the binding cannot be reassigned and a mutating method on it is rejected, so a plain `const` array literal proves the same thing `readonly const` does. The binding also has to be read and nothing else, passing it to a function, capturing it in a closure, or calling any method on it keeps the check. A `const` global that passes that test is fixed-length for the whole run, which is why a counting loop over one qualifies as well even though it is not a binding of the function around the loop.

Indexing with a `Range` is sugar for `.slice()`: `statuses[0..2]` is `statuses.slice(0, 2)`, `statuses[0..=1]` is inclusive of index `1`, and every open-ended form works too, `statuses[1..]`, `statuses[..1]`, `statuses[..=1]`, and the full-range `statuses[..]`. Like `.slice()` itself, this always copies into a new array, tyrus arrays have no zero-copy borrowed-slice representation yet.

The native backend implements the static `Array.isArray(value)`, `Array.of(...)` and `Array.from(array)` builtins and the instance methods `at`, `first`, `last`, `random`, `push`, `pop`, `shift`, `splice`, `unshift`, `reverse`, `rotate`, `shuffle`, `sample`, `includes`, `equals`, `indexOf`, `lastIndexOf`, `slice`, `splitAt`, `count`, `concat`, `fill`, `copyWithin`, `toReversed`, `with`, `join`, `keys`, `values`, `entries`, `map`, `filter`, `partition`, `windows`, `scan`, `cartesianProduct`, `transpose`, `unique`, `uniqueBy`, `groupBy`, `some`, `every`, `find`, `findLast`, `findIndex`, `findLastIndex`, `forEach`, `reduce`, `reduceRight`, `sum`, `product`, `avg`, `sort`, `toSorted`, `sortBy`, `sortedBy`, `flat`, `flatMap`, `zip`, `toggle`, and `toggleAll`. Mutating methods require a `let` receiver. `zip(other)` interleaves the receiver and the argument into an array of pairs `(T, U)[]`; the sources must have the same length or a recoverable `ZipError` (code `ERR_ARRAY_ZIP_MISMATCH`) is thrown rather than aborting, so callers catch it with `try`/`catch` or propagate it with `throws ZipError`. Because tyrus values have static types, `Array.isArray(value)` evaluates `value` once and returns `true` for array values and `false` for non-array values.

#### Array utility benchmarks

The runtime includes Criterion benchmarks for the native `unique()` and `groupBy()` paths, plus a deliberately quadratic `unique()` baseline. They measure input sizes 32, 1,024, and 16,384 using the same ABI entry points used by generated programs. Run them with:

```text
cargo bench -p tyrus-runtime --features benchmarking --bench array_utils
```

The benchmark is an engineering baseline for native throughput and allocation behavior; results depend on the host, compiler profile, and runtime environment.

`count()` returns the array's length; `count(value)` counts elements equal to `value`; `count(condition)`, a plain expression referencing exactly one identifier not already declared in the current scope, is promoted to an implicit per-element condition, sugar for `count((implicitParam): boolean => condition)`, with no arrow function to write:

```typescript
const numbers: i32[] = [1, 2, 3, 4, 5, 6];
console.log(numbers.count());                 // 6
console.log(numbers.count(3));                // 1
console.log(numbers.count(value % 2 === 0));   // 3
console.log(numbers.count(value > 3));         // 3
```

An identifier that already resolves in scope, `let value = 10; numbers.count(value % 2 === 0);`, is not free, so this is not sugar: it is checked as an ordinary `count(value: T)` call, comparing the (constant) `boolean` result against `T`, which is a compile error naming the shadowed identifier. An expression referencing more than one undeclared identifier is also a compile error, since the sugar only ever introduces one implicit parameter.

`splitAt(index)` splits an array into `[T[], T[]]` at `index` and always returns two dynamically sized arrays, including when called on a fixed-size array. `index` may equal the array's length (yielding an empty second half), but a larger index is a compile error when the array's length is statically known, and a runtime abort otherwise.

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

`for...of` also iterates a `Range` directly, binding each of its numeric values, no array is materialized:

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
| Access | `at`, indexing (bounds-checked), `length`, `capacity` | not planned |
| Mutation | `push`, `pop`, `shift`, `splice`, `unshift`, `reverse`, `fill`, `copyWithin`, `sort` (require `let`) | not planned |
| Copying | `slice`, `splitAt`, `concat`, `toReversed`, `toSorted`, `with`, `Array.of`, `Array.from` | `splitAt` returns `[T[], T[]]`, never a fixed-size `[T; N]` pair |
| Search | `includes`, `equals`, `indexOf`, `lastIndexOf`, `find`, `findLast`, `findIndex`, `findLastIndex`, `count` | not planned |
| Toggle | `toggle`, `toggleAll` | non-mutating; `toggle(item, "key")` compares by a named field |
| Iteration | `keys`, `values`, `entries`, `forEach`, `map`, `filter`, `some`, `every`, `reduce`, `reduceRight`, `flat`, `flatMap` | `flat` depth is a literal (static result type) |
| Joining | `join` (string arrays) | not planned |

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

`random()` returns a uniformly selected `T?` and produces absence for an empty array. `shuffle()` returns a new uniformly shuffled copy. `sample(count, options?)` returns a new uniformly selected array and requires `1 <= count <= length`; `{ repeat: true }` permits repeated source positions but does not guarantee them.

`length` follows the TypeScript API. `capacity` is a read-only tyrus extension that exposes the reserved native storage used by the Rust-backed array. The internal data pointer is deliberately not accessible from safe tyrus code.

Array capacity cannot currently be assigned or reserved explicitly. A literal starts with capacity equal to its element count, so `[10, 20, 30]` has length and capacity `3`; an empty literal starts with capacity `0`. Mutating operations grow capacity automatically when length would exceed it. The growth factor is an implementation detail and programs must not depend on its exact value.

### Conversions and parsing

Primitives convert to strings explicitly, and strings parse to numbers. `x.toString()` and `String(x)` render any numeric type, `boolean`, or `string`; parsing returns `T?` (`None` when the text does not parse), keeping tyrus safe instead of producing `NaN`.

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
const strict: f64? = Number("2.5abc");      // None, whole string must parse
console.log(port ?? -1);
```

The annotation picks the parse width, mirroring Rust's `str::parse::<T>()`. `parseInt` narrows to any integer type and `parseFloat`/`Number` to `f32` or `f64`; with no annotation they stay `i64?` and `f64?`. Text whose value does not fit the target simply does not parse as that type, so the result is absence rather than a truncated value, the same reason `"-5".parse::<u32>()` fails in Rust.

```typescript
const port: i32? = parseInt("8080");         // 8080, parsed as i32
const overflowed: i32? = parseInt("9999999999"); // empty, does not fit an i32
const wide: i64? = parseInt("9999999999");   // 9999999999
const count: u32? = parseInt("-5");          // empty, u32 has no negatives
const single: f32? = parseFloat("3.5");      // 3.5, parsed as f32
```

A plain `as T` preserves the value or aborts; it never wraps around. What fits depends on the bounds of both types rather than on their widths, so a `u32` holds a value above `i32::MAX` while a negative number never fits a `u32`, not even one of the same width.

```typescript
const large: i64 = 3000000000;
const port = large as u32;                      // 3000000000, fits a u32
const negative: i32 = -5;
const invalid = negative as u32;                // aborts, a u32 has no negatives
```

`as T?` is a fallible cast and follows the same rule, except that a value outside the range of `T` becomes absence instead of aborting, which is how a program recovers from one. A cast from a float to an integer truncates toward zero, and `NaN` yields absence.

```typescript
const wide: i64 = 9999999999;
const narrowed = wide as i32?;                  // empty, does not fit an i32
const fits = 7 as i32?;                         // 7
const truncated = parseFloat("2.9") as i32?;    // 2
const unbounded = parseFloat("1e30") as i32?;   // empty
```

### Command-line arguments

`process.argv` is the process arguments as a `string[]`. A tyrus program *is* the executable, so index `0` is the program's own path and the user's arguments start at index `1`, the C and Rust convention.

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

### Process information

`process.pid` and `process.ppid` are the current process's own PID and its parent's PID, both `u32`. `process.cwd()` returns the current working directory as a `string`. `process.uptime()` returns how many milliseconds the process has been running, as a `u64`. `process.memoryUsage()` returns a `MemoryInfo` with the process's resident set size in bytes (`rss: u64`), tyrus compiles to native code and allocates through the libc allocator directly, so there is no separate managed heap to report the way Node does on V8. `process.cpuUsage()` returns a `CpuUsage` with cumulative user/system CPU time in microseconds since the process started (`user: u64`, `system: u64`), matching Node's real `process.cpuUsage()` rather than an instantaneous percentage; on non-Unix targets it returns `{ user: 0, system: 0 }`.

```typescript
const main = (): void => {
    console.log(`pid ${process.pid}, ppid ${process.ppid}`);
    console.log(`running from ${process.cwd()}`);
    console.log(`up for ${process.uptime()}ms`);

    const memory = process.memoryUsage();
    console.log(`rss ${memory.rss} bytes`);

    const cpu = process.cpuUsage();
    console.log(`cpu ${cpu.user}us user, ${cpu.system}us system`);
};
```

### Checking and testing

`tyrus check` runs the full semantic analysis, types, ownership and borrows, across every module without generating a binary, so it is the fastest way to validate a change. Any error is reported with a `rustc`-style code frame (`^^^^`), related information, and a concrete `help:` line for the common cases, and the command exits non-zero.

`tyrus run <path>` compiles and executes the specified source file as a standalone entry point. This is useful for quick experiments and examples with top-level statements; without a path, `tyrus run` continues to execute `src/main.tyr`.

Tests are files: any file named `*.test.tyr` is a test file, wherever it sits in the project. `__tests__/` is the conventional folder for them, but not a required one, so a test can also live next to the code it covers. `tyrus test` finds every test file, compiles each one into its own binary, runs it in its own process, and exits with status 1 when any test fails. For multi-file runs, a separator distinguishes each file result from the aggregate totals; nonzero passed, failed, skipped, and todo counts are bold green, red, yellow, and gray respectively. Only a test file may import `tyrus:test`; the import is rejected anywhere else (`E0434`), including in a helper module a test imports, so the runner it arms never reaches a production binary.

`describe`, `it` (alias `test`) and `expect` come from the `tyrus:test` module, together with the `beforeAll`, `afterAll`, `beforeEach` and `afterEach` hooks. `beforeEach`/`afterEach` also wrap every test of nested suites, and tests and nested suites run in the order they are written.

```typescript
// __tests__/clamp.test.tyr
import { describe, it, expect } from "tyrus:test";

const clamp = (value: i32, low: i32, high: i32): i32 => {
    if (value < low) {
        return low;
    }
    if (value > high) {
        return high;
    }
    return value;
};

describe("clamp", () => {
    it("lowers a value above the range", () => {
        expect(clamp(15, 0, 10)).toBe(10);
        expect(clamp(15, 0, 10)).not.toBe(15);
    });
});
```

The matchers are `toBe`, `toEqual` and `toStrictEqual` (scalar values, objects field by field, and arrays element by element, including arrays of objects and arrays of arrays), `toBeTruthy`, `toBeFalsy`, `toBeNull`, `toBeUndefined`, `toBeDefined`, `toBeGreaterThan`, `toBeGreaterThanOrEqual`, `toBeLessThan`, `toBeLessThanOrEqual`, `toBeCloseTo` (within `0.005`), `toHaveLength` (strings and arrays), `toContain` (a substring of a string, or an element of an array), `toMatch` (substring of a string) and `toThrow()`/`toThrow(message)`, which calls a function that declares `throws` and takes no arguments; `.not` inverts any of them. The value given to `expect` is evaluated exactly once, and a failure names the compared values: `expected 15 to be 10`. `.rejects` before `toThrow` settles a promise and asserts that it failed, as in `expect(load()).rejects.toThrow("not found")`, and `.resolves` settles one and hands the matcher that follows the value it resolved to, as in `expect(load()).resolves.toBe(42)`, so every matcher works after it and no `await` is needed. A promise that failed fails a `.resolves` assertion, naming what it rejected with. The two are exclusive of each other, and `toThrow` belongs to `.rejects`.

`test.skip` and `describe.skip` keep a test or suite listed without running it (its body still compiles), `test.only` and `describe.only` focus a file so only focused tests run (`.skip` wins over `.only`), `test.todo(name)` lists a test not written yet, and `test.each(name, cases, callback)` registers one test per case (named `name [0]`, `name [1]`, …, with the cases written inline); `it` accepts the same modifiers, and aliased imports work too. Test and hook callbacks can be `async`: each one is awaited before the next runs, and a failed assertion after an `await` fails its test.

`tyrus test --filter <text>` keeps only tests whose `suite > name` path contains `<text>` (suites left empty do not run their hooks), `--bail` stops at the first failure (the running suite's `afterAll` still runs), `--ci` turns color off, implies `--bail` and refuses a file that focuses tests with `.only`, `--color auto|always|never` controls color (`auto` follows the terminal and `NO_COLOR`), `--jobs <n>` compiles and runs that many test files at once (default: processors; `--sequential` is `--jobs 1`). `tyrus test <path>` runs a single test file, or every test file under a directory.

The built-in `assert(condition, message?)`, `assertEqual(a, b)` (for scalar values) and `assertThrows(fn)` are part of the language and work anywhere. Outside a runnable `it`/`test` callback, they throw on failure. Inside one, every failed built-in assertion is collected, execution continues, and the test is reported once with the number of assertion failures and a file, line, and column link for each failure in compatible terminals. `assertThrows(fn)` fails when `fn` returns without throwing, and `assertThrows(fn, expectedMessage)` also compares the thrown `string`. `fn` must declare what it throws and take no arguments: a function without a `throws` clause is rejected at compile time (`E0277`), since there would be no type to catch and the assertion would pass for a function that can never throw. A message can only be compared when the value thrown is a `string`. Internally the assertion lowers to an ordinary `try`/`catch`, so it uses the same error path as the rest of the language rather than a second mechanism.

```typescript
// __tests__/assertions.test.tyr
import { it } from "tyrus:test";

const double = (n: i32): i32 => n * 2;

const alwaysRejects = (): void throws string => {
    throw "insufficient funds";
};

it("doubles", () => {
    assert(double(0) === 0, "doubling zero stays zero");
    assertEqual(double(21), 42);
});

it("throws", () => {
    assertThrows(alwaysRejects);
    assertThrows(alwaysRejects, "insufficient funds");
});
```

```
$ tyrus test
Running 3 tests...

clamp
  ✓ lowers a value above the range
✓ doubles
✓ throws

3 passed, 0 failed (0.01s)
```

### Tuples

Tuples use TypeScript-style `[T, U]` type syntax or the equivalent generic `Tuple<T, U>` spelling, with fixed-length array literal syntax. They compile to native LLVM structs (`{ T, U, … }`) and support heterogeneous elements, constant index access, destructuring, nesting, and use as function parameters and return types:

```typescript
const point: [f64, f64] = [3.0, 4.0];
const x: f64 = point[0];
const y: f64 = point[1];

const [left, right] = point;

const pair: [i32, string] = [1, "one"];
const namedPair: Tuple<i32, string> = [1, "one"];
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
- A Copy tuple is passed to a function by value (copied), so no borrow is needed. A tuple can still be borrowed with `&` and indexed through the   reference (auto-deref, like Rust), useful to avoid moving a non-Copy tuple.

```typescript
let pair: [i32, string] = [1, "a"];
pair[0] = 5;     // ok: `let` allows in-place element writes
pair[1] = "b";

const sum = (p: [i32, i32]): i32 => p[0] + p[1];
const coords: [i32, i32] = [3, 4];
console.log(sum(coords)); // 7, passed by value (Copy)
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

tyrus recognizes `async` functions, `await` expressions, and the native `Promise<T>` type. An `async` function must declare or infer a `Promise<T>` return type, `return value` inside that function is checked against the payload `T`, and `await expr` is only valid inside an async function when `expr` has type `Promise<T>`. `Promise` is reserved for the native async result type: importing, aliasing, or redeclaring it in user code is rejected with `E3049`.

```tyrus
async function load(): Promise<void> {
    console.log("loaded");
}

async function main(): Promise<void> {
    await load();
    console.log("done");
    try {
        const failure: Error = { message: "async failure", code: "ERR_ASYNC_FAILURE" };
        await Promise.reject(failure);
    } catch (error: Error) {
        console.log(error.message);
    } finally {
        console.log("cleanup");
    }
}
```

An async function may return either its payload or a native `Promise` for that payload. Direct Promise returns are adopted without an additional suspension while preserving fulfillment, rejection, cancellation, and payload ownership; `no-unnecessary-await` reports and safely fixes redundant `return await expr`. Rejections use the native `Error` type with a readonly `message`; arbitrary rejection values are rejected. `AggregateError` adds a stable message and an ordered readonly `errors: Error[]` list. The LSP provides native hover, completion, signature metadata, diagnostics, and deterministic Quick Fixes from the same semantic analysis used by the compiler.

The native state machine supports suspensions in expressions and through recursively nested blocks, conditions, branches, loops, switches, and `try`/`catch`/`finally`. Multiple sibling paths preserve their common CFG prefix without recreating active loops. When both sides of an `if` suspend, each side has an independent continuation chain, so suspension counts, payload types, discarded values, assignments, and branch-local bindings may differ while the condition is evaluated exactly once. Rejections route to the nearest active `catch`; synchronous or suspending `catch` and `finally` bodies may resume repeatedly before control converges.

Async frames persist every live supported local, parameter, capture, pending dependency, error, and abrupt completion across suspension. Copy values use direct frame slots; strings, arrays, optionals, and recursively supported objects use generated type-specific clone/drop glue and initialization flags. Rebinding evaluates and clones the replacement before releasing the old value, and frame destruction or cancellation drops every initialized owned value exactly once. Any type that lacks a native owned representation or recursive clone/drop glue is rejected semantically before code generation by the applicable stable diagnostic. A Promise cannot be discarded as a bare expression: `E3005` requires callers to await it, return it, or keep it for an explicit later await.

A `switch` in an async function may await its subject, arbitrarily composed case expressions with one or more suspensions, and multiple direct suspensions across its cases and `default`. Case expressions preserve left-to-right evaluation and short-circuiting, run sequentially, and stop after the first match; the subject is consumed once before dispatch, unselected cases bypass their suspensions, and each resumption preserves case-local bindings, fallthrough, `break`, rejection, and supported payload ownership. A clause may contain a suspending `if` or a suspending `while`, `do...while`, `for`, or `for...of`, whose binding is a view of the array element of any type, as in a synchronous loop; loop state survives every suspension and `break`/`continue` retain their normal targets. One suspending `switch` may also appear directly inside those control-flow forms or a `try` whose handlers are synchronous.

Synchronous Tyrus functions that return a supported owned value use a caller-owned return ABI. Strings, Copy arrays, string arrays, and recursively supported objects returned this way may be stored in async frames, reassigned from another owned return where the local form permits it, and destroyed exactly once.

When the `try` itself suspends, `catch` and `finally` may contain repeated direct `await` statements, awaited bindings, and awaited assignments. A `catch` may also suspend after a synchronous `try` throws. A single `if` may suspend in either or both branches; when both suspend, the branches may contain different numbers of direct awaits with independent payload types, assignments, discarded values, and branch-local bindings. Inside a `try`, rejected dependencies route to the local `catch`; both `catch` and `finally` may suspend before all paths converge. An asynchronous `finally` runs exactly once; successful cleanup preserves a pending rejection, and a rejection from `finally` replaces the pending rejection.

Suspensions may cross arbitrarily nested blocks, `if` branches, and loops. The native state machine preserves common enclosing loop instances and lexical scopes between sibling suspension paths, including nested `if` statements whose two branches suspend, so `break`, `continue`, branch-local bindings, and surrounding statements retain their normal behavior.

A suspending `finally` persists its pending completion explicitly in the async frame. Normal flow, rejection, `return`, `break`, `continue`, and `throw` resume only after every cleanup suspension finishes; a completion produced by `finally` overrides the pending completion, and rejection from an awaited cleanup operation takes precedence. The cleanup body runs exactly once.

Loop conditions may place a short-circuiting guard before a nested suspension, as in `while (active && await next(index) < limit)`. The guard is evaluated before creating the dependency on every iteration; when false, the loop exits without calling or awaiting that dependency. The awaited payload must currently be Copy.

Owned async payloads currently include strings, Copy arrays, string arrays, and objects recursively composed of Copy, string, string-array, or other supported object fields. Fulfillment clones deeply when ownership is not transferred, `return await` transfers once, and generated type-specific destructors release nested object payloads. Async object parameters use the same recursive clone/drop rules.

The borrow checker treats `await` as a suspension point. Stored references and reference parameters that are still live across `await` are rejected with `async-borrow-across-await`; owned values and `Copy` values may cross a supported suspension point.

Promise operations can settle across threads, and supported `await` expressions suspend without busy-wait until the awaited operation completes. Payload ownership transfers once, and supported owned payloads receive deep cleanup when discarded without consumption. Aggregate runtime operations preserve input order, retain losing inputs until settlement, enforce checked allocation limits, and select the first observed settlement for races. Continuation callbacks are scheduled instead of running inline, and returned Promises are flattened.

The executable v0.1.0 Promise library includes `Promise.resolve`, `Promise.reject`, `Promise.all`, `Promise.race`, `Promise.allSettled`, `Promise.any`, `Promise.withResolvers`, `then`, `catch`, and `finally`. Method calls accept explicit generic arguments when inference is unavailable, including `Promise.reject<T>(error)` and `Promise.withResolvers<T>()`. Only native `Promise<T>` values are awaitable, rejections use `Error` or `AggregateError`, and tyrus does not claim JavaScript microtask ordering. Top-level `await` and Node.js interoperability remain outside v0.1.0.

The native `tyrus:task` module provides synchronous `sleep(ms: u64): void`, non-blocking `sleepAsync(ms: u64): Promise<void>`, cooperative `cancel<T>(promise: Promise<T>, reason: string, graceMillis?: u64): boolean`, and `spawn<T>(task: () => Promise<T>): JoinHandle<T>`. `sleep(ms)` blocks the current thread; `await sleepAsync(ms)` suspends only the current async function without blocking an executor thread. Cancelling asks the work to stop and it unwinds: its `finally` blocks run, so what it holds across an `await` is released, and the statements after the block do not run. A `catch` does not see the cancellation, because a `catch` is written for the failures a program expects from its own work, and handling "you were told to stop" as one of them means a handler that logs and carries on, or retries, starts fresh work on a task that is already ending. Being cancelled and awaiting something cancelled are different things, and only the first skips the `catch`: a task awaiting a Promise someone else cancelled has been told nothing, and its `catch` is the only place it can learn what happened. The Promise settles once the work has finished unwinding rather than when the request is made, so a caller that stops a worker and then reuses its port, its file or its connection is not racing the release, and it carries the reason the caller passed whatever the task reached on the way out. Cancellation reaches work the runtime is doing on the task's behalf: a task waiting on a request has that request stopped and the connection closed. `graceMillis` bounds how long the cleanup may take, after which the work is cut and the Promise carries `cancellation cleanup exceeded its deadline` instead; omitting it means the cleanup is never cut, because cleanup still making progress is not something to interrupt on a guess. Cancellation is cooperative, taking effect at a suspension point rather than in the middle of a statement, so a task in a long computation reaches none and is never interrupted; `isCancelled(): boolean`, usable only inside an `async` function, is what such a loop uses to stop itself, and a value it returns afterwards does not become the Promise's value. `spawn` runs an `async` task concurrently with its caller and returns a `JoinHandle<T>`; `JoinHandle<T>.join(): Promise<T>` resolves to the task's result, and `JoinHandle<T>.abort(): void` cooperatively cancels it through the same mechanism as `cancel`. `.join()` consumes the handle, mirroring Rust's own `JoinHandle::join(self)`, so joining the same handle twice, or calling `.abort()` after `.join()`, is rejected at compile time (`E3033`); `.abort()` itself does not consume the handle, so it may be called any number of times before `.join()`. A thrown error inside a spawned task rejects the `Promise<T>` `join()` returns, exactly like any other async function. `await spawn(...)` directly and `await spawn(...).join()` chained in one expression are both rejected at compile time (`E3031`), they defeat the purpose of running the task in the background, and a discarded `JoinHandle<T>` is rejected the same way an unused `Promise<T>` is. `JoinHandle<T>` is exported by `tyrus:task`: a binding whose type is only inferred needs no import, but naming it in an annotation requires `import { JoinHandle } from "tyrus:task";`, and the compiler reports a missing one as `E0412` with a quick fix that adds it. `Promise<T>` is a native type that never needs an import.

`tyrus:task` also provides `channel<T>(capacity?: usize): [Sender<T>, Receiver<T>]` for moving typed values between concurrent tasks. `capacity` is optional, omit it for an unbounded channel, or pass a `usize` to bound how many values may be buffered. `Sender<T>.send(value: T): Promise<void>` waits for room and delivers `value`, rejecting with `channel is closed` once every `Receiver<T>` has been dropped; `Sender<T>.trySend(value: T): boolean` never waits, returning whether the value was accepted immediately. `Receiver<T>.recv(): Promise<T?>` waits for the next message, resolving to `None` once every `Sender<T>` has been dropped and nothing remains buffered; `Receiver<T>.tryRecv(): T?` never waits. `Receiver<T>.close(): void` is the channel's canonical close point, `send`/`trySend` start failing afterward, while `recv`/`tryRecv` still drain whatever was already buffered. Channel payloads are restricted to the same subset `Promise<T>` itself supports: `string`, arrays of `Copy` elements, and `Copy` scalars. A `Sender<T>`/`Receiver<T>` moved into a `spawn` task is consumed there like any other owned value, so capturing the same endpoint into two tasks is a compile-time move error. Like `JoinHandle<T>`, `Sender<T>`/`Receiver<T>` are exported by `tyrus:task` and need an import only when an annotation names them, as in `import { Sender, channel } from "tyrus:task";`.

`tyrus:task` composes multiple tasks with `joinAll<T>(handles: JoinHandle<T>[]): Promise<T[]>`, `race<T>(handles: JoinHandle<T>[]): Promise<T>`, and `timeout<T>(ms: u64, task: Promise<T>): Promise<T>`. `joinAll` resolves once every handle has, with the results in the same order as the input array, or rejects with the first rejection. `race` resolves or rejects with whichever handle settles first and cooperatively cancels every other handle through the same mechanism `cancel`/`JoinHandle<T>.abort()` use, cancelling an already-settled handle is a harmless no-op. `timeout` races `task` against a timer: if `task` settles first, `timeout` adopts its outcome; if the timer elapses first, `timeout` rejects and cooperatively cancels `task`. Every `JoinHandle<T>` passed to `joinAll`/`race` is consumed the same way `.join()` consumes one, so reusing a handle already passed to either is rejected at compile time (`E3033`).

`tyrus:task` also provides `Mutex<T>(value: T): Mutex<T>` for protecting exclusive access to a value shared between concurrently spawned tasks. `Mutex<T>.lock(): Promise<MutexGuard<T>>` waits for the lock and resolves with a guard; `Mutex<T>.tryLock(): MutexGuard<T>?` never waits, resolving immediately with the acquired guard or `None` if the lock is currently held elsewhere. `guard.value` reads and writes the protected value directly, in place, including compound assignment (`guard.value += 1`); the lock releases automatically once the guard goes out of scope, so there is no explicit unlock call. A `MutexGuard<T>` (or `MutexGuard<T>?` from `tryLock`) must not still be alive across an `await` (`E3034`). `Mutex<T>`'s payload is restricted to the same subset `channel<T>` accepts: `string`, `Copy` scalars, and arrays of `Copy` elements (`E3037` otherwise). Unlike `Sender<T>`/`Receiver<T>`/`JoinHandle<T>`, which are exported types that only `channel` and `spawn` produce, `Mutex` is both the ambient type name and its own importable constructor function; `MutexGuard<T>` is a native type that never needs an import.

`tyrus:task` also provides `RwLock<T>(value: T): RwLock<T>` for allowing multiple concurrent readers, or one exclusive writer, over a value shared between concurrently spawned tasks. `RwLock<T>.read(): Promise<RwReadGuard<T>>` waits for read access and resolves with a guard; any number of readers may hold the lock at the same time. `RwLock<T>.write(): Promise<RwWriteGuard<T>>` waits for exclusive write access. `RwLock<T>.tryRead(): RwReadGuard<T>?` and `RwLock<T>.tryWrite(): RwWriteGuard<T>?` never wait, resolving immediately with the acquired guard or `None` if the requested access is not currently available. `guard.value` reads the protected value directly, in place; on an `RwWriteGuard<T>` it also writes, including compound assignment, while on an `RwReadGuard<T>` it is read-only, assigning through it is a compile error. Either kind of guard releases its half of the lock automatically once it goes out of scope, and must not still be alive across an `await` (`E3034`). `RwLock<T>`'s payload is restricted to the same subset `Mutex<T>` accepts (`E3038` otherwise). Like `Mutex`, `RwLock` is both the ambient type name and its own importable constructor function; `RwReadGuard<T>`/`RwWriteGuard<T>` are native types that never need an import.

`tyrus:task` also provides `Semaphore(permits: usize): Semaphore` for limiting how many tasks may enter a region of code at the same time. Unlike `Mutex<T>`/`RwLock<T>`, it protects no value of its own, it only counts concurrent access, so it carries no type parameter. `Semaphore.acquire(): Promise<SemaphorePermit>` waits for a permit and resolves once one is available; `Semaphore.tryAcquire(): SemaphorePermit?` never waits, resolving immediately with the acquired permit or `None` if every permit is already held. The permit releases automatically once it goes out of scope. Unlike a `MutexGuard<T>`/`RwReadGuard<T>`/`RwWriteGuard<T>`, a `SemaphorePermit` is allowed to stay alive across an `await`, bounding concurrent I/O while holding a permit is the intended use, not a hazard the compiler rejects. Like `Mutex`/`RwLock`, `Semaphore` is both the ambient type name and its own importable constructor function; `SemaphorePermit` is a native type that never needs an import.

The native `tyrus:stream` module defines the importable capability types `ReadableStream<T>`, `WritableStream<T>`, `DuplexStream<TRead, TWrite>`, `TransformStream<TInput, TOutput>`, and `StreamError`. Reads, writes, piping, closing, finite capacity, byte-weighted backpressure, cancellation, and structured stream failures are implemented at the shared runtime boundary. Cancelling a pending `pipeTo()` operation fails both endpoints with `ERR_STREAM_CANCELLED` and discards buffered chunks. `readFileStream(path)` returns a bounded `ReadableStream<u8[]>`, `writeFileStream(path)` returns a bounded `WritableStream<u8[]>` whose close completion waits for the file buffer to flush, `tyrus:process.exec(command, args?)` returns `Result<ChildProcess, ProcessError>`, `ChildProcess.wait()` returns `Promise<Result<i32, ProcessError>>`, `ChildProcess.kill()` returns `Promise<Result<void, ProcessError>>`, and the child's `stdin`, `stdout`, and `stderr` use the same bounded byte streams after success, and `StreamBody` connects a bounded byte stream to server HTTP requests and responses. TCP and WebSocket both expose bounded `DuplexStream<u8[], u8[]>` adapters; WebSocket preserves one complete binary message per chunk. Binary content uses opaque `u8[]` chunks, so encoded video, encoded audio, and arbitrary files can share the same transport without introducing format-specific chunk types.

Every task runs on a shared asynchronous runtime that needs no setup. By default it uses one worker thread per logical CPU; `runtime.workerThreads` in `tyrus.json` sets a different number, and the `TYRUS_WORKER_THREADS` environment variable overrides that at startup, so a deployment can fit a program to the machine it landed on without rebuilding it. The configured value is baked into the binary, a count below `1` is a build error, and a count well above the detected number of logical CPUs is honoured but reported on stderr. A program's asynchronous lifetime is `main`'s: once `main` settles, the runtime stops and any task still pending is cancelled rather than awaited. `TYRUS_REPORT_PENDING_TASKS=1` asks the runtime to name how many were left pending on stderr; it is opt-in rather than a default warning because `race` and `timeout` cancel the tasks they did not pick, so a correct program can end with pending tasks by design.

A `Promise<T>` is consumed by `await` exactly as a `JoinHandle<T>` is by `.join()`: the runtime holds one reference and `await` takes it, so awaiting the same binding twice is rejected at compile time (`E3006`), bind the awaited value and read that instead. A loop in an `async` function whose condition is the literal `true` and whose body has no `await`, `break`, `return` or `throw` is warned about (`E3032`): it can neither end nor hand its worker thread back, so every other task sharing that thread waits behind it. A loop with a real condition is left alone. A literal capacity of `0` passed to `channel<T>` or `Semaphore` is rejected (`E3035`): neither can ever make progress, so the constant is caught where it was written rather than deadlocking at run time.

In the editor, signature help for a method on a `tyrus:task` value is resolved through the receiver's type rather than the method name, which is what lets `handle.join()` and `array.join(separator)` each show their own signature. `await spawn(...)` offers a Quick Fix that calls the task directly; the `await spawn(...).join()` form deliberately offers none, since what work belongs between the spawn and the join is the author's decision.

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

`export protect` narrows who may import a name. A protected name is visible in the folder that declares it and in every subfolder of that folder, never in the parent folder and never in a sibling folder:

```typescript
// src/auth/token.tyr
export protect const verify = (id: i32): i32 => id + 1;
export const open = (id: i32): i32 => id + 2;
```

`src/auth/login.tyr` and `src/auth/session/refresh.tyr` may both import `verify`; `src/http/handler.tyr` and `src/main.tyr` may not, and get `E3308` naming the symbol, the folder it is limited to, and the two ways out. The rule depends only on the declaring file, never on the depth of `src/`, so moving a whole folder preserves every relation inside it. A nested folder is a new, narrower boundary: a name protected in `src/auth/session/` is not visible in `src/auth/`, even through a barrel file in between.

A re-export carries the original scope unchanged, so neither `export *` nor `export { name } from` can widen it, and a namespace import omits the protected names instead of smuggling them out. `protect` is rejected on a default export (`E3309`) and on a re-export (`E3310`), since neither declares the name it publishes. Colocate tests that need a protected name inside the folder that owns it; there is no exemption for test files. The `export-protect-no-effect` lint rule warns when the modifier sits in the source root, where its folder already covers the whole project.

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

`export *` forwards named exports only, it never forwards the source's `default`, matching ECMAScript. Two exports publishing the same public name are a compile error rather than a silent last-one-wins.

`export default` accepts a named declaration (`export default function name() { ... }`), a reference to an existing binding (`export default name;`), or an anonymous function. It rejects other anonymous expressions such as `export default 42;`: an unnamed binding publishes a type importers cannot observe, so the compiler asks for a name first.

Imports are resolved recursively at compile time. Circular imports, duplicate names and imports of non-exported symbols are compilation errors. Native standard-library modules use the `tyrus:` prefix. External packages are not supported yet.

Projects can also declare static internal aliases in `tyrus.json` under `imports`:

```json
{
  "imports": {
    "#": "./src",
    "#config": "./src/config"
  }
}
```

```typescript
import { settings } from "#config/settings";
import { formatDate } from "#/utils/dates";
```

Each alias begins with `#` and names a local directory. `#` maps the source root, so `#/utils/dates` resolves inside `src`; `#config` maps `src/config`, so `#config/settings` resolves inside that directory. Longer alias prefixes win over shorter ones. Aliases expand once at compile time and do not resolve packages, URLs, or runtime values.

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

The catch clause names the type it binds. Without an annotation, `catch (error)` binds `Error`, the `{ message, code }` interface recoverable errors use, so `error.message` and `error.code` are available directly; a thrown `string` or any other type needs its type written, as in `catch (e: string)`. The compiler emits a type error (`E0308`) when the thrown type is not assignable to the catch type.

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

A thrown value carries its type, and a `catch` only takes a value of the type it names: a synchronous `throw` or a call that throws is handled by the innermost enclosing `catch` that names its type, and a `catch` that names another type is skipped after its `finally` runs. A rejected `await` follows the same rule: a `catch` that does not name the rejection runs its `finally` and passes it to the next enclosing `try` of the same function, and past the outermost one it fails the function, which then has to declare it with `throws`. A `finally` that awaits runs on that path too, for a rejected `await` and for a synchronous error alike. One case is refused instead (`E3299`): a synchronous error passed on through a `finally` that awaits in a `try` whose body does not await, since that `try` is lowered as a synchronous jump that cannot wait; catch the error in that `try`, or move the `await` out of its `finally`.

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

// loop (infinite until a break; a break with a value makes it an expression)
const found: i32 = loop {
    break 42;
};
console.log(found);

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

The operator is left-associative and binds looser than arithmetic, so `a + b |> f` is `(a + b) |> f`. In implicit mode, the right side must be callable; a non-callable target (e.g. `x |> 5`) is a `E3290` error. In topic mode, `%` is only valid on the right side of a pipe, and nested pipeline topics do not leak into the outer pipe. The type checker verifies the piped value at the effective argument position and the whole expression takes the right side's return type. The formatter preserves `|>` verbatim and prints chains with more than one pipe line-by-line.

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

Pattern matching destructures and matches values using `pattern =>` arms. A single returned expression may use the compact `pattern => expression;` form, whose semicolon is required; block arms remain valid with an optional trailing semicolon. Combined with union types, it mirrors the expressiveness of Rust enums:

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
- `<literal> =>`, matches a specific literal value (integers, floats, strings, booleans)
- `_ =>`, wildcard, matches any value (acts as default)
- `<name> =>`, captures the value in a new binding
- `<pattern> if (<cond>) =>`, guarded arm (both pattern and guard must match)
- `({ key: "literal", key2 }) =>`, object destructure with literal field matching and bindings
- `[a, b, ...rest] =>`, parsed, but currently rejected with a semantic diagnostic until array-pattern codegen is implemented
- `a..b =>` / `a..=b =>` / `..b =>` / `a.. =>`, range pattern over a numeric or `char` subject; `a..b` excludes `b`, `a..=b` includes it, and either bound may be omitted for an open range

The compiler narrows the matched variant and exposes only the fields present in that variant as typed bindings in the arm body and guard. For union subjects, `match` must cover every variant unless it has a wildcard or default arm. Arms that cannot be reached are reported as warnings.

A range pattern's bounds must be assignable to the subject's own type, and an empty or inverted range (`10..5`) is a warning, not an error, it simply never matches:

```typescript
const letterGrade = (score: i32): string => {
    match (score) {
        90..=100 => "A";
        80..=89 => "B";
        _ => "F";
    }
};

console.log(letterGrade(95)); // "A"
console.log(letterGrade(150)); // "F"
```

### Type Assertions (`as`)

Type assertions use the `as` keyword to explicitly tell the compiler that a value should be treated as a different type. This is a compile-time-only construct, no runtime check is performed in release builds, though debug builds may validate the conversion.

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
const whole: i32 = 3.99 as f64 as i32; // 3, truncates toward zero

const lost: u32 = u64.MAX as u32;      // aborts: the value does not fit
const negative: u32 = (-1) as u32;     // aborts: a u32 has no negatives
```

Use `as T?` when a value that does not fit is an expected case: it yields absence instead of aborting, so the program recovers with `??`, `?.` or narrowing.

```typescript
const maybe: u32? = u64.MAX as u32?;   // empty, no abort
console.log(maybe ?? 0);
```

**Every profile emits these checks.** Signed arithmetic overflow and narrowing conversions are verified in release exactly as in debug, so a debug run predicts what the shipped binary does. Skipping them in release used to make `i32.MAX + 1` abort under test and silently produce `i32.MIN` in production; that difference is gone. Unsigned *arithmetic* still wraps by definition (`u8` `255 + 1` is `0`), that is modular arithmetic on the type, not a lost conversion.

Non-primitive assertions (object types, arrays) pass through as identity. This is equivalent to TypeScript's `value as Type` syntax.

### `typeof` Operator

The `typeof` operator returns a string describing the tyrus type of a value: the type's own name, not a JavaScript category. Numeric types stay distinct (`i32`, `u64`, `f128`) instead of collapsing to `"number"`, an array reports its element type (`i32[]`), an interface reports its name, and an optional keeps its `?`. Only two shapes answer with a category, because they have no name to give: an anonymous object type (`"object"`) and a function (`"function"`):

```typescript
const t1: string = typeof 42;       // "i32"
const t2: string = typeof "hello";  // "string"
const t3: string = typeof true;     // "boolean"
const t4: string = typeof [1, 2];   // "i32[]"
const t5: string = typeof 12.50d;   // "decimal"
```

**Type query**, captures the compile-time type of an expression in a type alias:

```typescript
type T = typeof 42;
const x: T = 100;   // T is i32
```

**Narrowing**, `typeof` comparisons in `if` conditions narrow the flow type of the variable:

```typescript
const value: string | i32 = 42;
if (typeof value === "i32") {
    console.log(typeof value);  // typeof narrows to "i32" here
}
```

At runtime, `typeof` on a union reads the union tag and returns the native type name of the active variant.

**`unknown` values** are narrowed the same way. An `unknown` holds a `string`, `boolean`, `char`, numeric or `decimal` value tagged with its category, so a `typeof` check proves its type and the branch reads it as that type. The comparison works in either order, the `else` branch of `!==` is narrowed too, and outside the proven branch the value stays `unknown`:

```typescript
const payload: unknown = "Tyrus";

if (typeof payload === "string") {
    console.log(payload.length); // 5
}
```

`"object"` and `"function"` prove no single type, so they leave an `unknown` unnarrowed. Comparing `typeof` with a name it never produces (`"number"`, `"String"`) is `E0795`, with a quick fix when one category is clearly meant, and storing an array, object, interface, optional or function in `unknown` is `E0794`.

### `is` / `not is` Operators

The `is` operator checks whether a runtime value matches a specific type within a union, returning `boolean`. It is the primary mechanism for type narrowing on union types:

```typescript
function process(value: string | number): void {
    if (value is string) {
        console.log(value.length); // string length
    } else {
        console.log(value + 1); // number
    }
}
```

Inside the `true` branch, the compiler narrows `value` to `string`. Outside, it remains `string | number`.

`not is` is the negated form:

```typescript
function handle(value: string | number): void {
    if (value not is string) {
        console.log(value + 1); // number
    } else {
        console.log(value.length); // string
    }
}
```

`is`/`not is` also work in `while` conditions and boolean assignments. The check runs at runtime by comparing the union's type tag against the target type.

A caught error keeps the type it was thrown as, so `is` also tells errors apart: in `catch (error)`, `error is FsError` is `true` when the value thrown was an `FsError` (a native error raised through `throws`, or an interface that extends `Error`), and inside that branch `error` has every field of the subtype. A `catch (error: A | B)` narrows to the variant the same way. Narrowing a caught `Error` works in synchronous and `async` functions alike, including for an error that arrives as a rejected `await`, whose code names the module error it came from, and in a `catch (error)` that awaits before checking; a `Result` error remains a value until the program matches or throws it, and only an `Error` that did not come from a `catch` cannot tell its subtype (`E3297`), so catch the union of the error types there. A handler that checks for the errors it knows ends with `throw error;` for the rest: the value goes on with its subtype, so the next `catch` still tells it apart, and an error type added later is passed on instead of silenced.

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
| Pattern match | ❌ (no native syntax) | `match (expr) { pattern => expression; }` | Exhaustive checking and destructuring without `if`/`switch` boilerplate |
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
