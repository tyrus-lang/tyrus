---
title: Strings
description: Strings literales, template literals, interpolación, texto multiline y tipos string literales en tyrus.
---

# Strings

`string` es el tipo nativo de texto UTF-8 en tyrus. La sintaxis fuente sigue formas familiares de TypeScript mientras la implementación de runtime es nativa.

## Strings con comillas

```tyrus
const doubleQuoted: string = "hello";
const singleQuoted: string = 'hello';
```

El formatter normaliza comillas según `quote_style`.

## Template literals

Usa template literals para interpolación y texto multiline.

```tyrus
const name: string = "Ada";
const greeting: string = `Hello, ${name}`;

const message: string = `line one
line two`;
```

## Tipos string literales

String literals pueden participar en unions literales y tagged unions.

```tyrus
type Role = "admin" | "operator" | "viewer";

interface Success {
    tag: "success";
    data: string;
}
```

::: warning Valores literales no son miembros de enum
Usa strings literales para pequeños dominios textuales cerrados. Usa `enum` cuando el dominio necesita miembros nombrados y semántica nativa de enum.
:::

## Métodos de string

Strings exponen member completion en el Language Server y operaciones nativas de runtime donde estén implementadas.

```tyrus
const slug: string = " TYRUS Docs ".trim().toLowerCase().replace(" ", "-");
const hasDocs: boolean = slug.includes("docs");
```
