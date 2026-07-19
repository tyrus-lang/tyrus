---
title: Validator Decorations
description: Native validation annotations for interfaces, object types, function parameters, HTTP boundaries, and runtime checks.
---

# Validator Decorations

Validator Decorations are native validation annotations for tyrus. They can be attached to interface fields, object type fields and function parameters. The compiler checks that each validator exists, targets a compatible type and receives literal arguments of the expected kind.

## Example

```tyrus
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

```tyrus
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

```tyrus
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

## Validator Targets

A numeric validator is checked in the arithmetic of the type it decorates: an `i64` field is compared as an integer and an `f64` field as a float. A whole number past 2^53 therefore keeps its exact value, and the compile-time verdict always agrees with the check emitted for the same value.

`@port`, `@powerOfTwo`, and `@statusCode` target integer types only, because their rules have no reading on a fractional value. A port is not `8080.5`.

`@unique` compares elements by value, so it accepts arrays of numbers, strings, booleans, enums, tuples, object types, and named interfaces whose fields are themselves compared by value. An array of arrays is rejected at compile time: arrays are compared by address, so `[[1, 2], [1, 2]]` would be reported as unique.

## Validator Operation

```tyrus
interface ProductFilter {
    @min(5)
    pageSize: i32;
}

const buildFilter = (pageSize: i32): ProductFilter => {
    return { pageSize: pageSize };
};
```

Validation is applied automatically when typed objects are created or updated and when decorated functions are called. Route-schema behavior belongs to the HTTP roadmap and is not part of this language-level mechanism.

## Optional Targets

A validator placed on an optional target applies to the value the optional carries, so it only runs when a value is present. An absent optional passes every validator except `@notNull` and `@required`, which test presence itself and therefore apply to the optional rather than to its payload.

```tyrus
interface Contact {
    @email()
    email?: string;
}

const acceptAge = (@min(18) age?: i32): void => {
    console.log(age ?? -1); // -1
};

const main = (): void => {
    const empty: Contact = {};
    console.log(empty.email ?? "no e-mail"); // "no e-mail"
    try {
        acceptAge();
    } catch (error: ValidationError) {
        console.log(error.issues[0].validator); // "min"
    }
};
```

Neither the omitted `email` field nor the omitted `age` argument fails validation: there is no value to check. Supplying an invalid value makes the same validators fail exactly as they would on a required target.

## Recoverable Runtime Validation

Dynamic validation failures throw `ValidationError`; they do not stop the application when handled. `ValidationError.issues` is always present and contains at least one read-only `ValidationIssue`, so the same handling works whether one rule or several rules fail. A decorated function implicitly declares this effect. An intermediate function must catch it or propagate it with `throws ValidationError`, while `main` must handle every reachable error and cannot declare `throws`.

Each issue target is a deterministic logical path. Nested fields use dot notation such as `profile.address.zipCode`, and array elements include their zero-based index such as `members[0].address.zipCode`.

The path is rooted at the value the operation validates, not at some outermost type. Building a nested object into its own variable first makes that construction a validation operation of its own, so its issues are rooted there: the target is `zipCode`, not `members[0].address.zipCode`.

One validation operation collects every failed rule before throwing: an object creation or update collects issues across all decorated fields, and a decorated function call collects issues across all decorated parameters. Issues preserve declaration and evaluation order. Separate operations throw separate `ValidationError` values and are never merged.

```tyrus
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
        console.log(input.username); // "a"
    } catch (error: ValidationError) {
        match (error.issues.length === (1 as usize)) {
            when (true) => {
                const issue = error.issues[0];
                console.log(issue.target); // "username"
                console.log(issue.message); // "must be at least 3 characters"
            }
            _ => {
                for (const issue of error.issues) {
                    console.log(issue.target); // field name
                    console.log(issue.message); // validation message
                }
            }
        }
    }
};
```

`ValidationIssue` is normally inferred when an item is read from `error.issues`; developers do not construct or throw it. Passing an issue to a read-only helper does not require writing `&`.

Reading and iterating `error.issues` inside the `catch` is the usual pattern. A direct move or return of `error.issues` is also safe: ownership follows the returned array instead of being released with the caught error.

```tyrus
const printIssue = (issue: ValidationIssue): void => {
    console.log(issue.validator); // "email"
    console.log(issue.message); // "invalid e-mail"
};

const printValidation = (error: ValidationError): void => {
    for (const issue of error.issues) {
        printIssue(issue);
    }
};
```

Typed `.env` validation is the exception: invalid startup configuration is fatal because the application cannot start with an invalid environment.

`@in` and `@notIn` accept an inline homogeneous array or a module-level `const` array that can be fully resolved at compile time. The array may contain enum members. Runtime variables, `let` bindings, function calls and API values are rejected because decoration arguments are compile-time metadata. Typed `.env` schemas continue to use inline arrays because `.env` files have no tyrus symbol or import scope.

```tyrus
enum Role: string {
    Admin = "admin",
    User = "user",
}

const allowedRoles: Role[] = [Role.Admin, Role.User];

const authorize = (@in(allowedRoles) role: Role): void => {
    console.log(role); // Role.Admin or Role.User
};
```

## RegExp Validators

```tyrus
interface SlugInput {
    @regex(/^[a-z0-9-]+$/)
    slug: string;
}
```

`@regex` uses the native `RegExp` type. Supported flags are `i`, `m`, `s` and `x`; look-around and backreferences are intentionally not supported because the runtime uses Rust `regex`.
