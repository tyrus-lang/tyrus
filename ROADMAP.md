# Roadmap da linguagem rsts

Objetivo: oferecer binários nativos rápidos e segurança de memória inspirada em
Rust, preservando uma sintaxe familiar para quem desenvolve em TypeScript. O
foco inicial é software de backend e ferramentas de linha de comando, não o
JavaScript executado em navegadores.

## Prioridade imediata: completude básica da linguagem

Antes de ampliar HTTP, banco de dados, concorrência ou outras plataformas,
fechar as construções cotidianas abaixo. Esses itens devem permanecer à frente
de funcionalidades grandes enquanto ainda houver lacunas básicas.

## Implementado

- [x] Projetos com manifesto `rsts.json` e ponto de entrada configurável
- [x] Lexer e parser para arquivos `.rsts`
- [x] `rsts fmt` — formatador de código nativo com configuração `rsts-fmt.json`
- [x] Tipos primitivos básicos: `i32`, `i64`, `f32`, `f64`, `bool`, `string` e `void`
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
- [x] Tipos opcionais `T?`, `null`, `??`, `?.` e unwrap `!`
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
- [x] Interfaces estruturais, object literals, propriedades opcionais, checagem
      de excesso de propriedades, atualização imutável e acesso tipado a
      propriedades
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
- [ ] Operador `as` para type assertions (`value as Type`)
- [ ] Operadores de narrowing `typeof` e `in`, compartilhados pelo compilador e LSP
- [ ] `typeof` type query operator para reuso de tipos (`type T = typeof expr`)
- [ ] Literais numéricos hexadecimais, binários, octais, notação científica e separadores `_`
- [ ] Conversões numéricas explícitas, com regras documentadas para truncamento, sinal, overflow e divisão por zero

### Controle de fluxo

- [x] `break` e `continue` com validação de contexto
- [x] Encadeamento `else if`
- [x] Laço `do ... while`
- [x] Laço `for...of` para iteração sobre arrays
- [x] `switch` com `case`, `default` e análise de fluxo (fallthrough explícito pendente)
- [ ] Código inalcançável e validação consistente de todos os caminhos de retorno

### Funções e declarações

- [x] Parâmetros opcionais, valores padrão e parâmetros rest
- [x] Inferência de retorno para funções nomeadas sem anotação explícita
- [x] Desestruturação de arrays e objetos em declarações
- [ ] Desestruturação de arrays e objetos em parâmetros
- [x] Operadores spread e rest para arrays e objetos (parsing, AST, type-checking, codegen com `Expr::Spread`)
- [ ] Type aliases, tipos literais, unions e narrowing correspondente
- [ ] Modificadores `readonly` para referências, propriedades e arrays

### Tipos e biblioteca essencial

- [x] API nativa de `string`: `length`, `charAt`, `charCodeAt`, `indexOf`, `lastIndexOf`, `includes`, `startsWith`, `endsWith`, `slice`, `substring`, `trim`, `trimStart`, `trimEnd`, `toLowerCase`, `toUpperCase`, `split`, `concat`, `replace`, `repeat`, `padStart` e `padEnd`
- [ ] Interpolação e conversão explícita para string de todos os tipos primitivos
- [ ] `Array.isArray` e métodos essenciais ainda ausentes, com matriz de compatibilidade documentada
- [ ] Objetos com propriedades opcionais, readonly, atualização imutável e verificação de excesso de propriedades
- [ ] Definir os equivalentes seguros de `unknown`, `never` e `undefined`, sem introduzir `any` implicitamente
- [x] Conjunto completo de tipos numéricos: `i32`, `i64`, `i128`, `u32`, `u64`, `u128`, `f32`, `f64`, `f128`, com suporte a constantes mín/máx, wrapping semântico e conversões explícitas entre todos os pares
- [x] Comentários de documentação `/** ... */` integrados a hover, completion e futura geração automática de documentação

## Próximos fundamentos da linguagem

- [ ] Análise de fluxo para ownership, moves e nullability em todos os caminhos
- [ ] Lifetimes e validação de referências que escapam do escopo
- [ ] Destruição determinística (`Drop`) para valores com recursos
- [x] Arrays tipados, mutáveis e com indexação verificada em runtime
- [ ] Slices emprestados com integração ao borrow checker
- [ ] Tuplas e structs
- [ ] Enums algébricos nativos, fechados e nominais, sem reproduzir o objeto JavaScript emitido pelo TypeScript
- [ ] Variantes de enum unitárias, com payload posicional e com campos nomeados
- [ ] Representação LLVM discriminada (`tag` + payload), com layout estável somente quando declarado explicitamente para FFI ou persistência
- [ ] Proibir enums heterogêneos e conversões implícitas de inteiros ou strings; parsing, serialização e acesso ao nome da variante devem ser explícitos
- [x] Pattern matching com sintaxe TypeScript (`match`, `case`, `default`, wildcard `_`, bindings, object/array destructure, guards `when`) — codegen retorna erro temporário
- [ ] Checagem de exaustividade e detecção de braços inalcançáveis
- [ ] Generics, traits e bounds completos
- [x] Funções genéricas nomeadas com sintaxe `<T>`, argumentos explícitos, inferência por argumentos, constraints `extends` e substituição recursiva de tipos
- [x] Monomorfização LLVM sob demanda, com uma especialização reutilizável por combinação concreta de tipos
- [ ] Funções genéricas como valores, múltiplas constraints e bounds equivalentes a traits
- [x] Contextual typing de arrow functions em callbacks e valores de função, com inferência de parâmetros e retorno
- [ ] Closures com captura de ambiente completa
- [x] Closure conversion nativa para capturas por valor de tipos `Copy`, com representação `{ function, environment }` e chamadas indiretas via LLVM
- [x] ABI tipada para callbacks síncronos, com liberação de ambientes temporários e preservação de closures armazenadas
- [ ] Captura de recursos não-`Copy`, escolha entre move/borrow e validação de closures que escapam do escopo
- [ ] Compatibilidade progressiva com a superfície moderna do TypeScript 7, com matriz explícita de recursos suportados, divergentes e pendentes
- [ ] Imports default e por namespace, reexports e resolução de pacotes externos
- [ ] Visibilidade pública e privada
- [ ] Macros e metaprogramação (macros higiênicas ou equivalente)
- [ ] Sistema de atributos/decorators (`@test`, `@deprecated`, serialization hints etc.)
- [ ] Tratamento de erros com tipos equivalentes a `Result<T, E>` e `?`
- [ ] Operações `unsafe` isoladas e auditáveis para FFI e baixo nível

## Plataforma de backend

- [x] Métodos nativos de arrays: `push`, `unshift`, `reverse`, `includes`, `indexOf`, `lastIndexOf`, `slice`, `concat`, `fill`, `copyWithin`, `toReversed`, `with` e `join`
- [x] Métodos funcionais de arrays `map`, `filter`, `reduce`, `find`, `some`, `every` e `forEach`
- [ ] Estender ownership e lifetimes da ABI de closures para callbacks assíncronos ou que escapem da chamada
- [x] Inferência genérica contextual para callbacks e métodos de coleções, incluindo acumuladores heterogêneos em `reduce`
- [x] Conjunto funcional de arrays: `map`, `filter`, `reduce`, `reduceRight`, `find`, `findIndex`, `findLast`, `findLastIndex`, `some`, `every`, `forEach`, `sort`, `toSorted`, `flat` e `flatMap`
- [ ] Generalizar `flat` para profundidade determinada em runtime quando o sistema de tipos suportar representação existencial do resultado
- [ ] API `Temporal` nativa em Rust alinhada à especificação ECMAScript, sem dependência de Node.js
- [ ] Biblioteca padrão para strings, coleções e iteradores
- [ ] Abstração nativa de sistema de arquivos na biblioteca padrão, sem dependência de Node.js
- [ ] APIs de arquivos com erros tipados equivalentes a `Result`, sem encerrar o processo automaticamente
- [ ] Sistema de pacotes, resolução de dependências e lockfile
- [x] `rsts fmt` — formatador de código nativo (seguir `dprint` ou `rustfmt` como referência)
- [ ] Test runner, linter e gerador de documentação
- [ ] Modo de desenvolvimento com hot reload para HTTP e outros executáveis, avaliando `rsts dev` como interface principal e `rsts run --watch` como alternativa, com file watcher, debounce, recompilação incremental, reinício do processo e graceful shutdown
- [ ] Argumentos de linha de comando e variáveis de ambiente
- [ ] Diretórios, processos e sinais
- [x] Runtime HTTP nativo baseado em Axum, Hyper e Tokio, com roteador por método, fallback e processamento concorrente
- [x] API `HttpRouter` com `get`, `post`, `put`, `patch`, `delete`, `fallback` e `listen`
- [x] Métodos HTTP `head`, `options`, `connect`, `trace` e `all`
- [x] CORS configurável por roteador com preflight, credentials, headers expostos e cache
- [ ] Parâmetros de rota, query string, headers, cookies e respostas configuráveis
- [ ] Middleware, estado compartilhado, tratamento tipado de erros e graceful shutdown
- [ ] Geração automática de documentação OpenAPI e interface Swagger UI a partir de rotas e tipos HTTP
- [ ] TCP, UDP, DNS, HTTP e TLS
- [ ] Runtime assíncrono com `async` / `await`, timers e cancelamento
- [ ] Concorrência segura com threads, canais e tipos `Send` / `Sync`
- [ ] Drivers de banco de dados e pooling de conexões
- [ ] Serialização JSON e formatos comuns
- [ ] FFI C com ABI estável
- [ ] Builds reproduzíveis e compilação cruzada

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
- [ ] Implementação de Non-Lexical Lifetimes (NLL) para reduzir falsos positivos no borrow checker
- [ ] Análise de fluxo de controle isolada por ramificação (`if`/`else`) para invalidação de ownership em moves
- [ ] Semântica de movimentação explícita vs Cópia implícita para tipos primitivos (`Copy` trait equivalente interno)
- [ ] Especificação e diferenciação semântica entre tipos `string` (owned/heap) e `&string` (fatia/borrowed)

### Especificação de Compatibilidade e Divergência com TS
- [ ] Publicação do Manifesto de Divergências (ex: abolição de `undefined`, `any` e herança de classes)
- [ ] Validação estrita de tipagem estrutural vs representação nominal no LLVM (geração de v-tables otimizadas)
- [ ] Suporte a Template Literals `` `text ${expr}` `` com otimização de alocação de buffer em tempo de compilação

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
- [ ] Diagnósticos específicos para ownership, borrow e nullability
- [ ] Stack traces legíveis em panics controlados
- [ ] `RSTS_BACKTRACE=1` para depuração
- [ ] `--explain E0001` para explicar códigos de erro
- [ ] Sistema de error codes com categorias, estabilidade semântica e versionamento
- [ ] `--emit llvm-ir`
- [ ] `--emit ast`
- [ ] `--emit hir`
- [ ] `--emit mir` ou IR semântico próprio

## Strings e texto

- [ ] Strings multilinhas
- [ ] Escapes Unicode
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

### Cores no terminal

import { styleText } from 'node:util';

// Exemplo básico de uso
const mensagemErro = styleText('red', 'Deu ruim no servidor!');
console.log(mensagemErro);

// Aplicando múltiplos estilos (passando um array)
const sucessoNegrito = styleText(['green', 'bold'], 'Sucesso absoluto!');
console.log(sucessoNegrito);
Os estilos mais comuns suportados nativamente:
Modificadores: bold, italic, underline, strikethrough

Cores de Texto: black, red, green, yellow, blue, magenta, cyan, white, gray

Cores de Fundo: bgBlack, bgRed, bgGreen, bgYellow, bgBlue, bgMagenta, bgCyan, bgWhite

## Critério de segurança

Os itens atuais de ownership e borrowing são uma base, não equivalem ainda às
garantias completas do Rust. A linguagem só deverá se declarar segura para uso
em produção depois de validar lifetimes, destruição, concorrência, FFI, análise
de fluxo e todos os caminhos de controle com uma suíte ampla de testes negativos.

---

### Ordem recomendada para os próximos ciclos

1. ~~Corrigir short-circuit, optional chaining, unwrap, divisão por zero e ordem de avaliação.~~ ✅
2. ~~Operadores unários, incremento/decremento, `break`, `continue`, `else if`, ternário e literais numéricos completos.~~ ✅
3. ~~API nativa de `string`~~ ✅
4. ~~Parâmetros opcionais/default/rest, inferência de retorno e desestruturação.~~ ✅
5. ~~Bitwise, `do ... while`, `switch`, spread/rest, pattern matching e refinamento da análise de fluxo.~~ ✅
6. ~~Type aliases, unions, tipos literais, `readonly`, `unknown` e `never`.~~ ✅
7. ~~**Desestruturação em parâmetros** — estender `ParamPattern` para arrays e objetos em parâmetros de função.~~ ✅
8. ~~**`for...of`** — iteração sobre arrays com sintaxe `for (const elem of array)`.~~ ✅
9. ~~**Objetos: opcionais, excesso de props, atualização imutável** — campos `?` em object types, checagem de props extras, `{ ...obj, key: val }`.~~ ✅
10. ~~**Type assertions (`as`)** — `value as Type` para narrowing explícito, com validação em debug.~~ ✅
11. ~~**Operador `typeof`** — narrowing em runtime (`typeof x === "string"`) e type query (`type T = typeof expr`).~~ ✅  
    - *Limitação conhecida:* o narrowing vale apenas no type checker; o codegen ainda não aplica narrowing de tipos em escopos de `if`/`else`, portanto `console.log(x)` dentro de um branch narrowed ainda vê o tipo união original.
12. ~~**Conjunto completo de tipos numéricos** — `i32`, `i64`, `i128`, `u32`, `u64`, `u128`, `f32`, `f64`, `f128`, constantes mín/máx, wrapping semântico e conversões explícitas entre todos os pares.~~ ✅
13. ~~**`as const`** — literais profundamente imutáveis com tipo widening controlado.~~ ✅
14. ~~**Comentários de documentação `/** ... */`** — integrados a hover, completion e futura geração de docs.~~ ✅
15. ~~**Conversões e literais numéricos** — hex `0xFF`, bin `0b101`, oct `0o77`, notação científica, separadores `_`, regras de truncamento e overflow.~~ ✅
16. **Análise de fluxo para ownership** — NLL (Non-Lexical Lifetimes), invalidação por ramificação, precisão em cadeias de if/else.
17. **Codegen de narrowing com uniões taggeadas** — representar uniões como structs LLVM com discriminante + payload para que `typeof` em runtime e o acesso a `val` dentro de branches narrowed reflitam o tipo real do valor. Desbloqueia `console.log(val)` dentro de `if (typeof val === "number")`.
18. **Lifetimes e validação de referências** — impedir que referências escapem do escopo do dado emprestado.
19. **Tuplas e structs** — tipos produto nominais com sintaxe `struct` e desestruturação.
20. **Pattern matching exaustivo** — detector de braços inalcançáveis e cobertura total de variantes de enum/união.
21. **Closures completas** — captura de recursos não-`Copy`, escolha entre move/borrow, closures que escapam.
22. **Error handling (`Result<T, E>` e `?`)** — equivalente nativo a `Result` do Rust com operador `?` para propagação.
