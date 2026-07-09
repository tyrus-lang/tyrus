---
title: Formateador
description: Vista general del formatter de rsts y de la configuración de formato.
---

# Formateador

El formatter de rsts normaliza archivos fuente según la configuración del proyecto.

## Configuración

Las opciones de formato están documentadas en el archivo `RSTS-FMT.md` del repositorio y deben reflejarse aquí conforme el sitio de documentación madure.

## Comandos

```bash
rsts fmt
rsts fmt --check
rsts fmt --stdout src/main.rsts
rsts fmt --init
rsts fmt --default
```

`--check` reporta si los archivos ya están formateados. `--stdout` imprime la salida formateada para rutas explícitas. `--init` agrega opciones ausentes a `rsts-fmt.json` preservando valores existentes. `--default` redefine `rsts-fmt.json` a valores default.

## Status

El formatter forma parte del tooling del repositorio y debe seguir documentado junto con `RSTS-FMT.md` hasta que el sitio se convierta en la referencia canónica orientada al usuario.
