---
title: Errores y diagnósticos
description: Diagnósticos de compilador, linter, runtime y editor con ejemplos.
---

# Errores y diagnósticos

Los diagnósticos de tyrus usan códigos estables, rangos de origen precisos, labels relacionados y ayuda accionable cuando existe una corrección concreta. El mismo análisis del compilador alimenta la CLI y el Language Server.

::: tip Lee el rango primero
Los diagnósticos deben apuntar al token, expresión, declaración o inicializador que causó el problema. Cuando el editor muestra un squiggle, empieza por el rango resaltado.
:::

## Errores del compilador

Los errores de tipo detienen la compilación antes de la generación de código LLVM.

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

## Errores de borrow y move

Los valores non-Copy se mueven por default. Después de un move, el binding anterior queda inválido.

```tyrus
const name: string = "Ada";
const moved: string = name;
console.log(name); // [!code error]
```

```text
error[E0382]: use of moved value
  --> src/main.tyr:3:15
   |
 2 | const name: string = "Ada";
   |         ---- move occurs because `name` has type `string`
 3 | const moved: string = name;
   |                       ---- value moved here
 4 | console.log(name);
   |               ^^^^ value used here after move
   |
help: clone the value if you need to use it again
```

::: warning Ownership se aplica antes del runtime
Los errores de move y borrow son fallas de compilación. El binario generado nunca necesita un garbage collector para recuperarse de estos errores.
:::

## Warnings del linter

Los warnings de lint reportan código válido, pero riesgoso, ruidoso o inconsistente con la arquitectura del proyecto.

```tyrus
let retries: u32 = 3; // [!code warning]
console.log(retries); // 3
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

Cuando la corrección es determinística, el Language Server expone la misma edición como Quick Fix.

## Fallas de runtime

Los programas generados escriben fallas de runtime en stderr y terminan con status distinto de cero. La salida normal de `console.log` permanece en stdout.

```tyrus
const divisor: i32 = 0;
const value: i32 = 10 / divisor; // [!code error]
```

```text
runtime error: division by zero
```

Las fallas de runtime incluyen comprobaciones de seguridad insertadas por el compilador, como overflow, división por cero, narrowing inválido, unwrap forzado de optional y fallas de validación.

## Fallas de validación

Validator decorations pueden fallar en tiempo de compilación para literales y en runtime para valores dinámicos.

```tyrus
interface UserInput {
    @minLength(3)
    name: string;
}

const input: UserInput = { name: "Al" }; // [!code error]
```

```text
error[E0001]: validation failed for `name`
  --> src/main.tyr:6:33
   |
 2 |     @minLength(3)
   |               - minimum length is 3
 3 |     name: string;
   |           ------ field declared here
 6 | const input: UserInput = { name: "Al" };
   |                                 ^^^^^^ value `"Al"` has length 2, expected at least 3
   |
help: provide a value with at least 3 characters
```

::: danger Aborts de validación usan stderr
Las fallas de validación en runtime llaman al helper de panic de validación del runtime, imprimen el diagnóstico en stderr y terminan el proceso con status distinto de cero.
:::

## Diagnósticos en el editor

VS Code, Neovim, Zed e IntelliJ/WebStorm deben recibir diagnósticos desde `tyrus lsp`. Los clientes específicos de editor no deben reimplementar reglas de tipo.
