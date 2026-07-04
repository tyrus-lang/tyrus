# Prompts interativos (`rsts:cli`) — estilo inquirer

## Status: v1 implementado

Entregue: `rsts:cli` com `input`, `password`, `confirm`, `select`, `multiselect`
e `number` (objeto de opções, crate `inquire`), tipagem/interfaces em rsts-core,
runtime C-ABI com TTY guard e validação por dados, codegen (struct de opções +
retorno de array do `multiselect`), suporte no LSP/hover/completion, realce das
interfaces na extensão, exemplo em hello-rsts, seção no README e `rsts new`
interativo com templates `script`/`cli`/`api` (o `cli` já traz `src/prompts/`).
Também: parser passou a aceitar keywords como nome de propriedade de objeto
(ex.: `default:`), e `ProjectInfo.target` foi adicionado ao `rsts.json`.
Fase 2 (pendente) descrita ao final.

## Objetivo

Oferecer prompts interativos de terminal (input, confirm, select, etc.),
inspirados no `inquirer`/`@inquirer/prompts` do npm, expostos ao usuário via o
módulo nativo `rsts:cli` e implementados por baixo dos panos com uma crate de
prompts em Rust. A mesma funcionalidade será usada pelo comando `rsts new` para
perguntar o nome do projeto e escolher o target.

## Decisão sobre disponibilidade (gating)

- A funcionalidade fica em `rsts:cli` (nome = interação por terminal), mas é
  **importável de qualquer target** (`script`, `cli`, `api`, `web`).
- A restrição real é **existência de TTY interativo no stdin**, ortogonal ao
  target declarado no `rsts.json`. Segue o modelo híbrido já usado no
  `styleText`/`NO_COLOR`: compile-time permissivo, runtime aplica a restrição do
  ambiente.
- Sem TTY (pipe, CI, redirecionamento): o runtime aborta limpo em **stderr** com
  exit ≠ 0, via helper de runtime (`rsts_panic`), conforme AGENTS.md.
- **Streams**: a UI do prompt (pergunta, opções, cursor) vai para **stderr**
  (padrão do `inquire`), tratada como chrome de interação, não como erro. O stdout
  segue exclusivo para `console.log` (dados do programa), mantendo captura em pipe
  limpa. AGENTS.md atualizado para refletir isso.
- **Sem warning por target** (decidido): `rsts:cli` fica livre em qualquer
  target, sem lint. A única imposição é o erro de runtime quando não há TTY.

## Crate por baixo dos panos — ✅ `inquire`

Decidido: **`inquire`**. Moderna, ativa, API muito próxima do inquirer (`Text`,
`Password`, `Confirm`, `Select`, `MultiSelect`, `CustomType` para números,
`Editor`, `DateSelect`, autocomplete), validação embutida e boa renderização.
Renderiza em **stderr** por padrão, alinhando com a regra stdout/stderr.

## Superfície proposta em rsts — ✅ objeto de opções

Decidido: **API de objeto de opções** (estilo `@inquirer/prompts`), e **conjunto
completo/profissional**. Cada prompt recebe um único objeto de configuração
tipado por uma interface nativa do `rsts:cli`:

```ts
import { input, confirm, select, multiselect, password, number } from "rsts:cli";

const name: string = input({ message: "Project name?", default: "my-app" });
const git: bool = confirm({ message: "Initialize git?", default: true });
const target: string = select({
    message: "Target?",
    choices: ["script", "cli"],
    default: "cli",
});
const features: string[] = multiselect({
    message: "Features?",
    choices: ["eslint", "tests", "ci"],
});
const secret: string = password({ message: "Token?" });
const port: f64 = number({ message: "Port?", default: 3000, min: 1, max: 65535 });
```

Por que objeto funciona sem E0310: argumentos de chamada são checados com
`check_expr_as(arg, expected)` (`type_checker.rs:2659`), então o literal de
objeto é tipado **contextualmente** pelo parâmetro (a interface nativa) e não
exige anotação. Campos opcionais usam `Field.optional`.

Conjunto v1 (completo, decidido — tudo agora, incluindo `multiselect`):

- `input(options: InputOptions) => string`
- `password(options: PasswordOptions) => string`
- `confirm(options: ConfirmOptions) => bool`
- `select(options: SelectOptions) => string`
- `multiselect(options: MultiSelectOptions) => string[]`
- `number(options: NumberOptions) => f64`

**Validação por dados no v1** (profissional, sem callback): o `number` rejeita
entrada não numérica (o usuário digitar "tomate" em idade) e aplica `min`/`max`;
`input` aplica `minLength`/`maxLength`; campos obrigatórios são exigidos. O
`inquire` já traz o parse e a revalidação em loop — a mensagem de erro do prompt
vai para stderr e o prompt repete até uma entrada válida (não é abort).

Fast-follow (fase 2): `editor` (abre `$EDITOR`), `autocomplete`/`suggest`,
`dateSelect`, validação/`filter`/`transform` por **callback** rsts (exige closure
no runtime, padrão do `http serve`) e choices rotulados. Prompts são
**bloqueantes/síncronos**.

## Interfaces de opções (nativas, em `rsts:cli`)

Registradas como tipos nomeados nativos com `interface_fields` (como
`HttpRequest`/`HttpResponse`). Campos com `?` são opcionais. Proposta:

```ts
interface InputOptions {
    message: string;
    default?: string;
    placeholder?: string;
    help?: string;
    minLength?: i32;
    maxLength?: i32;
}
interface PasswordOptions { message: string; help?: string; confirm?: bool; }
interface ConfirmOptions { message: string; default?: bool; help?: string; }
interface SelectOptions {
    message: string;
    choices: string[];
    default?: string;
    help?: string;
    pageSize?: i32;
}
interface MultiSelectOptions {
    message: string;
    choices: string[];
    help?: string;
    pageSize?: i32;
}
interface NumberOptions {
    message: string;
    default?: f64;
    min?: f64;
    max?: f64;
    help?: string;
}
```

Representação de opcionais (sentinela): confirmado que campo opcional vira
`Optional(T)` → **ponteiro**, e `emit_object_literal_with_fields`
(`arrays.rs:22`) preenche campo omitido com `emit_zero`, ou seja **ponteiro nulo
= ausente**. Sem flags `has_`; o runtime lê null = ausente, senão deref. String
opcional ausente = ponteiro nulo. Isso NÃO é a validação de dados (que é a
checagem `min`/`max`/tipo do `number` etc.); são coisas distintas.

🔶 Choices com rótulo (`{ value, name, hint }[]`) exigem passar **array de
structs** ao runtime (ABI novo) — fase 2. v1 usa `choices: string[]`
(reaproveita `RstsStringArray`).

## Tipagem (rsts-core)

- Novo `cli_builtins()` em `module_loader.rs`, registrado em `native_builtins`
  para `"rsts:cli"`, espelhando `fs_builtins`/`http_builtins`.
- Cada prompt é um `ExportInfo { target: "__rsts_cli_<nome>", ty: Type::Function
  { params: [Type::Named("<Prompt>Options")], ret }, .. }`.
- Cada `*Options` é registrado com `interface_fields: Some(vec![...])` (campos
  opcionais via `Field.optional`), para o literal de objeto casar
  contextualmente. Sem nó de AST novo nem caminho especial no type checker.
- `select`/`multiselect` recebem `string[]` — já suportado como parâmetro nativo
  (ver `cors`).

## Codegen + ABI (rsts-codegen / rsts-runtime)

- Emitir chamadas às funções C-ABI do runtime via `declare_libc_fn`, como
  `fs`/`http`. Sem tratamento especial de expressão.
- **Objeto de opções** vira um struct `#[repr(C)]` por prompt (ex.: `InputOpts`,
  `SelectOpts`), espelhando o padrão do `CorsOptions`: campos string como
  `*const c_char`, opcionais ausentes como ponteiro nulo / sentinela, `choices`
  como `RstsStringArray`. O codegen materializa o literal de objeto nesse struct
  e passa por referência. Manter o layout do struct em sincronia entre codegen e
  `rsts-runtime/src/types.rs`.
- Arrays de entrada (`choices`) reaproveitam `RstsStringArray` — **de-risca o
  ABI** de entrada.
- Retornos: `string` como `*mut c_char` (o runtime aloca; padrão dos getters
  atuais); `bool` como i8; `number` como f64.
- `multiselect` retorna múltiplas strings: 🔶 definir a **convenção de retorno de
  array** (hoje só há `RstsStringArray` de entrada). Opções: retornar
  `RstsStringArray` por valor/ponteiro alocado pelo runtime, com o codegen
  convertendo para o `string[]` nativo do rsts. Primeiro item de ABI a resolver.

## Runtime (`crates/rsts-runtime/src/cli.rs`, novo)

- Funções `#[no_mangle] extern "C"`: `__rsts_cli_input`, `_password`, `_confirm`,
  `_select`, `_multiselect`, `_number`. Cada uma recebe `*const <Prompt>Opts`.
- Cada uma monta o prompt `inquire` correspondente a partir das opções (aplicando
  `default`, `help`, `pageSize`, e validação por dados `min`/`max`/`minLength`/
  `maxLength`), lê a resposta e retorna no ABI.
- **TTY guard**: se `!std::io::stdin().is_terminal()` (ou equivalente da crate),
  abortar via `rsts_panic` em stderr com exit ≠ 0 e mensagem clara.
- **Cancelamento** (Ctrl-C / EOF): tratar como cancelamento do usuário — mensagem
  em stderr + exit ≠ 0 (não stdout). 🔶 Definir código/mensagem.
- Renderização do prompt vai para **stderr** (padrão das crates candidatas),
  mantendo stdout limpo.
- Lembrete AGENTS.md: após mexer no runtime, regenerar `librsts_runtime.a` com
  build `--workspace`.

## `rsts new` interativo

- **Dois consumidores da mesma crate**, mantendo comportamento consistente:
  1. O comando `rsts new` (código Rust do CLI) usa a crate **diretamente**.
  2. Os builtins de `rsts:cli` para programas do usuário, via wrapper no runtime.
- Fluxo novo do `rsts new`: perguntar nome do projeto (input) → escolher target
  (select: `script`, `cli`; depois `api`; futuramente `web`).
- Implica **templates de boilerplate por target** (hoje o boilerplate é fixo).
  Definir o que muda por target (estrutura de `src`, exemplo inicial, deps).
- **Target `cli`**: gerar uma pasta já pronta com um exemplo de prompts usando o
  objeto de opções preenchido (ex.: `src/prompts/` com um `input`+`select`+
  `confirm` funcional importando `rsts:cli`), para o usuário ter um ponto de
  partida profissional. Targets `script`/`api` não incluem essa pasta.
- `rsts new <name>` (nome via argumento) deve continuar funcionando de forma não
  interativa; flags para pular prompts (ex.: `--target`) a definir.

## Qualidade / integração (AGENTS.md)

- Testes: tipagem dos builtins (assinaturas, aridade, erro de tipo em args),
  IR das chamadas, e testes de runtime possíveis sem TTY (ex.: guard de não-TTY).
- Exemplo executável em `../hello-rsts` (pasta temática, em inglês), importado
  por `src/main.rsts`.
- `README.md`: seção "Interactive prompts (`rsts:cli`)".
- Extensão VS Code: realce do módulo `rsts:cli`, completion/hover dos prompts,
  possivelmente snippets.

## Riscos / questões abertas

- **Retorno de array (`multiselect`)**: ABI de saída ainda não existe (só entrada
  `RstsStringArray`). Primeiro item a resolver — bloqueia o `multiselect`.
- **Struct de opções por prompt**: manter o layout `#[repr(C)]` em sincronia
  entre codegen e runtime; opcionais ausentes precisam de sentinela clara (ponteiro
  nulo para strings; para numéricos, um "presente?" separado ou NaN/sentinela).
- Choices rotulados (`{ value, name }[]`) exigem array-de-struct — fase 2.
- Validação/`filter` por callback exigem closure rsts no runtime (padrão do
  `http serve`) — fase 2.
- Testar prompts sem TTY é limitado; cobrir sobretudo o guard de não-TTY e a
  tipagem. Testes E2E interativos ficam manuais.
- Templates por target no `rsts new` são um workstream à parte.

## Ordem de implementação sugerida (faseada)

1. `rsts-core`: `cli_builtins` + interfaces `*Options` + tipagem + testes (sem
   runtime real ainda; valida a tipagem contextual do objeto de opções).
2. ABI de saída de array (`RstsStringArray` de retorno) — desbloqueia
   `multiselect`.
3. `rsts-runtime`: `cli.rs` com `inquire`, TTY guard, structs de opções e as seis
   funções C-ABI.
4. `rsts-codegen`: materialização do struct de opções + emissão das chamadas +
   conversão de retorno + testes IR.
5. Exemplo `hello-rsts` + README + realce/completion na extensão.
6. `rsts new` interativo (consumo direto da crate `inquire`) + templates por
   target.

## Fase 2 (pós-v1)

- Choices rotulados; `editor`, `autocomplete`, `dateSelect`.
- Validação/`filter`/`transform` por callback rsts.
