---
title: RegExp
description: Expressões regulares nativas no rsts.
---

# RegExp

O rsts aceita literais de expressão regular no estilo JavaScript e os compila para chamadas nativas no runtime.

```typescript
const slug = /^[a-z0-9-]+$/;

if (slug.test("release-010")) {
    console.log("valid slug");
}
```

## Literais

Use `/pattern/flags` para criar uma expressão regular. A sintaxe mantém a forma familiar de JavaScript, enquanto a execução fica no runtime nativo.

```typescript
const email = /^[^@]+@[^@]+\.[^@]+$/i;
const ok: boolean = email.test("docs@rsts.dev");
```

## Métodos

O método mais importante é `test`, que retorna `boolean`.

```typescript
const version = /^v\d+\.\d+\.\d+$/;
console.log(version.test("v0.1.0"));
```

## Uso com validators

Use RegExp quando a validação precisa expressar uma regra textual objetiva. Para modelos de dados, prefira validators declarativos quando eles já cobrem o caso.

```typescript
interface PackageName {
    @regex(/^[a-z][a-z0-9-]*$/)
    value: string;
}
```
