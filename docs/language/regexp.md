---
title: RegExp
description: Native regular expressions, literals, constructor, flags, methods, string integration, validators, and limitations.
---

# RegExp

`RegExp` is a native tyrus type. It keeps TypeScript-like syntax while using a Rust-backed runtime engine.

## Construction

```tyrus
const literal: RegExp = /^[a-z0-9-]+$/i;
const dynamic: RegExp = new RegExp("^[a-z0-9-]+$", "i");
```

Literal patterns and literal constructor arguments are validated during type checking. Dynamic constructor values are validated by the runtime before use.

## Flags

Supported flags are `i` for case-insensitive matching, `m` for multiline anchors, `s` for dot-all and `x` for free-spacing mode. The JavaScript flags `g`, `u`, `y` and `d` are intentionally not supported.

## Methods

```tyrus
const email: RegExp = /^([a-z]+)@([a-z]+)\.([a-z]{2,})$/;
const result: string[]? = email.exec("hello@example.com");

if (result) {
    console.log(result[0]); // "hello@example.com"
    console.log(result[1]); // "hello"
}
```

`test(str)` returns `boolean`. `exec(str)` returns `string[]?`. `execAll(str)` returns `string[][]?`. String methods such as `.match(re)`, `.matchAll(re)`, `.search(re)`, `.replace(re, replacement)` and `.split(re)` accept `RegExp`.

## Limitations

tyrus does not clone JavaScript `RegExp` byte-for-byte. There is no mutable `lastIndex`, no `g` flag, no well-known symbol hooks, no `RegExpExecArray` object, and no look-around or backreferences.
