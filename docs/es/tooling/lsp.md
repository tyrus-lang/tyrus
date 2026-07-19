---
title: Language Server
description: Vista general del soporte de editor mediante el Language Server de tyrus.
---

# Language Server

El Language Server de tyrus ofrece inteligencia compartida de editor para integraciones con VS Code, Neovim, Zed e IntelliJ/WebStorm.

## Recursos

- Diagnósticos
- Hover
- Completion
- Signature help
- Code actions
- Semantic tokens

## Inicia el Server

<!-- @include: ../../.fragments/tooling/lsp-start-server.md -->

El server se comunica por stdio. Las integraciones de editor deben iniciar `tyrus lsp` y depender de los diagnósticos compartidos del compilador en vez de duplicar reglas del lenguaje en cada cliente de editor.

## Diagnósticos y Fixes

Los diagnósticos del compilador y del linter deben preservar códigos estables, rangos precisos, información relacionada y ayuda concreta. Cuando el compilador o linter tenga una edición determinística, el Language Server debe exponerla como code action.
