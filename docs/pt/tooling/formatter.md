---
title: Formatador
description: Referência completa dos comandos e da configuração do rsts-fmt.
---

# Formatador

`rsts fmt` formata arquivos fonte `.rsts` a partir da raiz do projeto. O formatter lê `rsts-fmt.json` quando ele existe; toda chave é opcional e chaves omitidas usam o default interno.

## Comandos

```bash
rsts fmt
rsts fmt --check
rsts fmt --stdout src/main.rsts
rsts fmt --init
rsts fmt --default
```

`rsts fmt` reescreve arquivos do projeto no local. `--check` verifica formatação sem escrever arquivos e é o modo adequado para CI. `--stdout` imprime a saída formatada para caminhos explícitos. `--init` cria ou atualiza `rsts-fmt.json` adicionando opções ausentes e preservando valores existentes. `--default` redefine `rsts-fmt.json` para a configuração default completa.

## Configuração de exemplo

```json
{
  "array_expand": "simple",
  "blank_lines": "collapse",
  "blank_lines_around_blocks": true,
  "blank_lines_around_decorations": true,
  "brace_spacing": true,
  "brace_style": "same-line",
  "final_newline": true,
  "indent_style": "spaces",
  "indent_width": 4,
  "imports_sort": true,
  "line_width": 80,
  "object_expand": "simple",
  "pipeline_chain_layout": "line-by-line",
  "quote_style": "double",
  "remove_unused_imports": true,
  "trailing_comma": "es5"
}
```

## Opções

| Opção | Default | Valores | Finalidade |
|-------|---------|---------|------------|
| `array_expand` | `"simple"` | `"simple"`, `"expand-all"` | Controla quando arrays literais são expandidos para múltiplas linhas. |
| `blank_lines` | `"collapse"` | `"collapse"`, `"off"` | Controla linhas em branco entre imports, declarações, statements e blocos de fluxo. |
| `blank_lines_around_blocks` | `true` | `true`, `false` | Adiciona linhas em branco antes e depois de statements de bloco e funções. |
| `blank_lines_around_decorations` | `true` | `true`, `false` | Adiciona separação ao redor de campos decorados em interface/type. |
| `brace_spacing` | `true` | `true`, `false` | Imprime objetos como `{ x: 1 }` ou `{x: 1}`. |
| `brace_style` | `"same-line"` | `"same-line"`, `"next-line"` | Controla chaves de abertura em funções e blocos de controle. |
| `final_newline` | `true` | `true`, `false` | Garante newline final no arquivo. |
| `indent_style` | `"spaces"` | `"spaces"`, `"tab"` | Seleciona espaços ou tabs para indentação. |
| `indent_width` | `4` | inteiro `>= 0` | Número de espaços por nível quando `indent_style` é `"spaces"`. |
| `imports_sort` | `true` | `true`, `false` | Ordena imports por caminho de módulo e mantém imports `rsts:*` primeiro. |
| `line_width` | `80` | inteiro `>= 0` | Expande arrays, objetos, argumentos de chamada e ternários que excedem a largura configurada. |
| `object_expand` | `"simple"` | `"simple"`, `"expand-all"` | Controla quando objetos literais são expandidos para múltiplas linhas. |
| `pipeline_chain_layout` | `"line-by-line"` | `"line-by-line"`, `"inline"` | Controla o layout de chains com mais de um `|>`. |
| `quote_style` | `"double"` | `"double"`, `"single"` | Seleciona aspas preferidas para strings. |
| `remove_unused_imports` | `true` | `true`, `false` | Remove specifiers de import não usados ou declarações inteiras de import não usado. |
| `trailing_comma` | `"es5"` | `"es5"`, `"all"`, `"none"` | Controla vírgulas finais em arrays e objetos multi-line. |

## Campos decorados

`blank_lines_around_decorations` mantém interfaces com muitos validators fáceis de ler.

```typescript
interface ProductFilter {
    @notEmpty()
    query: string;

    @min(5)
    pageSize: i32;
}
```

## Antes e depois

```rsts
import { add } from "./math";
import { readFileSync } from "rsts:fs";
const result = { value:add(1,2),source:readFileSync("README.md","utf8") };
```

```rsts
import { readFileSync } from "rsts:fs";

import { add } from "./math";

const result = {
    value: add(1, 2),
    source: readFileSync("README.md", "utf8"),
};
```

::: tip Use `--check` no CI
`rsts fmt --check` verifica formatação sem escrever arquivos, então é o comando certo para pull requests e pipelines de release.
:::

## Layout de pipeline

`pipeline_chain_layout` é útil para transformações funcionais porque cada etapa continua fácil de escanear.

```typescript
const result = value
    |> normalize
    |> validate(%)
    |> save(%);
```

Defina como `"inline"` quando o projeto preferir chains curtas e compactas.

```typescript
const result = value |> normalize |> validate(%) |> save(%);
```
