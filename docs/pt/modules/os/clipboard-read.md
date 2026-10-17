---
title: clipboardRead
description: Leia o texto atual da área de transferência do sistema através do módulo nativo tyrus:os.
---

# clipboardRead

`clipboardRead` lê o texto atual da área de transferência do sistema.

<SignatureBlock label="Assinatura">clipboardRead(): string?</SignatureBlock>



<!-- @include: ../../../.fragments/modules/os/usage-clipboard-read.md -->
Devolve ausência, não um erro, se a área de transferência está vazia, contém conteúdo que não é texto (uma imagem, uma lista de arquivos), ou não pode ser alcançada (sem serviço de área de transferência, ex.: uma máquina headless). Veja [`clipboardWrite`](./clipboard-write.md) para uma ressalva relacionada de timing específica do X11 ao ler de volta um valor que este mesmo programa acabou de escrever.
