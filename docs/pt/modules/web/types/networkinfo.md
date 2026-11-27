---
title: Tipo NetworkInfo
description: Tipo efetivo de conexão, largura de banda, latência e economia de dados.
---

# NetworkInfo

Representa telemetria de conectividade e rede retornada por `getNetworkInfo`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `effectiveType` | `string` | Tipo efetivo da conexão (ex: `"4g"`, `"3g"`). |
| `downlink` | `f64` | Largura de banda estimada para download em megabits por segundo. |
| `rtt` | `i32` | Latência estimada de ida e volta em milissegundos. |
| `saveData` | `boolean` | Verdadeiro se o usuário ativou o modo de economia de dados. |



<!-- @include: ../../../../.fragments/modules/web/types/networkinfo.md -->
