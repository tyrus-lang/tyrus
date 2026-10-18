---
title: Primeros Pasos
description: Instala tyrus, crea un pequeño programa y ejecútalo localmente.
---

# Primeros Pasos

tyrus es un lenguaje compilado nativo con sintaxis concisa y reglas estrictas de seguridad. Esta documentación describe el build del repositorio y el flujo local de la CLI para v0.1.0.

## Prerrequisitos

- LLVM 22 y Clang 22.
- La CLI `tyrus` compilada desde este repositorio.

## Compila e Instala el Compilador

<!-- @include: ../../.fragments/docs/install-script.md -->

El script de instalación compila el compilador, el runtime y el Language Server, y luego instala el punto de entrada de la CLI usado por los ejemplos locales.

## Crea un Proyecto

<!-- @include: ../../.fragments/docs/create-project.md -->

`tyrus new` también puede recibir un target explícitamente:

<!-- @include: ../../.fragments/docs/target-api.md -->

Los targets soportados son `script`, `cli` y `api`. El proyecto generado inclui `tyrus.json`, configuración del formatter, configuración del linter y archivos fuente para el target seleccionado.

## Primer Programa

Edita el archivo obligatorio `src/main.tyr`:

<!-- @include: ../../.fragments/docs/first-program.md -->

Ejecútalo con:

<!-- @include: ../../.fragments/docs/run.md -->

La primera línea imprime el valor calculado y la segunda línea imprime el valor esperado para una verificación visual rápida.

## Siguiente Paso

Lee la [vista general de la sintaxis](./syntax.md) para conocer la sintaxis concisa de tyrus y sus comprobaciones nativas de seguridad.
