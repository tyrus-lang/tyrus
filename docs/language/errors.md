---
title: Errors and Diagnostics
description: Compiler, linter, runtime, and editor diagnostics with examples.
---

# Errors and Diagnostics

tyrus diagnostics use stable codes, precise source ranges, related labels, and actionable help when a concrete fix exists. The same compiler analysis feeds the CLI and the Language Server.

::: tip Read the range first
Diagnostics should point to the token, expression, declaration, or initializer that caused the problem. When the editor shows a squiggle, start at that highlighted range.
:::

## Compiler Errors

Type errors stop compilation before LLVM code generation.

```tyrus
const maxUsers: u32 = "100"; // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:1:19
   |
 1 | const maxUsers: u32 = "100";
   |                       ^^^^^ expected `u32`, found `string`
   |
help: convert the value before assigning it to `maxUsers`
```

## Borrow and Move Errors

Non-Copy values move by default. After a move, the previous binding is invalid.

```tyrus
const name: string = "Ada";
const moved: string = name;
console.log(name); // [!code error]
```

```text
error[E0382]: use of moved value
  --> src/main.tyr:3:15
   |
 2 | const name: string = "Ada";
   |         ---- move occurs because `name` has type `string`
 3 | const moved: string = name;
   |                       ---- value moved here
 4 | console.log(name);
   |               ^^^^ value used here after move
   |
help: clone the value if you need to use it again
```

::: warning Ownership is enforced before runtime
Move and borrow errors are compile-time failures. The generated binary never needs a garbage collector to recover from these mistakes.
:::

## Linter Warnings

Lint warnings report code that is valid but risky, noisy, or inconsistent with project architecture.

```tyrus
let retries: u32 = 3; // [!code warning]
console.log(retries); // 3
```

```text
warning[prefer-const]: `retries` is never reassigned
  --> src/main.tyr:1:1
   |
 1 | let retries: u32 = 3;
   | ^^^
   |
help: use `const` for `retries`
```

When the fix is deterministic, the Language Server exposes the same edit as a Quick Fix.

## Runtime Failures

Generated programs write runtime failures to stderr and exit with a non-zero status. Normal `console.log` output stays on stdout.

```tyrus
const divisor: i32 = 0;
const value: i32 = 10 / divisor; // [!code error]
```

```text
runtime error: division by zero
```

Runtime failures include safety checks inserted by the compiler, such as overflow, division by zero, invalid narrowing, forced optional unwrap, and validation failures.

## Validation Failures

Validator decorations can fail at compile time for literals and at runtime for dynamic values.

```tyrus
interface UserInput {
    @minLength(3)
    name: string;
}

const input: UserInput = { name: "Al" }; // [!code error]
```

```text
error[E0001]: validation failed for `name`
  --> src/main.tyr:6:33
   |
 2 |     @minLength(3)
   |               - minimum length is 3
 3 |     name: string;
   |           ------ field declared here
 6 | const input: UserInput = { name: "Al" };
   |                                 ^^^^^^ value `"Al"` has length 2, expected at least 3
   |
help: provide a value with at least 3 characters
```

::: danger Validation aborts use stderr
Runtime validation failures call the runtime validation panic helper, print the validation diagnostic to stderr, and stop the process with a non-zero exit status.
:::

## Editor Diagnostics

VS Code, Neovim, Zed, and IntelliJ/WebStorm integrations should all receive diagnostics from `tyrus lsp`. Editor-specific clients should not reimplement type rules.
