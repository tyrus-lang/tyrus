---
title: Playground
description: Escreva, compile e execute código tyrus diretamente no navegador.
---

# Playground

O Tyrus Playground é um editor web para escrever, compilar e executar código tyrus sem precisar instalar nada localmente. Ele compila seu código para WebAssembly no servidor e o executa em um Web Worker sandboxed no navegador.

## Acesso

Abra [playground.tyruslang.org](https://playground.tyruslang.org) em qualquer navegador moderno.

## Funcionalidades

- **Monaco Editor** com syntax highlighting customizado para Tyrus.
- **Temas escuro e claro** via botão de alternância.
- **Exemplos pré-carregados** (Hello World, Fibonacci, Match, Loops, Const, Enums).
- **Ctrl+Enter** para compilar e executar.
- **Painel de saída** mostrando stdout, stderr e erros de compilação.
- **Links de compartilhamento** via URLs curtas (`/s/{shortId}`).

## Como Funciona

1. Você escreve código no editor.
2. Clicar em **Run** envia o código para o backend.
3. O backend compila para WebAssembly usando `tyrus build --compile-target wasm`.
4. O binário WASM é carregado em um Web Worker sandboxed.
5. O Worker executa o código e captura stdout/stderr.
6. A saída é exibida no painel de saída.

## Limitações

- O código é limitado a 8 KB.
- A execução é limitada a 5 segundos.
- A memória WASM é limitada a 8 MB.
- Módulos de sistema de arquivos, rede e SO estão indisponíveis no sandbox.
- A compilação tem limite de 5 requisições por minuto por IP.
