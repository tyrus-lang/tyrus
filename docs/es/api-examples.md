---
title: Ejemplos de la API de Runtime
description: Ejemplos prácticos de tyrus con interfaces, validators, pattern matching, pipelines y módulos nativos.
---

# Ejemplos de la API de Runtime

Estos ejemplos muestran el estilo esperado en programas tyrus: sintaxis TypeScript-like, tipos explícitos cuando ayudan a la lectura, módulos de runtime nativos y semántica de seguridad basada en Rust.

## Interface y validators

```tyrus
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

Validator decorations se verifican en tiempo de compilación para valores literales y en runtime para valores dinámicos.

## Pattern matching

```tyrus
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

`match` sobre conjuntos cerrados se verifica por exhaustividad.

## Operador pipeline

```tyrus
const normalize = (value: string): string => value.trim().toLowerCase();
const slugify = (value: string): string => value.replace(" ", "-");

const slug = " TYRUS Docs "
    |> normalize(%)
    |> slugify(%);

console.log(slug);
```

El placeholder `%` marca dónde se pasa el valor del pipeline a la siguiente llamada.

## Módulo de archivos

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

const contents: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", contents, "utf8");
```

`tyrus:fs` está implementado por el runtime nativo, no por Node.js.

## Controller HTTP

```tyrus
import { HttpReply, HttpStatus } from "tyrus:http";

interface HealthResponse {
    ok: boolean;
}

export const health = (request: EmptyRequest, reply: HttpReply<HealthResponse>): void => {
    const response: HealthResponse = { ok: true };
    reply.status(HttpStatus.Ok).send(response);
};
```

Las reglas de lint para API prefieren `HttpStatus`, exigen que caminos exitosos del controller envíen respuesta y mantienen separadas las capas route, controller, service y repository.

## Helpers CLI

```tyrus
import { confirm, input } from "tyrus:cli";
import { styleText } from "tyrus:utils";

const projectName: string = input({ message: "Project name?" });
const install: boolean = confirm({ message: "Install dependencies?", default: true });

console.error(styleText("green", "created"));
console.log(projectName);
console.log(install);
```

UI chrome de terminal va a stderr para mantener stdout útil para salida de datos.
