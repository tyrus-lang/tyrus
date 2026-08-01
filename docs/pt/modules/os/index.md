---
title: tyrus:os
description: Identificação multiplataforma do sistema operacional baseada no runtime do tyrus.
---

# tyrus:os

`tyrus:os` expõe informações multiplataforma sobre o sistema operacional em que o binário compilado está rodando: plataforma, arquitetura, hostname, versão do kernel, locale e a constante de fim de linha. É somente leitura e puramente informativo — informações no nível do processo (`pid`, `cwd()`, `memoryUsage()`, etc.) ficam no global embutido `process`, documentado em [Variáveis de Ambiente](../../docs/environment.md).

## Imports

<!-- @include: ../../../.fragments/modules/os/imports.md -->

## Funções e Constantes

| Export | Assinatura | Finalidade |
|--------|------------|------------|
| `platform` | `() => OsPlatform` | A plataforma alvo: `OsPlatform.Linux`, `.MacOS`, `.Windows`, ou `.Other`. |
| `arch` | `() => OsArch` | A arquitetura de CPU alvo: `OsArch.X86_64`, `.Aarch64`, `.X86`, `.Arm`, ou `.Other`. |
| `EOL` | `string` | A constante nativa de fim de linha: `"\r\n"` no Windows, `"\n"` nos demais. |
| `hostname` | `() => string` | O hostname de rede da máquina. |
| `release` | `() => string` | A versão de release/build do kernel (ex.: `"6.8.0-generic"`). |
| `systemName` | `() => string` | O nome do sistema no padrão POSIX (`uname -s`): `"Linux"`, `"Darwin"`, ou `"Windows"`. |
| `locale` | `() => string` | O código de locale atual (ex.: `"en-US"`, `"pt-BR"`). |
| `language` | `() => string` | O subtag de idioma do locale atual (ex.: `"en"`, `"pt"`). |

`platform()` e `arch()` refletem o alvo para o qual este binário foi compilado, não um palpite em tempo de execução. `systemName()` deliberadamente não é o nome da distribuição Linux que `release`/`hostname` poderiam sugerir — é o nome POSIX do próprio kernel, equivalente ao `os.type()` do Node.

::: tip Valores não resolvidos nunca abortam o programa
`hostname()`, `release()`, e `systemName()` caem para `"unknown"` se o sistema operacional não reportar um valor. `locale()` e `language()` caem para `"und"` — o subtag padrão de "locale indeterminado" — se o locale reportado pelo SO não puder ser lido. Nenhuma dessas funções pode falhar o programa como um erro de filesystem falharia.
:::

`EOL` é uma constante nativa, não uma chamada de função: ela resolve para um valor fixo quando o próprio compilador foi construído, então referenciá-la nunca envolve uma consulta em tempo de execução.

## Exemplo

<!-- @include: ../../../.fragments/modules/os/example.md -->
