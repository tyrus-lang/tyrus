# Regras do projeto Tyrus

## Regra zero: oriente-se pelo graphify antes de explorar o código

- **Antes de qualquer exploração de código, rode o graphify.** Isto vale para toda pergunta do tipo "onde está", "quem chama", "como funciona" ou "o que quebra se eu mudar": use `graphify query "<pergunta>"`, `graphify explain "<conceito>"` ou `graphify path "<A>" "<B>"` **antes** de `grep`, `find`, `rg` ou de abrir arquivos de código para entender a estrutura.
- A única exceção é quando você **já sabe** o arquivo e a linha exatos e vai apenas editar ou depurar aquele trecho; aí pode ler e alterar direto. Descobrir onde fica o trecho não é exceção: isso é exploração e exige o graphify primeiro.
- Arquivos sujos em `graphify-out/` são esperados e **não** são motivo para pular o graphify. Só pule se a tarefa for justamente sobre grafo desatualizado ou incorreto, ou se o usuário disser explicitamente para não usar.
- **Depois de modificar código, rode `graphify update .`** para manter o grafo em dia (só AST, sem custo de API).
- Esta regra vale igualmente para subagentes: inclua-a no prompt de todo subagente que for explorar código.
- Os detalhes de cada comando estão na seção `graphify` no fim deste arquivo.

## Comunicação

- Sempre se comunique com o usuário em português.
- Seja direto, técnico e explícito sobre resultados, limitações e próximos passos.

## Idioma do repositório

- Todo conteúdo do repositório deve ser escrito em inglês: código, identificadores, comentários, mensagens, diagnósticos, documentação, exemplos, fixtures, testes e saída de scripts.
- As únicas exceções são `ROADMAP.md`, este `AGENTS.md`, os arquivos de planejamento em `../tyrus-roadmaps`, os arquivos Markdown localizados em português brasileiro e espanhol dentro de `docs/pt` e `docs/es`, e textos localizados na configuração i18n do VitePress em `docs/.vitepress`.
- Não introduza textos de interface ou demonstração em português fora dessas exceções e não introduza textos em espanhol fora dessas exceções.

## Direção da linguagem

- O tyrus combina sintaxe familiar de TypeScript com semântica, segurança e geração de código nativo inspiradas em Rust.
- Preserve sintaxe TypeScript sempre que ela não comprometer as garantias da linguagem. Exemplos: `T?`, `??`, `?.` e narrowing em vez de expor diretamente `Option<T>`, `Some`, `None` ou o próprio `null`. O tyrus não tem `null` nem `undefined` como valores: ausência não é um valor, e sim o estado de um `T?` sem valor. Ela é produzida de forma explícita por omissão de campo ou parâmetro opcional, por um `return;` vazio numa função que retorna `T?`, por um binding opcional declarado sem inicializador (`let x: T?;`, que começa vazio e legível via `??`/`?.`/narrowing) e por métodos nativos que não encontram resultado (`array.find` etc.). O literal `null` permanece proibido em qualquer posição de valor.
- O compilador e o Language Server devem compartilhar a mesma análise semântica. Não duplique regras de tipos ou resolução no cliente do editor.
- Funcionalidades específicas de editor devem usar LSP sempre que forem aplicáveis a mais de um editor.
- Use o TypeScript 7 como referência principal para sintaxe, sistema de tipos, biblioteca declarativa e experiência de editor, acompanhando o compilador e o Language Server nativos reescritos em Go (`typescript-go`/`tsgo`). Preserve a semântica moderna compatível com TypeScript sem confundir a implementação do compilador de referência com a implementação nativa do tyrus em Rust e LLVM.
- Trate APIs modernas de JavaScript e ECMAScript como recursos da biblioteca padrão/runtime e não como construções exclusivas do compilador TypeScript; forneça implementação nativa em Rust, sem depender de Node.js. Para data e hora, a referência é a **sintaxe** no estilo da proposta `Temporal` do JavaScript (superfície familiar e ergonômica), não a API `Temporal` em si — que sequer foi lançada no JS. O tyrus não implementa o spec do `Temporal`: expõe apenas uma sintaxe parecida e delega o gerenciamento real de datas/horas a uma crate nativa de Rust.
- Não alegue compatibilidade completa com TypeScript 7 enquanto sintaxe, tipos, runtime ou editor tiverem lacunas. Registre diferenças intencionais, como a imutabilidade profunda de arrays `const`, e mantenha diagnósticos explícitos.

## Arquitetura

- `crates/tyrus-core`: lexer, parser, AST, análise semântica, tipos, módulos e borrow checker.
- `crates/tyrus-codegen`: geração de LLVM IR e código nativo.
- `crates/tyrus-lsp`: implementação independente de editor do Language Server.
- `editors/vscode`: cliente TypeScript do VS Code, gramática e empacotamento.
- `editors/neovim`: filetype e `syntax/tyrus.vim` (gerado) + config de cliente LSP.
- `editors/zed`: extensão do Zed (crate WASM à parte, fora do workspace) que registra o `tyrus lsp` e referencia a grammar tree-sitter.
- `editors/tree-sitter-tyrus`: grammar tree-sitter (Zed/Neovim); `queries/highlights.scm` é gerado pelo `xtask`.
- `editors/intellij`: instruções para IntelliJ/WebStorm via LSP4IJ (sem plugin próprio por enquanto).
- `xtask`: gera os artefatos estáticos de editor a partir de `tyrus_core::keywords` (fonte única).
- `src`: CLI e integração dos componentes.
- `scripts/tyrus`: testa, compila e instala o compilador e o Language Server.
- `scripts/code`: valida, empacota e reinstala somente a extensão do VS Code.
- `scripts/editors`: regenera os artefatos de todos os editores (xtask + tree-sitter) e reinstala a extensão do VS Code.
- `../tyrus-roadmaps/ROADMAP.md`: roadmap principal da linguagem e referência canônica para o status geral de implementação.
- Enums nativos exportados por módulos `tyrus:*` devem seguir o padrão de `HttpStatus`: registrar o export no módulo nativo, fornecer `ResolvedEnum`, integrar analyzer/checker/codegen/LSP, cobrir alias de import e documentar apenas a API pública no `README.md`.

## Toolchain

- A versão de referência do Rust para o projeto é `v1.96.0`.
- O ambiente de desenvolvimento de referência possui `rustfmt`, Clippy, `cargo-audit`, `cargo-deny`, `cargo-llvm-cov`, `cargo-fuzz`, `cargo-geiger`, `cargo-nextest`, `cargo-outdated`, `cargo-mutants`, `cargo-bloat`, `cargo-flamegraph`, `cargo-machete`, `cargo-semver-checks`, Miri, Sanitizers LLVM, Valgrind, Hyperfine, Clang 17 e `llvm-symbolizer-17`; consulte `../tyrus-roadmaps/tyrus-devtools.md` para finalidade, instalação, execução, limitações e cadência recomendada de cada ferramenta.

## Runtime e código gerado

- Mensagens de erro, falha de validação e abort do programa gerado devem ser escritas em **stderr** e encerrar o processo com status diferente de zero. Reserve o stdout exclusivamente para a saída normal do programa (`console.log`). O stderr também carrega a "chrome" de interação com o terminal (UI de prompts interativos, progress), não apenas erros/warnings: é dado de interface, não a saída de dados do programa. Assim o stdout permanece limpo para captura em pipe (`x=$(programa)`), seguindo a convenção de `git`/`npm`/`cargo`. Todo abort de runtime deve passar por um helper de runtime: checagens de segurança inseridas pelo compilador (overflow, divisão por zero, range de narrowing, unwrap de `null`, expoente negativo) usam `tyrus_panic`; falhas de validator decorations usam `tyrus_panic_validation`. Não emita erro de runtime via `puts`/`printf` (stdout).
- O compilador instalado linka a staticlib canônica `target/<profile>/libtyrus_runtime.a`; em builds de desenvolvimento e testes, também reconhece a staticlib com hash produzida pelo Cargo em `target/<profile>/deps/libtyrus_runtime-*.a`. Após alterar `crates/tyrus-runtime`, use `cargo build --workspace` ou `cargo build -p tyrus-runtime` para regenerar a staticlib canônica; `cargo test --workspace` produz e valida a variante com hash. Um `cargo build` simples na raiz compila o runtime apenas como dependência `rlib`. O fluxo de instalação `scripts/tyrus` regenera e instala a staticlib explicitamente.

## Qualidade

- Adicione ou atualize testes para toda mudança comportamental.
- Para cada nova funcionalidade da linguagem, runtime, biblioteca padrão ou integração, adicione ou atualize um exemplo executável em `../hello-tyrus`. Organize o exemplo em uma pasta temática dentro de `src`, mantenha todo o seu conteúdo em inglês e exponha uma função que possa ser importada pelo `src/main.tyr`. Exemplos não substituem testes automatizados.
- Todo exemplo em `../hello-tyrus` deve ser autoverificável: imediatamente após cada `console.log` que imprime um valor processado pela funcionalidade, emita `console.log("assert:", <valor esperado>);` com o valor esperado escrito como literal. Assim a saída fica em pares (valor calculado seguido do valor esperado) e dá para conferir a olho se o programa produziu o resultado certo. Use o segundo argumento do `console.log` (não interpolação em template) para o valor esperado, pois ele preserva a renderização nativa de cada tipo (por exemplo `boolean` como `true`/`false`). Isto é um recurso de demonstração e não substitui os testes automatizados.
- Toda funcionalidade nova ou alterada que envolva alocação, posse ou liberação de memória (containers como `Map`/`Set`, closures, `async`/`await`, genéricos monomorfizados, agregados com campos alocados, `throw`/`catch`, controle de fluxo que sai de escopo) precisa de uma bateria de reprodução em `tests/leaks/` rodada sob valgrind (`scripts/leak-check`) antes de a funcionalidade ser considerada concluída — no mínimo um caso em loop, um temporário não vinculado, um rebind e, quando aplicável, aninhamento. Se vazar ou corromper, documente a causa raiz e o que fecharia como novo arquivo em `tests/leaks/known/` e uma linha em `tests/leaks/README.md` antes de prosseguir para outra tarefa; se ficar limpo, promova para `tests/leaks/clean/` com a mesma disciplina de documentação das entradas existentes. Corrupção (double free, use-after-free, IR inválido) é sempre categoricamente pior que vazamento: pare e resolva antes de seguir, nunca remende sob pressão.
- Para cada nova funcionalidade, atualize o `README.md` principal quando ela alterar a superfície da linguagem, CLI, runtime, biblioteca padrão ou fluxo de uso.
- **Editores compartilham a inteligência via LSP e artefatos gerados; não implemente regra de linguagem por editor.** Toda semântica (diagnósticos, hover, completion, rename, references, signature help, semantic tokens) vive no compilador e no `tyrus-lsp`, que servem VS Code, Neovim, Zed e IntelliJ/WebStorm. Não há "editar a extensão do VS Code e replicar nas outras": uma mudança de linguagem entra no `tyrus-core`/`tyrus-lsp` e chega a todos automaticamente.
- **Artefatos estáticos de editor são gerados, nunca editados à mão**: o pattern de reservadas do TextMate (VS Code), o `syntax/tyrus.vim` (Neovim) e o `queries/highlights.scm` (tree-sitter/Zed) são gerados de `tyrus_core::keywords` pelo `xtask`. Após alterar `RESERVED_FUTURE`/`ACTIVE_KEYWORDS`/`PRIMITIVE_TYPES`/`LITERAL_KEYWORDS`, rode `cargo run -p xtask` e verifique com `cargo run -p xtask -- --check`. Só edite à mão a "chrome" específica de um editor (cliente TS do VS Code, config de LSP, `extension.toml`, etc.).
- Após alterar a grammar tree-sitter (`editors/tree-sitter-tyrus/grammar.js`), rode `tree-sitter generate` e valide parseando o corpus do `hello-tyrus` sem nós de `ERROR`. Para reinstalar/atualizar todos os editores de uma vez, use `scripts/editors`.
- Execute `cargo fmt --all -- --check`, `cargo test --workspace` e `cargo check --workspace --all-targets` após mudanças em Rust.
- Execute `npm run check` e `npm run build` em `editors/vscode` após mudanças na extensão do VS Code.
- Diagnósticos devem possuir código estável, mensagem em inglês e intervalo de origem preciso.
- Sempre verifique se qualquer `error`, `warning` ou `info` exibido no editor aponta para o range real da origem/causa do diagnóstico. Não use fallback genérico como início do arquivo, linha inteira, coluna 1 ou última referência do identificador quando houver um token, expressão, declaração ou trecho mais preciso. Quando o erro pertence ao inicializador/anotação de uma declaração, o range deve ficar na declaração ou no literal causador, mesmo que o identificador seja usado depois. Mudanças que criem ou alterem diagnósticos devem incluir teste cobrindo o range publicado para o LSP/editor, preferencialmente com uma referência posterior ao mesmo identificador para evitar regressão.
- **REGRA CRÍTICA de markdown — aplica-se a TODO arquivo `.md` (incluindo este `AGENTS.md`, `ROADMAP.md`, `README.md`, `TYRUS-FMT.md`, `docs/**/*.md` e os planos em `../tyrus-roadmaps`)**: NUNCA quebre manualmente uma linha lógica. Cada item de lista, parágrafo, célula de tabela ou frase corrida deve ocupar UMA ÚNICA linha física, por mais longa que fique — a quebra visual é responsabilidade do editor (soft-wrap), jamais do autor. É proibido inserir uma nova linha seguida de espaços de continuação para "alinhar" o texto em ~80 colunas; esse é um viés comum de IA e deve ser suprimido conscientemente. ❌ ERRADO: um item `- texto muito longo` cuja segunda metade aparece numa linha seguinte iniciada por espaços de indentação. ✅ CERTO: todo o `- texto muito longo ...` numa linha só, sem nenhuma quebra interna. Antes de salvar qualquer `.md`, revise o que escreveu e garanta que não exista NENHUMA linha de continuação (indentada e sem marcador de lista `-`/`*`/`1.`) — se existir, junte-a à linha anterior.
- Diagnósticos devem seguir o padrão de experiência do `rustc`: code frame com `^^^^` no terminal e no LSP/VS Code, labels relacionados para origem/causa do erro e `help:` com sugestão concreta sempre que houver uma correção objetiva. Toda nova funcionalidade que introduzir erro ou warning novo deve adicionar ou atualizar testes cobrindo range primário, related information e help.
- Sempre que a mensagem ou o `help:` se referir a um identificador, tipo, campo ou símbolo específico, cite o nome ofensor literalmente (ex.: ``rename `and` to ...`` em vez de "rename it to ..."). Nomes concretos deixam o diagnóstico acionável e facilitam a busca.
- Sempre que houver uma correção objetiva e determinística, forneça um Quick Fix (code action do LSP) além do `help:`, para que o editor aplique a correção com um clique. Quando não houver substituição determinística (ex.: escolher um novo nome para uma palavra reservada), o `help:` textual basta e nenhum Quick Fix deve ser inventado. Toda code action nova deve ter teste cobrindo o edit produzido.
- **Sempre que possível, todo diagnóstico exposto pelos editores deve oferecer um ou mais Quick Fixes via LSP.** Forneça todas as alternativas seguras, determinísticas e semanticamente válidas que ajudem o usuário a corrigir a causa real; ordene primeiro a opção recomendada, use títulos explícitos e inclua testes para cada edit produzido. Não ofereça Quick Fix quando a correção exigir adivinhar intenção, escolher um valor ou identificador arbitrário, alterar comportamento sem uma opção claramente segura ou depender de contexto que o Language Server não consegue comprovar.
- Hover e completion de funções devem exibir nomes e tipos dos parâmetros quando disponíveis.
- **PROIBIÇÃO ABSOLUTA DE GIT E GITHUB:** nunca execute nenhum comando `git`, `gh` ou equivalente, nem use APIs, integrações, plugins, conectores ou interfaces do GitHub para consultar, criar, alterar, disparar, cancelar ou remover commits, branches, tags, remotes, issues, pull requests, releases, actions, workflows ou qualquer outro estado local ou remoto relacionado ao Git/GitHub. Não execute sequer comandos Git somente de leitura, como `git status`, `git diff`, `git log` ou `git show`. O usuário é o único responsável por todas as ações de Git e GitHub; limite-se a editar e validar arquivos locais sem operar o Git, e apenas sugira mensagens de commit em texto quando houver arquivos modificados.
- Quando sugerir mensagens de commit, escreva-as sempre em inglês (são conteúdo do repositório), usando Conventional Commits com o prefixo apropriado (`feat:`, `fix:`, `docs:`, `test:`, `refactor:` ou `chore:`), porém sem escopo e apenas com a mensagem curta em uma única linha, sem corpo. Exemplo: `feat: add .env syntax highlighting`.
- Preserve alterações existentes do usuário e não modifique arquivos fora do escopo da tarefa.
- Nunca edite ou modifique um `.gitignore` existente. A única exceção é o comando `tyrus new`, que cria o `.gitignore` inicial de um projeto novo; nenhum outro fluxo (build, LSP, etc.) deve tocar no `.gitignore`.

## Documentação e sincronização entre idiomas

- A documentação em `docs/` existe em três locales que devem permanecer idênticos em conteúdo: a raiz `docs/` é o inglês (`en`), `docs/pt/` é o português brasileiro (`pt-BR`) e `docs/es/` é o espanhol (`es`). Toda edição, adição ou remoção feita em qualquer arquivo de um locale deve ser replicada na página equivalente dos outros dois no mesmo commit, preservando a estrutura (mesmos títulos, seções, blocos de código e ordem). Só o texto em prosa muda de idioma; identificadores, exemplos de código e saídas permanecem em inglês em todos os locales, conforme a regra de idioma do repositório. Nunca deixe um locale à frente dos outros.
- Após qualquer mudança em `docs/`, rode `npm run docs:check` e garanta que a checagem de paridade estrutural passe para as três línguas.
- `README.md`, `../tyrus-roadmaps/ROADMAP.md` e os três locales de `docs/` descrevem a mesma linguagem e devem contar a mesma história. Quando uma mudança de comportamento (linguagem, CLI, runtime, biblioteca padrão ou ferramenta) alterar qualquer um desses documentos, atualize os demais na mesma passada para que listas de tipos, palavras‑chave, operadores, exemplos e status de recursos não divirjam entre si nem do compilador. Antes de afirmar que um recurso existe em qualquer um desses documentos, confirme no código; ao marcar um item do `ROADMAP.md` como concluído, verifique que o `README.md` e os três locales de `docs/` já o refletem.
- Todo exemplo de código em `docs/` e `README.md` deve compilar com o `tyrus` do workspace (`target/debug/tyrus`), exceto blocos que ilustram deliberadamente um erro (marcados com `// [!code error]` ou por prosa que anuncia a falha) e fragmentos que claramente não são um programa completo (assinaturas de API, trechos com identificadores externos). Não use o `tyrus` instalado no `PATH` para validar: ele pode estar defasado e produzir falsos positivos/negativos.

### Extensões de Markdown do VitePress

- **Documente o tyrus como uma linguagem própria, pela sua API e pelo comportamento observável.** Não faça menções a TypeScript, Rust, JavaScript, Node.js, Tokio, LLVM, Axum, Hyper, crates ou outros detalhes de implementação na documentação VitePress, salvo quando a referência for estritamente necessária para explicar uma incompatibilidade que afeta o usuário, um requisito real de instalação ou plataforma, uma integração pública, uma limitação técnica observável, uma decisão de segurança ou uma página explicitamente dedicada à arquitetura interna. Não use comparações com outras linguagens como introdução, justificativa, slogan ou reforço recorrente; prefira explicar diretamente a sintaxe, a semântica, as garantias e as limitações do tyrus. Quando uma exceção for necessária, limite a menção ao trecho mínimo que ajuda o usuário e não transforme detalhes internos em contrato público.
- A documentação roda em VitePress, que oferece extensões de Markdown além do padrão. Use-as quando comunicarem melhor que prosa corrida — um aviso que o leitor não pode perder, a linha exata de um bloco que causa o erro — e não como enfeite. O catálogo com exemplos renderizados vive em `docs/markdown-examples.md`; abra-o só quando precisar da sintaxe exata de algo que não esteja resumido abaixo.
- **Markdown Includes — a ferramenta contra a divergência entre locales.** Todo trecho que é *idêntico* nos três idiomas (diagramas ASCII, árvores de diretório, blocos de código, tabelas de identificadores) deve viver uma única vez em `docs/.fragments/`, espelhando o caminho da página, e ser incluído nos três locales. Escrito uma vez, é impossível divergir. Sintaxe: `<!-- @include: <caminho>.md -->`.
- O caminho do include é relativo **ao arquivo que inclui**, e a profundidade muda por locale: de `docs/docs/architecture.md` é `../.fragments/docs/architecture/compiler-pipeline.md`, mas de `docs/pt/docs/architecture.md` é `../../.fragments/docs/architecture/compiler-pipeline.md`. Errar isso quebra o build, não a paridade. O `architecture.md` é o precedente a copiar.
- O `npm run docs:check` compara títulos e blocos de código do markdown bruto. Um trecho movido para fragmento **some** da comparação estrutural nos três locales ao mesmo tempo, o que é correto e desejado — mas só funciona se os três passarem a usar o include. Nunca mova para fragmento em um locale e deixe o conteúdo inline nos outros.
- **Vue Global Components — quando a estrutura é a mesma e só as strings mudam.** Componentes são registrados em `docs/.vitepress/theme/index.ts` e implementados em `docs/.vitepress/theme/components/`. Prefira um componente quando os três locales teriam a mesma marcação e diferissem só no texto: aí cada locale só traduz as strings.
- Regra que dá sentido ao ponto acima: **todo texto traduzível de um componente entra por prop ou slot a partir do `.md`, nunca embutido no `.vue`.** Texto embutido no componente é intraduzível e faz o mesmo idioma aparecer nos três locales. `ExampleLinkCard` é o precedente: título e descrição chegam por slot.
- Containers: `::: info`, `::: tip`, `::: warning`, `::: danger` e `::: details`, fechados com `:::`. Aceitam título logo após o tipo, como `::: danger ALERT` ou `::: tip Prefira mensagens customizadas`.
- Realce dentro de bloco de código: sufixo de linha na cerca (`` ```tyrus{4} ``) para destacar a linha 4, e marcadores de comentário no final da linha: `// [!code error]`, `// [!code warning]`, `// [!code focus]`, `// [!code --]` e `// [!code ++]` (os dois últimos renderizam um diff).
- `<Badge type="tip|info|warning|danger" text="..." />` para status inline.
- Um container, badge, realce ou marcador usado em um locale deve ser replicado nos outros dois, como qualquer outro conteúdo — só a prosa dentro dele muda de idioma. Um container a mais em um locale quebra a paridade do `docs:check`.
- `// [!code error]` não é apenas visual: ele tem papel semântico nas regras acima, marcando o bloco que ilustra um erro de propósito e que por isso não precisa compilar.

## Configuração do formatador (`tyrus-fmt`)

- Toda nova propriedade do `tyrus-fmt` deve ser documentada em `TYRUS-FMT.md` e incluída no boilerplate gerado por `tyrus new` em `src/main.rs`.
- O enum correspondente em `crates/tyrus-fmt/src/config.rs` deve usar `#[serde(rename_all = "kebab-case")]` e implementar `Default`.
- Novas variantes de enum devem ser adicionadas ao `TYRUS-FMT.md` e ao JSON de exemplo em `src/main.rs`.
- Toda nova propriedade do `tyrus-fmt` deve ter hover e completion via JSON Schema em `editors/vscode/schemas/tyrus-fmt.schema.json`.
- Propriedades do `tyrus-fmt` devem ser mantidas em **ordem alfabética** nos seguintes locais:
  - `TYRUS-FMT.md` (seções)
  - `src/main.rs` (boilerplate do `tyrus new`)
  - `../hello-tyrus/tyrus-fmt.json`

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- For codebase questions, first run `graphify query "<question>"` when graphify-out/graph.json exists. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
