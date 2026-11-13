# Plano de Implementação: `tyrus:web` (Framework Web Declarativo com Signals para o Tyrus)

## 1. Visão Geral e Filosofia

O `tyrus:web` é um framework web declarativo e de alto desempenho para o Tyrus. Ele une a familiaridade da marcação HTML padrão ao poder reativo moderno dos **Signals**, com execução unificada em arquivos regulares `.tyr` e divisão automática entre servidor e cliente pelo compilador.

Pilares de design:
- **Reatividade com Signals de Leitura Direta**: `const [count, setCount] = signal(0)`. No corpo da marcação, o desenvolvedor interpola diretamente `{count}` sem necessidade de invocar chamadas de função como `count()`. O compilador reconhece o tipo `Signal<T>` e liga a inscrição reativa diretamente ao nó de texto ou atributo do DOM.
- **Marcação HTML Nativa em `.tyr`**: Sintaxe padrão `<div>{texto}</div>` e `<MeuComponente>{texto}</MeuComponente>` diretamente em arquivos `.tyr`, sem necessidade de extensões separadas (como `.tyrx` ou `.tsx`) e sem funções utilitárias verbosas como `h()`.
- **Detecção Automática de Cliente e Servidor (Zero Diretivas)**: O compilador faz análise estática na AST. Componentes que utilizam ouvintes de eventos (`onClick`, `onInput`) ou `signal` são automaticamente compilados como ilhas interativas no WebAssembly do cliente. Componentes estáticos rodam exclusivamente no backend nativo gerando HTML puro com zero custo de bundle no navegador.
- **Renderização Isomórfica com Hidratação Automática**: O servidor pré-renderiza a página completa instantaneamente (SSR) e o cliente WASM apenas acopla a interatividade nos nós existentes (hidratação cirúrgica), sem recriar elementos no DOM.
- **Sanitização Automática por Padrão**: Todas as expressões dinâmicas `{expr}` são escapadas contra ataques XSS durante a serialização HTML.

## 2. Sintaxe de Componentes em `.tyr`

Componentes são funções normais em arquivos `.tyr` que recebem propriedades tipadas e retornam um nó de marcação `VNode`:

```tyrus
import { signal, VNode } from "tyrus:web";

interface CounterProps {
    initialCount?: i32;
    label: string;
}

export const Counter = (props: CounterProps): VNode => {
    const [count, setCount] = signal<i32>(props.initialCount ?? 0);

    return (
        <div class="counter-box">
            <h3>{props.label}</h3>
            <p>Contagem atual: {count}</p>
            <button onClick={() => setCount(count + 1)}>Incrementar</button>
        </div>
    );
};
```

### 2.1. Estrutura de Diretórios da Aplicação Web (`web/`)

Assim como em aplicações modernas (Vite/React), o projeto web possui um arquivo anfitrião `index.html` que recebe os componentes compilados:

- `web/index.html`: Página HTML com `<div id="app"></div>` e o carregador do bundle cliente.
- `web/tyrus.json`: Manifesto do projeto Tyrus com comandos de compilação para WebAssembly (`tyrus build --compile-target wasm`).
- `web/src/main.tyr`: Ponto de entrada do Tyrus que importa a função `mount` e renderiza a raiz da aplicação no `#app`.
- `web/src/counter.tyr`: Componentes isolados com reatividade via Signals.

### 2.2. Regras da Marcação HTML em `.tyr`

- **Tags Nativas**: Nomes de tags em minúsculas (ex: `<div>`, `<span>`, `<button>`, `<input>`, `<form>`) geram elementos HTML nativos correspondentes.
- **Componentes Customizados**: Nomes iniciados em maiúsculas (ex: `<Counter />`, `<Navbar />`, `<UserProfile />`) chamam funções de componentes definidas no código.
- **Tags Autofechadas**: Tags sem nós filhos suportam a forma simplificada `<tag />` ou `<Componente />`.
- **Fragmentos**: `<> ... </>` agrupa múltiplos elementos irmãos sem gerar nós wrappers adicionais no DOM.
- **Interpolação de Signals Direta**: Ao interpolar uma variável `{count}` onde `count` é `Signal<T>`, o compilador gera a vinculação reativa automática. Não é necessário escrever `count()`.
- **Propriedades Opcionais e Ausência**: O Tyrus não possui `null` ou `undefined`. Props opcionais usam `T?` com valores padrão resolvidos via `??` (ex: `props.initialCount ?? 0`).

```tyrus
export const ListaTarefas = (props: { tarefas: string[] }): VNode => {
    return (
        <ul class="lista">
            {props.tarefas.map((tarefa: string): VNode => (
                <li key={tarefa} class="item">{tarefa}</li>
            ))}
        </ul>
    );
};
```

## 3. Motor de Reatividade: Signals

A reatividade de granularidade fina (fine-grained reactivity) executa a função do componente apenas uma única vez para montar a estrutura, garantindo máximo desempenho e alinhamento com a segurança de memória do Tyrus.

### 3.1. Primitivas Principais

- `signal<T>(valorInicial: T): [Signal<T>, SetSignal<T>]`: Retorna uma tupla contendo o leitor do sinal e a função de atualização.
- `computed<T>(fn: () => T): Signal<T>`: Cria um sinal derivado que recalcula seu valor apenas quando os sinais lidos em seu interior mudarem.
- `effect(fn: () => void | (() => void)): void`: Executa um efeito colateral e o re-executa automaticamente sempre que qualquer sinal lido em seu escopo for atualizado. Pode opcionalmente retornar uma closure de limpeza.

### 3.2. Formas Suportadas de Atualização do Signal

O Tyrus oferece ergonomia flexível para mutação de sinais numéricos e escalares:
- **Atribuição Direta / Função**: `setCount(count + 1)` ou com função updater `setCount(c => c + 1)`.
- **Operador de Incremento Direto**: `count++` ou `++count` podem ser usados diretamente em callbacks de eventos (`onClick={() => count++}`), sem necessidade de invocar explicitamente a função setter.
- **Incremento dentro do Setter**: `setCount(count++)` é tratado de forma segura pelo compilador, atualizando o sinal para o próximo valor incremental sem sofrer da armadilha clássica de avaliar o valor pré-fixado como no JavaScript comum.

```tyrus
const [primeiroNome, setPrimeiroNome] = signal<string>("Ada");
const [sobrenome, setSobrenome] = signal<string>("Lovelace");

// Computado reativo que memoriza a combinacao
const nomeCompleto = computed<string>(() => `${primeiroNome} ${sobrenome}`);

// Efeito disparado apenas quando nomeCompleto for alterado
effect(() => {
    print(`Nome completo alterado para: ${nomeCompleto}`);
});
```

### 3.2. Vantagens dos Signals no Compilador Tyrus

- **Sem Virtual DOM Diffing**: O cliente WebAssembly não compara árvores inteiras de nós. Quando um sinal muda, o compilador emite uma instrução direta de mutação para o nó de texto ou atributo inscrito.
- **Zero Sobrecarga de Re-render**: O corpo do componente não é executado novamente após a montagem inicial.
- **Compatibilidade com Ownership**: Elimina problemas de closures desatualizadas (stale closures), pois a leitura do valor acessa diretamente a célula reativa gerenciada pelo runtime.

## 4. Divisão Automática entre Servidor e Cliente (Zero Diretivas)

O Tyrus dispensa diretivas manuais como `"use client"`. O compilador realiza uma análise estática de dependências diretamente na árvore sintática da aplicação:

### 4.1. Classificação Automática

1. **Ilha de Cliente (Compilada para WASM + SSR)**: O componente é classificado automaticamente como cliente se:
   - Contém manipuladores de eventos do navegador (`onClick`, `onInput`, `onSubmit`, `onKeyDown`, etc.).
   - Cria ou recebe e manipula instâncias de `signal()`, `computed()` ou `effect()`.
   - Acessa APIs específicas de navegador (como nós de DOM ou eventos de janela).
2. **Componente de Servidor Puro (Apenas Binário Nativo)**: O componente é classificado automaticamente como servidor se:
   - Apenas renderiza marcação e textos a partir de suas propriedades recebidas.
   - Faz chamadas a módulos de backend como `tyrus:db`, `tyrus:fs` e `tyrus:http`.
   - Gera exclusivamente HTML estático para o navegador, sem gerar nenhum código WebAssembly no pacote do cliente.

```tyrus
// O compilador identifica automaticamente: sem eventos ou signals = Componente de Servidor Puro
import { db } from "tyrus:db";
import { VNode } from "tyrus:web";

export const PainelUsuario = async (props: { id: i32 }): Promise<VNode> => {
    const usuario = await db.query("SELECT nome, papel FROM usuarios WHERE id = ?", [props.id]);

    return (
        <div class="painel">
            <h2>{usuario.nome}</h2>
            <span>Papel: {usuario.papel}</span>
        </div>
    );
};
```

```tyrus
// O compilador identifica automaticamente: possui signal e onClick = Componente de Cliente
import { signal, VNode } from "tyrus:web";

export const CurtirBotao = (props: { inicial: i32 }): VNode => {
    const [curtidas, setCurtidas] = signal<i32>(props.inicial);

    return (
        <button onClick={() => setCurtidas(curtidas + 1)}>
            Curtidas: {curtidas}
        </button>
    );
};
```

### 4.2. Fluxo de Compilação e Hidratação

1. **Build Inteligente**: O comando `tyrus build` compila o executável do backend com as rotas e os componentes de servidor, empacotando apenas os componentes interativos necessários no arquivo WebAssembly otimizado em `target/web/app.wasm`.
2. **Entrega de HTML Inicial (SSR)**: Em uma requisição HTTP, o servidor nativo emite o HTML completo com marcadores de hidratação leves (`data-hid="0"`).
3. **Hidratação Transparente**: O navegador carrega o WASM em segundo plano e vincula diretamente os ouvintes de eventos e inscrições reativas nos nós que já existem na tela, sem recriar elementos gráficos.

## 5. Serialização e Sanitização HTML (`renderToString` e `renderToStream`)

O motor de SSR atua como um serializador de alta velocidade e como um **sanitizador de segurança**:
- **Escape Automático contra XSS**: Todos os textos dinâmicos interpolados via `{expr}` passam por substituição automática de caracteres perigosos (`<` vira `&lt;`, `>` vira `&gt;`, `&` vira `&amp;`, `"` vira `&quot;`, `'` vira `&#39;`).
- **Injeção Explícita de HTML Não-Sanitizado**: Caso o desenvolvedor precise deliberadamente injetar HTML confiável (por exemplo, Markdown convertido em HTML), deve usar a função explícita `rawHtml(conteudo)`:

```tyrus
import { rawHtml, VNode } from "tyrus:web";

export const Artigo = (props: { htmlPronto: string }): VNode => {
    return (
        <article class="conteudo">
            {rawHtml(props.htmlPronto)}
        </article>
    );
};
```

- **Streaming Progressivo**: `renderToStream` envia pedaços de HTML conforme componentes assíncronos terminam de carregar seus dados no servidor, utilizando a infraestrutura nativa de `ReadableStream<u8[]>` do Tyrus.

## 6. Tratamento de Erros e `WebError`

Erros recuperáveis em runtime (falhas de hidratação, container DOM não encontrado, etc.) utilizam a interface `WebError`:
- `code: string`: Identificadores estáveis no padrão `ERR_WEB_<MOTIVO>`, como `ERR_WEB_CONTAINER_NOT_FOUND`, `ERR_WEB_HYDRATION_MISMATCH` e `ERR_WEB_SIGNAL_CYCLE`.
- `message: string`: Descrição textual detalhada da falha.
- **Limites de Erro (Error Boundaries)**: Podem ser configurados em volta de componentes para interceptar falhas durante a renderização e exibir uma interface alternativa sem interromper a execução do restante da tela.

## 7. Roteiro de Implementação em Fases Atualizado

1. **Fase 1: Alinhamento de Especificação e Regras (Concluída)**: Definição do modelo de Signals com leitura direta `{count}`, sintaxe HTML nativa em `.tyr`, divisão automática de cliente/servidor sem diretivas e SSR isomórfico com sanitização.
2. **Fase 2: Motor Central de Signals e Reatividade (Em Andamento)**:
   - **2.1**: Implementação da estrutura de dados central `SignalCell<T>` e dos handles de leitura e escrita (`Signal<T>`, `SetSignal<T>`).
   - **2.2**: Implementação do contexto de rastreamento (`ObserverScope`) e despacho reativo de dependências para `computed` e `effect`.
   - **2.3**: Registro das exportações e tipos do módulo `tyrus:web` em `crates/tyrus-core/src/module_loader/`.
   - **2.4**: Disponibilização do primeiro teste executável para validação de criação de sinal, leitura direta e mutação via `setCount` / `count++`.
3. **Fase 3: Frontend do Compilador para Marcação HTML em `.tyr`**: Implementar no lexer e no parser de `crates/tyrus-core` o reconhecimento de tags HTML diretamente em arquivos `.tyr`, diferenciando expressões de abertura `<tag>` de operadores relacionais `<`.
4. **Fase 4: Análise Estática de Cliente vs Servidor**: Implementar no analisador semântico de `crates/tyrus-core` o detector automático de fronteira de cliente (detecção de eventos e signals), gerando a lista de ilhas para compilação WASM.
5. **Fase 5: Serializador SSR Nativo e Sanitizador**: Implementar `renderToString` com escape seguro contra XSS e `renderToStream` com streaming de bytes integrado ao `tyrus:http`.
6. **Fase 6: Runtime WASM e Ponte com o DOM**: Implementar o despachante de eventos e as funções FFI de criação e atualização cirúrgica de nós no `crates/tyrus-runtime-wasm`.
7. **Fase 7: Mecanismo de Hidratação Isomórfica**: Implementar `hydrateRoot` no cliente WASM com casamento de atributos de hidratação (`data-hid`).
8. **Fase 8: Suporte em Ferramental (LSP, Tree-Sitter, VS Code, Formatter)**: Estender a gramática tree-sitter e o cliente LSP para realce de tags HTML em arquivos `.tyr`, além de regras no `tyrus-fmt` e `tyrus-lint`.

## 8. Próximos Passos de Frontend SPA e Framework Web

Com as primitivas reativas centrais (`signal`, `computed`, `effect`), templates JSX, Co-located Scoped CSS e passagem de props reativas já funcionais, os próximos passos para o framework web são:

### 8.1. Router SPA Declarativo Nativo (Inspirado em Solid Router e TanStack)
- **Roteamento Baseado em Signals**: Em vez de reconciliação de Virtual DOM pesado, o roteador é gerido por um signal de rota ativa (`currentPath()`). Componentes fixos (como Header e Sidebar) nunca são remontados ou destruídos ao trocar de página; apenas os links ativos e o conteúdo interno reagem de forma cirúrgica.
- **Componentes Declarativos**:
  - `<Router>`: Provedor do contexto de navegação que escuta eventos `popstate` do navegador.
  - `<Routes>`: Selecionador reativo que renderiza a rota ativa.
  - `<Route path="/caminho" component={MinhaPagina} />`: Mapeamento declarativo de caminho para componente.
  - `<Outlet />`: Ponto de inserção para páginas filhas dentro de um layout persistente (rotas aninhadas).
  - `<Link to="/caminho">`: Renderiza uma tag `<a>` padrão para SEO e acessibilidade, interceptando cliques para navegação via `history.pushState` sem recarregar a página.
  - `<NavLink to="/caminho">`: Versão de `<Link>` que detecta automaticamente se a rota atual coincide com `to` e aplica a classe `active` dinamicamente.
  - `navigate(path: string)`: Função de navegação imperativa/programática.
  - `useParams()` ou `props.params`: Acesso tipado a parâmetros dinâmicos de URL (ex: `/usuario/:id`).
  - Rota curinga `<Route path="*" component={NotFoundPage} />`: Tratamento transparente de páginas 404.

### 8.2. Ciclo de Vida e Cleanup (`onMount` e `onCleanup`)
- **`onMount`**: Execução garantida uma única vez após o nó ser montado no DOM real. Ideal para inicializar timers, requisições de dados (`fetch`), Canvas/WebGL e instâncias WebAssembly.
- **`onCleanup`**: Registro de callbacks de desmontagem para limpeza de `setInterval`, ouvintes globais em `window` e cancelamento de tarefas quando o componente sai da tela.

### 8.3. Two-Way Data Binding em Formulários
- **Vinculação Direta com Signals**: Ergonomia simplificada em inputs nativos (`<input bind:value={nome} />` ou açúcar sintático para `value={nome} onInput={setNome}`), com suporte a `input[type=text]`, `input[type=checkbox]`, `select` e `textarea`.

### 8.4. Automação de WebAssembly via Pasta `src/wasm/` e Helper `loadWasm`
- **Convenção de Pasta `src/wasm/`**: Arquivos `.tyr` colocados dentro de `src/wasm/` (por exemplo, `src/wasm/math.tyr`) são detectados automaticamente pelo `tyrus dev` e `tyrus build`.
- **Compilação Automática para WASM**: O compilador compila esses arquivos usando o alvo WebAssembly nativo do Tyrus e gera os binários correspondentes (ex: `math.tyr` gera `math.wasm`) na pasta de distribuição/assets, sem requerer scripts manuais ou ferramentas externas como Clang.
- **Helper `loadWasm` no Runtime Web**: Função utilitária no cliente web para carregar e instanciar esses módulos com facilidade e tipagem estática nos retornos das exportações.

### 8.5. Otimização e Minificação em Modo Release
- Minificação do JavaScript gerado (`app.js`) e do CSS escopado (`app.css`) quando o comando `tyrus build --release` for executado, removendo espaços e reduzindo o peso do bundle para produção.
