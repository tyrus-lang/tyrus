---
title: revealInFolder
description: Abra o gerenciador de arquivos da plataforma no diretório de um caminho através do módulo nativo tyrus:os.
---

# revealInFolder

`revealInFolder` abre o gerenciador de arquivos da plataforma no diretório que contém `path` (ou no próprio `path`, se ele já for um diretório).

<SignatureBlock label="Assinatura">revealInFolder(path: string): void</SignatureBlock>



<!-- @include: ../../../.fragments/modules/os/usage-reveal-in-folder.md -->
::: tip Melhor esforço, não uma seleção garantida
Diferente de uma integração nativa com Explorer/Finder, isto não garante que `path` termine pré-selecionado, nenhuma crate cross-platform expõe isso, e o mecanismo de "selecionar no gerenciador de arquivos" de cada desktop é uma flag de linha de comando diferente e não documentada. Numa máquina headless, ou se nenhum gerenciador de arquivos está registrado, isto é um no-op silencioso em vez de um erro.
:::
