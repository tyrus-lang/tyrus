---
title: Strings
description: Strings literais, template literals, interpolação, texto multiline e tipos string literais em tyrus.
---

# Strings

`string` é o tipo nativo de texto UTF-8 no tyrus. A sintaxe fonte segue formas familiares de TypeScript enquanto a implementação de runtime é nativa.

## Strings com aspas

```tyrus
const doubleQuoted: string = "hello";
const singleQuoted: string = 'hello';
```

O formatter normaliza aspas conforme `quote_style`.

## Template literals

Use template literals para interpolação e texto multiline.

```tyrus
const name: string = "Ada";
const greeting: string = `Hello, ${name}`;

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

## Métodos de string

Strings expõem member completion no Language Server e operações nativas de runtime onde implementadas.

```tyrus
const slug: string = " TYRUS Docs ".trim().toLowerCase().replace(" ", "-");
const hasDocs: boolean = slug.includes("docs");
```
