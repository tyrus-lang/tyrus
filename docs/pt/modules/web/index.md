---
title: tyrus:web
description: Primitivas para aplicações web reativas, montagem no DOM e roteamento.
---

# tyrus:web

`tyrus:web` fornece as primitivas essenciais para a criação de aplicações de página única (SPA) reativas no Tyrus. Ele inclui reatividade fina baseada em sinais, desaçucaramento automático para Virtual DOM com sintaxe nativa JSX/HTML, CSS com escopo por componente, roteador SPA declarativo e integração com WebAssembly.

## Importações

Importe cada nome do `tyrus:web` pelo nome, inclusive os tipos citados numa anotação de tipo:

<!-- @include: ../../../.fragments/modules/web/index/imports.md -->

## Referência por Tema

Todos os exports do `tyrus:web`, agrupados pela página que os documenta. Para escolher entre ramos num componente, veja [Renderização Condicional](./conditional-rendering.md).

### Componentes

<!-- @include: ../../../.fragments/modules/web/index/components.md -->

### Reatividade

<!-- @include: ../../../.fragments/modules/web/index/reactivity.md -->

### Ciclo de Vida

<!-- @include: ../../../.fragments/modules/web/index/lifecycle.md -->

### Montagem e Renderização

<!-- @include: ../../../.fragments/modules/web/index/rendering.md -->

### Roteamento

<!-- @include: ../../../.fragments/modules/web/index/routing.md -->

### Formulários

<!-- @include: ../../../.fragments/modules/web/index/forms.md -->

### Temporizadores e Agendamento

<!-- @include: ../../../.fragments/modules/web/index/timers.md -->

### HTTP e Rede

<!-- @include: ../../../.fragments/modules/web/index/networking.md -->

### Armazenamento

<!-- @include: ../../../.fragments/modules/web/index/storage.md -->

### Área de Transferência

<!-- @include: ../../../.fragments/modules/web/index/clipboard.md -->

### DOM e Elementos

<!-- @include: ../../../.fragments/modules/web/index/dom.md -->

### Página, Histórico e Rolagem

<!-- @include: ../../../.fragments/modules/web/index/page.md -->

### Arquivos e Downloads

<!-- @include: ../../../.fragments/modules/web/index/files.md -->

### Dispositivo e Recursos do Navegador

<!-- @include: ../../../.fragments/modules/web/index/device.md -->

### Mídia, Áudio e Fala

<!-- @include: ../../../.fragments/modules/web/index/media.md -->

### Interação, Gestos e Animação

<!-- @include: ../../../.fragments/modules/web/index/interaction.md -->

### Texto, Formatação e Codificação

<!-- @include: ../../../.fragments/modules/web/index/text-utilities.md -->

### Workers e Mensagens

<!-- @include: ../../../.fragments/modules/web/index/workers.md -->

### Utilitários Reativos

<!-- @include: ../../../.fragments/modules/web/index/reactive-utilities.md -->

### Tipos

<!-- @include: ../../../.fragments/modules/web/index/types.md -->

## Conceitos Principais

- [CSS com Escopo](./scoped-css.md): estilização de componentes sem configuração usando arquivos `.css` companheiros.
- [WebAssembly](./wasm.md): compile e execute módulos `.wasm` de alto desempenho diretamente de `src/wasm/`.
- [Virtual DOM (`VNode`)](./vnode.md): representação de nós virtuais com inferência automática de tipo pelo compilador.
- [Tipos e Erros](./types.md): interfaces estruturadas para propriedades de rota, links e erros.

## Integração com Tailwind CSS

Defina `project.target` como `web` e `css.tailwind` como `true` em `tyrus.json`. O Tyrus continua aceitando a antiga chave `tailwind` no nível superior em projetos existentes, mas novas configurações devem usar `css.tailwind`. `tyrus new --target web` pergunta se deve ativar essa opção e prepara o CLI standalone oficial do Tailwind CSS 4.3.5; ativá-la manualmente prepara o CLI antes do próximo `tyrus build` ou `tyrus dev`. O executável fica no cache do usuário e seu SHA-256 é conferido com o checksum da release antes da instalação. Se a preparação falhar, o Tyrus informa o erro e tenta novamente após cinco segundos até concluir ou você interromper o processo com Ctrl+C. Os builds web executam o Tailwind para analisar os arquivos `.tyr` e o `index.html`, depois combinam o resultado com o stylesheet da aplicação. O CSS dos componentes continua escopado pelo Tyrus com seletores `data-tyr`. Durante `tyrus dev`, alterações em `app.js`, inclusive classes Tailwind alteradas em arquivos `.tyr`, recarregam a página automaticamente; alterações somente em `app.css` atualizam o link da folha de estilos sem recarregar a página. Se não houver um link correspondente, o Tyrus recarrega a página. A página verifica alterações uma vez por segundo e pausa enquanto a aba está oculta, verificando de novo assim que a aba volta a ficar visível.

```json
{
  "project": { "target": "web" },
  "css": { "tailwind": true }
}
```

## Variáveis de Ambiente no Navegador

Bundles do navegador são arquivos públicos. Um build web inclui como literais JavaScript somente as variáveis declaradas em `security.envFile` cujos nomes começam com `TYRUS_PUBLIC_`; nunca coloque credenciais, chaves de assinatura ou tokens privados nesse prefixo. O ambiente do build tem precedência sobre o valor do arquivo env, exceto quando `security.envSealed` está habilitado, como no runtime nativo. Os valores são interpretados conforme o `@type` declarado e verificados pelos validadores antes da emissão. Acesse-os com `process.env.TYRUS_PUBLIC_API_URL`. O acesso a uma variável privada ou ao objeto `process.env` inteiro interrompe o build web, para que valores privados não sejam inseridos silenciosamente no código do navegador. Considere todo valor `TYRUS_PUBLIC_*` visível para qualquer pessoa que baixe o bundle.

```env
# @type(string)
TYRUS_PUBLIC_API_URL=https://api.example.com
```

```tyrus
const apiUrl: string = process.env.TYRUS_PUBLIC_API_URL;
```

## Comportamento da Linguagem no Navegador

Um projeto web é escrito em JavaScript, sem programa nativo. A linguagem se comporta como nos outros alvos: `match`, `defer`, `?`, `onfail`, divisão inteira, cópia de valores, comparações e `await` em qualquer posição dão os mesmos resultados, e um índice fora dos limites ou uma divisão inteira por zero encerra o programa com erro. As diferenças são:

- Inteiros são exatos até 9007199254740991 (2^53 - 1) em valor absoluto. Valores maiores de `i64`, `u64` e `i128` perdem precisão; guarde identificadores grandes como `string`.
- O estouro de um inteiro não encerra o programa: o resultado continua crescendo além dos limites do tipo.
- O `tyrus check` recusa o que uma página não tem. O [`E3318`](../../language/errors.md) aponta o import de um módulo que executa nativamente, como `tyrus:fs`, e o [`E3319`](../../language/errors.md) aponta um valor ou método sem equivalente no navegador, como `decimal`.
- Uma página tem um único tipo de número e nenhum `char`. `typeof`, `is` e `print` sobre uma união cujas variantes são o mesmo valor em JavaScript, como `i32 | f64`, são `E3319`.
- Decorators de validação não são verificados na página; valide formulários com [`createFieldValidator`](./forms.md) e mantenha os validadores onde os dados são recebidos.

## Propriedade reativa

Um componente funcional é proprietário da subárvore renderizada e a descarta quando o ramo ou a rota é removido. Um effect é proprietário de suas inscrições e das limpezas de cada execução; um valor computed é descartado junto do owner em que foi criado. Um resource aborta a solicitação ativa quando esse owner é descartado. Listeners de DOM e helpers do navegador que documentam suporte a owners registram seu disposer no owner ativo; chame o disposer retornado diretamente quando o trabalho precisar terminar antes. Owners e disposers são idempotentes.

## Inspetor de desenvolvimento

Quando um projeto web é executado por `tyrus dev`, o navegador recebe um inspetor reativo disponível apenas em desenvolvimento. Abra-o com `Alt+Shift+Y` para inspecionar signals, valores computed, effects ativos, resources, owners, IDs de dependências e a linha do tempo recente de eventos. Os filtros abrangem componente, rota, tipo de nó e busca textual. Os registros de signals e effects apontam para arquivo, linha e coluna Tyrus por meio de source maps de desenvolvimento do bundle principal e dos chunks lazy; a localização corresponde ao statement emitido mais próximo. O conteúdo de strings e os valores de objetos são redigidos, a linha do tempo em memória é limitada a 500 eventos e nenhum dado de depuração é enviado para fora do navegador. Selecione **Open separate window** para mover o inspetor a um painel de desenvolvimento em tela cheia e deixar a área da aplicação livre; o painel lê o snapshot da janela da aplicação na mesma origem.

## Metadados do Build

`tyrus build` grava `target/web/module-graph.json` e `dist/module-graph.json`. O manifesto registra módulos Tyrus, imports estáticos resolvidos, imports apenas de tipo, o intervalo de cada módulo no programa achatado, símbolos exportados pelo compilador e chunks de rota com suas folhas de estilo com escopo. Exports de módulos importados usados como valores `component` de rotas são emitidos em chunks JavaScript separados e carregados na primeira renderização; módulos compartilhados e o runtime permanecem em `app.js`. Um estado de carregamento e um botão de nova tentativa tratam o download. `Link` e `NavLink` aceitam `prefetch={true}` para carregar a rota correspondente ao passar o ponteiro ou ao receber foco pelo teclado; isso fica desativado por padrão e compartilha carregamentos em andamento com a navegação. Componentes inline e rotas com `element` permanecem no bundle inicial.

## Publicação

O manifesto versão 3 permanece em `dist/module-graph.json`; `dynamicImports` mapeia a entrada `app.js` para os módulos de rota, e `lazyChunks` registra cada chunk, export e folha de estilos opcional. Os nomes dos chunks JavaScript e CSS incluem impressões digitais do conteúdo, então um host estático pode armazenar esses arquivos como imutáveis; mantenha `app.js`, `app.css` e o manifesto sujeitos à revalidação para que um novo build possa apontar para os nomes atuais dos chunks. As referências geradas à entrada e aos chunks são relativas, então a saída pode ficar sob um subdiretório de URL quando o host preservar a estrutura `app.js` e `chunks/`. O Tyrus não gera service worker nem cache offline e ainda não oferece uma configuração de caminho-base.

## Builds de produção

`tyrus build --release` grava JavaScript compacto em `dist/app.js` e em cada chunk de rota; quando a aplicação gera CSS, `dist/app.css` também é compactado. O build remove comentários JavaScript e espaços desnecessários, preservando limites de linha, strings, expressões regulares e o conteúdo de template literals. Ele não renomeia identificadores nem faz tree shaking.
