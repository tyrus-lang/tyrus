---
title: Runtime API Examples
description: Practical tyrus examples for interfaces, validators, pattern matching, pipelines, and native modules.
---

# Runtime API Examples

These examples show the style expected from tyrus programs: TypeScript-like syntax, explicit types where they help readers, native runtime modules, and Rust-backed safety semantics.

## Interface and Validators

```tyrus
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

```tyrus
type PaymentStatus = { tag: "pending" } | { tag: "paid"; amount: i32 };

const describe = (status: PaymentStatus): void => {
    match (status) {
        when ({ tag: "pending" }) => {
            console.log("pending");
        }
        when ({ tag: "paid", amount }) => {
            console.log(amount);
        }
    }
};
```

`match` over closed sets is checked for exhaustiveness.

## Pipeline Operator

```tyrus
const normalize = (value: string): string => value.trim().toLowerCase();
const slugify = (value: string): string => value.replace(" ", "-");

const slug = " TYRUS Docs "
    |> normalize(%)
    |> slugify(%);

console.log(slug);
```

The placeholder `%` marks where the piped value is passed to the next call.

## File Module

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

const contents: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", contents, "utf8");
```

`tyrus:fs` is implemented by the native runtime, not by Node.js.

## HTTP Controller

```tyrus
import { HttpReply, HttpStatus } from "tyrus:http";

interface HealthResponse {
    ok: boolean;
}

export const health = (request: EmptyRequest, reply: HttpReply<HealthResponse>): void => {
    const response: HealthResponse = { ok: true };
    reply.status(HttpStatus.Ok).send(response);
};
```

API lint rules prefer `HttpStatus`, require successful controller paths to send a response, and keep route, controller, service, and repository layers separated.

## CLI Helpers

```tyrus
import { confirm, input } from "tyrus:cli";
import { styleText } from "tyrus:utils";

const projectName: string = input({ message: "Project name?" });
const install: boolean = confirm({ message: "Install dependencies?", default: true });

console.error(styleText("green", "created"));
console.log(projectName);
console.log(install);
```

Terminal UI chrome goes to stderr so stdout remains useful for data output.
