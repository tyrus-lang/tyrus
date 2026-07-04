MOTOR DE TIPOS UTILITÁRIOS (SISTEMA DE TIPAGEM ESTRUTURAL ESTÁTICO)

Como a linguagem opera puramente através de padrões funcionais, eliminando a
necessidade de classes e tabelas dinâmicas em tempo de execução, os seguintes tipos
utilitários são resolvidos pelo checador estático durante o processo de build:

* extends      -> Validação de herança estrutural de campos entre tipos.
* Partial<T>   -> Altera as propriedades de um objeto para torná-las opcionais (?).
* Required<T>  -> Altera as propriedades tornando todos os campos obrigatórios.
* Pick<T, K>   -> Cria um novo tipo filtrando e mantendo apenas as chaves selecionadas.
* Omit<T, K>   -> Cria um novo tipo removendo explicitamente as chaves selecionadas.
* Readonly<T>  -> Trava todas as chaves do objeto no modo de leitura estrita.
* Record<K, T> -> Mapeia dicionários dinâmicos definindo chaves e tipos de valores fixos.
* Exclude<T, U>-> Remove membros específicos de uma união de tipos literais.
* Extract<T, U>-> Mantém apenas a interseção de membros entre uniões de tipos.
* ReturnType<T>-> Captura e isola o tipo do retorno de uma função.
* Parameters<T>-> Captura os tipos dos argumentos de uma função em formato de tupla.

================================================================================
PLANO DE IMPLEMENTAÇÃO
================================================================================

## Decisões tomadas com o usuário

- Representação: **`Type::Apply { name, args }` geral** (aplicação genérica de
  tipo), destravando também **interfaces e type aliases genéricos** do usuário
  (`interface Box<T>`, `type Pair<A, B> = ...`).
- **`keyof T`** incluído agora.
- **Tipos condicionais + `infer`** incluídos como mecanismo geral; os utilitários
  de função/união (`ReturnType`/`Parameters`/`Exclude`/`Extract`) são definidos em
  prelúdio na própria linguagem, como no TypeScript.
- **Herança de interface** (`interface B extends A`) incluída.
- **`Record<K, T>`**: chaves literais (`Record<"a" | "b", T>`) → struct fixo
  (type-level); chaves abertas (`Record<string, T>`) → **tipo Map dinâmico de
  runtime** (hash real em Rust, com ABI própria). Acesso por índice: em Map
  dinâmico `m["k"]` retorna `T?` (a chave pode não existir em runtime); em Record
  de chave literal `m["a"]` retorna `T`.
- Sintaxe do Map: `const m: Record<string, i32> = { a: 1 }` cria, `m["k"]` lê
  (`i32?`), `m["k"] = 2` escreve; iteração e `size`/`has`/`delete`/`keys`.

## Pré-requisitos descobertos (chaves-função em interface)

- [x] Parser: **função-tipo com parâmetro nomeado** `(x: i32) => i32` em posição
      de tipo (hoje só `(i32) => i32` parseia). Nomes são ignorados na semântica
      (só documentam), mas devem parsear e formatar.
- [x] Checker/codegen: **chamar campo-função direto** `obj.metodo(args)` quando o
      campo é uma função (hoje dá `E0599`; só funciona via variável intermediária).

## Fase 0 — Parsing & AST (só sintaxe; sem semântica)

- [x] `Type::Apply { name: String, args: Vec<Type> }` no AST + parse de
      `Nome<Arg, ...>` em `parse_base_type` (generalizar o caso `Array<T>`), com
      split de `>>`/`>>>` para genéricos aninhados.
- [x] `type_params: Vec<TypeParam>` em `Item::InterfaceDecl` e `Item::TypeAlias`
      + parse de `interface Box<T>` / `type Pair<A, B> = ...`.
- [x] `extends` em `Item::InterfaceDecl` (`interface B extends A, C`) — lista de
      supertipos.
- [x] `keyof T` → novo `Type::KeyOf(Box<Type>)`.
- [x] Tipos condicionais `T extends U ? X : Y` → `Type::Conditional { check, bound, then, otherwise }`.
- [x] `infer R` dentro do ramo `extends` → `Type::InferVar(nome)` (placeholder de
      inferência, distinto do `Type::Infer` contextual).
- [x] `Record<string, T>` em posição de tipo → representação via `Type::Apply` de
      `Record` (resolvido depois; runtime usa `Type::Map`).
- [x] Formatter (`rsts-fmt`): apply, keyof, condicional, infer, type params e
      extends impressos; teste de round-trip/idempotência. `collect_item_names`
      passou a coletar supertipos/constraints (import não é dropado indevidamente).

## Fase 1 — Resolvedor de tipos genéricos (checker)

Núcleo compartilhado em `crates/rsts-core/src/type_resolve.rs` (`GenericDefs`),
usado pelo checker e pelo codegen para manter a resolução idêntica.

- [x] Ambiente de type params + **substituição** de tipos (`substitute`) recursiva.
- [x] Resolver `Type::Apply` de genéricos do usuário (`Box<i32>` → instancia os
      campos/corpo). Walker `normalize_program` resolve `Apply`/`keyof` em **toda**
      anotação (var/param/retorno/campo/corpo de alias/`as`/type args). Rodado no
      analyze (checker) e no `compile` (codegen). Verificado end-to-end: `const b:
      Box<i32>`, `Pair<i32, string>`, retorno de função genérico.
- [x] `keyof T` → união de literais string das chaves. Verificado usável para
      valores (`const k: keyof User = "name"`).
- [x] Herança de interface: mescla campos dos supertipos (com detecção de
      conflito) — end-to-end no checker e codegen.
- [x] Diagnósticos do resolvedor com **range preciso** (via subject → nome do
      tipo): `generic-arity`, `generic-unknown-type`, `generic-missing-arguments`,
      `keyof-non-object`, `interface-field-conflict`, `interface-extends-non-interface`.
- [x] **Atribuibilidade de união literal** (`const c: "a" | "b" = "a"`): um literal
      que casa uma variante da união é tipado como a união (resolve alias antes) —
      habilita `keyof` para valores. Era limitação pré-existente, agora corrigida.
- [x] Testes: unit do resolvedor (substitute/Apply/keyof/herança/diagnósticos),
      semânticos (herança, alias genérico, aplicação direta, união literal/keyof,
      conflito) e range (`generic-unknown-type` aponta o nome do tipo).

## Fase 2 — Mapped types + utilitários estruturais

Resolvidos no mesmo `type_resolve.rs` (checker e codegen), reduzindo cada
utilitário a um `Type::Object(fields)` concreto.

- [x] Núcleo de "mapped type": reescreve os campos de um objeto (`map_fields`) com
      o modificador de opcional/readonly, ou filtra por conjunto de chaves.
- [x] `Partial<T>` (todos `?`), `Required<T>` (remove `?`), `Readonly<T>` (todos
      `readonly`).
- [x] `Pick<T, K>` (mantém chaves em `K`), `Omit<T, K>` (remove `K`); `K` é união
      de literais string e cada chave é validada contra `T` (`utility-unknown-key`).
- [x] `Record<K, T>` de **chave literal** → `Object` com essas chaves : `T`
      (`Record<string, T>` fica para a Fase 4).
- [x] Resolução canônica para `Type::Object(fields)` idêntica no checker e no
      codegen (campos clonados → campos-função preservados). Verificado end-to-end.
- [x] Testes: unit de cada utilitário + erro (`utility-unknown-key`,
      `utility-non-object`), semânticos, e exemplo executável no hello-rsts.
- Diagnósticos: `utility-arity`, `utility-non-object`, `utility-key-not-literal`,
  `utility-unknown-key`.

## Fase 3 — Condicionais + `infer` + utilitários de função/união

- [x] Avaliar `T extends U ? X : Y` (`resolve_conditional`): relação estrutural
      (`type_extends`/`simple_extends`) + **distribuição sobre uniões** no check.
- [x] `infer R`: ligado ao casar o `bound` (ex.: função `(i32) => infer R` liga
      `R` ao tipo de retorno); substituído no ramo verdadeiro.
- [x] Álgebra de união de literais: `union_from` (flatten, dedup, remove `never`,
      colapsa para tipo único/`never`).
- [x] Utilitários (implementados diretamente sobre o motor de condicional/infer):
      - [x] `ReturnType<T>` — tipo de retorno de um tipo função (ou alias de função).
      - [x] `Parameters<T>` — tupla dos parâmetros.
      - [x] `Exclude<T, U>` — remove membros de `T` atribuíveis a `U`.
      - [x] `Extract<T, U>` — mantém membros atribuíveis a `U`.
- [x] Aliases não-genéricos passam a **expandir** para o corpo no resolvedor (ex.:
      `type Colors = "a" | "b"` vira a união para distribuição); interfaces seguem
      nominais.
- [x] Testes: unit (condicional/infer/ReturnType/Parameters/Exclude/Extract),
      semânticos e exemplo executável no hello-rsts. Verificado end-to-end.
- Diagnóstico novo: `utility-non-function` (ReturnType/Parameters de não-função).
- Limitação conhecida: `ReturnType<typeof fn>` com `typeof` requer o tipo função
  via um alias (`type Fn = (...) => R`); `typeof` puro na aplicação depende de
  resolver o `typeof` antes (integração futura checker/normalize).

## Fase 4 — Runtime Map (`Record<string, T>` dinâmico)

- [x] `Type::Map(Box<Type> chave, Box<Type> valor)` (chave string no v1) + resolver
      `Record<string, T>` → `Map` (recursão em `resolve_depth`/`substitute`).
- [x] Runtime `crates/rsts-runtime/src/map.rs`: hash map em Rust com ABI C
      (`rsts_map_new`, `_insert`, `_get` → ponteiro nulo-anulável = `T?`, `_has`,
      `_delete`, `_size`, `_keys`, `_free`), valor por tamanho (`value_size`).
- [x] Codegen (`crates/rsts-codegen/src/maps.rs`): literal `{ a: 1 }` tipado como
      `Map` → `rsts_map_new` + inserts; `m["k"]` (leitura) → `_get` retornando `T?`;
      `m["k"] = v` → `_insert`; `m.size`/`m.has(k)`/`m.delete(k)`/`m.keys()`;
      iteração via `for (const k of m.keys())`.
- [x] Precedência: `Map` vs objeto struct decidida pelo tipo declarado (literal
      contra `Type::Map`).
- [x] Regenerar `librsts_runtime.a` (`--workspace`).
- [x] Testes: unidade de runtime (insert/get/has/delete/size/keys), IR
      (`emits_runtime_calls_for_dynamic_map`), semânticos (sucesso e falhas
      `E0308`/`E0599`), unit do resolvedor (`Record<string,T>` → `Map`) e E2E no
      hello-rsts (`src/type-utilities/dynamic-maps.rsts`).

## Fase 5 — LSP, formatter, extensão VS Code, docs, exemplos

- [x] Completion dos métodos do Map (`has`/`delete`/`keys`/`size`) no LSP; hover
      dos utilitários/`keyof`/condicionais já vem do `Display` compartilhado.
- [x] Gramática do VS Code: `Record` já é realçado como utilitário (Fase 2); o Map
      não introduz novas palavras (operações são acessos normais de método).
- [x] Formatter (`rsts-fmt`): impressão de `Record<K, V>` + teste de idempotência.
- [x] Exemplos executáveis consolidados em `../hello-rsts/src/type-utilities`
      (generics, keyof/extends, mapped types, condicionais/infer, map dinâmico),
      cada saída seguida de `console.log("assert:", <esperado>)`, importados por
      `src/main.rsts`.
- [x] Seção no `README.md` (tabela consolidada dos utilitários + subseção do Map
      dinâmico).

## Verificação (a cada fase e no final)

- [x] `cargo fmt --all -- --check`, `cargo test --workspace`,
      `cargo check --workspace --all-targets`.
- [x] `npm run check` e `npm run build` em `editors/vscode`.
- [x] E2E: `rsts run` no hello-rsts exercitando os utilitários e o Map.

================================================================================
NOTAS PARA O README (acumular por fase; escrever a seção final na Fase 5)
================================================================================

Cada entrada no README diz apenas: **o que é / pra que serve / como usar**, com
um exemplo curto. Sem detalhes de implementação, sem códigos de diagnóstico e sem
apontar o arquivo de exemplo executável. Os tipos que o usuário **define** (ex.:
um genérico `Container<T>`) são só ilustração de "como declarar", não tipos
embutidos; deixar isso claro para não parecer que `Container`/`Pair` são
fornecidos pela linguagem.

## Já documentar (Fase 1 — implementado)

- **Interfaces e type aliases genéricos** — o usuário declara os seus
  (`interface Container<T> { value: T }`, `type Pair<A, B> = [A, B]`) e aplica com
  argumentos de tipo (`Container<i32>`, `Pair<i32, string>`). Genéricos aninhados
  funcionam.
- **`keyof T`** — a união dos nomes das chaves de um objeto/interface como tipos
  literais string (`keyof User` = `"name" | "age"`). Serve para restringir a
  chaves válidas.
- **`extends` (herança de interface)** — `interface Admin extends User, Timestamps
  { role: string }` reúne os campos dos supertipos.
- **Uniões de tipos literais** — `type Level = "low" | "medium" | "high"`;
  restringe um valor a um conjunto fixo de literais.

## Já documentar (Fase 2 — implementado)

Tipos utilitários embutidos que derivam um novo tipo de objeto a partir de outro
(o usuário só aplica; a linguagem fornece):

- **`Partial<T>`** — torna todos os campos de `T` opcionais. Uso: `type Patch =
  Partial<User>` para objetos de atualização parcial.
- **`Required<T>`** — torna todos os campos obrigatórios (remove o `?`).
- **`Readonly<T>`** — torna todos os campos somente-leitura.
- **`Pick<T, K>`** — mantém só as chaves em `K` (`Pick<User, "name">`). `K` é uma
  chave ou união de chaves literais.
- **`Omit<T, K>`** — remove as chaves em `K` (`Omit<User, "email">`).
- **`Record<K, T>`** com chaves literais — objeto com essas chaves, cada uma do
  tipo `T` (`Record<"active" | "admin", boolean>`). (`Record<string, T>` dinâmico
  vem na Fase 4.)

## Já documentar (Fase 3 — implementado)

- **Tipos condicionais** — `type IsText<T> = T extends string ? boolean : i32`.
  Escolhe um tipo conforme `T` ser atribuível a `U`; distribui sobre uniões.
- **`infer`** — captura parte de um tipo dentro do `extends`
  (`T extends (i32) => infer R ? R : never` liga `R` ao retorno).
- **`ReturnType<T>`** — o tipo de retorno de um tipo função (`ReturnType<Fn>`).
- **`Parameters<T>`** — a tupla dos parâmetros de um tipo função.
- **`Exclude<T, U>`** — remove de `T` os membros atribuíveis a `U`
  (`Exclude<"a" | "b" | "c", "b">` = `"a" | "c"`).
- **`Extract<T, U>`** — mantém só os membros de `T` atribuíveis a `U`.
- Nota de uso: para `ReturnType`/`Parameters`, informe o tipo função via um alias
  (`type Fn = (i32) => string`).

## Documentar nas próximas fases (preencher conforme implementar)

- Fase 4: `Record<string, T>` dinâmico (Map) — criação, `m["k"]` (retorna `T?`),
  `m["k"] = v`, `size`/`has`/`delete`/`keys`, iteração.
- Recursos de sintaxe a mencionar: função-tipo com parâmetro nomeado
  (`(x: i32) => i32`) e chamada direta de campo-função (`obj.metodo(args)`).
