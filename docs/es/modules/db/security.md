---
title: Seguridad SQL
description: Vinculación de parámetros y superficie SQL admitida por tyrus:db.
---

# Seguridad SQL

`db.exec`, `db.getOne<T>` y `db.getMany<T>` reciben literales de cadena SQL y un literal de array separado para los valores. Cada marcador `?` se vincula como valor mediante la API de sentencias SQLite; los valores de los parámetros nunca se concatenan al texto SQL.

Los marcadores no representan nombres de tablas, nombres de columnas, operadores ni fragmentos SQL. Estas API rechazan las expresiones SQL dinámicas y la concatenación. Si la aplicación necesita un conjunto pequeño de formas de consulta, elige entre alternativas completas de SQL literal en el flujo del programa.

El compilador valida las sentencias admitidas con el snapshot local del schema. `db.exec` admite un único `INSERT`, `UPDATE` o `DELETE` de una tabla; `UPDATE` y `DELETE` requieren `WHERE`. Los métodos de lectura admiten el subconjunto documentado de `SELECT`. No admiten SQL arbitrario, joins ni expresiones calculadas.

En un `SELECT *` de una sola tabla, la generación de código sustituye `*` por los campos escapados de la interfaz de resultado solicitada, para que SQLite devuelva solo las columnas que necesita el decodificador. Las proyecciones explícitas pueden usar alias, pero sus nombres de salida deben coincidir de forma única y exacta con los campos de la interfaz de resultado. Las columnas desconocidas, los campos ausentes o adicionales, los alias ambiguos, las expresiones no admitidas y las cantidades o tipos de parámetros incompatibles se rechazan durante la validación.

Estas restricciones y los parámetros vinculados impiden que los valores de consulta alteren la estructura SQL mediante las API de `tyrus:db`. Valida también la autorización y las reglas de negocio en el código de la aplicación; la validación del schema no determina si quien llama puede acceder a una fila.

Usa [`tyrus db explain-sql`](/es/tooling/cli#comandos-del-schema-de-la-base) con SQL enviado por stdin para inspeccionar el SQL normalizado y los tipos de parámetros inferidos. El comando valida con el snapshot local sin abrir la base, oculta los literales de cadena y numéricos y nunca muestra los valores vinculados.
