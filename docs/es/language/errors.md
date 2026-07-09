---
title: Errores y Diagnósticos
description: Cómo rsts reporta diagnósticos del compilador, linter, runtime y editor.
---

# Errores y Diagnósticos

Los diagnósticos de rsts usan códigos estables, rangos de origen precisos y ayuda accionable siempre que sea posible.

## Diagnósticos del Compilador

Los diagnósticos del compilador son emitidos por el análisis semántico compartido usado tanto por la CLI como por el Language Server.

Los errores del compilador deben apuntar al token, expresión, declaración o inicializador de origen que causó el problema. Cuando existe una corrección objetiva, los diagnósticos deben incluir ayuda accionable y el Language Server debe exponer un quick fix correspondiente.

## Diagnósticos del Linter

El linter reporta problemas de estilo y arquitectura por separado de los errores del compilador.

```bash
rsts lint
rsts lint --fix
rsts lint --format json
```

## Fallos de Runtime

Los programas generados escriben fallos de runtime en stderr y terminan con status distinto de cero.

Los fallos de runtime incluyen comprobaciones de seguridad insertadas, como overflow aritmético, división por cero, narrowing inválido, unwrap inválido de `null` y fallos de validación. La salida normal del programa permanece en stdout.

## Diagnósticos del Editor

Los diagnósticos del editor vienen del Language Server. Las integraciones de VS Code, Neovim, Zed e IntelliJ/WebStorm deben compartir la misma inteligencia del compilador y del linter en vez de duplicar reglas del lenguaje en cada cliente de editor.
