---
title: Changelog
description: Notas de release para mudanças de linguagem, compilador, runtime, tooling e documentação do tyrus.
---

# Changelog

## v0.2.1

Uma versão de correções. Ela corrige erros de memória nos programas compilados, roda a linguagem inteira no navegador, faz o formatador manter o significado do que formata e aponta cada erro no lugar que o causa. Alguns programas que compilavam antes agora são recusados porque estavam errados em execução: leia a primeira lista antes de atualizar.

### Mudanças que podem exigir edição

- `fetch`, `fetch.get` e os outros verbos, e `fetch.stream` retornam `Promise<Result<T, HttpError>>` em vez de lançar. Leia a resposta com `match`, `onfail` ou `await fetch(url)?`.
- Alterar uma coleção enquanto ela está emprestada ou sendo visitada por `for...of` é recusado (`E0506`).
- Uma closure que vive mais que a sua função trabalha sobre uma cópia própria, então atribuir a uma variável capturada dentro dela é recusado (`E0436`). Callbacks de `forEach` e closures locais podem escrever em variáveis de fora.
- Escrever em um `Map` ou `Set` que uma função `async` recebeu ou capturou é recusado (`E0384`), já que ela tem uma cópia.
- Braços de `match` com um literal não contam mais como cobertura do tipo inteiro, e um padrão que cita um enum, variante ou campo desconhecido é recusado.
- `===` entre enums cujas variantes guardam valores é recusado: use `match`.
- Uma função ou uma promise cujo tipo guarda os valores de outra forma não é mais aceita no lugar de outra (`E0308`).
- Funções cujos `return` discordam, ou que retornam um objeto literal sem tipo declarado, precisam de um tipo de retorno explícito (`E0283`).
- Uma interface ou um enum que contém a si mesmo por valor é recusado (`E3321`).
- `print` e templates recusam o que não sabem escrever, como funções, em vez de imprimir um texto vazio. Strings dentro de um valor impresso são escapadas.
- Um projeto web não gera binário nativo, recusa módulos que só existem no nativo (`E3318`) e recusa `decimal` (`E3319`).
- `<<` e `>>` ligam mais forte que as comparações.
- Duas rotas com o mesmo método e caminho são recusadas pelo `tyrus check`.
- Opções de linha de comando desconhecidas são recusadas, e `tyrus fmt` termina com status 1 quando não consegue ler um arquivo.
- `const` protege arrays em qualquer profundidade: `grid[0].push(1)` numa variável `const` é recusado (`E0384`).
- Um objeto literal lançado sem ser capturado nem declarado com `throws` é recusado (`E3011`), como já acontecia com erros de tipo nomeado.
- Guardar o resultado de uma chamada que retorna `void`, ou usar `void` como tipo de um valor, é recusado (`E3325`).
- Os diagnósticos têm códigos somente na forma `E####`.

### Linguagem

- Uma condição estreita tudo o que ela testa: opcionais, uniões, valores `Result` e o campo literal de uma união de interfaces, através de `&&`, `||` e `!`, em ternários e no corpo de `while` e `for`. Um ramo que sempre sai estreita o resto do bloco.
- Atribuir dentro de um ramo estreitado pode dar à variável de novo qualquer valor do seu tipo declarado.
- `match` pode dar o seu valor a uma declaração: `const x = match (value) { ... };`.
- Padrões comparam todo tipo de literal por valor, aceitam números negativos, alcançam os campos de um objeto dentro de um payload e rodam a guarda só onde o padrão casa.
- Elementos podem ser atribuídos em qualquer profundidade, também com operadores compostos: `rows[0].cells[1] += 7`.
- `===` compara opcionais e uniões com um valor simples.
- `a ?? b` aceita uma alternativa que também pode estar ausente, então `a ?? b ?? "none"` funciona.
- Um campo que algumas variantes de uma união podem omitir é lido como `T?`, e um campo com o mesmo tipo em todas as variantes pode receber atribuição sem definir a variante.
- Closures capturam através das closures em volta delas, em qualquer profundidade.
- Arrow functions locais têm parâmetros padrão, e os parâmetros de callbacks são inferidos da chamada.
- `(x?: T) => R` mantém o seu parâmetro opcional, e `T?[]` é um array de opcionais.
- Tipos e variantes de enum podem ser citados por `import * as name`.
- Literais de array aninhados são inferidos, e templates podem ser aninhados dentro de `${...}`.
- `Ok` e `Err` aceitam qualquer valor atribuível ao tipo declarado.
- Cadeias longas de operadores e de `else if` são aceitas, e o limite de aninhamento é apontado onde é atingido (`E3320`).
- `@optional` e `@notNull` são aceitos em campos escritos com `?`.
- Um `loop` sem `break valor;` usado como valor pede o `break valor;` que lhe dá um.

### Programas compilados

- Closures, enums com valores, opcionais, uniões, `Map` e `Set` são donos do que guardam. Isso elimina muitas liberações duplas, leituras de memória liberada e vazamentos, entre eles os de valores guardados em um `Map`, funções mantidas em campos e arrays, valores tirados de um `Result` e listas alteradas no lugar.
- Escrever por um parâmetro `&mut` alcança a variável de quem chamou.
- Um valor guardado como um tipo mais amplo, como `i32[]` em `(i32?)[]`, ou como uma interface com os campos em outra ordem, é reconstruído em vez de ser lido com o formato errado.
- `match` sobre um enum sem valores entra no braço certo.
- `finally`, `defer`, `break` e `continue` mantêm corretos o valor retornado e os tratadores de erro.
- Os argumentos dados a `joinAll`, `race`, `connectWebSocket` e `fetch` são liberados uma única vez.
- O cursor `after` passado a `findMany` continua utilizável depois da chamada.
- Um `catch` deixado por `return`, `break`, `continue` ou `throw` dentro de um bloco aninhado libera o erro que capturou, e o mesmo vale para uma função `async` que o relança.
- Coleções de `tyrus:algorithm` e roteadores passam de um dono para o seguinte por `return` e atribuição, e podem ser mantidos durante um `await`.
- Tipos sem nome que diferem só nos campos não compartilham mais o código que os libera.
- Muitas formas `async` que falhavam no build funcionam: desestruturação, `await` em atribuições e condições, `onfail` e `catch` dentro de laços, coleções mantidas através de um `await`.
- Efeitos escritos antes de um `await` rodam na ordem em que foram escritos.
- `string.search` retorna uma posição em caracteres.
- `for...in` visita os campos na ordem em que são declarados.

### Web

- `match`, `defer`, `?`, `onfail`, divisão inteira, deslocamentos, conversões, comparações e cópias se comportam no navegador como no nativo.
- Textos e atributos se atualizam quando muda uma prop, uma função que eles chamam ou um sinal de módulo.
- O texto entre tags é literal, então um apóstrofo é só um apóstrofo, e um espaço entre dois filhos na mesma linha é mantido.
- Eventos de ponteiro, toque, foco e arrasto são tipados, com `currentTarget`, `relatedTarget` e `setDragImage`. Elementos podem ser rolados e podem capturar o ponteiro.
- `files`, `readFileAsText`, `readFileAsDataUrl`, `currentDate` e `formatDate` são novos.
- `setCount((n) => n + 1)` atualiza um sinal a partir do valor atual.
- Um timer iniciado por um tratador de evento vive tanto quanto o componente, e ícones dentro de listas com chave se atualizam.
- O `tyrus check` recusa um `<Match>` fora de um `<Switch>` (`E3327`), que estourava a pilha no navegador, e um filho de `<Switch>` que não é `<Match>` (`E3326`), que era ignorado sem aviso.
- `condição && <elemento />` explica que `&&` não renderiza e oferece `condição ? <elemento /> : <></>` como Quick Fix.
- A referência do `tyrus:web` está organizada por tema, com páginas de [renderização condicional](./modules/web/conditional-rendering.md), `Show`, `Switch` e `Match`, e todos os exports com link na visão geral.

### HTTP e biblioteca padrão

- O template `api` e o servidor informam uma falha na partida e terminam com status 1.
- Handles de rede são liberados uma vez só, também quando são tirados de um `Result`.
- `Mutex`, `RwLock` e canais guardam structs e listas de structs, e um lock é liberado no fim do seu bloco.
- Servidores, tempos limite de buscas de nome e o stream de `reply.stream()` são liberados.
- `joinAll`, `Promise.all` e `Promise.allSettled` aceitam promises de `void`, e as chamadas dentro de `Promise.allSettled` não precisam de `catch`.
- Modelos de `tyrus:db` paginam por cursor.
- `tyrus:db` encontra o arquivo SQLite a partir do diretório do projeto, explica uma tabela ausente e aceita literais inteiros nos filtros.
- `tyrus:temporal` exporta `timeZone` e as diferenças arredondadas.
- `fetch` responde a um nome sob `.invalid` com `ERR_HTTP_FETCH_DNS` na hora, sem consultar a rede.

### Ferramentas

- `tyrus fmt` nunca muda o significado de um programa: mantém parênteses necessários, escapes de string, decorators e imports, e formatar duas vezes não muda nada. Um resultado que divergiria do original é recusado e o arquivo fica como estava.
- `tyrus lint --fix` aplica todas as correções de um arquivo.
- Todo comando aceita `--help`.
- Os erros sublinham o nome, campo, argumento ou token exato, aparecem uma vez e sugerem o nome que provavelmente se queria.
- `==` e `!=` são explicados, com correção para `===` e `!==` (`E3324`).
- Todo erro de sintaxe tem posição e mostra os tokens como foram escritos.
- Os erros de um `import` ou `export` mostram o arquivo, o lugar e o nome que provavelmente se queria, e arquivos que importam um ao outro aparecem também no editor (`E3323`).
- O editor resolve, renomeia e mostra o tipo dos nomes declarados por padrões de `match` e por `catch`.
- O autocomplete, o hover e a ajuda de assinatura mostram todos os exports dos módulos `tyrus:*` com o tipo que o compilador verifica. O completion de `writeFileSync` não insere mais um argumento `encoding`, tipos como `DragEvent` e `FsError` são oferecidos para importação e todo exemplo mostrado no hover compila.
- O `tyrus fmt` mantém a aspa que exige menos escapes: `'{"name":"Ada"}'` não é mais reescrito como `"{\"name\":\"Ada\"}"`, e os exemplos da documentação usam aspas simples quando a string contém aspas duplas.

## v0.2.0

Adiciona o módulo `tyrus:web` para aplicações no navegador, com componentes de interface, roteamento, estado reativo, renderização no servidor e compilações WebAssembly. Adiciona `tyrus:icons` com componentes SVG do Lucide removíveis pelo tree-shaking. Torna o arquivo de ambiente opcional quando não há um esquema de ambiente configurado e aprimora a linkagem nativa no macOS e no Windows. Inclui suporte ampliado à linguagem, ao runtime, às ferramentas e à documentação.

## v0.1.0

Lançamento inicial do Tyrus, com uma linguagem de tipos estáticos, compilação nativa e verificações de ownership e borrowing. Inclui criação de projetos, formatter, linter e Language Server.
