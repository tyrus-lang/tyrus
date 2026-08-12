---
title: timingSafeEqual
description: Comparação em tempo constante para dados de mesmo tamanho através de tyrus:crypto.
---

# timingSafeEqual

`timingSafeEqual` compara dados de mesmo tamanho em tempo constante para prevenir ataques de side-channel por timing.

```tyrus
import { timingSafeEqual } from "tyrus:crypto";

const a: u8[] = encodeUtf8("secret");
const b: u8[] = encodeUtf8("secret");
const equal: boolean = timingSafeEqual(a, b);
```

## Assinatura

<SignatureBlock>timingSafeEqual(a: string | u8[], b: string | u8[]): boolean</SignatureBlock>

Tamanhos diferentes retornam `false` imediatamente; a função não oculta o tamanho dos dados.
