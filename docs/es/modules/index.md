---
title: Módulos Nativos
description: Estructura de documentación para módulos nativos expuestos por rsts.
---

# Módulos Nativos

Los módulos nativos exponen funcionalidad de runtime mediante rutas de import estables `rsts:*`.

Los módulos nativos son implementados por el compilador y el runtime de rsts. Deben documentarse solo cuando sus imports públicos, tipos, errores y comportamiento de code generation sean lo suficientemente estables para que los usuarios dependan de ellos.

## Patrón de Página de Módulo

Cada módulo nativo debe usar la misma estructura de página:

- Página de overview con imports soportados y status de estabilidad.
- Una página por función pública, método, enum o tipo exportado.
- Comportamiento de errores y diagnósticos cuando la API pueda fallar.
- Pequeños ejemplos ejecutables cuando la API sea estable.

## Módulos Actuales

- [rsts:fs](./fs/)
- [rsts:http](./http/)

## Estabilidad

El árbol de módulos ya está disponible para mantener links y estructura de búsqueda estables. Las páginas individuales de funciones todavía pueden ser placeholders cuando la API de runtime no esté finalizada.
