---
title: Validator Decorations
description: Native validation annotations for interfaces, object types, function parameters, HTTP boundaries, and runtime checks.
---

# Validator Decorations

Validator Decorations are native validation annotations for rsts. They can be attached to interface fields, object type fields and function parameters. The compiler checks that each validator exists, targets a compatible type and receives literal arguments of the expected kind.

## Example

```rsts
interface UserInput {
    @minLength(3)
    name: string;

    @email("invalid e-mail")
    primaryEmail: string;

    @min(18)
    age: i32;
}

const divide = (a: f64, @notEqual(0, "division by zero is not allowed") b: f64): f64 => a / b;
```

Compile-time validation runs when the compiler sees a literal value. Runtime validation is emitted for dynamic values in decorated parameters, object literals and object updates.

## Error Messages

Every validator has a default error message. You can override it by passing your own string literal message as the last argument accepted by that validator.

```rsts
interface SignupInput {
    @minLength(3)
    username: string;

    @minLength(8, "password must have at least 8 characters")
    password: string;

    @email("use a valid company e-mail")
    email: string;
}
```

The same rule works on decorated function parameters.

```rsts
const divide = (value: f64, @notEqual(0, "division by zero is not allowed") divisor: f64): f64 => {
    return value / divisor;
};
```

::: tip Prefer user-facing custom messages at boundaries
Default messages are useful during development. Custom messages are better for API boundaries, CLI prompts, and validation failures that may be shown to users.
:::

## Validator Families

| Family | Examples |
| --- | --- |
| Numeric | `@min`, `@max`, `@range`, `@positive`, `@negative`, `@nonNegative`, `@nonPositive`, `@multipleOf`, `@powerOfTwo`, `@integer`, `@safeInteger`, `@port`, `@statusCode` |
| String | `@minLength`, `@maxLength`, `@length`, `@notEmpty`, `@notBlank`, `@isTrimmed`, `@isLowercase`, `@isUppercase`, `@startsWith`, `@endsWith`, `@includes`, `@regex` |
| Format | `@email`, `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6`, `@e164`, `@cep`, `@cpf`, `@cnpj` |
| Arrays and values | `@minItems`, `@maxItems`, `@lengthItems`, `@notEmptyItems`, `@unique`, `@in`, `@notIn`, `@equal`, `@notEqual`, `@notNull`, `@optional`, `@required` |

## Validator Operation

```rsts
interface ProductFilter {
    @min(5)
    pageSize: i32;
}

const buildFilter = (pageSize: i32): ProductFilter => {
    return { pageSize: pageSize };
};
```

For named interfaces, codegen emits a hidden native validator such as `rsts_validate_ProductFilter` and calls it from typed object literals and object updates. Decorated function parameters also get hidden native validators. A failed internal invariant calls `rsts_panic_validation`, prints to stderr and stops the process; this is memory-safe but intentionally non-recoverable, like an uncaught Rust panic. External HTTP schemas use non-aborting predicates instead and return a structured `400 Bad Request`, so invalid client input does not stop the server.

`@in` and `@notIn` accept an inline homogeneous array or a module-level `const` array that can be fully resolved at compile time. The array may contain enum members. Runtime variables, `let` bindings, function calls and API values are rejected because decoration arguments are compile-time metadata. Typed `.env` schemas continue to use inline arrays because `.env` files have no rsts symbol or import scope.

```rsts
enum Role: string {
    Admin = "admin",
    User = "user",
}

const allowedRoles: Role[] = [Role.Admin, Role.User];

const authorize = (@in(allowedRoles) role: Role): void => {
    console.log(role);
};
```

## RegExp Validators

```rsts
interface SlugInput {
    @regex(/^[a-z0-9-]+$/)
    slug: string;
}
```

`@regex` uses the native `RegExp` type. Supported flags are `i`, `m`, `s` and `x`; look-around and backreferences are intentionally not supported because the runtime uses Rust `regex`.
