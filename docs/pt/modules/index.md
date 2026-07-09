---
title: Módulos Nativos
description: Estrutura da documentação para módulos nativos expostos pelo rsts.
---

# Módulos Nativos

Módulos nativos expõem funcionalidades de runtime por caminhos de import estáveis `rsts:*`.

Módulos nativos são implementados pelo compilador e pelo runtime do rsts. Eles devem ser documentados apenas quando seus imports públicos, tipos, erros e comportamento de code generation estiverem estáveis o suficiente para usuários dependerem deles.

## Padrão de Página de Módulo

Cada módulo nativo deve usar a mesma estrutura de página:

- Página de overview com imports suportados e status de estabilidade.
- Uma página por função pública, método, enum ou tipo exportado.
- Comportamento de erros e diagnósticos quando a API puder falhar.
- Pequenos exemplos executáveis depois que a API estiver estável.

## Módulos Atuais

- [rsts:fs](./fs/)
- [rsts:http](./http/)

## Estabilidade

A árvore de módulos já está disponível para manter links e estrutura de busca estáveis. Páginas individuais de funções ainda podem ser placeholders quando a API de runtime não estiver finalizada.
