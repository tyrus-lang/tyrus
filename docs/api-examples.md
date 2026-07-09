---
title: Runtime API Examples
description: Practical rsts examples for interfaces, validators, pattern matching, pipelines, and native modules.
---

# Runtime API Examples

These examples show the style expected from rsts programs: TypeScript-like syntax, explicit types where they help readers, native runtime modules, and Rust-backed safety semantics.

## Interface and Validators

```typescript
interface CreateUserInput {
    @minLength(3)
    name: string;

    @email("invalid e-mail")
    email: string;

    @min(18)
    age: i32;
}

const input: CreateUserInput = {
    name: "Ada",
    email: "ada@example.com",
    age: 37,
};
```

Validator decorations are checked at compile time for literal values and at runtime for dynamic values.

## Pattern Matching

```typescript
enum PaymentStatus {
    Pending,
    Paid,
    Refused,
}

const label = match (status) {
    when (PaymentStatus.Pending) => "pending";
    when (PaymentStatus.Paid) => "paid";
    when (PaymentStatus.Refused) => "refused";
};

console.log(label);
```

`match` over closed sets is checked for exhaustiveness.

## Pipeline Operator

```typescript
const normalize = (value: string): string => value.trim().toLowerCase();
const slugify = (value: string): string => value.replace(" ", "-");

const slug = " RSTS Docs "
    |> normalize(%)
    |> slugify(%);

console.log(slug);
```

The placeholder `%` marks where the piped value is passed to the next call.

## File Module

```typescript
import { readFileSync, writeFileSync } from "rsts:fs";

const contents: string = readFileSync("README.md");
writeFileSync("target/readme-copy.md", contents);
```

`rsts:fs` is implemented by the native runtime, not by Node.js.

## HTTP Controller

```typescript
import { HttpStatus } from "rsts:http";

interface HealthResponse {
    ok: boolean;
}

export function health(reply: HttpReply): void {
    const response: HealthResponse = { ok: true };
    reply.status(HttpStatus.Ok).send(response);
}
```

API lint rules prefer `HttpStatus`, require successful controller paths to send a response, and keep route, controller, service, and repository layers separated.

## CLI Helpers

```typescript
import { confirm, input } from "rsts:cli";
import { styleText } from "rsts:utils";

const projectName: string = input({ message: "Project name?" });
const install: boolean = confirm({ message: "Install dependencies?", default: true });

console.error(styleText("green", "created"));
console.log(projectName);
console.log(install);
```

Terminal UI chrome goes to stderr so stdout remains useful for data output.
