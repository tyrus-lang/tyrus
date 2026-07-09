---
title: Linter
description: Vista general de comandos, fixes, configuración y diagnósticos de lint de rsts.
---

# Linter

El linter de rsts reporta diagnósticos de estilo, seguridad y arquitectura separados de los errores del compilador.

## Comandos

```bash
rsts lint
rsts lint --fix
rsts lint --format json
rsts lint --max-warnings 0
rsts lint --explain no-unused-variable
rsts lint --init
rsts lint --default
```

`--fix` aplica fixes seguros y determinísticos y luego vuelve a ejecutar linting. `--format json` emite reportes legibles por máquina. `--max-warnings` termina con status distinto de cero cuando el conteo de warnings supera el límite configurado. `--init` fusiona reglas ausentes en `rsts-lint.json`; `--default` redefine el archivo a severidades default.

## Diagnósticos

Los diagnósticos de lint deben usar nombres de regla estables, rangos de origen precisos, ayuda accionable y quick fixes cuando exista una edición determinística.

## Defaults del Target API

Los proyectos creados con `rsts new --target api` reciben defaults de lint orientados a API para que el código HTTP generado siga las convenciones de arquitectura usadas por el compilador y el runtime.
