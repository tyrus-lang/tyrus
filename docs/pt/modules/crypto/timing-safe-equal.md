---
title: timingSafeEqual
description: Comparação em tempo constante para dados de mesmo tamanho através de tyrus:crypto.
---

# timingSafeEqual

`timingSafeEqual` compara dados de mesmo tamanho em tempo constante para prevenir ataques de side-channel por timing.

<SignatureBlock>timingSafeEqual(a: string | u8[], b: string | u8[]): boolean</SignatureBlock>



```tyrus
import { timingSafeEqual } from "tyrus:crypto";

const a: u8[] = encodeUtf8("secret");
const b: u8[] = encodeUtf8("secret");
const equal: boolean = timingSafeEqual(a, b);
```
Tamanhos diferentes retornam `false` imediatamente; a função não oculta o tamanho dos dados.
