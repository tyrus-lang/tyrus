---
title: Exemplos da API de Runtime
description: Exemplos práticos de rsts com interfaces, validators, pattern matching, pipelines e módulos nativos.
---

# Exemplos da API de Runtime

Estes exemplos mostram o estilo esperado em programas rsts: sintaxe TypeScript-like, tipos explícitos quando ajudam a leitura, módulos de runtime nativos e semântica de segurança baseada em Rust.

## Interface e validators

```typescript
interface CreateUserInput {
    @minLength(3)
    name: string;

    @email("invalid e-mail")
    email: string;

    @min(18)
    age: i32;
}

const input: CreateUserInput = {
    name: "Ada",
    email: "ada@example.com",
    age: 37,
};
```

Validator decorations são checadas em tempo de compilação para valores literais e em runtime para valores dinâmicos.

## Pattern matching

```typescript
enum PaymentStatus {
    Pending,
    Paid,
    Refused,
}

const label = match (status) {
    when (PaymentStatus.Pending) => "pending";
    when (PaymentStatus.Paid) => "paid";
    when (PaymentStatus.Refused) => "refused";
};

console.log(label);
```

`match` sobre conjuntos fechados é verificado por exaustividade.

## Operador pipeline

```typescript
const normalize = (value: string): string => value.trim().toLowerCase();
const slugify = (value: string): string => value.replace(" ", "-");

const slug = " RSTS Docs "
    |> normalize(%)
    |> slugify(%);

console.log(slug);
```

O placeholder `%` marca onde o valor do pipeline é passado para a próxima chamada.

## Módulo de arquivos

```typescript
import { readFileSync, writeFileSync } from "rsts:fs";

const contents: string = readFileSync("README.md");
writeFileSync("target/readme-copy.md", contents);
```

`rsts:fs` é implementado pelo runtime nativo, não por Node.js.

## Controller HTTP

```typescript
import { HttpStatus } from "rsts:http";

interface HealthResponse {
    ok: boolean;
}

export function health(reply: HttpReply): void {
    const response: HealthResponse = { ok: true };
    reply.status(HttpStatus.Ok).send(response);
}
```

Regras de lint para API preferem `HttpStatus`, exigem que caminhos de sucesso do controller enviem resposta e mantêm camadas route, controller, service e repository separadas.

## Helpers CLI

```typescript
import { confirm, input } from "rsts:cli";
import { styleText } from "rsts:utils";

const projectName: string = input({ message: "Project name?" });
const install: boolean = confirm({ message: "Install dependencies?", default: true });

console.error(styleText("green", "created"));
console.log(projectName);
console.log(install);
```

UI chrome de terminal vai para stderr para manter stdout útil para saída de dados.
