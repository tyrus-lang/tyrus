---
title: Validator Decorations
description: Anotaciones nativas de validación para interfaces, tipos de objeto, parámetros de función, fronteras HTTP y comprobaciones de runtime.
---

# Validator Decorations

Validator Decorations son anotaciones nativas de validación de rsts. Pueden adjuntarse a campos de interface, campos de tipos de objeto y parámetros de función. El compilador verifica que cada validator exista, apunte a un tipo compatible y reciba argumentos literales del tipo esperado.

## Ejemplo

```rsts
interface UserInput {
    @minLength(3)
    name: string;

    @email("invalid e-mail")
    primaryEmail: string;

    @min(18)
    age: i32;
}

const divide = (a: f64, @notEqual(0, "division by zero is not allowed") b: f64): f64 => a / b;
```

La validación en tiempo de compilación corre cuando el compilador ve un valor literal. La validación en runtime se emite para valores dinámicos en parámetros decorados, literales de objeto y updates de objeto.

## Mensajes de error

Todo validator tiene un mensaje de error default. Puedes sobrescribirlo pasando tu propio mensaje string literal como el último argumento aceptado por ese validator.

```rsts
interface SignupInput {
    @minLength(3)
    username: string;

    @minLength(8, "password must have at least 8 characters")
    password: string;

    @email("use a valid company e-mail")
    email: string;
}
```

La misma regla funciona en parámetros de función decorados.

```rsts
const divide = (value: f64, @notEqual(0, "division by zero is not allowed") divisor: f64): f64 => {
    return value / divisor;
};
```

::: tip Prefiere mensajes customizados en fronteras con usuario
Los mensajes default son útiles durante el desarrollo. Los mensajes customizados son mejores para fronteras de API, prompts de CLI y fallas de validación que pueden aparecer para usuarios.
:::

## Familias de Validators

| Familia | Ejemplos |
| --- | --- |
| Numéricos | `@min`, `@max`, `@range`, `@positive`, `@negative`, `@nonNegative`, `@nonPositive`, `@multipleOf`, `@powerOfTwo`, `@integer`, `@safeInteger`, `@port`, `@statusCode` |
| String | `@minLength`, `@maxLength`, `@length`, `@notEmpty`, `@notBlank`, `@isTrimmed`, `@isLowercase`, `@isUppercase`, `@startsWith`, `@endsWith`, `@includes`, `@regex` |
| Formato | `@email`, `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6`, `@e164`, `@cep`, `@cpf`, `@cnpj` |
| Arrays y valores | `@minItems`, `@maxItems`, `@lengthItems`, `@notEmptyItems`, `@unique`, `@in`, `@notIn`, `@equal`, `@notEqual`, `@notNull`, `@optional`, `@required` |

## Operación del Validator

```rsts
interface ProductFilter {
    @min(5)
    pageSize: i32;
}

const buildFilter = (pageSize: i32): ProductFilter => {
    return { pageSize: pageSize };
};
```

Para interfaces nombradas, codegen emite un validator nativo oculto como `rsts_validate_ProductFilter` y lo llama desde object literals tipados y object updates. Los parámetros de función decorados también reciben validators nativos ocultos. Una invariante interna violada llama `rsts_panic_validation`, imprime en stderr y termina el proceso; esto preserva la seguridad de memoria, pero es intencionalmente irrecuperable, como un panic de Rust no capturado. Los schemas HTTP externos usan predicates no abortivos y devuelven un `400 Bad Request` estructurado, por lo que una entrada inválida del cliente no termina el servidor.

`@in` y `@notIn` aceptan un array homogéneo inline o un array `const` de nivel de módulo que pueda resolverse completamente en tiempo de compilación. El array puede contener miembros de enum. Variables runtime, bindings `let`, llamadas de función y valores de API son rechazados porque los argumentos de decorations son metadatos de compilación. Los schemas `.env` tipados continúan usando arrays inline porque los archivos `.env` no tienen scope de símbolos ni imports de rsts.

```rsts
enum Role: string {
    Admin = "admin",
    User = "user",
}

const allowedRoles: Role[] = [Role.Admin, Role.User];

const authorize = (@in(allowedRoles) role: Role): void => {
    console.log(role);
};
```

## Validators con RegExp

```rsts
interface SlugInput {
    @regex(/^[a-z0-9-]+$/)
    slug: string;
}
```

`@regex` usa el tipo nativo `RegExp`. Las flags soportadas son `i`, `m`, `s` y `x`; look-around y backreferences no son soportados intencionalmente porque el runtime usa Rust `regex`.
