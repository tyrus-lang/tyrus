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
      campos/corpo). Wired em corpo de type alias no checker e codegen; verificado
      end-to-end (`type IntBox = Box<i32>` roda). Falta normalizar `Apply` em
      anotação direta (`const b: Box<i32>` sem alias) — precisa do walker de AST.
- [x] `keyof T` → união de literais string das chaves de `T`. Resolvido correto;
      o *uso* da união literal em atribuição esbarra numa limitação **pré-existente**
      (literal `"x"` tipado como `string`, não atribuível a `"x" | "y"`) — separada
      do resolvedor.
- [x] Herança de interface: mescla campos dos supertipos (com detecção de
      conflito) — end-to-end no checker e codegen, testado (`Admin extends User,
      Timestamps`).
- [x] Diagnósticos do resolvedor: `generic-arity`, `generic-unknown-type`,
      `generic-missing-arguments`, `keyof-non-object`, `interface-field-conflict`,
      `interface-extends-non-interface`, ciclo. Faltam ranges precisos (locators no
      analysis.rs) para os de anotação direta.
- [x] Testes: unit do resolvedor (substitute/Apply/keyof/herança/diagnósticos) +
      semânticos (herança, alias genérico, conflito).

Pendências para fechar 100% da Fase 1: (a) walker `normalize_program` para
`Apply`/`keyof` em **qualquer** anotação (não só corpo de alias); (b) ranges
precisos dos diagnósticos de anotação; (c) atribuibilidade de união literal
(pré-existente, habilita `keyof` para valores).

## Fase 2 — Mapped types + utilitários estruturais

- [ ] Núcleo de "mapped type": iterar os campos de um objeto aplicando modificador
      (`?`, `-?`, `readonly`, `-readonly`) e/ou filtro de chaves.
- [ ] `Partial<T>` (todos `?`), `Required<T>` (remove `?`), `Readonly<T>` (todos
      `readonly`).
- [ ] `Pick<T, K>` (mantém chaves em `K`), `Omit<T, K>` (remove `K`), com `K`
      restrito a `keyof T` (valida que as chaves existem).
- [ ] `Record<K, T>` de **chave literal** → `Object` com essas chaves : `T`.
- [ ] Resolução canônica para `Type::Object(fields)` idêntica no checker e no
      codegen (ordem de campos determinística p/ ABI). **Preservar campos-função.**
- [ ] Testes: cada utilitário, incluindo interface com campo-função preservado.

## Fase 3 — Condicionais + `infer` + utilitários de função/união

- [ ] Avaliar `T extends U ? X : Y`: relação de atribuibilidade estrutural +
      distribuição sobre uniões (como no TS).
- [ ] `infer R`: casar padrão e ligar `R` (ex.: `(...args) => infer R`).
- [ ] Álgebra de união de literais: normalização, igualdade literal, dedup.
- [ ] Prelúdio (na própria linguagem, tipos built-in):
      - [ ] `ReturnType<T>` = `T extends (...a) => infer R ? R : never` (T via `typeof fn`).
      - [ ] `Parameters<T>` = `T extends (...a: infer P) => any ? P : never` (tupla).
      - [ ] `Exclude<T, U>` = `T extends U ? never : T`.
      - [ ] `Extract<T, U>` = `T extends U ? T : never`.
- [ ] Testes: cada utilitário + condicionais/infer do usuário.

## Fase 4 — Runtime Map (`Record<string, T>` dinâmico)

- [ ] `Type::Map(Box<Type> chave, Box<Type> valor)` (chave string no v1) + resolver
      `Record<string, T>` → `Map`.
- [ ] Runtime `crates/rsts-runtime/src/map.rs`: hash map em Rust com ABI C
      (`rsts_map_new`, `_insert`, `_get` → valor + flag presente, `_has`, `_delete`,
      `_size`, `_keys`, `_free`), respeitando genericidade do valor por tamanho.
- [ ] Codegen: literal `{ a: 1 }` tipado como `Map` → sequência de inserts;
      `m["k"]` (leitura) → `_get` retornando `T?`; `m["k"] = v` → `_insert`;
      `m.size`/`m.has(k)`/`m.delete(k)`/iteração (`for (const k of keys)` ou
      `for..in`).
- [ ] Precedência: `Map` vs objeto struct decidida pelo tipo declarado.
- [ ] Regenerar `librsts_runtime.a` (`--workspace`).
- [ ] Testes: unidade de runtime (insert/get/has/delete/size/keys), IR, e E2E no
      hello-rsts.

## Fase 5 — LSP, formatter, extensão VS Code, docs, exemplos

- [ ] Hover/completion dos utilitários e do `keyof`/condicionais no LSP.
- [ ] Realce na gramática do VS Code (novas palavras/formas onde aplicável).
- [ ] Exemplos executáveis em `../hello-rsts` (pasta temática) cobrindo cada
      utilitário, herança, condicional/infer e o Map dinâmico.
- [ ] Seção no `README.md` (superfície de tipos utilitários + Record/Map).

## Verificação (a cada fase e no final)

- [ ] `cargo fmt --all -- --check`, `cargo test --workspace`,
      `cargo check --workspace --all-targets`.
- [ ] `npm run check` e `npm run build` em `editors/vscode`.
- [ ] E2E: `rsts run` no hello-rsts exercitando os utilitários e o Map.
