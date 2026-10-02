---
title: Registro automático de rutas
description: Descubra y registre plugins de ruta en `src/routes/`.
---

# Registro automático de rutas

En un proyecto de API, el entrypoint de Tyrus descubre recursivamente los módulos de ruta dentro de `src/routes/`. Cada módulo de ruta puede declarar un export default con la firma `(router: HttpRouter) => void`; Tyrus lo llama con el router de la aplicación cuando se ejecuta `createRouter()`, antes de que el servidor empiece a escuchar. No hace falta crear `index.tyr` ni importar cada ruta.

<!-- @include: ../../../.fragments/modules/http/automatic-routes.md -->

## Discovery rules

Un archivo `.tyr` en `src/routes/` sin export default se trata como módulo auxiliar y no se invoca. Un export default en esa carpeta debe coincidir con la firma del plugin de ruta o el proyecto falla al cargarse. Los archivos terminados en `.test.tyr` se excluyen de la detección.

Los exports default fuera de `src/routes/` nunca se registran automáticamente. Importe e invoque esos módulos explícitamente cuando haga falta.
