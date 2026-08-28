---
title: drop
description: Libera un valor con propiedad antes de salir del ámbito.
---

# drop

<SignatureBlock>drop(value: string): void</SignatureBlock>

<SignatureBlock>drop&lt;T&gt;(value: T[]): void</SignatureBlock>

`drop(value)` consume un `string` o array local y libera su asignación inmediatamente cuando existe. Los valores estáticos no necesitan liberación. El binding no puede usarse después.

Cuando el flujo de control tiene más de una ruta posible, el binding solo se considera descartado después de la bifurcación cuando todas las rutas lo descartan. Una ruta que mantiene el valor disponible impide que el código posterior lo trate como disponible con seguridad.

<!-- @include: ../../../.fragments/modules/memory/drop.md -->
