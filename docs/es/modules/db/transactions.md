---
title: Transacciones
description: Handles explícitos de transacción SQL para agrupar operaciones db.query.
---

# Transacciones de base de datos

Usa `db.beginTransaction()` para iniciar una transacción, pasa su handle como `{ transaction }` en el tercer argumento de `db.query` y finaliza con `db.commitTransaction(transaction)` o `db.rollbackTransaction(transaction)`. Cada llamada es asíncrona y devuelve `Promise<Result<T, DbError>>`; gestiona cada resultado con `onfail`, `?` o pattern matching.

`db.beginTransaction()` devuelve `Promise<Result<DbTransaction, DbError>>`; commit y rollback devuelven `Promise<Result<void, DbError>>`. Importa `DbTransaction` desde `tyrus:db` solo cuando lo escribas en una anotación de tipo explícita; los handles inferidos no necesitan un import separado.

## Alcance

El handle de la transacción mantiene las consultas SQL en la misma conexión y transacción para SQLite, PostgreSQL o MySQL. El contexto público de transacción actual se aplica a `db.query`; los métodos de Model todavía no lo aceptan. Las transacciones de MongoDB no están disponibles en esta API.

Las transacciones son explícitas: una secuencia exitosa debe ejecutar commit, mientras que una secuencia con errores debe ejecutar rollback antes de devolver el error. Si se abandona una transacción sin ninguna de estas operaciones, el runtime la revierte cuando se cierra el servicio de base de datos; no uses esto como flujo normal.

El handle es opaco y debe devolverse sin cambios. No es un ID de fila ni un token de seguridad, y las aplicaciones no deben exponerlo a clientes.
