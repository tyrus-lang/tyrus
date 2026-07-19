---
title: Strings
description: Literais de string, template literals, interpolação, texto multiline e tipos string literais em tyrus.
---

# Strings

`string` é o tipo nativo de texto UTF-8 no tyrus. A sintaxe fonte segue formas familiares do TypeScript enquanto a implementação de runtime é nativa.

## Strings com aspas

```tyrus
const greeting: string = "hello";
const alternative: string = 'hello';
```

O formatter normaliza aspas conforme `quote_style`.

## Template literals

Use template literals para interpolação e texto multiline.

```tyrus
const name: string = "Ada";
const greeting: string = `Hello, ${name}`;      // "Hello, Ada"

const message: string = `line one
line two`;
```

## Tipos string literais

String literals podem participar de unions literais e tagged unions.

```tyrus
type Role = "admin" | "operator" | "viewer";

interface Success {
    tag: "success";
    data: string;
}
```

::: warning Valores literais não são membros de enum
Use strings literais para pequenos domínios textuais fechados. Use `enum` quando o domínio precisa de membros nomeados e semântica nativa de enum.
:::

## Propriedades de string

### length

```tyrus
const message: string = "tyrus";
const count: usize = message.length;          // 5
```

## Métodos de string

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

## Trabalhando com números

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

## Integração com RegExp

Strings trabalham nativamente com o tipo `RegExp`:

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

## Exemplos de Erro

::: danger Tipo incompatível
Passar um valor não-string para métodos de string é erro de compilação:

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

::: warning Literais de string não são `char`
Um literal de string com múltiplos caracteres não pode ser atribuído a `char`:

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
