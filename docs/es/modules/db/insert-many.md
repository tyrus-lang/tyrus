---
title: insertMany
description: Inserta un lote limitado de registros del modelo.
---

# Model.insertMany

Llama a `User.insertMany(rows)` en un modelo importado para insertar varios registros en una sola operación del backend. Todas las filas deben proporcionar los mismos campos en el mismo orden. Los backends SQL enlazan los valores como parámetros, y un error de constraint rechaza la operación con un `DbError` recuperable.

El tipo de retorno es `Promise<Result<ExecResult, DbError>>`; espera la llamada antes de usar el `Result`. El lote debe contener de 1 a 500 documentos. SQLite, PostgreSQL y MySQL usan el límite conservador de Tyrus de 999 parámetros SQL enlazados, por lo que el límite efectivo de filas es `min(500, floor(999 / cantidadDeCampos))`; por ejemplo, las filas con seis campos proporcionados permiten como máximo 166 registros por llamada. MongoDB envía documentos BSON en lugar de parámetros SQL, así que este límite no se aplica; admite hasta 500 documentos, sujeto al límite BSON de 16 MiB por documento.

Las columnas obligatorias, no nullable y sin default en la base de datos deben proporcionarse en todas las filas. Se pueden omitir las columnas nullable, las columnas con default en el snapshot local de la base de datos y la única clave primaria `@id` del modelo. La clave primaria omitida solo se genera cuando el schema de la tabla configurada define una identidad o un valor default.

Los backends SQL ejecutan el lote como una sola sentencia. MongoDB valida todos los documentos antes de enviarlos y usa una operación de inserción ordenada, pero un error del servidor aún puede dejar documentos insertados antes del fallo; `insertMany` no garantiza rollback entre backends. El `ExecResult` devuelto no contiene una lista de identificadores generados: `lastInsertRowId` sigue el comportamiento de cada backend documentado en [ExecResult](./exec-result.md), y PostgreSQL y MongoDB devuelven `0` para los lotes. Consulta los registros por un campo único cuando la aplicación necesite recuperarlos.

Este fragmento supone un modelo `User` importado con un campo `email`.

<!-- @include: ../../../.fragments/modules/db/insert-many/example.md -->

Usa [`Model.insertOne(data)`](./insert-one.md) para insertar un único registro.
