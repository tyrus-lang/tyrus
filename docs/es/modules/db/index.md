---
title: Base de datos
description: SQL y ORM/ODM para SQLite, PostgreSQL y MySQL con snapshots offline del schema.
---

# tyrus:db

`tyrus:db` ofrece operaciones SQL relacionales para SQLite, PostgreSQL y MySQL con validación offline del schema. Todas las operaciones SQL y ORM/ODM son asíncronas: usa `await` y trata su `Promise<Result<..., DbError>>`. Configura `database` en `tyrus.json` y proporciona un snapshot local del schema antes de compilar. La introspección del schema, la comprobación de diferencias y la comparación de solo lectura entre Models y snapshot admiten los tres backends SQL. SQLite admite migraciones incrementales seguras, incluidas reconstrucciones revisables de tablas. PostgreSQL y MySQL generan schemas iniciales y migraciones incrementales seguras para nuevas tablas de Model, columnas aditivas, valores predeterminados literales, constraints únicas y claves foráneas opcionales cuando el schema activo y el snapshot confirman la compatibilidad; las transformaciones destructivas y los cambios ambiguos requieren migraciones SQL escritas manualmente. Consulta [Comandos de schema de la base](/es/tooling/cli#comandos-del-schema-de-la-base).

## API disponible

- [`db.query<T>`](./query.md) ejecuta un `SELECT` validado y devuelve `Promise<Result<T[], DbError>>`; las mutaciones SQL usan la misma función y devuelven `Promise<Result<ExecResult, DbError>>`.
- [`Model.findMany(filter)`](./find-many.md)
- [`Model.findOne(filter)`](./find-one.md) devuelve un registro coincidente o un valor de ausencia tipado mediante un filtro tipado y parametrizado.
- [`Model.insertOne(data)`](./insert-one.md) inserta un registro del modelo y devuelve `Promise<Result<ExecResult, DbError>>`.
- [`Model.insertMany(rows)`](./insert-many.md) inserta un lote limitado de registros del modelo y devuelve `Promise<Result<ExecResult, DbError>>`.
- [`Model.updateOne(filter, changes)`](./update-one.md) actualiza un registro identificado por un campo único.
- [`Model.updateMany(filter, changes)`](./update-many.md) actualiza todos los registros que coinciden con un filtro no vacío.
- [`Model.deleteOne(filter)`](./delete-one.md) elimina un registro identificado por un campo único.
- [`Model.deleteMany(filter)`](./delete-many.md) elimina todos los registros que coinciden con un filtro no vacío.
- [`Model.count(filter)`](./count.md) devuelve la cantidad de registros coincidentes como `Promise<Result<u64, DbError>>` y acepta `{}` para contar todos los registros.
- [`Page<T>`](./page.md) documenta el tipo de resultado de paginación, que debe importarse explícitamente.
- [`ObjectId`](./models.md#objectid-de-mongodb) es el tipo explícito de identificador para los Models de MongoDB.
- [Modelos de base de datos](./models.md) declaran y validan mapeos explícitos de tablas y columnas relacionales.
- [Migraciones](./migrations.md) explica cómo generar, revisar y aplicar migraciones de schema y seeds.
- [Joins SQL](./joins.md) describen los joins internos y externos y los campos opcionales que requieren en el resultado.
- [Agregaciones](./aggregates.md) describen las proyecciones agregadas, los tipos de resultado y el comportamiento sin coincidencias.
- [`ExecResult`](./exec-result.md) informa las filas afectadas y el ID de la última inserción.
- [`DbError`](./errors.md) contiene un código de error estable y un mensaje legible.
- [Seguridad SQL](./security.md) describe la vinculación de parámetros, el SQL solo literal y el subconjunto de consultas admitido.

## Base de datos integrada y backends de servidor

Tyrus admite SQLite, PostgreSQL y MySQL para operaciones SQL y ORM en runtime mediante la misma API de modelos. MongoDB admite `count`, `findOne`, `findMany` con paginación numerada y por cursor, y las seis mutaciones de Model; los includes de relaciones y las consultas SQL no están disponibles para MongoDB. La paginación de MongoDB ordena por `_id`, y el recuento y la lectura de elementos son operaciones separadas, por lo que las escrituras concurrentes pueden afectar la consistencia entre ellas. El motor SQLite se incluye en las aplicaciones nativas de Tyrus, por lo que los desarrolladores y los usuarios de la aplicación no necesitan instalar SQLite por separado ni ejecutar un servidor de base de datos. La aplicación lee y escribe un archivo SQLite independiente; por eso, el directorio debe permitir la escritura y el archivo debe incluirse en el plan de copias de seguridad. [Descripción general de SQLite](https://www.sqlite.org/about.html)

Cuando `database.backend` es `mongodb`, las instrucciones SQL pasadas a `db.query` se rechazan durante la compilación con `E3306`. La configuración de MongoDB lee `database.connectionEnv` solo en runtime, verifica la conexión con `ping` y devuelve valores `DbError` redactados si falla la conexión. El pool aplica `maxConnections`, `connectTimeoutMs`, `acquireTimeoutMs`, `queryTimeoutMs` e `idleTimeoutMs`; `database.tls.caFile` puede señalar un archivo CA relativo al proyecto. La verificación del certificado y del hostname permanece activa. El pool de MongoDB acepta `maxConnections` (1–100), `connectTimeoutMs`, `acquireTimeoutMs` y `queryTimeoutMs` (1–120.000 ms), e `idleTimeoutMs` (1–86.400.000 ms). `acquireTimeoutMs` limita cuánto espera una operación por un cupo de conexión del runtime de Tyrus y devuelve `ERR_DB_POOL_TIMEOUT` si vence el plazo. Los certificados de cliente y `maxLifetimeMs` no se admiten y se rechazan si se configuran. Los filtros de lectura admiten igualdad, comparación, pertenencia y `or`; `like` usa un patrón que distingue mayúsculas y minúsculas, con `%` y `_` como comodines. Los valores de filtros y mutaciones se comprueban durante la compilación frente a los tipos de los campos declarados en el Model. En runtime, se rechazan los documentos BSON y filtros que superen el límite de 16 MiB de MongoDB con `ERR_DB_DOCUMENT_TOO_LARGE` ([límites de documentos de MongoDB](https://www.mongodb.com/docs/manual/reference/limits/)). Tyrus no traduce SQL a consultas de documentos. Los includes de relaciones en backends distintos de SQLite se rechazan durante la compilación con `E3307`.

El runtime procesa como máximo 32 operaciones de base de datos en paralelo y acepta hasta 128 solicitudes adicionales en la cola. Cuando está llena, la llamada devuelve `ERR_DB_BUSY` para que la aplicación pueda reintentar con una espera progresiva, sin acumular trabajo pendiente sin límite.

Los servidores PostgreSQL y MySQL permanecen fuera de la aplicación. Configura `database.backend` como `postgresql` o `mysql` y asigna a `database.connectionEnv` el nombre de la variable de entorno que contiene la URL de conexión; no se acepta `urlEnv` como alias. En runtime, Tyrus lee esa variable del entorno del proceso o del archivo configurado mediante `security.envFile`; la URL no se incluye en el programa generado ni se escribe en diagnósticos. El bloque opcional `database.pool` acepta `maxConnections` (1–100), `connectTimeoutMs`, `acquireTimeoutMs` y `queryTimeoutMs` (1–120.000 ms cada uno), e `idleTimeoutMs` y `maxLifetimeMs` (1–86.400.000 ms cada uno). Los valores predeterminados son 10 conexiones, 10.000 ms, 5.000 ms, 30.000 ms, 30.000 ms y 1.800.000 ms, respectivamente. Los timeouts de conexión, adquisición y operación devuelven `ERR_DB_CONNECTION_TIMEOUT`, `ERR_DB_POOL_TIMEOUT` y `ERR_DB_QUERY_TIMEOUT`, respectivamente. SQLite rechaza este bloque. MongoDB admite `maxConnections`, `connectTimeoutMs`, `queryTimeoutMs` e `idleTimeoutMs` dentro de los rangos documentados; las opciones no compatibles se rechazan en vez de ignorarse. Las conexiones de servidor exigen por defecto la verificación del certificado TLS y del hostname (`sslmode=verify-full` en PostgreSQL y `ssl-mode=VERIFY_IDENTITY` en MySQL); un modo explícitamente más débil se rechaza con `ERR_DB_TLS_CONFIGURATION`. Para una CA privada, configura `database.tls.caFile` con la ruta relativa al proyecto del certificado de la CA. Para mTLS, configura juntos `database.tls.certFile` y `database.tls.keyFile` con las rutas del certificado de cliente y la clave privada; se valida el par y se utiliza en conexiones PostgreSQL y MySQL. MongoDB admite una CA privada mediante `database.tls.caFile`, pero todavía no admite certificados de cliente. Tyrus mantiene todas las rutas TLS dentro del proyecto y sigue verificando el certificado y el hostname del servidor.

```json
{
  "database": {
    "backend": "postgresql",
    "connectionEnv": "DATABASE_URL",
    "tls": {
      "caFile": "certs/database-ca.pem",
      "certFile": "certs/database-client.pem",
      "keyFile": "certs/database-client-key.pem"
    }
  }
}
```

PostgreSQL admite actualmente booleanos, enteros con signo, números de punto flotante, texto y bytes. MySQL admite `SMALLINT`, `INT`, `BIGINT`, números de punto flotante, texto y bytes; las columnas de resultado MySQL `TINYINT` y `BOOLEAN` todavía no son compatibles. Las inclusiones de relaciones solo funcionan con SQLite; PostgreSQL y MySQL devuelven `ERR_DB_FEATURE_UNSUPPORTED` para ellas. Los valores sin signo que superen el rango de 64 bits con signo y los tipos nativos fuera de estos mapeos devuelven un `DbError` recuperable. PostgreSQL/MySQL admiten migraciones iniciales de Model, nuevas tablas de Model, columnas aditivas, valores predeterminados literales, constraints únicas, claves foráneas opcionales bajo condiciones validadas y archivos SQL manuales identificados por backend. La generación incremental verifica el schema activo frente al snapshot y rechaza cambios destructivos, cambios de definición o casos ambiguos. El estado, la aplicación, la introspección, la comprobación de diferencias y la comparación de solo lectura entre Models y snapshot funcionan en los tres backends SQL; la generación de migraciones destructivas o in-place sigue limitada a SQLite. El build y el Language Server permanecen offline y usan el snapshot local configurado. Los errores recuperables usan `Result`, nunca `throws`.

## Matriz de capacidades de los backends

El runtime asigna los valores de la base de datos a escalares de Tyrus, sin exponer tipos del driver. Usa `i64`, `u64` y `f64` para datos numéricos; los valores `u64` que superan el rango de 64 bits con signo no se pueden vincular a PostgreSQL o MySQL, y `f64` no conserva aritmética decimal exacta. Los tipos nativos de fecha y hora no tienen una correspondencia dedicada en la base de datos; usa una representación de texto explícita o trata `ERR_DB_DECODE_FAILED` cuando un backend devuelve un tipo fuera de las correspondencias admitidas.

| Capacidad | SQLite | PostgreSQL | MySQL |
| --- | --- | --- | --- |
| Sintaxis de parámetros enlazados | `?` | `?` de Tyrus, convertido a `$1`, `$2` y sucesivos | `?` |
| Valores binarios | SQLite `BLOB` ↔ `u8[]` | PostgreSQL `bytea` ↔ `u8[]` | MySQL `BLOB` ↔ `u8[]` |
| Identificadores entre comillas | Comillas dobles; la coincidencia sigue las reglas de identificadores sin distinción entre mayúsculas y minúsculas de SQLite | Comillas dobles; los nombres entre comillas conservan mayúsculas y minúsculas | Los identificadores entre comillas dobles de Tyrus se convierten en acentos graves; el comportamiento de mayúsculas y minúsculas de los nombres de tabla depende de la configuración del servidor |
| Inserciones por lotes | Hasta 500 filas y 999 parámetros enlazados | Hasta 500 filas y 999 parámetros enlazados | Hasta 500 filas y 999 parámetros enlazados |
| Resultado de mutación | `rowsAffected`; `lastInsertRowId` informa el último ID insertado en la conexión | `rowsAffected`; `lastInsertRowId` es `0` | `rowsAffected`; `lastInsertRowId` informa el ID devuelto por la inserción |
| Ejecución por lotes | Una instrucción con varias filas; el backend aplica la atomicidad de la instrucción | Una instrucción con varias filas; el backend aplica la atomicidad de la instrucción | Una instrucción con varias filas; el backend aplica la atomicidad de la instrucción |
| Paginación numerada y por cursor | Disponible; el orden usa `@id`, y `total` se lee con la página en una transacción | Disponible; el orden usa `@id`, y `total` se lee con la página en una transacción `REPEATABLE READ` | Disponible; el orden usa `@id`, y `total` se lee con la página en una transacción `REPEATABLE READ` |
| API pública de transacciones | No disponible; Tyrus usa transacciones internas para lecturas de páginas | No disponible; Tyrus usa transacciones internas para lecturas de páginas | No disponible; Tyrus usa transacciones internas para lecturas de páginas |
| Includes de relaciones | Admitidos, con límites explícitos para colecciones | `E3307` durante la compilación; la protección del runtime devuelve `ERR_DB_FEATURE_UNSUPPORTED` | `E3307` durante la compilación; la protección del runtime devuelve `ERR_DB_FEATURE_UNSUPPORTED` |
| Introspección del schema y comandos de migración | Introspección, generación, estado y aplicación | Generación inicial del Model, tablas nuevas, columnas aditivas seguras, valores predeterminados literales, constraints únicas, claves foráneas opcionales tras validar la compatibilidad, archivos SQL manuales, introspección, estado y aplicación | Generación inicial del Model, tablas nuevas, columnas aditivas seguras, valores predeterminados literales, constraints únicas, claves foráneas opcionales tras validar la compatibilidad, archivos SQL manuales, introspección, estado y aplicación |

Los drivers devuelven `DbError` para tipos nativos de resultado fuera de las correspondencias admitidas de booleano, entero, punto flotante, texto y binario. `db.query` usa marcadores `?` en el código fuente en todos los backends; el runtime solo reescribe la forma de PostgreSQL. Todos los backends aplican el mismo límite conservador de 999 parámetros por instrucción y el máximo de 500 filas por lote.
