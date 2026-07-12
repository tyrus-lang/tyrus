---
title: VS Code
description: Experiência de edição do rsts no VS Code com diagnósticos, completion, hover, inlay hints, semantic tokens e Quick Fixes.
---

# VS Code

A extensão do VS Code é um cliente para o servidor compartilhado `rsts lsp`. Ela deve parecer uma experiência nativa de linguagem mantendo regras semânticas no compilador e no Language Server.

## Instalar e abrir

Faça build ou instale a extensão a partir de `editors/vscode`, depois abra um projeto que contém arquivos `.rsts`.

```bash
cd editors/vscode
npm run package
code --install-extension rsts-language-support-*.vsix
```

A extensão se seleciona automaticamente como formatter padrão para arquivos `.rsts` e habilita a formatação ao salvar. Esses defaults não adicionam entradas ao `settings.json`, e configurações explícitas do usuário ou workspace têm precedência. Abra Settings com `Ctrl+,` e pesquise `rsts`, ou pesquise `@ext:rsts.rsts-language-support` para mostrar apenas as configurações da extensão.

O logotipo do rsts identifica a extensão na tela Extensions, e arquivos `.rsts` expõem o ícone da linguagem rsts no Explorer. Um tema de ícones de arquivo de terceiros pode substituir intencionalmente ícones fornecidos pelas linguagens pela própria arte.

::: tip Inteligência compartilhada
VS Code, Neovim, Zed e IntelliJ/WebStorm devem receber os mesmos diagnósticos e code intelligence de `rsts lsp`.
:::

## Diagnósticos

Diagnósticos do compilador e do linter aparecem como squiggles no editor e no painel Problems. Por padrão, a extensão também adiciona um fundo translúcido à linha inteira: vermelho para erros e amarelo para warnings. O squiggle e seu range preciso de origem permanecem visíveis.

Defina `rsts.diagnostics.highlightWholeLine` como `false` no `settings.json` para desativar o fundo da linha inteira sem alterar os diagnósticos. Como alternativa, pressione `Ctrl+,`, pesquise `rsts`, localize **Rsts › Diagnostics: Highlight Whole Line** e desmarque a caixa.

```rsts
const maxUsers: u32 = "100"; // [!code error]
let retries: i32 = 3; // [!code warning]
console.log(retries);
```

Feedback esperado no editor:

| Origem | Severidade | Exemplo |
|--------|------------|---------|
| Compilador | Error | `expected i32, found string` |
| Linter | Warning | `retries is never reassigned` |
| Schema de formatter/lint config | Error ou warning | Chaves desconhecidas ou inválidas em `rsts-fmt.json` e `rsts-lint.json`. |

## Completion

Completion inclui símbolos locais, símbolos importados, exports de módulos nativos, keywords, tipos primitivos, validator decorators, campos de objeto e membros de arrays, strings, `RegExp`, `HttpRouter`, `HttpStatus` e `HttpError`.

```rsts
import { HttpStatus } from "rsts:http";

reply.status(HttpStatus.); // [!code focus]
```

## Hover e Signature Help

Hover mostra tipos inferidos, assinaturas de imports nativos, campos de interface, documentação de validators e diagnósticos. Signature help mostra nomes de parâmetros e o argumento ativo durante o preenchimento de uma chamada.

```rsts
import { readFileSync } from "rsts:fs";

const contents = readFileSync("README.md", "utf8");
```

::: details Exemplo de hover
```text
readFileSync: (path: string, encoding: string) => string
```
:::

## Inlay hints

O Language Server fornece inlay hints de nomes de parâmetros e tipos inferidos.

```rsts
const names = ["Ada", "Grace"];
sendEmail("ada@example.com", "Welcome");
```

Hints esperados:

```text
const names: string[] = ["Ada", "Grace"];
sendEmail(to: "ada@example.com", subject: "Welcome");
```

## Quick Fixes

Quick Fixes ficam disponíveis quando a edição é determinística.

```diff
- let retries: i32 = 3;
+ const retries: i32 = 3;
```

Exemplos incluem importar um símbolo ausente, remover imports não usados e aplicar `prefer-const`.

## Semantic highlighting

Semantic tokens melhoram a coloração de símbolos, tipos primitivos, tipos nativos, interfaces, type aliases, keywords, literal keywords e palavras reservadas para recursos futuros da linguagem.

::: warning Highlighting não é validação semântica
Cores de sintaxe ajudam a leitura, mas diagnósticos do compilador e do linter são a fonte de verdade para correção.
:::
