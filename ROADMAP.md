# Roadmap da linguagem rsts

Objetivo: oferecer binários nativos rápidos e segurança de memória inspirada em Rust, preservando uma sintaxe familiar para quem desenvolve em TypeScript. O foco inicial é software de backend e ferramentas de linha de comando, não o JavaScript executado em navegadores.

## Prioridade imediata: completude básica da linguagem

Antes de ampliar HTTP, banco de dados, concorrência ou outras plataformas, fechar as construções cotidianas abaixo. Esses itens devem permanecer à frente de funcionalidades grandes enquanto ainda houver lacunas básicas.

## Implementado

- [x] Projetos com manifesto `rsts.json` e ponto de entrada configurável
- [x] Lexer e parser para arquivos `.rsts`
- [x] `rsts fmt` — formatador de código nativo com configuração `rsts-fmt.json`
- [x] Tipos primitivos básicos: `i32`, `i64`, `f32`, `f64`, `boolean`, `string` e `void`
- [x] Variáveis imutáveis com `const` e mutáveis com `let`
- [x] Anotações de tipo obrigatórias em declarações, com contextual typing para callbacks
- [x] Operadores aritméticos `+`, `-`, `*`, `/`, `%`, `**`
- [x] Operadores relacionais `>`, `<`, `>=`, `<=`, `===`, `!==`
- [x] Operadores lógicos `&&`, `||`, `!`
- [x] Operadores de atribuição composta `+=`, `-=`, `*=`, `/=`, `%=`, `**=`
- [x] Operadores de atribuição lógica `&&=`, `||=`, `??=`
- [x] Funções com parâmetros e retorno tipados
- [x] Condicionais `if` / `else`
- [x] Laços `while`
- [x] Laços `for` no formato TypeScript
- [x] Escopos léxicos em blocos
- [x] Tipos opcionais `T?`, `??`, `?.` e unwrap `!`, sem aceitar `null` como literal de usuário
- [x] Ownership básico e invalidação após move para valores não `Copy`
- [x] Empréstimos imutáveis `&T` e mutáveis `&mut T`
- [x] Verificações básicas de exclusividade de empréstimos em compilação
- [x] Geração de LLVM IR e binários nativos
- [x] Perfis debug (`-O0`) e release (`-O3`) com `--release`
- [x] `console.log`, `console.error` e `console.warn` básicos
- [x] Leitura e escrita síncrona com `readFileSync` e `writeFileSync` de `rsts:fs`
- [x] Módulos locais com imports nomeados, aliases, exports por declaração e detecção de ciclos
- [x] Módulos nativos com prefixo `rsts:`, começando por `rsts:fs`
- [x] Language Server básico com diagnósticos, hover, definição, completion e auto-import
- [x] Diagnósticos estruturados com código, arquivo, linha, coluna e trecho do código
- [x] Resolução de nomes, tabela de símbolos e spans para todos os nós semânticos
- [x] Verificação de tipos em expressões, operadores, atribuições, chamadas e retornos
- [x] Verificação de assinaturas importadas entre módulos
- [x] Interfaces estruturais, object literals, propriedades opcionais, checagem de excesso de propriedades, atualização imutável e acesso tipado a propriedades
- [x] Comentários de linha `//` e de bloco `/* ... */`, incluindo syntax highlighting no VS Code
- [x] Comentários de documentação `/** ... */` com extração estruturada, hover e completion no Language Server
- [x] Métodos funcionais de arrays com callbacks síncronos tipados e inferência contextual

### Correções semânticas prioritárias

- [x] Garantir curto-circuito real de `&&`, `||` e `??`, sem avaliar o operando direito desnecessariamente
- [x] Tornar `?.` lazy no codegen e propagar `null` com o tipo opcional correto
- [x] Validar unwrap `!` em runtime e emitir erro controlado em vez de dereferenciar `null`
- [x] Definir e testar divisão por zero, overflow aritmético e casts fora do intervalo em debug e release
- [x] Auditar avaliação única e ordem esquerda-para-direita de operandos, argumentos e callbacks

### Expressões e operadores

- [x] Operadores unários numéricos `-value` e `+value`
- [x] Incremento e decremento prefixo e postfixo: `++value`, `value++`, `--value`, `value--`
- [x] Operadores bitwise `&`, `|`, `^`, `~`, `<<`, `>>` e `>>>`, incluindo atribuições compostas
- [x] Operador condicional ternário `condition ? whenTrue : whenFalse`
- [x] Operador `as` para type assertions (`value as Type`)
- [x] Operadores de narrowing `typeof` e `in`, compartilhados pelo compilador e LSP
- [x] `typeof` type query operator para reuso de tipos (`type T = typeof expr`)
- [x] Literais numéricos hexadecimais, binários, octais, notação científica e separadores `_`
- [x] Literais de expressões regulares `/pattern/flags` com sintaxe próxima de TypeScript/ECMAScript e validação nativa pela crate Rust `regex`
- [x] API completa de expressões regulares (`test`, `exec`, `execAll`, `match`, `matchAll`, `search`, `replace`, `split`, `new RegExp`, propriedades e flags `i`/`m`/`s`/`x`), preservando semântica nativa e documentando recursos intencionalmente não suportados (look-around, look-behind, backreferences e flags `g`/`u`/`y`/`d`, com matching global explícito via `execAll`/`matchAll`)
- [x] Conversões numéricas explícitas, com regras documentadas para truncamento, sinal, overflow e divisão por zero

### Controle de fluxo

- [x] `break` e `continue` com validação de contexto
- [x] Encadeamento `else if`
- [x] Laço `do ... while`
- [x] Laço `for...of` para iteração sobre arrays
- [x] `switch` com `case`, `default` e análise de fluxo (fallthrough explícito pendente)
- [x] Código inalcançável (regra de lint `no-unreachable-code`) e validação de todos os caminhos de retorno no compilador

### Funções e declarações

- [x] Parâmetros opcionais, valores padrão e parâmetros rest
- [x] Inferência de retorno para funções nomeadas sem anotação explícita
- [x] Desestruturação de arrays e objetos em declarações
- [x] Desestruturação de arrays e objetos em parâmetros
- [x] Operadores spread e rest para arrays e objetos (parsing, AST, type-checking, codegen com `Expr::Spread`)
- [x] Type aliases, tipos literais, unions e narrowing correspondente
- [x] Modificadores `readonly` para referências, propriedades e arrays

### Tipos e biblioteca essencial

- [x] API nativa de `string`: `length`, `charAt`, `charCodeAt`, `indexOf`, `lastIndexOf`, `includes`, `startsWith`, `endsWith`, `slice`, `substring`, `trim`, `trimStart`, `trimEnd`, `toLowerCase`, `toUpperCase`, `split`, `concat`, `replace`, `repeat`, `padStart` e `padEnd`
- [ ] Interpolação e conversão explícita para string de todos os tipos primitivos
- [x] `Array.isArray`
- [ ] Métodos essenciais de arrays ainda ausentes, com matriz de compatibilidade documentada
- [x] Objetos com propriedades opcionais, readonly, atualização imutável e verificação de excesso de propriedades
- [x] Definir os equivalentes seguros de `unknown`, `never` e `undefined`, sem introduzir `any` implicitamente
- [x] Conjunto completo de tipos numéricos: `i32`, `i64`, `i128`, `isize`, `u32`, `u64`, `u128`, `usize`, `f32`, `f64`, `f128`, com suporte a constantes mín/máx, wrapping semântico e conversões explícitas entre todos os pares
- [x] Comentários de documentação `/** ... */` integrados a hover, completion e futura geração automática de documentação

### Tipos utilitários estáticos

- [x] Interfaces e type aliases genéricos do usuário (`interface Container<T>`, `type Pair<A, B>`), com genéricos aninhados
- [x] `keyof T`, herança de interface (`interface B extends A`) e uniões de tipos literais
- [x] Tipos condicionais `T extends U ? X : Y` com distribuição sobre uniões e `infer`
- [x] Utilitários estruturais: `Partial`, `Required`, `Readonly`, `Pick`, `Omit` e `Record` de chave literal
- [x] Utilitários de função e união: `ReturnType`, `Parameters`, `Exclude` e `Extract`
- [x] `Record<string, T>` dinâmico como map de runtime (hash map nativo com `size`, `has`, `delete`, `keys` e iteração)

## Próximos fundamentos da linguagem

- [x] Análise de fluxo para ownership, moves e nullability em todos os caminhos
- [x] Lifetimes e validação de referências que escapam do escopo
- [ ] Destruição determinística (`Drop`) para valores com recursos
- [x] Arrays tipados, mutáveis e com indexação verificada em runtime
- [ ] Slices emprestados com integração ao borrow checker
- [x] Tuplas TypeScript-like e interfaces como structs nativas
- [ ] Enums algébricos nativos, fechados e nominais, sem reproduzir o objeto JavaScript emitido pelo TypeScript
- [ ] Variantes de enum unitárias, com payload posicional e com campos nomeados
- [ ] Representação LLVM discriminada (`tag` + payload), com layout estável somente quando declarado explicitamente para FFI ou persistência
- [ ] Proibir enums heterogêneos e conversões implícitas de inteiros ou strings; parsing, serialização e acesso ao nome da variante devem ser explícitos
- [x] Pattern matching com sintaxe TypeScript (`match`, `case`, `default`, wildcard `_`, bindings, object destructure, guards `when`) com codegen para uniões discriminadas
- [x] Checagem de exaustividade e detecção de braços inalcançáveis para uniões
- [ ] Generics, traits e bounds completos
- [x] Funções genéricas nomeadas com sintaxe `<T>`, argumentos explícitos, inferência por argumentos, constraints `extends` e substituição recursiva de tipos
- [x] Monomorfização LLVM sob demanda, com uma especialização reutilizável por combinação concreta de tipos
- [ ] Funções genéricas como valores, múltiplas constraints e bounds equivalentes a traits
- [x] Contextual typing de arrow functions em callbacks e valores de função, com inferência de parâmetros e retorno
- [x] Closures com captura de ambiente completa
- [x] Closure conversion nativa para capturas por valor de tipos `Copy`, com representação `{ function, environment }` e chamadas indiretas via LLVM
- [x] ABI tipada para callbacks síncronos, com liberação de ambientes temporários e preservação de closures armazenadas
- [x] Captura de recursos não-`Copy`, escolha entre move/borrow e validação de closures que escapam do escopo
- [ ] Compatibilidade progressiva com a superfície moderna do TypeScript 7, com matriz explícita de recursos suportados, divergentes e pendentes
- [x] Imports nomeados com alias: `import { add as sum } from "./math"`
- [ ] Import default: `import sum from "./math"`
- [ ] Import por namespace: `import * as math from "./math"`
- [ ] Imports mistos quando fizerem sentido para a semântica do rsts: `import sum, { minus } from "./math"`
- [ ] Export nomeado por declaração já existente deve continuar como forma mínima: `export const sum = ...`, `export function sum(...) { ... }`, `export interface User { ... }` e `export type User = ...`
- [ ] Export separado de bindings já declarados: `const sum = ...; export { sum };`
- [ ] Export múltiplo separado: `export { sum, minus };`
- [ ] Export com alias: `export { sum as add };`
- [ ] Export default por referência: `const sum = ...; export default sum;`
- [ ] Export default por declaração: `export default function sum(...) { ... }` e `export default const sum = ...`
- [ ] Export misto default e nomeado quando adotado pela gramática: `export default sum, { minus };`
- [ ] Reexports de módulos locais: `export { sum } from "./math"` e `export * from "./math"`
- [ ] Resolução de pacotes externos
- [ ] Visibilidade pública e privada
- [ ] Macros e metaprogramação (macros higiênicas ou equivalente)
- [ ] Sistema de atributos/decorators (`@test`, `@deprecated`, serialization hints etc.)
- [x] Tratamento de erros com tipos equivalentes a `Result<T, E>` e `?`
- [ ] Operações `unsafe` isoladas e auditáveis para FFI e baixo nível
- [ ] Funções geradoras `Generator` e `AsyncGenerator` (`function*`, `yield`, `yield*`) com iteração preguiçosa

## Plataforma de backend

- [x] Métodos nativos de arrays: `push`, `unshift`, `reverse`, `includes`, `indexOf`, `lastIndexOf`, `slice`, `concat`, `fill`, `copyWithin`, `toReversed`, `with` e `join`
- [x] Métodos funcionais de arrays `map`, `filter`, `reduce`, `find`, `some`, `every` e `forEach`
- [ ] Estender ownership e lifetimes da ABI de closures para callbacks assíncronos ou que escapem da chamada
- [x] Inferência genérica contextual para callbacks e métodos de coleções, incluindo acumuladores heterogêneos em `reduce`
- [x] Conjunto funcional de arrays: `map`, `filter`, `reduce`, `reduceRight`, `find`, `findIndex`, `findLast`, `findLastIndex`, `some`, `every`, `forEach`, `sort`, `toSorted`, `flat` e `flatMap`
- [ ] Generalizar `flat` para profundidade determinada em runtime quando o sistema de tipos suportar representação existencial do resultado
- [ ] API de data e hora com **sintaxe** inspirada na proposta `Temporal` do JavaScript (apenas a superfície familiar, não a API `Temporal` em si, que nem foi lançada no JS), gerenciada por uma crate nativa de Rust, sem dependência de Node.js
- [ ] Biblioteca padrão para strings, coleções e iteradores
- [ ] Abstração nativa de sistema de arquivos na biblioteca padrão, sem dependência de Node.js
- [ ] APIs de arquivos com erros tipados equivalentes a `Result`, sem encerrar o processo automaticamente
- [ ] Sistema de pacotes, resolução de dependências e lockfile
- [x] `rsts fmt` — formatador de código nativo (seguir `dprint` ou `rustfmt` como referência)
- [x] Linter nativo `rsts lint` com regras `no-unused-vars`, `no-unused-imports`, `no-unused-functions`, `prefer-const`, `no-shadow`, `no-force-unwrap`, `no-unreachable-code`, `no-empty-catch` e `no-unsafe-finally`
- [ ] Test runner nativo integrado
- [ ] Gerador de documentação
- [ ] Modo de desenvolvimento com hot reload para HTTP e outros executáveis, avaliando `rsts dev` como interface principal e `rsts run --watch` como alternativa, com file watcher, debounce, recompilação incremental, reinício do processo e graceful shutdown
- [x] Variáveis de ambiente tipadas via `process.env` com schema `.env` e Validator Decorations
- [ ] Argumentos de linha de comando (`process.argv`)
- [ ] Diretórios, processos e sinais
- [x] Runtime HTTP nativo baseado em Axum, Hyper e Tokio, com roteador por método, fallback e processamento concorrente
- [x] API `HttpRouter` com `get`, `post`, `put`, `patch`, `delete`, `fallback` e `listen`
- [x] Métodos HTTP `head`, `options`, `connect`, `trace` e `all`
- [x] CORS configurável por roteador com preflight, credentials, headers expostos e cache
- [ ] Parâmetros de rota, query string, headers, cookies e respostas configuráveis
- [ ] Upload de corpo binário no runtime HTTP: hoje o corpo do request é entregue ao handler como texto (`CString`), então bytes nulos quebram uploads binários; suportar corpo binário (`Uint8Array`/`ArrayBuffer` ou stream), com limite de tamanho configurável (default 2 MB, igual ao Axum)
- [ ] Middleware, estado compartilhado, tratamento tipado de erros e graceful shutdown
- [ ] Geração automática de documentação OpenAPI e interface Swagger UI a partir de rotas e tipos HTTP
- [ ] TCP, UDP, DNS, HTTP e TLS
- [ ] Runtime assíncrono com `async` / `await`, timers e cancelamento
- [ ] Concorrência segura com threads, canais e tipos `Send` / `Sync`
- [ ] Drivers de banco de dados e pooling de conexões
- [ ] Serialização JSON e formatos comuns
- [ ] FFI C com ABI estável
- [ ] Builds reproduzíveis e compilação cruzada
- [ ] Exit codes explícitos do processo compilado, com convenção `0` para sucesso e diferente de zero para erro
- [ ] Captura de erros globais (handler de topo para erros/panics não tratados, escrevendo em stderr e encerrando com código diferente de zero)

## Coleções e estruturas de dados

- [x] `Map<K, V>` com API `new Map()`, `set`, `get`, `has`, `delete`, `size`, `keys`, `values`, `entries` e iteração `for...of` (entries `[K, V]`), sobre `HashMap` nativo com ordem de inserção e chaves string ou numéricas/booleanas; `Record<string, T>` compartilha o mesmo backend
- [x] `Set<T>` com `new Set()`, `add`, `has`, `delete`, `size`, `values`, unicidade e iteração `for...of` sobre `HashSet` nativo com ordem de inserção
- [ ] `WeakMap`, `WeakSet` e `WeakRef` com semântica de referências fracas
- [ ] `Symbol` como identificador único primitivo, com contador atômico global de 64 bits e comparação por id

## Dados binários e typed arrays

- [ ] `ArrayBuffer` e `DataView`
- [ ] Typed arrays: `Int8Array`, `Uint8Array`, `Uint8ClampedArray`, `Int16Array`, `Uint16Array`, `Int32Array`, `Uint32Array`, `Float32Array`, `Float64Array`, `BigInt64Array` e `BigUint64Array`

## Desempenho e produção

- [x] Testes automatizados do lexer, parser, checker e codegen
- [x] Suíte de programas que devem falhar em compilação
- [ ] Benchmarks reproduzíveis contra Node.js, Rust e outras runtimes
- [ ] Configuração de otimização por projeto e perfil
- [ ] LTO, otimização orientada por perfil e redução do tamanho do binário
- [ ] Sanitizers e fuzzing do parser e do compilador
- [ ] Política de compatibilidade e versionamento da linguagem
- [ ] Especificação formal da sintaxe e da semântica
- [ ] Rename, referências, signature help, formatação e tokens semânticos via LSP
- [ ] Debug symbols (DWARF), stepping e integração com depuradores (LLDB, GDB, VS Code Debug Adapter)

### Gerenciamento de Memória, Escopo e Ciclo de Vida (Lifetimes)
- [x] Implementação de Non-Lexical Lifetimes (NLL) para reduzir falsos positivos no borrow checker
- [x] Análise de fluxo de controle isolada por ramificação (`if`/`else`) para invalidação de ownership em moves
- [x] Semântica de movimentação explícita vs Cópia implícita para tipos primitivos (`Copy` trait equivalente interno)
- [x] Especificação e diferenciação semântica entre tipos `string` (owned/heap) e `&string` (fatia/borrowed)

### Especificação de Compatibilidade e Divergência com TS
- [ ] Publicação do Manifesto de Divergências (ex: abolição de `undefined`, `any` e herança de classes)
- [ ] Validação estrita de tipagem estrutural vs representação nominal no LLVM (geração de v-tables otimizadas)
- [x] Suporte a Template Literals `` `text ${expr}` `` com otimização de alocação de buffer em tempo de compilação

### Ecossistema, Testes e DX de Sistemas
- [ ] Comando `rsts check` para verificação rápida de tipos e empréstimos sem codegen
- [ ] Comando `rsts test` nativo com runner integrado e asserções integradas à linguagem
- [ ] Sistema de documentação executável (testes integrados em blocos de comentários JSDoc `/** */`)
- [ ] Diagnósticos ricos no terminal com renderização de código afetado (span highlighting) e sugestões de correção (`help:`)

## Compatibilidade e divergências com TypeScript

- [ ] Matriz oficial: suportado, parcialmente suportado, divergente e não planejado
- [ ] Documentar ausência intencional de `any`
- [ ] Documentar ausência intencional de `undefined`
- [ ] Explicar `T?` como alternativa segura a `T | null | undefined`
- [ ] Explicar diferenças entre classes TS e modelo rsts
- [ ] Explicar diferenças entre enum TS e enum algébrico rsts
- [ ] Explicar regras de coerção: sem coerções implícitas perigosas
- [ ] Explicar igualdade: `===` e `!==` como padrão obrigatório

## Ferramentas do ecossistema

- [ ] `rsts new --lib` para criar bibliotecas
- [ ] `rsts init` para inicializar projeto em pasta existente
- [ ] `rsts clean` — limpa o diretório target/
- [ ] `rsts build --target wasm32` — compilação para WebAssembly
- [ ] `rsts doc` — geração de documentação
- [ ] `rsts add` para adicionar dependências
- [ ] `rsts update` para atualizar lockfile
- [ ] Cache incremental de compilação — recompilar só o que mudou
- [ ] Diretório `target/` padronizado
- [ ] Lockfile `rsts.lock`

## Diagnósticos e experiência de erro

- [ ] Mensagens com `error:`, `help:` e `note:`
- [ ] Sugestões automáticas de correção
- [x] Diagnósticos específicos para ownership, borrow e nullability
- [ ] Stack traces legíveis em panics controlados
- [ ] `RSTS_BACKTRACE=1` para depuração
- [ ] `--explain E0001` para explicar códigos de erro
- [ ] Sistema de error codes com categorias, estabilidade semântica e versionamento
- [ ] `--emit llvm-ir`
- [ ] `--emit ast`
- [ ] `--emit hir`
- [ ] `--emit mir` ou IR semântico próprio

## Strings e texto

- [x] Strings multilinhas
- [x] Escapes Unicode
- [ ] Encoding UTF-8 documentado
- [ ] Iteração por bytes, chars e grapheme clusters

## Testes

- [ ] Funções de teste com decorator/atributo, exemplo: `@test`
- [ ] Asserções nativas: `assert`, `assertEqual`, `assertThrows`
- [ ] Snapshot tests opcionais
- [ ] Cobertura de código

## Interoperabilidade

- [ ] FFI C: expor funções rsts para C com ABI estável (`extern "C"`)
- [ ] Geração de headers `.h`
- [ ] Geração de bindings TypeScript `.d.ts`
- [ ] Exportar bibliotecas como `.so`, `.dll` e `.dylib`
- [ ] Geração de bindings JS para WASM

## Sistema de pacotes

- [ ] Registro de pacotes
- [ ] Dependências locais por path
- [ ] Dependências por Git
- [ ] Dependências versionadas
- [ ] SemVer oficial
- [ ] Namespaces de pacotes
- [ ] Publicação com `rsts publish`

## Especificação da linguagem

- [ ] Gramática oficial (formal)
- [ ] Especificação de tipos
- [ ] Especificação de ownership e borrowing
- [ ] Especificação de nullability
- [ ] Especificação de avaliação esquerda-para-direita
- [ ] Especificação de layout de memória
- [ ] Especificação de ABI
- [ ] Política de estabilidade

## Modelo de segurança

- [ ] Blocos `unsafe` isolados e auditáveis para FFI e baixo nível
- [ ] Regras do que é permitido em `unsafe`
- [ ] Lints para APIs unsafe
- [ ] Detecção de vazamento de referências
- [ ] Validação de ponteiros raw em debug

## Editores de código

- [ ] No VS Code em Command Palletes tem a opção rust analyzer: Restart server, queria essa mesma opção pra o rsts: Restart server e pesquisar por outras opções

## Critério de segurança

Os itens atuais de ownership e borrowing são uma base, não equivalem ainda às garantias completas do Rust. A linguagem só deverá se declarar segura para uso em produção depois de validar lifetimes, destruição, concorrência, FFI, análise de fluxo e todos os caminhos de controle com uma suíte ampla de testes negativos.

---

## Entrega da v0.1.0

Recorte de completude básica para fechar a v0.1.0, seguindo o foco em backend e ferramentas de linha de comando. Os fundamentos já implementados estão marcados nas seções acima; abaixo ficam apenas os tópicos que faltam ou que estão parcialmente prontos, com o que já existe marcado.

### Tier 1 — essencial (bloqueia programas do dia a dia)

- [x] Interpolação de todos os primitivos em template literals (`` `${valor}` ``)
- [x] Conversão explícita primitivo → string (`String(x)`, `x.toString()`)
- [x] Parsing string → número (`Number(s)`, `parseInt`, `parseFloat`), retornando `T?`
- [x] Métodos essenciais de arrays (`at`, `keys`, `values`, `entries`, `Array.from`, `Array.of`) com matriz de compatibilidade documentada no `README.md`
- [x] Exit codes explícitos do processo compilado (`process.exit(código)`; `0` no sucesso, `1` em erro não tratado)
- [x] Captura de erros globais (throw não tratado imprime em stderr e encerra com código diferente de zero)

### Tier 2 — recomendado (coerência e DX de um 0.1.0 sério)

- [x] Diagnósticos no padrão `rustc`: code frame com `^^^^`, related information e `help:` concretos nos erros comuns (`E0308`, `E0382`, `E0384`/`E0500`, `E0425`, `E0599`, borrow/ownership/nullability)
- [x] Comando `rsts check` para verificação rápida de tipos e empréstimos sem codegen
- [x] História de testes: `@test`, `rsts test` (relatório ok/FAIL + exit code) e asserções nativas `assert` e `assertEqual` (`assertThrows` pendente)

### Tier 3 — pode ficar para depois da v0.1.0

- [ ] Enums algébricos com payload (tagged unions já cobrem o caso de uso)
- [ ] `Generator` e `AsyncGenerator`
- [ ] Generics como valores, múltiplas constraints e traits/bounds completos
- [ ] Visibilidade `public`/`private`
- [ ] Destruição determinística (`Drop`) e slices emprestados
- [ ] `async`/`await`, concorrência, drivers de banco, data/hora com sintaxe estilo `Temporal` sobre crate nativa de Rust
- [ ] FFI C, WebAssembly e sistema de pacotes

---
