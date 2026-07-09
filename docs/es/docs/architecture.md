---
title: Arquitectura
description: Pipeline del compilador, estructura del workspace, enlace del runtime y arquitectura de editores.
---

# Arquitectura

rsts se implementa como un pipeline de compilador nativo. El código fuente pasa por lexer, parser, análisis semántico, comprobación de ownership, lowering a LLVM IR, enlace con el runtime nativo y compilación a binario de plataforma con `clang-17`.

## Pipeline del Compilador

```text
source.rsts
    |
    v
Lexer -> Parser -> Type Checker -> Borrow Checker -> Codegen -> clang-17 -> native binary
```

El lexer transforma texto fuente en tokens. El parser construye la AST. El type checker resuelve scopes, imports, tipos inferidos, assignability, generics, formas de objeto y diagnósticos. El borrow checker aplica ownership y borrowing inspirados en Rust. Codegen emite LLVM IR y llama al runtime nativo para console I/O, HTTP, filesystem, prompts, validación y otras APIs standard.

## Workspace

```text
rsts/
├── crates/
│   ├── rsts-core
│   ├── rsts-codegen
│   ├── rsts-fmt
│   ├── rsts-lsp
│   └── rsts-runtime
├── editors/
│   ├── vscode
│   ├── neovim
│   ├── zed
│   └── tree-sitter-rsts
├── scripts/
│   ├── rsts
│   ├── code
│   └── editors
└── src/main.rs
```

`rsts-core` contiene lexer, parser, AST, análisis semántico, módulos y borrow checker. `rsts-codegen` contiene generación de LLVM IR. `rsts-runtime` expone la ABI nativa enlazada en binarios generados. `rsts-fmt` formatea archivos `.rsts`. `rsts-lsp` comparte inteligencia del compilador con editores. Las integraciones de editor deben iniciar `rsts lsp` y evitar duplicar reglas del lenguaje.

## Enlace del Runtime

Los binarios generados enlazan la biblioteca estática canónica `target/<profile>/librsts_runtime.a`. Después de cambiar `crates/rsts-runtime`, ejecuta un build del workspace o `cargo build -p rsts-runtime` antes de compilar programas generados para que la biblioteca estática se actualice.

## Diagnósticos

Los diagnósticos deben usar códigos estables, rangos de origen precisos, información relacionada y mensajes `help:` concretos. La CLI y el Language Server usan el mismo análisis semántico para mantener consistentes la salida del terminal y la salida del editor.

## Ejemplos

Cada nuevo recurso de lenguaje, runtime, biblioteca o tooling debe tener tests automatizados y un ejemplo ejecutable en `../hello-rsts`. La salida del ejemplo debe ser autoverificable imprimiendo el valor calculado seguido de `console.log("assert:", expectedValue);`.
