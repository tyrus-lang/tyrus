---
title: Primeros Pasos
description: Instala tyrus, crea un pequeño programa y ejecútalo localmente.
---

# Primeros Pasos

tyrus es un lenguaje compilado nativo con sintaxis TypeScript-like y reglas de seguridad inspiradas en Rust. La documentación actual describe el build del repositorio y el flujo local de la CLI para v0.1.0.

## Prerrequisitos

- Rust y Cargo instalados con `rustup`.
- LLVM 22 y Clang 22.
- La CLI `tyrus` compilada desde este repositorio.

## Compila el Compilador

<!-- @include: ../../.fragments/docs/cargo-build.md -->

Esto compila los paquetes del repositorio. Después de cambios en el runtime, prefiere un build del workspace para regenerar la biblioteca estática del runtime.

## Ejecuta el Script de Instalación Local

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

Lee la [vista general de la sintaxis](./syntax.md) para ver cómo tyrus mantiene código con forma de TypeScript mientras aplica comprobaciones nativas de seguridad.
