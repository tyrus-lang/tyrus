---
title: Strings
description: String literals, template literals, interpolation, multiline text, and literal string types in tyrus.
---

# Strings

`string` is the native UTF-8 text type in tyrus. Source syntax follows familiar TypeScript shapes while the runtime implementation is native.

## Quoted Strings

```tyrus
const greeting: string = "hello";
const alternative: string = 'hello';
```

The formatter normalizes quotes according to `quote_style`.

## Template Literals

Use template literals for interpolation and multiline text.

```tyrus
const name: string = "Ada";
const greeting: string = `Hello, ${name}`;      // "Hello, Ada"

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

## String Properties

### length

```tyrus
const message: string = "tyrus";
const count: usize = message.length;          // 5
```

## String Methods

### toUpperCase

```tyrus
const language: string = "tyrus";
const loud: string = language.toUpperCase();  // "TYRUS"
```

### toLowerCase

```tyrus
const shout: string = "TYRUS";
const quiet: string = shout.toLowerCase();    // "tyrus"
```

### trim

```tyrus
const padded: string = "  hello  ";
const clean: string = padded.trim();          // "hello"
```

### trimStart

```tyrus
const padded: string = "  hello  ";
const left: string = padded.trimStart();      // "hello  "
```

### trimEnd

```tyrus
const padded: string = "  hello  ";
const right: string = padded.trimEnd();       // "  hello"
```

### includes

```tyrus
const sentence: string = "tyrus is native";
const found: boolean = sentence.includes("native");  // true
```

### startsWith

```tyrus
const filename: string = "main.tyr";
const isSource: boolean = filename.startsWith("main."); // true
```

### endsWith

```tyrus
const filename: string = "main.tyr";
const isTyrus: boolean = filename.endsWith(".tyr");    // true
```

### indexOf

```tyrus
const text: string = "hello world";
const position: i64 = text.indexOf("world");   // 6
const missing: i64 = text.indexOf("rust");     // -1
```

### lastIndexOf

```tyrus
const path: string = "src/main.tyr";
const lastSlash: i64 = path.lastIndexOf("/");  // 3
```

### slice

```tyrus
const code: string = "tyrus-lang";
const lang: string = code.slice(6);            // "lang"
const sub: string = code.slice(0, 5);          // "tyrus"
```

### substring

```tyrus
const version: string = "v0.1.0";
const numeric: string = version.substring(1);  // "0.1.0"
```

### replace

```tyrus
const path: string = "src/main.tyr";
const updated: string = path.replace(".tyr", ".ts"); // "src/main.ts"
```

### repeat

```tyrus
const divider: string = "-".repeat(20);        // "--------------------"
const pattern: string = "ab".repeat(3);        // "ababab"
```

### padStart

```tyrus
const id: string = "42";
const padded: string = id.padStart(5, "0");    // "00042"
```

### padEnd

```tyrus
const label: string = "Name";
const padded: string = label.padEnd(20, ".");  // "Name................"
```

### concat

```tyrus
const first: string = "Hello";
const second: string = " World";
const combined: string = first.concat(second); // "Hello World"
```

### charAt

```tyrus
const word: string = "tyrus";
const letter: string = word.charAt(0);         // "t"
```

### charCodeAt

```tyrus
const letter: string = "A";
const code: u32 = letter.charCodeAt(0);        // 65
```

### split

```tyrus
const csv: string = "rust,go,tyrus";
const languages: string[] = csv.split(",");
// ["rust", "go", "tyrus"]

const sentence: string = "hello world";
const words: string[] = sentence.split(" ");
// ["hello", "world"]
```

### match

```tyrus
const text: string = "order-123";
const result: string[]? = text.match(/^order-(\d+)$/);
if (result) {
    const orderId: string = result[0];         // "order-123"
    const digits: string = result[1];          // "123"
}
```

### matchAll

```tyrus
const text: string = "a1 b2 c3";
const matches: string[][]? = text.matchAll(/[a-z]\d/g);
if (matches) {
    for (const match of matches) {
        console.log(match[0]); // "a1", "b2", "c3"
    }
}
```

### search

```tyrus
const email: string = "user@example.com";
const atSign: i64 = email.search(/@/);         // 4
```

### chars

```tyrus
const emoji: string = "hello";
for (const letter of emoji.chars()) {
    console.log(letter); // "h", "e", "l", "l", "o"
}
```

## Working with Numbers

### parseInt

```tyrus
const count: i64? = parseInt("42 items");     // 42
const port: i32? = parseInt("8080");          // 8080
const overflow: i64? = parseInt("9999999999"); // value
const negative: u32? = parseInt("-5");        // empty — negative does not fit u32
```

### parseFloat

```tyrus
const ratio: f64? = parseFloat("3.14");       // 3.14
const scientific: f64? = parseFloat("1.5e3"); // 1500.0
const invalid: f64? = parseFloat("abc");      // empty
```

### toString

```tyrus
const number: i32 = 42;
const text: string = number.toString();       // "42"

const flag: boolean = true;
const label: string = flag.toString();        // "true"
```

## RegExp Integration

Strings work natively with the `RegExp` type:

```tyrus
const text: string = "error: file not found";

const hasError: boolean = text.includes("error");        // true
const firstSpace: i64 = text.indexOf(" ");               // 5
const afterColon: string = text.substring(firstSpace + 1); // "file not found"

const matched: string[]? = text.match(/error: (.+)/);
if (matched) {
    const message: string = matched[1];                   // "file not found"
}

const replaced: string = text.replace("error", "warning");
// "warning: file not found"

const parts: string[] = text.split(" ");
// ["error:", "file", "not", "found"]
```

## Error Examples

::: danger Type mismatch
Passing a non-string to string methods is a compile error:

```tyrus
const value: i32 = 42;
const upper: string = value.toUpperCase(); // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:2:35
   |
 2 | const upper: string = value.toUpperCase();
   |                                   ^^^^^^^^^ expected `string`, found `i32`
   |
help: call `.toString()` first to convert `i32` to `string`
```

:::

::: warning String literals are not `char`
A multi-character string literal cannot be assigned to `char`:

```tyrus
const letter: char = "ab"; // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:1:23
   |
 1 | const letter: char = "ab";
   |                       ^^^ expected `char`, found `string`
   |
help: use a single character: 'a'
```

:::
