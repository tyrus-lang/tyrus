---
title: Ejemplos de la API de Runtime
description: Ejemplos prácticos de tyrus con interfaces, validators, pattern matching, pipelines y módulos nativos.
---

# Ejemplos de la API de Runtime

Estos ejemplos muestran el estilo esperado en programas tyrus: sintaxis TypeScript-like, tipos explícitos cuando ayudan a la lectura, módulos de runtime nativos y semántica de seguridad basada en Rust.

## Interface y validators

<!-- @include: ../.fragments/api-examples/interface-and-validators.md -->

Validator decorations se verifican en tiempo de compilación para valores literales y en runtime para valores dinámicos.

## Pattern matching

<!-- @include: ../.fragments/api-examples/pattern-matching.md -->

`match` sobre conjuntos cerrados se verifica por exhaustividad.

## Operador pipeline

<!-- @include: ../.fragments/api-examples/pipeline-operator.md -->

El placeholder `%` marca dónde se pasa el valor del pipeline a la siguiente llamada.

## Módulo de archivos

<!-- @include: ../.fragments/api-examples/file-module.md -->

`tyrus:fs` está implementado por el runtime nativo, no por Node.js.

## Controller HTTP

<!-- @include: ../.fragments/api-examples/http-controller.md -->

Las reglas de lint para API prefieren `HttpStatus`, exigen que caminos exitosos del controller envíen respuesta y mantienen separadas las capas route, controller, service y repository.

## Helpers CLI

<!-- @include: ../.fragments/api-examples/cli-helpers.md -->

UI chrome de terminal va a stderr para mantener stdout útil para salida de datos.
