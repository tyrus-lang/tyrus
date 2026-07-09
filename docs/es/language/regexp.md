---
title: RegExp
description: Expresiones regulares nativas en rsts.
---

# RegExp

rsts acepta literales de expresión regular al estilo JavaScript y los compila hacia llamadas nativas del runtime.

```typescript
const slug = /^[a-z0-9-]+$/;

if (slug.test("release-010")) {
    console.log("valid slug");
}
```

## Literales

Usa `/pattern/flags` para crear una expresión regular. La sintaxis conserva la forma familiar de JavaScript, mientras la ejecución queda en el runtime nativo.

```typescript
const email = /^[^@]+@[^@]+\.[^@]+$/i;
const ok: boolean = email.test("docs@rsts.dev");
```

## Métodos

El método más importante es `test`, que devuelve `boolean`.

```typescript
const version = /^v\d+\.\d+\.\d+$/;
console.log(version.test("v0.1.0"));
```

## Uso con validators

Usa RegExp cuando la validación necesita expresar una regla textual objetiva. Para modelos de datos, prefiere validators declarativos cuando ya cubren el caso.

```typescript
interface PackageName {
    @regex(/^[a-z][a-z0-9-]*$/)
    value: string;
}
```
