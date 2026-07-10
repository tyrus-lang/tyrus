---
title: Exemplos da API de Runtime
description: Exemplos práticos de rsts com interfaces, validators, pattern matching, pipelines e módulos nativos.
---

# Exemplos da API de Runtime

Estes exemplos mostram o estilo esperado em programas rsts: sintaxe TypeScript-like, tipos explícitos quando ajudam a leitura, módulos de runtime nativos e semântica de segurança baseada em Rust.

## Interface e validators

```rsts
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

```rsts
type PaymentStatus = { tag: "pending" } | { tag: "paid"; amount: i32 };

const describe = (status: PaymentStatus): void => {
    match (status) {
        when ({ tag: "pending" }) => {
            console.log("pending");
        }
        when ({ tag: "paid", amount }) => {
            console.log(amount);
        }
    }
};
```

`match` sobre conjuntos fechados é verificado por exaustividade.

## Operador pipeline

```rsts
const normalize = (value: string): string => value.trim().toLowerCase();
const slugify = (value: string): string => value.replace(" ", "-");

const slug = " RSTS Docs "
    |> normalize(%)
    |> slugify(%);

console.log(slug);
```

O placeholder `%` marca onde o valor do pipeline é passado para a próxima chamada.

## Módulo de arquivos

```rsts
import { readFileSync, writeFileSync } from "rsts:fs";

const contents: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", contents, "utf8");
```

`rsts:fs` é implementado pelo runtime nativo, não por Node.js.

## Controller HTTP

```rsts
import { HttpReply, HttpStatus } from "rsts:http";

interface HealthResponse {
    ok: boolean;
}

export const health = (request: EmptyRequest, reply: HttpReply<HealthResponse>): void => {
    const response: HealthResponse = { ok: true };
    reply.status(HttpStatus.Ok).send(response);
};
```

Regras de lint para API preferem `HttpStatus`, exigem que caminhos de sucesso do controller enviem resposta e mantêm camadas route, controller, service e repository separadas.

## Helpers CLI

```rsts
import { confirm, input } from "rsts:cli";
import { styleText } from "rsts:utils";

const projectName: string = input({ message: "Project name?" });
const install: boolean = confirm({ message: "Install dependencies?", default: true });

console.error(styleText("green", "created"));
console.log(projectName);
console.log(install);
```

UI chrome de terminal vai para stderr para manter stdout útil para saída de dados.
