---
title: Erros e diagnósticos
description: Diagnósticos de compilador, linter, runtime e editor com exemplos.
---

# Erros e diagnósticos

Diagnósticos do tyrus usam códigos estáveis, ranges de origem precisos, labels relacionados e ajuda acionável quando existe uma correção concreta. A mesma análise do compilador alimenta a CLI e o Language Server.

::: tip Leia o range primeiro
Diagnósticos devem apontar para o token, expressão, declaração ou inicializador que causou o problema. Quando o editor mostra um squiggle, comece pelo range destacado.
:::

## Erros do compilador

Erros de tipo interrompem a compilação antes da geração de código LLVM.

```tyrus
const maxUsers: u32 = "100"; // [!code error]
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:1:19
   |
 1 | const maxUsers: u32 = "100";
   |                       ^^^^^ expected `u32`, found `string`
   |
help: convert the value before assigning it to `maxUsers`
```

## Erros de borrow e move

Valores non-Copy movem por default. Depois de um move, o binding anterior fica inválido.

```tyrus
const name: string = "Ada";
const moved: string = name;
console.log(name); // [!code error]
```

::: warning Ownership é aplicado antes do runtime
Erros de move e borrow são falhas de compilação. O binário gerado nunca precisa de garbage collector para se recuperar desses erros.
:::

## Warnings do linter

Warnings de lint reportam código válido, mas arriscado, ruidoso ou inconsistente com a arquitetura do projeto.

```tyrus
let retries: u32 = 3; // [!code warning]
console.log(retries);
```

```text
warning[prefer-const]: `retries` is never reassigned
  --> src/main.tyr:1:1
   |
 1 | let retries: u32 = 3;
   | ^^^
   |
help: use `const` for `retries`
```

Quando a correção é determinística, o Language Server expõe a mesma edição como Quick Fix.

## Falhas de runtime

Programas gerados escrevem falhas de runtime em stderr e encerram com status diferente de zero. Saída normal de `console.log` permanece no stdout.

```tyrus
const divisor: i32 = 0;
const value: i32 = 10 / divisor; // [!code error]
```

```text
runtime error: division by zero
```

Falhas de runtime incluem checagens de segurança inseridas pelo compilador, como overflow, divisão por zero, narrowing inválido, unwrap forçado de optional e falhas de validação.

## Falhas de validação

Validator decorations podem falhar em tempo de compilação para literais e em runtime para valores dinâmicos.

```tyrus
interface UserInput {
    @minLength(3)
    name: string;
}

const input: UserInput = { name: "Al" }; // [!code error]
```

::: danger Aborts de validação usam stderr
Falhas de validação em runtime chamam o helper de panic de validação do runtime, imprimem o diagnóstico em stderr e encerram o processo com status diferente de zero.
:::

## Diagnósticos no editor

VS Code, Neovim, Zed e IntelliJ/WebStorm devem receber diagnósticos de `tyrus lsp`. Clientes específicos de editor não devem reimplementar regras de tipo.
