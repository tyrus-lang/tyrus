---
title: Primeiros Passos
description: Instale o tyrus, crie um pequeno programa e execute localmente.
---

# Primeiros Passos

tyrus é uma linguagem compilada nativa com sintaxe TypeScript-like e regras de segurança inspiradas em Rust. A documentação atual descreve o build do repositório e o fluxo local da CLI para a v0.1.0.

## Pré-requisitos

- Rust e Cargo instalados pelo `rustup`.
- LLVM 22 e Clang 22.
- A CLI `tyrus` compilada a partir deste repositório.

## Compile o Compilador

<!-- @include: ../../.fragments/docs/cargo-build.md -->

Isso compila os pacotes do repositório. Depois de mudanças no runtime, prefira um build do workspace para regenerar a biblioteca estática do runtime.

## Execute o Script de Instalação Local

<!-- @include: ../../.fragments/docs/install-script.md -->

O script de instalação compila o compilador, o runtime e o Language Server, depois instala o ponto de entrada da CLI usado pelos exemplos locais.

## Crie um Projeto

<!-- @include: ../../.fragments/docs/create-project.md -->

`tyrus new` também pode receber um target explicitamente:

<!-- @include: ../../.fragments/docs/target-api.md -->

Os targets suportados são `script`, `cli` e `api`. O projeto gerado inclui `tyrus.json`, configuração do formatter, configuração do linter e arquivos fonte para o target selecionado.

## Primeiro Programa

Edite o arquivo obrigatório `src/main.tyr`:

<!-- @include: ../../.fragments/docs/first-program.md -->

Execute com:

<!-- @include: ../../.fragments/docs/run.md -->

A primeira linha imprime o valor calculado e a segunda linha imprime o valor esperado para verificação visual rápida.

## Próximo Passo

Leia a [visão geral da sintaxe](./syntax.md) para ver como o tyrus mantém código com formato TypeScript enquanto aplica checagens nativas de segurança.
