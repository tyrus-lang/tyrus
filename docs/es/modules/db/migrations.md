---
title: Migraciones
description: Generar y revisar migraciones y aplicar migraciones de los backends SQL y seeds con nombre.
---

# Migraciones de bases de datos

Las migraciones de Tyrus son archivos SQL numerados que el desarrollador revisa antes de aplicarlos. Los builds y las conexiones normales a la base nunca crean ni aplican migraciones automáticamente. Consulta [Comandos de schema de la base](../../../tooling/cli.md#comandos-del-schema-de-la-base) para ver la referencia completa de la CLI.

## Generar y revisar

`tyrus db migrate generate <name>` crea una migración inicial a partir de los Models del proyecto cuando la base configurada no existe. Las migraciones generadas validan cada `@foreignKey` contra los Models del proyecto en un schema inicial o contra el catálogo SQLite actual en cambios incrementales. Las migraciones iniciales también exigen tipos compatibles en los campos del Model; las incrementales comprueban la afinidad de tipos SQLite. Ambas verifican la tabla y las columnas de destino y su unicidad, incluidas las claves compuestas y los índices únicos, en el schema SQLite reproducido. La validación de identificadores SQLite en los snapshots no distingue mayúsculas de minúsculas, pero el snapshot conserva la grafía informada por la base. Para una base existente, requiere un snapshot actualizado del schema y puede crear tablas para Models nuevos, añadir columnas opcionales o columnas con valores predeterminados literales y reconstruir una tabla cuando un Model elimina columnas o cambia la clave primaria, constraints `@unique` o claves foráneas salientes. Las reconstrucciones copian los valores conservados y restauran los índices personalizados, los triggers de la tabla y las views desde el catálogo de schema de SQLite. Antes de guardar el SQL generado, la CLI lo reproduce en una copia en memoria del schema SQLite y valida las views y los triggers resultantes; las views y los triggers sin relación con la columna eliminada no bloquean la eliminación, pero las dependencias que fallen o hagan referencia a un campo eliminado de un trigger requieren una migración manual. La generación también se rechaza cuando una columna eliminada se usa en un índice, cuando otra tabla referencia la tabla reconstruida o cuando adiciones simultáneas impiden conservar los datos de forma segura. La aplicación de un cambio de clave o clave foránea puede fallar si los registros existentes lo infringen; en ese caso, la transacción SQLite se revierte. Los cambios en definiciones de columnas existentes requieren una migración escrita manualmente. El comando guarda un archivo SQL numerado y nunca modifica la base. Los nombres como `initial_schema` de los ejemplos son ilustrativos; sustitúyelos por un nombre descriptivo para tu migración o seed.

La comparación de migrations de Model sigue las reglas de SQLite que no distinguen mayúsculas de minúsculas para los nombres de tablas y columnas, incluidos los destinos de claves foráneas y los mapeos físicos de columnas. Dos Models o campos no pueden mapear nombres que solo se diferencian por mayúsculas y minúsculas.

## Flujo habitual

Para una base existente, modifica el Model, compáralo con la base activa y el snapshot actual, genera una migración, revisa el archivo SQL numerado en `db/migrations/`, aplícala y actualiza el snapshot. En el ejemplo, `add_profile` es un nombre elegido por el desarrollador. Para una base nueva, genera una migración inicial a partir de los Models, revisa y aplica el archivo y luego ejecuta `tyrus db introspect` para crear el snapshot.

<!-- @include: ../../../.fragments/modules/db/migrations/workflow.md -->

<!-- @include: ../../../.fragments/modules/db/migrations/commands.md -->

Inspecciona y edita el SQL generado antes de aplicarlo. Se rechazan los mapeos de tipos SQLite que puedan perder valores; los campos `u8[]` del modelo se mapean a columnas SQLite `BLOB` y al tipo lógico de snapshot `bytes`. Después de que una migración cambie el schema, ejecuta `tyrus db introspect` para actualizar el snapshot local que usan el compilador y el Language Server.

## Aplicar y seguir las migraciones

`tyrus db migrate status` enumera los archivos aplicados y pendientes sin modificar SQLite, PostgreSQL o MySQL. `tyrus db migrate apply` aplica las migraciones PostgreSQL en una sola transacción y registra el checksum de cada archivo en `_tyrus_migrations`; en MySQL, guarda el estado de recuperación `started` antes de cada migración, porque el DDL puede confirmar implícitamente. Las aplicaciones concurrentes en PostgreSQL usan un bloqueo advisory ligado a la transacción y en MySQL usan un bloqueo con nombre. PostgreSQL revierte un lote fallido. Si falla una migración MySQL, inspecciona la base y el archivo antes de reintentar; la entrada incompleta del historial impide la reaplicación automática. Los archivos aplicados no se pueden editar ni eliminar, y no existe un comando de downgrade automático.

## Migraciones iniciales de PostgreSQL y MySQL

Para PostgreSQL y MySQL, `tyrus db migrate generate <name>` crea una migración inicial a partir de los Models del proyecto sin conectarse a la base de datos. El generador admite campos de enteros con signo, punto flotante, texto y arrays de bytes, campos obligatorios y opcionales, valores predeterminados literales admitidos por el backend, claves primarias, constraints únicas y relaciones `@foreignKey` validadas. Las claves primarias enteras de PostgreSQL reciben generación de identidad; las de MySQL reciben `AUTO_INCREMENT`, y las tablas MySQL generadas usan InnoDB. El generador rechaza tipos sin soporte, claves o valores predeterminados de texto/binarios en MySQL, Models con `@timestamps` y nuevas generaciones de Model cuando ya existe un archivo de migración. Usa `tyrus db migrate create <name>` para crear un archivo SQL identificado por backend y escribir manualmente las migraciones posteriores. `status` y `apply` también admiten PostgreSQL y MySQL; la introspección y la comprobación de diferencias siguen siendo exclusivas de SQLite.

## Seeds

Los seeds SQL con nombre se guardan en `db/seeds/` y usan `tyrus db seed create`, `status` y `apply`. Aplica las migraciones antes de los seeds. La CLI registra cada seed aplicado y rechaza cambios en su checksum; usa un nuevo archivo de seed para cambios de datos posteriores. Escribe instrucciones idempotentes porque un lote fallido se puede volver a ejecutar.
