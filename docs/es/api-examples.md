---
title: Ejemplos de la API de Runtime
description: Ejemplos prácticos de rsts con interfaces, validators, pattern matching, pipelines y módulos nativos.
---

# Ejemplos de la API de Runtime

Estos ejemplos muestran el estilo esperado en programas rsts: sintaxis TypeScript-like, tipos explícitos cuando ayudan a la lectura, módulos de runtime nativos y semántica de seguridad basada en Rust.

## Interface y validators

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

Validator decorations se verifican en tiempo de compilación para valores literales y en runtime para valores dinámicos.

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

`match` sobre conjuntos cerrados se verifica por exhaustividad.

## Operador pipeline

```typescript
const normalize = (value: string): string => value.trim().toLowerCase();
const slugify = (value: string): string => value.replace(" ", "-");

const slug = " RSTS Docs "
    |> normalize(%)
    |> slugify(%);

console.log(slug);
```

El placeholder `%` marca dónde se pasa el valor del pipeline a la siguiente llamada.

## Módulo de archivos

```typescript
import { readFileSync, writeFileSync } from "rsts:fs";

const contents: string = readFileSync("README.md");
writeFileSync("target/readme-copy.md", contents);
```

`rsts:fs` está implementado por el runtime nativo, no por Node.js.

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

Las reglas de lint para API prefieren `HttpStatus`, exigen que caminos exitosos del controller envíen respuesta y mantienen separadas las capas route, controller, service y repository.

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

UI chrome de terminal va a stderr para mantener stdout útil para salida de datos.
