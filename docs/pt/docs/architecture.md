---
title: Arquitetura
description: Pipeline do compilador, estrutura do workspace, linkedição do runtime e arquitetura de editores.
---

# Arquitetura

rsts é implementado como um pipeline de compilador nativo. O código fonte passa por lexer, parser, análise semântica, checagem de ownership, lowering para LLVM IR, linkedição com o runtime nativo e compilação para binário de plataforma com `clang-17`.

## Pipeline do Compilador

```text
source.rsts
    |
    v
Lexer -> Parser -> Type Checker -> Borrow Checker -> Codegen -> clang-17 -> native binary
```

O lexer transforma texto fonte em tokens. O parser constrói a AST. O type checker resolve escopos, imports, tipos inferidos, assignability, generics, formatos de objeto e diagnósticos. O borrow checker aplica ownership e borrowing inspirados em Rust. Codegen emite LLVM IR e chama o runtime nativo para console I/O, HTTP, filesystem, prompts, validação e outras APIs standard.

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

`rsts-core` contém lexer, parser, AST, análise semântica, módulos e borrow checker. `rsts-codegen` contém geração de LLVM IR. `rsts-runtime` expõe a ABI nativa linkada aos binários gerados. `rsts-fmt` formata arquivos `.rsts`. `rsts-lsp` compartilha inteligência do compilador com editores. Integrações de editor devem iniciar `rsts lsp` e evitar duplicar regras da linguagem.

## Linkedição do Runtime

Binários gerados linkam a biblioteca estática canônica `target/<profile>/librsts_runtime.a`. Depois de alterar `crates/rsts-runtime`, rode um build do workspace ou `cargo build -p rsts-runtime` antes de compilar programas gerados para que a biblioteca estática seja atualizada.

## Diagnósticos

Diagnósticos devem usar códigos estáveis, ranges de origem precisos, informações relacionadas e mensagens `help:` concretas. A CLI e o Language Server usam a mesma análise semântica para manter consistentes a saída do terminal e a saída do editor.

## Exemplos

Cada novo recurso de linguagem, runtime, biblioteca ou tooling deve ter testes automatizados e um exemplo executável em `../hello-rsts`. A saída do exemplo deve ser autoverificável imprimindo o valor calculado seguido de `console.log("assert:", expectedValue);`.
