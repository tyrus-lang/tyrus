# rsts-lint Configuration

The linter reads `rsts-lint.json` from the project root. The file is a flat
JSON object mapping rule names to severities. There is no `extends`, no
`presets`, and no `rules` key. Rules omitted from the file use their built-in
default severity.

## Commands

Run the linter for the current project:

```sh
rsts lint
```

By default, the command lints every `.rsts` file under `src`. It reads
`rsts-lint.json` from the project root when the file exists; otherwise it uses
the built-in default severities.

Create or update `rsts-lint.json` without changing existing rule severities:

```sh
rsts lint --init
```

If the file does not exist, this writes the default lint configuration. If the
file already exists, it adds any missing implemented rules and keeps the
severities already configured by the project.

Create or reset `rsts-lint.json` to the default severities:

```sh
rsts lint --default
```

This overwrites `rsts-lint.json` with the built-in defaults for implemented
rules. Use it when the project should discard its current lint severity
overrides.

Severities:

| Value   | Meaning                                      |
|---------|----------------------------------------------|
| `off`   | Rule disabled                                |
| `info`  | Informative diagnostic, non-blocking         |
| `warn`  | Warning, does not break CI by default        |
| `error` | Error, causes the command to exit with code 1 |

Example:

```json
{
  "no-unused-vars": "warn",
  "no-unused-imports": "warn",
  "prefer-const": "warn",
  "no-unreachable-code": "error",
  "no-empty-block": "warn",
  "no-force-unwrap": "warn",
  "no-null-literal": "error",
  "exhaustive-match": "error",
  "no-duplicate-case": "error",
  "no-shadow": "warn"
}
```

---

- [`exhaustive-match`](#exhaustive-match)
- [`no-duplicate-case`](#no-duplicate-case)
- [`no-duplicate-imports`](#no-duplicate-imports)
- [`no-empty-block`](#no-empty-block)
- [`no-empty-catch`](#no-empty-catch)
- [`no-floating-enum`](#no-floating-enum)
- [`no-force-unwrap`](#no-force-unwrap)
- [`no-heterogeneous-enum`](#no-heterogeneous-enum)
- [`no-implicit-enum-primitive-cast`](#no-implicit-enum-primitive-cast)
- [`no-implicit-heavy-move`](#no-implicit-heavy-move)
- [`no-null-literal`](#no-null-literal)
- [`no-shadow`](#no-shadow)
- [`no-string-concat-in-loop`](#no-string-concat-in-loop)
- [`no-uninitialized-variable`](#no-uninitialized-variable)
- [`no-unnecessary-allocation`](#no-unnecessary-allocation)
- [`no-unnecessary-clone`](#no-unnecessary-clone)
- [`no-unreachable-code`](#no-unreachable-code)
- [`no-unsafe-finally`](#no-unsafe-finally)
- [`no-useless-null-check`](#no-useless-null-check)
- [`no-unused-functions`](#no-unused-functions)
- [`no-unused-imports`](#no-unused-imports)
- [`no-unused-vars`](#no-unused-vars)
- [`prefer-borrow`](#prefer-borrow)
- [`prefer-const`](#prefer-const)
- [`prefer-nullish-coalescing`](#prefer-nullish-coalescing)
- [`use-caught-error`](#use-caught-error)
- [`validator-decorations-failed`](#validator-decorations-failed)
- [`validator-decorations-redundant`](#validator-decorations-redundant)

---

## `exhaustive-match`

Requires `match` over a closed type (enum, union, literal union, boolean) to cover
every case. Enforced by the compiler (E0004).

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | correctness   | no      |

**Bad** (missing `Error` case):

```rsts
enum Status { Success, Error }

match (status) {
    when (Status.Success) => {}
}
```

**Good**:

```rsts
match (status) {
    when (Status.Success) => {}
    when (Status.Error) => {}
}
```

---

## `no-duplicate-case`

Detects duplicate cases in `switch` or `match`.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | correctness   | no      |

**Bad**:

```rsts
match (status) {
    when (Status.Success) => {}
    when (Status.Success) => {}
}
```

---

## `no-duplicate-imports`

Detects multiple import statements from the same module.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | correctness   | no      |

**Bad**:

```rsts
import { User } from "./user";
import { Role } from "./user";
```

**Good**:

```rsts
import { Role, User } from "./user";
```

---

## `no-empty-block`

Detects empty blocks without an explanatory comment.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | style         | no      |

**Bad**:

```rsts
if (ok) {
}
```

**Allowed**:

```rsts
if (ok) {
    // intentionally empty
}
```

---

## `no-empty-catch`

Detects an empty `catch` block without an explanatory comment.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | safety        | no      |

**Bad**:

```rsts
try {
    readFileSync("config.json");
} catch (error) {
}
```

**Allowed**:

```rsts
try {
    readFileSync("config.json");
} catch (error) {
    // intentionally ignored
}
```

---

## `no-floating-enum`

Forbids `f64`/`f128` values in an enum. Enforced by the compiler (E0701).

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | correctness   | no      |

**Bad**:

```rsts
enum Ratio {
    Half = 0.5,
}
```

---

## `no-force-unwrap`

Warns about forced unwrap (`expr!`) on optional values.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | safety        | no      |

**Bad**:

```rsts
const name: string? = getName();
console.log(name!);
```

**Better**:

```rsts
const name: string? = getName();
console.log(name ?? "anonymous");
```

---

## `no-heterogeneous-enum`

Forbids mixing value types within a primitive enum. Enforced by the compiler
(E0702).

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | correctness   | no      |

**Bad**:

```rsts
enum Mixed {
    Ok = 200,
    Error = "error",
}
```

---

## `no-implicit-enum-primitive-cast`

Forbids implicit conversion of an enum to its underlying primitive. Enforced by
the compiler (E0308).

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | safety        | no      |

**Bad**:

```rsts
const code: i32 = HttpStatus.Ok;
```

**Good**:

```rsts
const code: i32 = HttpStatus.Ok as i32;
```

---

## `no-implicit-heavy-move`

Warns when a large or non-Copy value is moved in a potentially surprising way.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | performance   | no      |

---

## `no-null-literal`

Forbids the `null` keyword. Nullable values use `T?`; absence is produced by
optional fields, optional parameters, and external boundaries.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | correctness   | no      |

**Bad**:

```rsts
const message = null;
```

**Good**:

```rsts
interface Message {
    text?: string;
}

const message: Message = {};
const text: string = message.text ?? "default";
```

---

## `no-shadow`

Detects a binding that shadows another binding from an enclosing scope.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | style         | no      |

**Bad**:

```rsts
const name: string = "Ada";

if (ok) {
    const name: string = "Grace";
}
```

**Good**:

```rsts
const name: string = "Ada";

if (ok) {
    const inner: string = "Grace";
}
```

---

## `no-string-concat-in-loop`

Detects repeated string concatenation inside a loop.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | performance   | no      |

**Bad**:

```rsts
let output: string = "";
for (let i: i32 = 0; i < items.length; i++) {
    output += items[i];
}
```

**Better**: use an array buffer and join when available.

---

## `no-uninitialized-variable`

Surfaces the compiler's definite-assignment diagnostics for deferred `let x: T;`
declarations: a variable used before it is assigned (`E0381`) or declared and
never assigned (`E0382`). The same diagnostics appear in the editor and, for
`E0381`, fail `rsts build`.

| Default | Category    | Autofix |
|---------|-------------|---------|
| `warn`  | correctness | no      |

**Bad**:

```rsts
let message: string;
console.log(message);   // used before being assigned

let other: string;      // declared but never assigned
```

**Good**:

```rsts
let message: string;
message = loadMessage();
console.log(message);
```

---

## `no-unnecessary-allocation`

Detects clearly unnecessary allocations.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `info`  | performance   | no      |

**Bad**:

```rsts
const copy: string = name.slice(0);
```

---

## `no-unnecessary-clone`

Detects a clone where the value could be borrowed instead.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | performance   | no      |

**Bad**:

```rsts
print(user.clone());
```

**Better**: pass `&user` if `print` only needs to read it.

---

## `no-unreachable-code`

Detects code that can never execute because it follows `return`, `break`,
`continue`, or `throw`.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | correctness   | no      |

**Bad**:

```rsts
return;
console.log("never");
```

---

## `no-unsafe-finally`

Detects `return`, `throw`, `break`, or `continue` inside a `finally` block,
which can override the try/catch result.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | safety        | no      |

**Bad**:

```rsts
try {
    return readConfig();
} finally {
    return defaultConfig();
}
```

---

## `no-useless-null-check`

Detects a null check on a value that can never be null. This rule is kept for
legacy configurations; new code is blocked earlier by `no-null-literal`.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | correctness   | no      |

---

## `no-unused-functions`

Detects non-exported functions that are never called. Exported functions are
treated as public API.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | correctness   | no      |

---

## `no-unused-imports`

Detects imported names that are never used.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | correctness   | yes     |

---

## `no-unused-vars`

Detects declared variables that are never used. Prefix a name with `_` to mark
it intentionally unused.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | correctness   | no      |

**Bad**:

```rsts
const name: string = "Ada";
```

**Help**: remove the declaration or prefix it with `_name`.

---

## `prefer-borrow`

Suggests passing a reference when a function does not need ownership.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `info`  | performance   | no      |

**Bad**:

```rsts
process(user);
```

**Better**: pass `&user` if `process` only needs to read the value.

---

## `prefer-const`

Suggests `const` when a `let` binding is never reassigned.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | style         | yes     |

**Bad**:

```rsts
let name: string = "Ada";
console.log(name);
```

**Good**:

```rsts
const name: string = "Ada";
console.log(name);
```

---

## `prefer-nullish-coalescing`

Suggests `??` instead of a ternary that falls back on null. This rule is kept
for legacy configurations; new code is blocked earlier by `no-null-literal`.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `info`  | style         | no      |

**Good**:

```rsts
const value: string = name ?? "default";
```

---

## `use-caught-error`

Detects a caught error that is never used. Rename it to `_error` to mark it
intentionally ignored.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | safety        | no      |

**Bad**:

```rsts
try {
    readFileSync("config.json");
} catch (error) {
    console.error("failed");
}
```

**Good**:

```rsts
try {
    readFileSync("config.json");
} catch (_error) {
    console.error("failed");
}
```

## `validator-decorations-failed`

Surfaces compile-time Validator Decoration failures for literal values.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `error` | correctness   | no      |

**Bad**:

```rsts
const divide = (a: i32, @notEqual(0) b: i32): i32 => {
    return a / b;
};

console.log(divide(12, 0));
```

**Good**:

```rsts
const divide = (a: i32, @notEqual(0) b: i32): i32 => {
    return a / b;
};

console.log(divide(12, 3));
```

## `validator-decorations-redundant`

Surfaces redundant Validator Decorations, such as repeated or looser bounds.

| Default | Category      | Autofix |
|---------|---------------|---------|
| `warn`  | style         | no      |

**Bad**:

```rsts
interface ProductFilter {
    @min(1)
    @min(5)
    pageSize: i32;
}
```

**Good**:

```rsts
interface ProductFilter {
    @min(5)
    pageSize: i32;
}
```
