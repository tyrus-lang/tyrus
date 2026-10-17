---
title: clipboardWrite
description: Escreva texto na área de transferência do sistema através do módulo nativo tyrus:os.
---

# clipboardWrite

`clipboardWrite` escreve `text` na área de transferência do sistema, substituindo o que estava lá.

<SignatureBlock label="Assinatura">clipboardWrite(text: string): void</SignatureBlock>



<!-- @include: ../../../.fragments/modules/os/usage-clipboard-write.md -->
::: tip Sem área de transferência, sem erro
Numa máquina headless (um runner de CI, um container, um servidor sem sessão gráfica), isto é um no-op silencioso em vez de um erro, não há serviço de área de transferência pra escrever.
:::

::: warning X11: a escrita não é necessariamente durável ainda quando esta chamada retorna
No Linux sob X11 (diferente de Wayland, macOS ou Windows), a área de transferência não é armazenada centralmente pelo sistema operacional, o próprio programa que escreveu continua servindo o conteúdo sob demanda, repassando essa responsabilidade a um processo em segundo plano de vida curta assim que sai. Ler de volta imediatamente depois, no mesmo programa, pode transitoriamente ver como ausente antes dessa transição terminar. Uma colagem real (um humano apertando uma tecla um instante depois) nunca é rápida o bastante pra cair nisso; só uma escrita-depois-leitura automatizada no mesmo instante é.
:::
