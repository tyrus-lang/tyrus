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

## Mensagens de erro

Todo validator tem uma mensagem de erro padrão. Você pode sobrescrevê-la passando sua própria mensagem string literal como o último argumento aceito por aquele validator.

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

A mesma regra funciona em parâmetros de função decorados.

```rsts
const divide = (value: f64, @notEqual(0, "division by zero is not allowed") divisor: f64): f64 => {
    return value / divisor;
};
```

::: tip Prefira mensagens customizadas em fronteiras com usuário
Mensagens padrão são úteis durante o desenvolvimento. Mensagens customizadas são melhores para fronteiras de API, prompts de CLI e falhas de validação que podem aparecer para usuários.
:::

## Famílias de Validators

| Família | Exemplos |
| --- | --- |
| Numéricos | `@min`, `@max`, `@range`, `@positive`, `@negative`, `@nonNegative`, `@nonPositive`, `@multipleOf`, `@powerOfTwo`, `@integer`, `@safeInteger`, `@port`, `@statusCode` |
| String | `@minLength`, `@maxLength`, `@length`, `@notEmpty`, `@notBlank`, `@isTrimmed`, `@isLowercase`, `@isUppercase`, `@startsWith`, `@endsWith`, `@includes`, `@regex` |
| Formato | `@email`, `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6`, `@e164`, `@cep`, `@cpf`, `@cnpj` |
| Arrays e valores | `@minItems`, `@maxItems`, `@lengthItems`, `@notEmptyItems`, `@unique`, `@in`, `@notIn`, `@equal`, `@notEqual`, `@notNull`, `@optional`, `@required` |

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

Para interfaces nomeadas, o codegen emite um validator nativo oculto como `rsts_validate_ProductFilter` e o chama a partir de object literals tipados e object updates. Parâmetros de função decorados também recebem validators nativos ocultos. Uma invariante interna violada chama `rsts_panic_validation`, imprime em stderr e encerra o processo; isso preserva a segurança de memória, mas é intencionalmente irrecuperável, como um panic Rust não capturado. Schemas HTTP externos usam predicates não abortivos e retornam um `400 Bad Request` estruturado, portanto uma entrada inválida do cliente não encerra o servidor.

`@in` e `@notIn` aceitam um array homogêneo inline ou um array `const` de nível de módulo que possa ser completamente resolvido em tempo de compilação. O array pode conter membros de enum. Variáveis runtime, bindings `let`, chamadas de função e valores de API são rejeitados porque os argumentos de decorations são metadados de compilação. Schemas `.env` tipados continuam usando arrays inline porque arquivos `.env` não possuem escopo de símbolos ou imports do rsts.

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

## Validators com RegExp

```rsts
interface SlugInput {
    @regex(/^[a-z0-9-]+$/)
    slug: string;
}
```

`@regex` usa o tipo nativo `RegExp`. As flags suportadas são `i`, `m`, `s` e `x`; look-around e backreferences não são suportados intencionalmente porque o runtime usa Rust `regex`.
