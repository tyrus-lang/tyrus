---
title: Arquitectura
description: Pipeline del compilador, estructura del workspace, enlace del runtime y arquitectura de editores.
---

# Arquitectura

tyrus se implementa como un pipeline de compilador nativo. El código fuente pasa por lexer, parser, análisis semántico, comprobación de ownership, lowering a LLVM IR, enlace con el runtime nativo y compilación a binario de plataforma con `clang`.

## Pipeline del Compilador

<!-- @include: ../../.fragments/docs/architecture/compiler-pipeline.md -->

El lexer transforma texto fuente en tokens. El parser construye la AST. El type checker resuelve scopes, imports, tipos inferidos, assignability, generics, formas de objeto y diagnósticos. El borrow checker aplica las reglas de ownership y borrowing. Codegen emite LLVM IR y llama al runtime nativo para console I/O, HTTP, filesystem, prompts, validación y otras APIs standard.

## Workspace

<!-- @include: ../../.fragments/docs/architecture/workspace.md -->

`tyrus-core` contiene lexer, parser, AST, análisis semántico, módulos y borrow checker. `tyrus-codegen` contiene generación de LLVM IR. `tyrus-runtime` expone la ABI nativa enlazada en binarios generados. `tyrus-fmt` formatea archivos `.tyr`. `tyrus-lsp` comparte inteligencia del compilador con editores. Las integraciones de editor deben iniciar `tyrus lsp` y evitar duplicar reglas del lenguaje.

## Enlace del Runtime

Los binarios generados enlazan la biblioteca estática canónica `target/<profile>/libtyrus_runtime.a`. Después de cambiar el runtime, ejecuta el script de build del repositorio antes de compilar programas generados para actualizar la biblioteca estática.

## Diagnósticos

Los diagnósticos deben usar códigos estables, rangos de origen precisos, información relacionada y mensajes `help:` concretos. La CLI y el Language Server usan el mismo análisis semántico para mantener consistentes la salida del terminal y la salida del editor.

## Ejemplos

Cada nuevo recurso de lenguaje, runtime, biblioteca o tooling debe tener tests automatizados y un ejemplo ejecutable en `../hello-tyrus`. La salida del ejemplo debe ser autoverificable imprimiendo el valor calculado seguido de `console.log("assert:", expectedValue);`.
