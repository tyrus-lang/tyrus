---
title: insertMany
description: Inserta atómicamente un lote limitado de registros del modelo.
---

# Model.insertMany

Llama a `User.insertMany(rows)` en un modelo importado para insertar varios registros en una sola instrucción SQL. Todas las filas deben proporcionar los mismos campos en el mismo orden. Los valores se enlazan como parámetros, y un error de constraint rechaza la instrucción con un `DbError` recuperable.

El tipo de retorno es `Promise<Result<ExecResult, DbError>>`; espera la llamada antes de usar el `Result`. El lote debe contener de 1 a 500 filas y no puede superar el límite conservador de 999 parámetros enlazados de Tyrus. El límite efectivo de filas es `min(500, floor(999 / cantidadDeCampos))`; por ejemplo, las filas con seis campos proporcionados permiten como máximo 166 registros por llamada.

Las columnas obligatorias, no nullable y sin default en la base de datos deben proporcionarse en todas las filas. Se pueden omitir las columnas nullable, las columnas con default en el snapshot local de la base de datos y la única clave primaria `@id` del modelo. La clave primaria omitida solo se genera cuando el schema de la tabla configurada define una identidad o un valor default.

Este fragmento supone un modelo `User` importado con un campo `email`.

<!-- @include: ../../../.fragments/modules/db/insert-many/example.md -->

Usa [`Model.insertOne(data)`](./insert-one.md) para insertar un único registro.
