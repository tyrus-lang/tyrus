---
title: drop
description: Libera um valor com posse antes da saída do escopo.
---

# drop

<SignatureBlock>drop(value: string): void</SignatureBlock>

<SignatureBlock>drop&lt;T&gt;(value: T[]): void</SignatureBlock>

`drop(value)` consome uma `string` ou array local e libera sua alocação imediatamente quando ela existe. Valores estáticos não precisam ser liberados. O binding não pode ser usado depois.

Quando o fluxo de controle tem mais de um caminho possível, o binding só é considerado descartado após o desvio quando todos os caminhos o descartam. Um caminho que mantém o valor disponível impede que o código posterior o trate como seguramente disponível.

<!-- @include: ../../../.fragments/modules/memory/drop.md -->
