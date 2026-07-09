---
title: Validator Decorations
description: Anotações nativas de validação para interfaces, tipos de objeto, parâmetros de função, fronteiras HTTP e checagens de runtime.
---

# Validator Decorations

Validator Decorations são anotações nativas de validação do rsts. Elas podem ser anexadas a campos de interface, campos de tipos de objeto e parâmetros de função. O compilador verifica se cada validator existe, mira um tipo compatível e recebe argumentos literais do tipo esperado.

## Exemplo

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

Validação em tempo de compilação roda quando o compilador vê um valor literal. Validação em runtime é emitida para valores dinâmicos em parâmetros decorados, literais de objeto e updates de objeto.

## Famílias de Validators

| Família | Exemplos |
| --- | --- |
| Numéricos | `@min`, `@max`, `@range`, `@positive`, `@negative`, `@nonNegative`, `@nonPositive`, `@multipleOf`, `@powerOfTwo`, `@integer`, `@safeInteger`, `@port`, `@statusCode` |
| String | `@minLength`, `@maxLength`, `@length`, `@notEmpty`, `@notBlank`, `@isTrimmed`, `@isLowercase`, `@isUppercase`, `@startsWith`, `@endsWith`, `@includes`, `@regex` |
| Formato | `@email`, `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6`, `@e164`, `@cep`, `@cpf`, `@cnpj` |
| Arrays e valores | `@minItems`, `@maxItems`, `@lengthItems`, `@notEmptyItems`, `@unique`, `@in`, `@notIn`, `@equal`, `@notEqual`, `@notNull`, `@optional`, `@required` |
| Fronteira HTTP | `@body()` |

## Operação do Validator

```rsts
interface ProductFilter {
    @min(5)
    pageSize: i32;
}

const buildFilter = (pageSize: i32): ProductFilter => {
    return { pageSize: pageSize };
};
```

Para interfaces nomeadas, codegen emite um validator nativo oculto como `rsts_validate_ProductFilter` e o chama a partir de literais de objeto tipados e updates de objeto. Parâmetros de função decorados também recebem validators nativos ocultos. Checagens de runtime que falham chamam `rsts_panic_validation`, imprimem em stderr e encerram o processo.

## Validators com RegExp

```rsts
interface SlugInput {
    @regex(/^[a-z0-9-]+$/)
    slug: string;
}
```

`@regex` usa o tipo nativo `RegExp`. As flags suportadas são `i`, `m`, `s` e `x`; look-around e backreferences não são suportados intencionalmente porque o runtime usa Rust `regex`.
