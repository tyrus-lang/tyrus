---
title: Primeiros Passos
description: Instale o tyrus, crie um pequeno programa e execute localmente.
---

# Primeiros Passos

tyrus é uma linguagem compilada nativa com sintaxe TypeScript-like e regras de segurança inspiradas em Rust. A documentação atual descreve o build do repositório e o fluxo local da CLI para a v0.1.0.

## Pré-requisitos

- Rust e Cargo instalados pelo `rustup`.
- LLVM 17 e Clang 17.
- A CLI `tyrus` compilada a partir deste repositório.

## Compile o Compilador

```bash
cargo build --release
```

Isso compila os pacotes do repositório. Depois de mudanças no runtime, prefira um build do workspace para regenerar a biblioteca estática do runtime.

## Execute o Script de Instalação Local

```bash
./scripts/tyrus
```

O script de instalação compila o compilador, o runtime e o Language Server, depois instala o ponto de entrada da CLI usado pelos exemplos locais.

## Crie um Projeto

```bash
tyrus new hello-tyrus
cd hello-tyrus
tyrus run
```

`tyrus new` também pode receber um target explicitamente:

```bash
tyrus new hello-api --target api
```

Os targets suportados são `script`, `cli` e `api`. O projeto gerado inclui `tyrus.json`, configuração do formatter, configuração do linter e arquivos fonte para o target selecionado.

## Primeiro Programa

Edite o arquivo obrigatório `src/main.tyr`:

```tyrus
function add(left: i32, right: i32): i32 {
    return left + right;
}

const main = (): void => {
    console.log(add(20, 22)); // 42
    console.log("assert:", 42);
};
```

Execute com:

```bash
tyrus run
```

A primeira linha imprime o valor calculado e a segunda linha imprime o valor esperado para verificação visual rápida.

## Próximo Passo

Leia a [visão geral da sintaxe](./syntax.md) para ver como o tyrus mantém código com formato TypeScript enquanto aplica checagens nativas de segurança.
