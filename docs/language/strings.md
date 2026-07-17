---
title: Strings
description: String literals, template literals, interpolation, multiline text, and literal string types in tyrus.
---

# Strings

`string` is the native UTF-8 text type in tyrus. Source syntax follows familiar TypeScript shapes while the runtime implementation is native.

## Quoted Strings

```tyrus
const doubleQuoted: string = "hello";
const singleQuoted: string = 'hello';
```

The formatter normalizes quotes according to `quote_style`.

## Template Literals

Use template literals for interpolation and multiline text.

```tyrus
const name: string = "Ada";
const greeting: string = `Hello, ${name}`;

const message: string = `line one
line two`;
```

## Literal String Types

String literals can participate in literal unions and tagged unions.

```tyrus
type Role = "admin" | "operator" | "viewer";

interface Success {
    tag: "success";
    data: string;
}
```

::: warning Literal values are not enum members
Use literal strings for small closed text domains. Use `enum` when the domain needs named members and native enum semantics.
:::

## String Methods

Strings expose member completion in the Language Server and native runtime operations where implemented.

```tyrus
const slug: string = " TYRUS Docs ".trim().toLowerCase().replace(" ", "-");
const hasDocs: boolean = slug.includes("docs");
```
