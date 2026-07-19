---
title: Language Server
description: Visão geral do suporte de editor pelo Language Server do tyrus.
---

# Language Server

O Language Server do tyrus fornece inteligência compartilhada de editor para integrações com VS Code, Neovim, Zed e IntelliJ/WebStorm.

## Recursos

- Diagnósticos
- Hover
- Completion
- Signature help
- Code actions
- Semantic tokens

## Inicie o Server

<!-- @include: ../../.fragments/tooling/lsp-start-server.md -->

O server se comunica por stdio. Integrações de editor devem iniciar `tyrus lsp` e depender dos diagnósticos compartilhados do compilador em vez de duplicar regras da linguagem em cada cliente de editor.

## Diagnósticos e Fixes

Diagnósticos do compilador e do linter devem preservar códigos estáveis, ranges precisos, informações relacionadas e ajuda concreta. Quando o compilador ou linter tiver uma edição determinística, o Language Server deve expô-la como code action.
