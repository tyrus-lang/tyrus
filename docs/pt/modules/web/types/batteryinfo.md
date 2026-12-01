---
title: Tipo BatteryInfo
description: Carga da bateria e informações sobre o tempo de carregamento.
---

# BatteryInfo

Representa a telemetria da bateria do dispositivo e o status de carregamento retornados por `getBattery`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `level` | `f64` | Nível atual da bateria entre `0.0` (vazia) e `1.0` (cheia). |
| `charging` | `boolean` | True se a bateria do dispositivo estiver carregando no momento. |
| `chargingTime` | `f64` | Tempo estimado restante até carga completa em segundos. |



<!-- @include: ../../../../.fragments/modules/web/types/batteryinfo.md -->
