---
title: Variables de Entorno
description: Archivos .env tipados, validación, diagnósticos, artefactos sealed y acceso mediante process.env.
---

# Variables de Entorno

Cuando `tyrus.json` define `security.envFile`, el compilador lee ese archivo `.env` y expone variables mediante `process.env` con tipos estáticos. El binario no embebe secrets. El compilador y el Language Server comparten el mismo análisis.

## Configuración

```json
{
  "security": {
    "envFile": ".env",
    "envSealed": false
  }
}
```

## .env Tipado

```dotenv
@type(string)
@in(["development", "production", "test", "staging"])
TYRUS_ENV=development

@type(u32)
@port("PORT must be a registered port between 1024 and 49151")
PORT=3000

@type(string)
SECRET=key=with=multiple=equals
```

El parser separa en el primer `=`, exige valor, elimina comillas opcionales, soporta interpolación `${VAR}`, ignora comentarios y líneas en blanco, acepta `export KEY=value` y trata `#` inline como parte del valor. Toda variable debe tener `@type`, raw o comentado como `# @type(...)` para compatibilidad con otros loaders de `.env`.

## Acceso

```tyrus
const environment = process.env.TYRUS_ENV;
const port = process.env.PORT;
const { TYRUS_ENV, PORT } = process.env;
console.log(`[${environment}] listening on ${port}`); // "[development] listening on 3000"
```

Member access y destructuring se tipan desde la declaración del `.env`. El acceso indexado como `process.env["PORT"]` se rechaza para que el compilador conserve garantías estáticas.

## Argumentos de Línea de Comandos

`process.argv` son los argumentos del proceso como un `string[]`. Un programa tyrus es el propio ejecutable, así que el índice `0` es la ruta del propio programa y los argumentos del usuario empiezan en el índice `1`.

<!-- @include: ../../.fragments/docs/environment/argv.md -->

Ejecútalo con `tyrus run -- tyrus`; los argumentos después de `--` van al programa, no al compilador. Leer un argumento que puede no existir sigue siendo explícito, porque `at()` devuelve `string?`.

::: warning El índice 0 es el programa, no un intérprete
Un binario compilado no tiene un intérprete delante, así que el primer argumento del usuario está en el índice `1`. El código portado desde un runtime donde el índice `0` es el intérprete y el índice `1` es el script necesita `slice(1)` aquí, no `slice(2)`.
:::

## Diagnósticos

Diagnósticos comunes incluyen `env-missing-type`, `env-missing-value`, `env-unknown-type`, `env-undefined-reference`, `env-cyclic-reference`, `env-export-raw-decorator`, `env-index-access`, `env-syntax`, `env-duplicate-variable`, `env-value-invalid`, `env-undeclared-variable`, `env-not-configured`, `env-invalid-process-use` y `env-file-missing`.

Un diagnóstico de `.env` nunca imprime el valor que rechaza. Nombra la variable y la regla que falló, y su code frame muestra el valor como `<redacted>` — y no una máscara del mismo ancho, que aún publicaría cuántos caracteres tiene el secreto. Un build que falla escribe sus diagnósticos directamente en un log de CI, y el code frame imprime la línea a la que apunta, así que un mensaje cuidadoso por sí solo no bastaría.

## Resolución en Runtime

Los valores en runtime se resuelven en este orden: el entorno real del proceso gana, y el archivo `.env` es fallback. La inicialización valida presencia, `@type` y Validator Decorations compatibles antes de ejecutar código de usuario. Los fallos imprimen en stderr y terminan con status distinto de cero.

## Env Sealed

Define `security.envSealed` como `true` para cifrar la fuente del env en `target/.env.sealed` con `age`. El binario generado pasa a exigir `.env.sealed` junto al ejecutable y rechaza fingerprints o claves incompatibles. Usa `tyrus build --rotate-seal-key` para generar un nuevo par de claves y reseal.

## .env.example

tyrus mantiene un espejo seguro `<envFile>.example` junto al archivo de env, preservando orden y decorators mientras limpia valores después de `=`. Este archivo está pensado para commit.
