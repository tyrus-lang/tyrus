# Implementação do `rsts-lint`

## Visão geral

O `rsts-lint` será o analisador estático oficial da linguagem rsts.

Ele deve detectar problemas de qualidade, segurança, legibilidade, uso incorreto da linguagem e possíveis bugs, sem assumir responsabilidade por formatação. A formatação continua sendo responsabilidade exclusiva do `rsts fmt`.

A configuração será feita por arquivo separado:

```text
rsts-lint.json
```

O arquivo deve ser um objeto JSON direto, sem `extends`, sem `presets` e sem chave `rules`.

Exemplo:

```json
{
  "no-unused-vars": "warn",
  "no-unused-imports": "warn",
  "prefer-const": "warn",
  "no-unreachable-code": "error",
  "no-empty-block": "warn",
  "no-force-unwrap": "warn",
  "exhaustive-match": "error",
  "no-duplicate-case": "error",
  "no-shadow": "warn"
}
```

Se uma regra não aparecer no arquivo, o linter deve usar o valor padrão definido internamente.

---

## Objetivos

- Reutilizar o parser, AST, resolver, type checker e borrow checker já existentes.
- Evitar parser próprio no linter.
- Produzir diagnósticos estruturados com código, severidade, arquivo, linha, coluna, span, `help:` e `note:`.
- Integrar com terminal, CI, LSP e VS Code.
- Permitir `--fix` somente para correções seguras.
- Ter autocomplete para as chaves e valores do `rsts-lint.json`.
- Manter a experiência semelhante ao `rsts-fmt`.

---

## Arquitetura recomendada

Pipeline:

```text
.rsts
  ↓
Lexer
  ↓
Parser
  ↓
AST
  ↓
Resolver / Symbol Table
  ↓
Type Checker
  ↓
Borrow Checker
  ↓
Lint Engine
  ↓
Diagnostics / Fixes
```

O `rsts-lint` deve ser uma camada sobre a infraestrutura do compilador.

Não deve duplicar:

- lexer;
- parser;
- AST;
- resolução de símbolos;
- type checker;
- borrow checker;
- análise de fluxo.

---

## Comandos

### Rodar o linter

```bash
rsts lint
```

### Rodar em um caminho específico

```bash
rsts lint src/
```

### Aplicar correções automáticas seguras

```bash
rsts lint --fix
```

### Saída JSON para CI e ferramentas

```bash
rsts lint --format json
```

### Quebrar CI se houver warnings

```bash
rsts lint --max-warnings 0
```

### Explicar uma regra

```bash
rsts lint --explain no-unused-vars
```

### Gerar arquivo de configuração padrão

```bash
rsts lint --init
```

Esse comando pode criar:

```text
rsts-lint.json
```

com os valores default explícitos.

---

## Arquivo `rsts-lint.json`

Formato desejado:

```json
{
  "no-unused-vars": "warn",
  "no-unused-imports": "warn",
  "prefer-const": "warn",
  "no-unreachable-code": "error",
  "no-empty-block": "warn",
  "no-force-unwrap": "warn",
  "exhaustive-match": "error",
  "no-duplicate-case": "error",
  "no-shadow": "warn"
}
```

Sem:

```json
{
  "extends": ["recommended"],
  "rules": {}
}
```

A configuração deve ser direta:

```json
{
  "nome-da-regra": "severidade"
}
```

---

## Severidades aceitas

Cada regra pode receber:

```text
off
info
warn
error
```

Significado:

| Valor | Significado |
|---|---|
| `off` | Regra desativada |
| `info` | Diagnóstico informativo |
| `warn` | Warning, não quebra por padrão |
| `error` | Erro de lint, quebra o comando |

---

## Valores default sugeridos

Quando o usuário não definir uma regra no `rsts-lint.json`, usar estes defaults:

```json
{
  "no-unused-vars": "warn",
  "no-unused-imports": "warn",
  "no-unused-functions": "warn",
  "no-duplicate-imports": "warn",
  "prefer-const": "warn",
  "no-unreachable-code": "error",
  "no-empty-block": "warn",
  "no-duplicate-case": "error",
  "no-shadow": "warn",
  "no-force-unwrap": "warn",
  "no-useless-null-check": "warn",
  "prefer-nullish-coalescing": "info",
  "exhaustive-match": "error",
  "no-empty-catch": "warn",
  "use-caught-error": "warn",
  "no-unsafe-finally": "error",
  "no-string-concat-in-loop": "warn",
  "no-unnecessary-allocation": "info",
  "prefer-borrow": "info",
  "no-unnecessary-clone": "warn",
  "no-implicit-heavy-move": "warn",
  "no-floating-enum": "error",
  "no-heterogeneous-enum": "error",
  "no-implicit-enum-primitive-cast": "error"
}
```

Observação: regras que já são erro obrigatório da linguagem podem ser implementadas diretamente no checker, não apenas no linter. Mesmo assim, podem aparecer documentadas no `RSTS-LINT.md` como regras de diagnóstico.

---

## JSON Schema para autocomplete

Para o VS Code e outros editores oferecerem autocomplete no `rsts-lint.json`, o projeto deve publicar um schema JSON.

Arquivo sugerido:

```text
schemas/rsts-lint.schema.json
```

Exemplo simplificado:

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "rsts-lint configuration",
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "no-unused-vars": {
      "$ref": "#/$defs/severity",
      "default": "warn",
      "description": "Detects declared variables that are never used."
    },
    "no-unused-imports": {
      "$ref": "#/$defs/severity",
      "default": "warn",
      "description": "Detects imports that are never used."
    },
    "prefer-const": {
      "$ref": "#/$defs/severity",
      "default": "warn",
      "description": "Suggests const when a let binding is never reassigned."
    },
    "no-unreachable-code": {
      "$ref": "#/$defs/severity",
      "default": "error",
      "description": "Detects code that can never execute."
    },
    "no-force-unwrap": {
      "$ref": "#/$defs/severity",
      "default": "warn",
      "description": "Warns about forced unwrap on optional values."
    },
    "exhaustive-match": {
      "$ref": "#/$defs/severity",
      "default": "error",
      "description": "Requires match expressions over closed types to cover all cases."
    }
  },
  "$defs": {
    "severity": {
      "type": "string",
      "enum": ["off", "info", "warn", "error"]
    }
  }
}
```

O Language Server da rsts pode associar automaticamente esse schema a arquivos chamados:

```text
rsts-lint.json
```

---

## Estrutura interna

### Tipos principais

```ts
type LintSeverity = "off" | "info" | "warn" | "error";

type LintConfig = Record<string, LintSeverity>;

type LintRule = {
    name: string;
    defaultSeverity: LintSeverity;
    meta: LintRuleMeta;
    run: (context: LintContext) => LintDiagnostic[];
};

type LintRuleMeta = {
    description: string;
    category: "correctness" | "safety" | "style" | "performance" | "complexity";
    fixable: boolean;
};

type LintContext = {
    ast: Program;
    symbols: SymbolTable;
    types: TypeTable;
    controlFlow: ControlFlowGraph;
    ownership: OwnershipInfo;
    source: SourceFile;
    config: ResolvedLintConfig;
};

type LintDiagnostic = {
    code: string;
    severity: LintSeverity;
    message: string;
    file: string;
    span: Span;
    help?: string;
    note?: string;
    fix?: LintFix;
};

type LintFix = {
    message: string;
    range: Span;
    replacement: string;
};
```

---

## Resolução da configuração

Fluxo:

1. Procurar `rsts-lint.json` na raiz do projeto.
2. Se não existir, usar todos os defaults.
3. Se existir, validar contra o schema.
4. Mesclar com defaults.
5. Regras ausentes recebem valor default.
6. Regras com `"off"` não executam ou não emitem diagnóstico.

Exemplo:

```json
{
  "no-force-unwrap": "error",
  "prefer-const": "off"
}
```

Resultado interno:

```text
no-force-unwrap = error
prefer-const = off
demais regras = default interno
```

---

## Diagnósticos

Formato no terminal:

```text
warning[no-unused-vars]: variable `name` is never used
  --> src/main.rsts:3:7
   |
 3 | const name: string = "Ada";
   |       ^^^^
   |
help: remove the declaration or prefix it with `_name`
```

Formato JSON:

```json
[
  {
    "code": "no-unused-vars",
    "severity": "warn",
    "file": "src/main.rsts",
    "line": 3,
    "column": 7,
    "message": "variable `name` is never used",
    "help": "remove the declaration or prefix it with `_name`"
  }
]
```

---

## Exit codes

```text
0 = nenhum erro de lint
1 = pelo menos um diagnóstico com severity error
2 = erro interno do linter
```

Com:

```bash
rsts lint --max-warnings 0
```

Warnings também devem fazer o comando retornar `1`.

---

## Regras iniciais

### `no-unused-vars`

Detecta variáveis declaradas e não utilizadas.

Exemplo:

```rsts
const name: string = "Ada";
```

Diagnóstico:

```text
warning[no-unused-vars]: variable `name` is never used
```

Sugestões:

```text
help: remove the declaration or prefix it with `_name`
```

---

### `no-unused-imports`

Detecta imports não utilizados.

Exemplo:

```rsts
import { User } from "./user";
```

Pode ter autofix seguro removendo o import. (Já tem essa implementação no rsts-fmt)

---

### `no-unused-functions`

Detecta funções privadas não utilizadas.

Não deve alertar para:

```rsts
export function run(): void {}
```

Regra:

```text
Funções exportadas são consideradas API pública e não devem ser marcadas como não utilizadas.
```

---

### `no-duplicate-imports`

Detecta imports duplicados do mesmo módulo.

Exemplo:

```rsts
import { User } from "./user";
import { Role } from "./user";
```

Autofix possível:

```rsts
import { Role, User } from "./user";
```

---

### `prefer-const`

Sugere `const` quando uma variável `let` nunca é reatribuída.

Exemplo:

```rsts
let name: string = "Ada";
console.log(name);
```

Diagnóstico:

```text
warning[prefer-const]: variable `name` is never reassigned
```

Fix:

```rsts
const name: string = "Ada";
```

---

### `no-unreachable-code`

Detecta código inalcançável após:

- `return`;
- `break`;
- `continue`;
- `throw`.

Exemplo:

```rsts
return;
console.log("never");
```

Diagnóstico:

```text
error[no-unreachable-code]: this code is unreachable
```

---

### `no-empty-block`

Detecta blocos vazios sem comentário.

Exemplo:

```rsts
if (ok) {
}
```

Permitido:

```rsts
if (ok) {
    // intentionally empty
}
```

---

### `no-shadow`

Detecta variável que sombreia outra do escopo externo.

Exemplo:

```rsts
const name: string = "Ada";

if (ok) {
    const name: string = "Grace";
}
```

---

### `no-force-unwrap`

Alerta sobre unwrap forçado em valores opcionais.

Exemplo:

```rsts
const name: string? = getName();
console.log(name!);
```

Diagnóstico:

```text
warning[no-force-unwrap]: avoid force unwrap on optional value
```

Sugestão:

```text
help: check for null before using the value or use `??`
```

---

### `no-useless-null-check`

Detecta null check em valor que não pode ser null.

Exemplo:

```rsts
const name: string = "Ada";

if (name !== null) {
    console.log(name);
}
```

---

### `prefer-nullish-coalescing`

Sugere `??` quando apropriado.

Exemplo:

```rsts
const value: string = name !== null ? name : "default";
```

Sugestão:

```rsts
const value: string = name ?? "default";
```

---

### `exhaustive-match`

Exige que `match` cubra todos os casos possíveis quando o valor for:

- enum fechado;
- union fechada;
- literal union;
- boolean.

Exemplo:

```rsts
enum Status {
    Success,
    Error,
}

match (status) {
    when (Status.Success) => {
        console.log("ok");
    }
}
```

Diagnóstico:

```text
error[exhaustive-match]: non-exhaustive match

missing case:
Status.Error
```

---

### `no-duplicate-case`

Detecta casos duplicados em `switch` ou `match`.

Exemplo:

```rsts
match (status) {
    when (Status.Success) => {}
    when (Status.Success) => {}
}
```

---

## Regras para `try/catch/finally`

Como a rsts usa `try/catch/finally` em vez de `Result<T, E>`, o linter pode ter regras específicas de tratamento de erro.

### `no-empty-catch`

Detecta `catch` vazio sem comentário explicativo.

Exemplo proibido:

```rsts
try {
    readFileSync("config.json");
} catch (error) {
}
```

Permitido:

```rsts
try {
    readFileSync("config.json");
} catch (error) {
    // intentionally ignored
}
```

Default sugerido:

```json
{
  "no-empty-catch": "warn"
}
```

---

### `use-caught-error`

Detecta `catch (error)` quando o erro não é usado.

Exemplo:

```rsts
try {
    readFileSync("config.json");
} catch (error) {
    console.error("failed");
}
```

Sugestão:

```text
help: use the caught error or rename it to `_error`
```

Default sugerido:

```json
{
  "use-caught-error": "warn"
}
```

---

### `no-unsafe-finally`

Detecta `return`, `throw`, `break` ou `continue` dentro de `finally`, porque isso pode sobrescrever o fluxo original de erro ou retorno.

Exemplo:

```rsts
try {
    return readConfig();
} finally {
    return defaultConfig();
}
```

Diagnóstico:

```text
error[no-unsafe-finally]: control flow inside finally can override try/catch result
```

Default sugerido:

```json
{
  "no-unsafe-finally": "error"
}
```

---

### `prefer-specific-catch`

Quando o sistema de erros tipados existir, sugerir capturar erros específicos.

Default inicial:

```json
{
  "prefer-specific-catch": "off"
}
```

---

## Regras de performance

### `no-string-concat-in-loop`

Detecta concatenação repetida de string dentro de laços.

Exemplo:

```rsts
let output: string = "";

for (let i: i32 = 0; i < items.length; i++) {
    output += items[i];
}
```

Sugestão:

```text
help: use an array buffer and join, or a StringBuilder equivalent when available
```

---

### `no-unnecessary-allocation`

Detecta alocações claramente desnecessárias.

Exemplo:

```rsts
const copy: string = name.slice(0);
```

---

### `prefer-borrow`

Sugere passar referência quando a função não precisa tomar ownership.

Exemplo:

```rsts
process(user);
```

Sugestão:

```text
help: pass `&user` if `process` only needs to read the value
```

---

### `no-unnecessary-clone`

Detecta clone desnecessário quando o valor poderia ser emprestado.

Exemplo:

```rsts
print(user.clone());
```

---

### `no-implicit-heavy-move`

Alerta quando um valor grande ou não-Copy é movido de forma potencialmente surpreendente.

---

## Regras de enum

### `no-floating-enum`

Garante que `f64` e `f128` não sejam usados em enum.

Exemplo proibido:

```rsts
enum Ratio {
    Half = 0.5,
}
```

---

### `no-heterogeneous-enum`

Garante que enum primitivo não misture tipos.

Exemplo proibido:

```rsts
enum Mixed {
    Ok = 200,
    Error = "error",
}
```

---

### `no-implicit-enum-primitive-cast`

Garante que enum não seja convertido implicitamente para seu primitivo.

Exemplo proibido:

```rsts
const code: i32 = HttpStatus.Ok;
```

Correto:

```rsts
const code: i32 = HttpStatus.Ok as i32;
```

---

## Autofix

O `--fix` só deve aplicar correções seguras.

Regras com autofix seguro inicial:

- `no-unused-imports`;
- `no-duplicate-imports`;
- `prefer-const`.

Regras sem autofix inicial:

- `no-force-unwrap`;
- `exhaustive-match`;
- `no-unreachable-code`;
- `no-empty-catch`;
- `no-unsafe-finally`;
- `prefer-borrow`;
- `no-unnecessary-clone`.

---

## Integração com LSP

O Language Server deve usar o mesmo motor do `rsts-lint`.

Recursos esperados:

- diagnostics em tempo real;
- hover com explicação da regra;
- quick fix quando houver `fix`;
- code action para remover import;
- code action para trocar `let` por `const`;
- code action para juntar imports duplicados;
- autocomplete do `rsts-lint.json`.

---

## Integração com `rsts fmt`

Separação de responsabilidades:

```text
rsts fmt
→ formatação

rsts lint
→ qualidade, segurança, bugs e sugestões
```

O linter não deve implementar regras de:

- indentação;
- quebra de linha;
- espaçamento;
- alinhamento;
- aspas;
- layout visual.

Essas regras pertencem ao `rsts fmt`.

---

## Documentação `RSTS-LINT.md`

Além da implementação, criar um arquivo:

```text
RSTS-LINT.md
```

Esse arquivo deve documentar:

- o objetivo do linter;
- o formato do `rsts-lint.json`;
- as severidades;
- os comandos;
- a lista de regras;
- exemplos bons e ruins;
- quais regras têm autofix;
- como usar no CI;
- como integrar com LSP.

---

## Implementação sugerida em etapas

### Etapa 1 — infraestrutura

- Criar comando `rsts lint`.
- Ler `rsts-lint.json`.
- Validar configuração.
- Mesclar com defaults.
- Executar parser, resolver e checker.
- Criar `LintEngine`.
- Criar estrutura de `LintRule`.
- Criar saída pretty no terminal.
- Criar saída JSON.

### Etapa 2 — primeiras regras

Implementar:

- `no-unused-vars`;
- `no-unused-imports`;
- `no-duplicate-imports`;
- `prefer-const`;
- `no-unreachable-code`;
- `no-empty-block`.

### Etapa 3 — nullability e match

Implementar:

- `no-force-unwrap`;
- `no-useless-null-check`;
- `prefer-nullish-coalescing`;
- `exhaustive-match`;
- `no-duplicate-case`.

### Etapa 4 — try/catch/finally

Implementar:

- `no-empty-catch`;
- `use-caught-error`;
- `no-unsafe-finally`.

### Etapa 5 — ownership e performance

Implementar:

- `prefer-borrow`;
- `no-unnecessary-clone`;
- `no-implicit-heavy-move`;
- `no-string-concat-in-loop`;
- `no-unnecessary-allocation`.

### Etapa 6 — enum

Implementar ou integrar diagnósticos:

- `no-floating-enum`;
- `no-heterogeneous-enum`;
- `no-implicit-enum-primitive-cast`.

### Etapa 7 — LSP e DX

- Diagnósticos no editor.
- Quick fixes.
- Code actions.
- Autocomplete do `rsts-lint.json`.
- Hover explicativo por regra.
- Comando `rsts lint --explain <rule>`.

---

## Testes

### Testes positivos

- Arquivos sem problemas não geram diagnósticos.
- Configuração vazia `{}` usa defaults.
- Regras com `"off"` não emitem diagnóstico.
- Regras com `"error"` retornam exit code `1`.
- `--fix` altera apenas regras seguras.

### Testes negativos

- Chave desconhecida no `rsts-lint.json`.
- Valor inválido em regra.
- JSON inválido.
- Regra com fix que conflita com outro fix.
- Arquivo com syntax error.
- Arquivo com type error.

---

## Exemplo recomendado inicial

```json
{
  "no-unused-vars": "warn",
  "no-unused-imports": "warn",
  "prefer-const": "warn",
  "no-unreachable-code": "error",
  "no-empty-block": "warn",
  "no-force-unwrap": "warn",
  "exhaustive-match": "error",
  "no-empty-catch": "warn",
  "use-caught-error": "warn",
  "no-unsafe-finally": "error"
}
```

---

## Decisões finais

- O arquivo de configuração será separado: `rsts-lint.json`.
- O formato será objeto direto, sem `extends` e sem `rules`.
- Regras ausentes usam valores default.
- O LSP deve oferecer autocomplete para keys e values.
- O linter deve usar o mesmo parser/checker do compilador.
- `try/catch/finally` substitui a ideia de `Result<T, E>` como mecanismo principal de tratamento de erros.
- Regras de `Result<T, E>` não devem ser implementadas agora.
- O `rsts-lint` deve complementar o `rsts-fmt`, não competir com ele.
