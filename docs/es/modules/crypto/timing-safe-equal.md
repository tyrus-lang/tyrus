---
title: timingSafeEqual
description: Comparación en tiempo constante para datos del mismo tamaño a través de tyrus:crypto.
---

# timingSafeEqual

`timingSafeEqual` compara datos del mismo tamaño en tiempo constante para prevenir ataques de side-channel por timing.

<SignatureBlock>timingSafeEqual(a: string | u8[], b: string | u8[]): boolean</SignatureBlock>



```tyrus
import { timingSafeEqual } from "tyrus:crypto";

const a: u8[] = encodeUtf8("secret");
const b: u8[] = encodeUtf8("secret");
const equal: boolean = timingSafeEqual(a, b);
```
Los tamaños diferentes devuelven `false` inmediatamente; la función no oculta el tamaño de los datos.
