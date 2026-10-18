---
title: Changelog
description: Notas de release para mudanças de linguagem, compilador, runtime, tooling e documentação do tyrus.
---

# Changelog

O changelog resume mudanças visíveis ao usuário por release. Ele deve cobrir sintaxe da linguagem, type checking, borrow checking, comportamento de runtime, comandos da CLI, regras do formatter, regras do linter, comportamento do LSP, módulos nativos, templates de projeto gerados e atualizações de documentação.

## v0.1.0

Target inicial de documentação para a linguagem e o tooling do tyrus.

### Documentação

- Adicionado o site de documentação com VitePress, dark theme por default e toggle de tema controlado pelo usuário.
- Adicionado inglês como locale default da documentação, com rotas em português brasileiro e espanhol preparadas para conteúdo localizado.
- Adicionada metadata de versão para builds de documentação atuais e arquivados futuros.
- Adicionadas páginas para fundamentos da linguagem, módulos nativos, tooling, exemplos e manutenção da documentação.

### Tooling

- Documentados os pontos de entrada da CLI, formatter, linter e Language Server.
- Adicionada validação de CI para o build da documentação.

### Runtime e Linguagem

- Documentado o comportamento estável e experimental atual sem declarar compatibilidade completa com outras linguagens.
