# tyrus:web: Framework Web Reativo Nativo para Tyrus

## 1. Visão Geral e Filosofia

O `tyrus:web` é o módulo frontend do Tyrus projetado para a construção de Single Page Applications (SPA) reativas, rápidas e tipadas diretamente em arquivos `.tyr`.

Diferente de frameworks tradicionais que realizam diffing custoso de Virtual DOM ou que utilizam modelos complexos de hooks com regras de execução cíclica, o `tyrus:web` adota reatividade de granularidade fina (fine-grained reactivity) baseada em **Signals**:

- **Execução Única do Corpo do Componente**: As funções de componentes são executadas apenas uma vez durante a montagem inicial da árvore. O código não re-executa a cada alteração de estado.
- **Atualização Cirúrgica do DOM**: Quando o valor de um sinal muda, apenas as expressões de texto ou atributos diretamente ligados àquele sinal sofrem mutação no navegador, eliminando reconciliação de árvores de nós.
- **Reatividade Pura sem Hooks Estilo React (`use*`)**: No Tyrus, mutabilidade de estado, transições e parâmetros de roteamento pertencem exclusivamente aos signals e primitivas reativas. Não existem hooks estilo React como `useState`, `useEffect`, `useRef`, `useTransition`, `useParams` ou `useLocation`. Toda a reatividade é expressa diretamente por `signal`, `computed`, `effect`, `resource`, `transition`, `params` e `location`.
- **Co-located Scoped CSS**: Arquivos `.css` posicionados ao lado de seus componentes `.tyr` (ex: `Header.tyr` e `Header.css`) são escopados automaticamente pelo compilador usando atributos isolados `data-tyr`, sem necessidade de bibliotecas externas de CSS-in-JS ou CSS Modules.
- **Automação WebAssembly**: Arquivos `.tyr` colocados na pasta `src/wasm/` são compilados nativamente para módulos `.wasm` de alto desempenho, integrados ao frontend via o helper `loadWasm`.

---

## 2. Primitivas de Reatividade

### 2.1. `signal`

Cria um contêiner de estado reativo atômico:

```tyrus
import { signal } from "tyrus:web";

let [count, setCount] = signal<i32>(0);

// Leitura reativa dentro de JSX ou efeitos
print(count); // no JSX: <span>{count}</span>

// Mutação direta ou funcional
setCount(count + 1);
setCount((prev: i32): i32 => prev + 1);
```

### 2.2. `computed`

Cria um sinal derivado que memoriza seu valor e rastreia automaticamente sinais lidos em sua função:

```tyrus
import { computed, signal } from "tyrus:web";

let [firstName, setFirstName] = signal<string>("Ada");
let [lastName, setLastName] = signal<string>("Lovelace");

const fullName = computed<string>((): string => {
    return firstName + " " + lastName;
});
```

### 2.3. `effect`

Registra uma rotina de efeito colateral que executa imediatamente e re-executa de forma reativa sempre que qualquer sinal lido em seu escopo for atualizado:

```tyrus
import { effect, signal } from "tyrus:web";

let [count, setCount] = signal<i32>(1);

effect((): void => {
    print("Contador alterado: " + String(count));
});
```

### 2.4. `batch`

Executa múltiplas alterações de sinais agrupadas, suprimindo notificações intermediárias e disparando efeitos apenas uma vez ao final do lote:

```tyrus
import { batch, signal } from "tyrus:web";

let [a, setA] = signal<i32>(1);
let [b, setB] = signal<i32>(2);

batch((): void => {
    setA(10);
    setB(20);
});
```

### 2.5. `untrack`

Executa uma função lendo sinais sem registrar dependências no escopo reativo chamador, evitando re-execuções desnecessárias ou laços reativos circulares:

```tyrus
import { effect, signal, untrack } from "tyrus:web";

let [count, setCount] = signal<i32>(0);
let [logging, setLogging] = signal<boolean>(true);

effect((): void => {
    const isLoggingEnabled: boolean = untrack((): boolean => logging());
    if (isLoggingEnabled) {
        print("Contador: " + String(count()));
    }
});
```

### 2.6. `createRoot`

Cria um escopo de computação reativa desacoplado do ciclo de vida de componentes pais, fornecendo uma função explícita de descarte (`dispose`) para liberar subscrições e efeitos colaterais manualmente quando necessário:

```tyrus
import { createRoot, effect, signal } from "tyrus:web";

const dispose = createRoot((disposeRoot: () => void): (() => void) => {
    let [count, setCount] = signal<i32>(0);
    effect((): void => {
        print("Valor isolado: " + String(count()));
    });
    return disposeRoot;
});

// Mais tarde, quando não for mais necessário:
dispose();
```

---

## 3. Componentes Declarativos de Controle de Fluxo

Em vez de usar ternários aninhados ou `Array.prototype.map` verbosos no JSX, o `tyrus:web` fornece componentes declarativos otimizados para reatividade fina:

### 3.1. `<Show>`

Renderização condicional declarativa sem desmontar nem recriar nós desnecessariamente:

```tyrus
import { Show, signal, VNode } from "tyrus:web";

let [isLoggedIn, setIsLoggedIn] = signal<boolean>(false);

export const AuthStatus = (): VNode => {
    return (
        <Show
            when={isLoggedIn}
            fallback={<button onClick={() => setIsLoggedIn(true)}>Entrar</button>}
        >
            <p>Bem-vindo de volta!</p>
        </Show>
    );
};
```

### 3.2. `<For>`

Iteração granular sobre coleções com mapeamento individual de itens e tratamento de lista vazia via `fallback`:

```tyrus
import { For, signal } from "tyrus:web";

interface Topic {
    id: string;
    name: string;
}

let [items, setItems] = signal<Topic[]>([
    { id: "tyrus", name: "Tyrus" },
    { id: "web", name: "Web" },
    { id: "signals", name: "Signals" },
]);

export const ItemList = () => {
    return (
        <ul>
            <For
                each={items}
                keyBy="id"
                fallback={<li>Nenhum item cadastrado</li>}
            >
                {(item: Topic, index: usize) => (
                    <li class="item">{item.name} (indice {index})</li>
                )}
            </For>
        </ul>
    );
};
```

### 3.3. `<Switch>` e `<Match>`

Controle de fluxo condicional exclusivo multirramo, avaliando sequencialmente as condições dos ramos `<Match>` e exibindo a primeira que resultar verdadeira:

```tyrus
import { Match, Switch, signal, VNode } from "tyrus:web";

let [tab, setTab] = signal<string>("overview");

export const TabPanel = (): VNode => {
    return (
        <Switch fallback={<div>Aba desconhecida</div>}>
            <Match when={tab === "overview"}>
                <section>Visao Geral</section>
            </Match>
            <Match when={tab === "analytics"}>
                <section>Relatorios e Metricas</section>
            </Match>
            <Match when={tab === "settings"}>
                <section>Configuracoes do Sistema</section>
            </Match>
        </Switch>
    );
};
```

### 3.4. `<ErrorBoundary>`

Captura exceções disparadas durante a renderização de subárvores de componentes ou em efeitos reativos, exibindo uma interface de contingência amigável em vez de interromper toda a aplicação:

```tyrus
import { ErrorBoundary, VNode } from "tyrus:web";

export const SafeView = (): VNode => {
    return (
        <ErrorBoundary
            fallback={(err: unknown, reset: () => void): VNode => (
                <div class="error-banner">
                    <p>Ocorreu uma falha inesperada: {String(err)}</p>
                    <button onClick={reset}>Tentar Novamente</button>
                </div>
            )}
        >
            <DangerousComponent />
        </ErrorBoundary>
    );
};
```

### 3.5. `<Suspense>` e `resource()`

Coordena o carregamento assíncrono de dados gerenciados por `resource()`, exibindo uma interface de fallback enquanto as operações pendentes não forem resolvidas:

```tyrus
import { Suspense, resource, fetchJson } from "tyrus:web";

interface UserProfileData {
    name: string;
    role: string;
}

const UserCardContent = () => {
    const [user, refetch] = resource((signal: unknown): Promise<UserProfileData> => {
        return fetchJson<UserProfileData>("/api/user", signal);
    });

    return (
        <div class="user-card">
            <h3>{user.name}</h3>
            <p>{user.role}</p>
            <button onClick={refetch}>Recarregar</button>
        </div>
    );
};

export const UserCard = () => (
    <Suspense fallback={<p class="loading">Carregando perfil...</p>}>
        <UserCardContent />
    </Suspense>
);
```

O componente que cria o `resource` precisa ser renderizado como filho do `<Suspense>` para que a requisição inicial seja registrada pelo limite. O `refetch` também é acompanhado pelo mesmo limite. Se houver chamadas sobrepostas, somente a mais recente pode atualizar os dados ou o erro; o runtime aborta a requisição anterior quando `AbortController` está disponível e ignora resultados tardios mesmo quando não há suporte ao aborto. O descarte do escopo também aborta a requisição ativa quando possível.

### 3.6. Transições Reativas com `transition` e `startTransition`

A implementação atual não adia nem prioriza atualizações síncronas: `startTransition` executa a tarefa imediatamente e expõe `isPending` principalmente enquanto uma tarefa assíncrona retornada permanece pendente. O agendador que permite dividir trabalho custoso sem bloquear a interface ainda está planejado:

```tyrus
import { transition, signal, Show, VNode } from "tyrus:web";

export const NavigationTabs = (): VNode => {
    let [activeTab, setActiveTab] = signal<string>("overview");
    const [isPending, startTransition] = transition();

    const switchTab = (nextTab: string): void => {
        startTransition((): void => {
            setActiveTab(nextTab);
        });
    };

    return (
        <div class="tabs-container">
            <button onClick={() => switchTab("overview")}>Visao Geral</button>
            <button onClick={() => switchTab("reports")}>Relatorios</button>
            <Show when={isPending()}>
                <span>Atualizando visualizacao...</span>
            </Show>
            <section>Aba atual: {activeTab}</section>
        </div>
    );
};
```

### 3.7. Server-Side Rendering (SSR) com `renderToString`

Converte qualquer árvore de componentes ou VNode em uma string HTML pura e segura, pronta para renderização em servidores HTTP backend (`tyrus:http`), pré-renderização estática ou testes unitários headless:

```tyrus
import { renderToString, VNode } from "tyrus:web";

export const PageHeader = (): VNode => {
    return (
        <header class="app-header">
            <h1>Layout Renderizado no Servidor</h1>
        </header>
    );
};

export const htmlOutput: string = renderToString(<PageHeader />);
```

### 3.8. Modais e Diálogos com `<Portal>`

Renderiza nós filhos diretamente em um contêiner DOM externo (por padrão `document.body` ou um seletor CSS via `mount`), permitindo que modais, menus suspensos, tooltips e notificações escapem das restrições de overflow e z-index dos contêineres pais:

```tyrus
import { Portal, Show, signal, VNode } from "tyrus:web";

export const ModalView = (): VNode => {
    let [isOpen, setIsOpen] = signal<boolean>(false);

    return (
        <div>
            <button onClick={() => setIsOpen(true)}>Abrir Modal</button>
            <Show when={isOpen()}>
                <Portal mount="body">
                    <div class="modal-backdrop">
                        <div class="modal-dialog">
                            <h2>Titulo do Dialogo</h2>
                            <p>Renderizado diretamente no document.body.</p>
                            <button onClick={() => setIsOpen(false)}>Fechar</button>
                        </div>
                    </div>
                </Portal>
            </Show>
        </div>
    );
};
```

### 3.9. Renderização Dinâmica com `<Dynamic>`

Permite instanciar componentes ou tags HTML decididos dinamicamente em tempo de execução via sinais reativos ou propriedades, sem necessidade de condicionais verbosas repetitivas:

```tyrus
import { Dynamic, signal, VNode } from "tyrus:web";

export const Overview = (): VNode => {
    return <section>Conteudo da Visao Geral</section>;
};

export const Details = (): VNode => {
    return <section>Metricas e Registros Detalhados</section>;
};

export const DynamicPanel = (): VNode => {
    let [activeTab, setActiveTab] = signal<unknown>(Overview);

    return (
        <div>
            <button onClick={() => setActiveTab(Overview)}>Visao Geral</button>
            <button onClick={() => setActiveTab(Details)}>Detalhes</button>
            <Dynamic component={activeTab} />
        </div>
    );
};
```

---

## 4. Diretivas e Propriedades JSX Especiais

### 4.1. `classList` Reativo e Estático

Permite alternar classes CSS condicionalmente usando um mapa chave-valor, onde chaves verdadeiras ativam a classe correspondente:

```tyrus
import { signal, VNode } from "tyrus:web";

let [activeTab, setActiveTab] = signal<string>("all");

export const Tabs = (): VNode => {
    return (
        <button
            class="tab-btn"
            classList={{ active: activeTab === "all" }}
            onClick={() => setActiveTab("all")}
        >
            Todas as Abas
        </button>
    );
};
```

### 4.2. Captura de Referências DOM via `ref` com Signals

O Tyrus dispensa `useRef`. Referências a elementos do navegador são capturadas diretamente com o setter de um sinal ou com um callback:

```tyrus
import { signal, VNode } from "tyrus:web";

let [inputElement, setInputElement] = signal<unknown>(0);

export const FormView = (): VNode => {
    return (
        <div>
            <input
                ref={setInputElement}
                type="text"
                placeholder="Foco automatico..."
            />
        </div>
    );
};
```

### 4.3. Sincronização Bidirecional com `bind:value` e `bind:checked`

Para formulários, o Tyrus suporta vinculação bidirecional direta de sinais com elementos de entrada:

```tyrus
import { signal, VNode } from "tyrus:web";

let [username, setUsername] = signal<string>("");
let [agreed, setAgreed] = signal<boolean>(false);

export const UserForm = (): VNode => {
    return (
        <form>
            <input type="text" bind:value={username} placeholder="Seu nome" />
            <input type="checkbox" bind:checked={agreed} />
            <p>Digitado: {username}</p>
        </form>
    );
};
```

---

## 5. Roteador SPA Declarativo

O `tyrus:web` inclui um roteador SPA completo que rastreia navegações do navegador via `popstate` e `hashchange`:

### 5.1. Componentes do Roteador

- `<Router>`: Contêiner raiz de roteamento que inicializa a escuta de URLs.
- `<Routes>`: Comutador reativo que renderiza a rota ativa.
- `<Route path="/caminho" component={MinhaPagina} />`: Declaração de rota associada a um componente.
- `<Link to="/caminho">`: Link declarativo que intercepta o clique do usuário para navegação no cliente.
- `<NavLink to="/caminho">`: Versão inteligente do `<Link>` que adiciona automaticamente a classe CSS `active` quando a rota estiver ativa.
- `<Outlet />`: Marcador de posição para rotas aninhadas em layouts persistentes.
- `navigate(path: string)`: Navegação imperativa via código.
- `params()`: Acesso reativo a parâmetros de rota como sinal.
- `location()`: Acesso reativo a `pathname`, `search` e `hash`.

```tyrus
import { Link, NavLink, Route, Router, Routes, VNode, mount } from "tyrus:web";
import { HomePage } from "#/pages/HomePage.tyr";
import { UserPage } from "#/pages/UserPage.tyr";

export const App = (): VNode => {
    return (
        <Router>
            <nav class="navbar">
                <NavLink to="/" class="nav-item">Inicio</NavLink>
                <NavLink to="/users" class="nav-item">Usuarios</NavLink>
            </nav>
            <main>
                <Routes>
                    <Route path="/" component={HomePage} />
                    <Route path="/users" component={UserPage} />
                </Routes>
            </main>
        </Router>
    );
};

const main = (): void => {
    mount("#app", <App />);
};
```

---

## 6. Ciclo de Vida e Utilitários Web

### 6.1. Ciclo de Vida

- **`onMount(fn)`**: Executa após a árvore ser montada no DOM do navegador. Ideal para requisições iniciais, inicialização de WebAssembly e configuração de títulos.
- **`onCleanup(fn)`**: Registra uma rotina de descarte executada na desmontagem do componente ou antes de re-executar efeitos.

### 6.2. Utilitários do Navegador

- `setInterval(fn, ms: i32): i32`: Agenda repetição de rotinas.
- `clearInterval(id: i32): void`: Cancela intervalo agendado.
- `setTimeout(fn, ms: i32): i32`: Agenda execução única após atraso.
- `clearTimeout(id: i32): void`: Cancela atraso agendado.
- `setTitle(title: string): void`: Atualiza o título do documento HTML.
- `setMeta(name: string, content: string): void`: Define ou atualiza meta tags no cabeçalho do documento.
- `getStorageItem(key: string): string?`: Lê item do `localStorage`.
- `setStorageItem(key: string, value: string): void`: Grava item no `localStorage`.
- `removeStorageItem(key: string): void`: Remove item do `localStorage`.
- `clearStorage(): void`: Limpa todo o `localStorage`.
- `getSessionItem(key: string): string?`: Lê item do `sessionStorage`.
- `setSessionItem(key: string, value: string): void`: Grava item no `sessionStorage`.
- `removeSessionItem(key: string): void`: Remove item do `sessionStorage`.
- `clearSession(): void`: Limpa todo o `sessionStorage`.
- `getCookie(name: string): string?`: Lê cookie pelo nome via `document.cookie`.
- `setCookie(name: string, value: string): void`: Grava cookie no navegador.
- `removeCookie(name: string): void`: Remove cookie do navegador.

---

## 7. Requisições HTTP Frontend

Requisições assíncronas no navegador utilizam métodos HTTP tipados nativos (`fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson` e `fetchText`), sem dependência de bibliotecas de terceiros. `fetchJson` e `postJson` retornam `Promise<Result<T, WebError>>` e tratam falhas recuperáveis com `onfail`:

```tyrus
import { deleteJson, fetchJson, fetchText, onMount, patchJson, postJson, putJson, signal } from "tyrus:web";

interface Post {
    id: usize;
    title: string;
    body: string;
}

export const PostsView = () => {
    let [posts, setPosts] = signal<Post[]>([]);
    let [rawDoc, setRawDoc] = signal<string>("");

    onMount(async (): Promise<void> => {
        const data: Post[] = await fetchJson<Post[]>("/api/posts") onfail {
            return;
        };
        const doc: string = await fetchText("/robots.txt");
        setPosts(data);
        setRawDoc(doc);
    });

    const handleCreate = async (): Promise<void> => {
        const created: Post = await postJson<Post>("/api/posts", { title: "New", body: "Content" }) onfail {
            return;
        };
    };

    const handleUpdate = async (id: usize): Promise<void> => {
        const updated: Post = await putJson<Post>("/api/posts/" + String(id), { title: "Updated" });
    };

    const handleDelete = async (id: usize): Promise<void> => {
        await deleteJson<{ success: boolean }>("/api/posts/" + String(id));
    };

    return (
        <div>...</div>
    );
};
```

---

## 8. WebAssembly Integrado (`src/wasm/` e `loadWasm`)

O Tyrus permite combinar a reatividade da interface web com a performance de algoritmos compilados nativamente para WebAssembly:

1. **Estrutura**: Adicione rotinas em `src/wasm/<nome>.tyr`.
2. **Compilação**: Durante `tyrus build`, o compilador compila automaticamente cada arquivo `.tyr` em `src/wasm/` gerando `public/wasm/<nome>.wasm`.
3. **Consumo no Frontend**: Carregue o módulo de forma assíncrona com `loadWasm<T>("<nome>")`:

```tyrus
import { loadWasm, onMount, signal, VNode } from "tyrus:web";

interface MathModule {
    fib: (n: i32) => i32;
    sum: (n: i32) => i32;
}

export const WasmDemo = (): VNode => {
    let [result, setResult] = signal<i32>(0);

    onMount(async (): Promise<void> => {
        const wasm: MathModule = await loadWasm<MathModule>("math");
        setResult(wasm.fib(20));
    });

    return <div>Fibonacci: {result}</div>;
};
```

---

## 9. Tabela de Exportações e Interfaces do Módulo

| Exportação | Tipo | Finalidade |
|------------|------|------------|
| `signal` | Função genérica | Criação de sinal reativo `[Signal<T>, (T) => void]`. |
| `computed` | Função genérica | Sinal derivado que recalcula ao mudar dependências. |
| `effect` | Função | Efeito colateral reativo com rastreamento automático. |
| `batch` | Função genérica | Agrupamento de mutações de sinais em um único ciclo. |
| `untrack` | Função genérica | Avaliação de leitura sem subscrição no escopo reativo chamador. |
| `createRoot` | Função genérica | Criação de escopo de computação reativa desacoplado com descarte manual. |
| `Show` | Componente | Renderização condicional binária com fallback. |
| `For` | Componente | Reconciliação de listas por propriedade `keyBy`, descarte de escopo por item e fallback de lista vazia. |
| `VirtualFor` | Componente | Renderiza somente uma janela keyed de lista com altura fixa, overscan, navegação por teclado e descarte das linhas fora da janela. |
| `Switch` | Componente | Contêiner condicional exclusivo multirramo. |
| `Match` | Componente | Ramo condicional avaliado dentro de `<Switch>`. |
| `ErrorBoundary` | Componente | Captura de falhas em subárvores e exibição de fallback. |
| `Suspense` | Componente | Coordenação assíncrona de recursos com exibição de fallback. |
| `resource` | Função genérica | Criação de recurso reativo assíncrono `[Resource<T>, () => void]`. |
| `transition` | Função | Coordenação de transições reativas de estado sem bloqueio da UI. |
| `startTransition` | Função | Agendamento de atualizações em contexto de transição adiada. |
| `renderToString` | Função | Renderização de componentes virtual DOM para strings HTML puras (SSR). |
| `Portal` | Componente | Renderização de elementos filhos em contêiner DOM externo (ex: document.body). |
| `Dynamic` | Componente | Renderização de componente ou elemento HTML decidido dinamicamente. |
| `Router` | Componente | Contêiner raiz do roteador SPA. |
| `Routes` | Componente | Comutador reativo de rotas ativas. |
| `Route` | Componente | Declaração de caminho e componente associado. |
| `Link` | Componente | Link de navegação no cliente sem recarregamento. |
| `NavLink` | Componente | Link com comutação automática da classe `active`. |
| `Outlet` | Componente | Ponto de inserção de rotas filhas. |
| `navigate` | Função | Navegação programática. |
| `params` | Função | Acesso a parâmetros dinâmicos de rota como sinal reativo. |
| `location` | Função | Acesso a pathname, search query e hash. |
| `onMount` | Função | Callback disparado após montagem no DOM. |
| `onCleanup` | Função | Callback de descarte e limpeza de recursos. |
| `mount` | Função | Monta a árvore no DOM e retorna uma função idempotente que descarta o escopo e os nós montados. |
| `rawHtml` | Função | Injeção deliberada de HTML confiável não-sanitizado. |
| `fetchJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Requisição HTTP GET no navegador com resposta JSON ou erro estruturado. |
| `postJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Requisição HTTP POST com corpo JSON e resposta JSON ou erro estruturado. |
| `loadWasm` | Função genérica | Carregamento e instanciação de binários WebAssembly. |
| `setTitle` | Função | Atualização do título do documento HTML. |
| `setMeta` | Função | Configuração de meta tags no cabeçalho do documento. |
| `setInterval` / `clearInterval` | Funções | Agendamento e cancelamento de timers periódicos. |
| `setTimeout` / `clearTimeout` | Funções | Agendamento e cancelamento de atrasos. |
| `getStorageItem` / `setStorageItem` | Funções | Leitura e escrita síncronas no `localStorage`. |
| `removeStorageItem` / `clearStorage` | Funções | Remoção e limpeza de entradas no `localStorage`. |
| `getSessionItem` / `setSessionItem` | Funções | Leitura e escrita síncronas no `sessionStorage`. |
| `removeSessionItem` / `clearSession` | Funções | Remoção e limpeza de entradas no `sessionStorage`. |
| `getCookie` / `setCookie` / `removeCookie` | Funções | Leitura, escrita e remoção de cookies no navegador. |
| `VNode` | Interface | Nó representativo do Virtual DOM. |
| `WebError` | Interface | Estrutura de erro de runtime (`code`, `message`). |
| `RouteProps` | Interface | Propriedades aceitas pelo componente `<Route>`. |
| `LinkProps` | Interface | Propriedades aceitas pelo componente `<Link>`. |
| `NavLinkProps` | Interface | Propriedades aceitas pelo componente `<NavLink>`. |
| `ShowProps` | Interface | Propriedades aceitas pelo componente `<Show>`. |
| `ForProps` | Interface | Propriedades aceitas pelo componente `<For>`. |
| `VirtualForProps` | Interface | Coleção, altura fixa, chave estável, overscan e propriedades acessíveis de `<VirtualFor>`. |
| `SwitchProps` | Interface | Propriedades aceitas pelo componente `<Switch>`. |
| `MatchProps` | Interface | Propriedades aceitas pelo componente `<Match>`. |
| `ErrorBoundaryProps` | Interface | Propriedades aceitas pelo componente `<ErrorBoundary>`. |
| `SuspenseProps` | Interface | Propriedades aceitas pelo componente `<Suspense>`. |
| `PortalProps` | Interface | Propriedades aceitas pelo componente `<Portal>`. |
| `DynamicProps` | Interface | Propriedades aceitas pelo componente `<Dynamic>`. |
| `Resource` | Tipo genérico | Recurso reativo assíncrono com sinais de loading e error. |
| `FormEvent` | Interface | Evento sintético de formulários do navegador. |
| `MouseEvent` | Interface | Evento sintético de mouse (`clientX`, `clientY`). |
| `KeyboardEvent` | Interface | Evento sintético de teclado (`key`, `code`). |
| `DragEvent` | Interface | Evento sintético de arrastar e soltar (`clientX`, `clientY`). |
| `TouchEvent` | Interface | Evento sintético de toque em dispositivos móveis (`touchesCount`). |
| `FocusEvent` | Interface | Evento sintético de foco (`isFocused`). |
| `EventTarget` | Interface | Elemento alvo de evento com acesso a `value` e `checked`. |

---

## 10. Catálogo Completo de APIs e Recursos de Navegador do tyrus:web

O `tyrus:web` é concebido para ser uma camada completa de interface e runtime frontend nativa do Tyrus, fornecendo cobertura total para as APIs e funcionalidades do navegador sem recorrer a bibliotecas externas nem a hooks no estilo React (`use*`). Todas as capacidades do ambiente web operam através de Signals atômicos, callbacks reativos e chamadas assíncronas tipadas:

### 10.1. Viewport, Janela e Observadores Reativos

Permite monitorar dimensões de tela, posições de rolagem e intersecções de elementos com granularidade fina:

- `windowSize(): [() => i32, () => i32]`: Retorna um par de sinais `[width, height]` que atualizam cirurgicamente quando a janela do navegador sofre redimensionamento (`resize`).
- `windowScroll(): [() => i32, () => i32]`: Retorna um par de sinais `[scrollX, scrollY]` sincronizados continuamente com o evento de rolagem do documento.
- `scrollTo(x: i32, y: i32, smooth?: boolean): void`: Desloca a janela ou elemento para coordenadas absolutas com suporte a rolagem suave.
- `scrollBy(dx: i32, dy: i32, smooth?: boolean): void`: Desloca a rolagem por uma distância relativa.
- `inViewport(selectorOrElement: unknown): () => boolean`: Sinal reativo baseado em `IntersectionObserver` que informa se um elemento está visível no viewport.
- `createIntersectionObserver(target: unknown, callback: (entry: unknown) => void, options?: unknown): () => void`: Cria um observador de intersecção com retorno de função de descarte automático.
- `createResizeObserver(target: unknown, callback: (entry: unknown) => void): () => void`: Monitora alterações geométricas de um elemento DOM específico.
- `createMutationObserver(target: unknown, callback: (mutations: unknown[]) => void, options?: unknown): () => void`: Monitora alterações estruturais na árvore DOM de um nó.

### 10.2. Área de Transferência e Compartilhamento (Clipboard & Share)

Acesso à área de transferência do sistema operacional e diálogo nativo de compartilhamento:

- `clipboardWriteText(text: string): Promise<void>`: Grava texto na área de transferência do usuário (`navigator.clipboard.writeText`).
- `clipboardReadText(): Promise<string>`: Lê texto da área de transferência com tratamento de permissões (`navigator.clipboard.readText`).
- `share(data: { title?: string, text?: string, url?: string }): Promise<void>`: Abre o menu nativo de compartilhamento do dispositivo móvel ou desktop (`navigator.share`).
- `canShare(data?: unknown): boolean`: Verifica se o dispositivo suporta compartilhamento dos dados especificados (`navigator.canShare`).

### 10.3. Notificações e Badges do Sistema

Envio de avisos na central de notificações do sistema operacional e contadores no ícone da aplicação (PWA):

- `requestNotificationPermission(): Promise<string>`: Solicita autorização ao usuário para emissão de notificações (`"granted" | "denied" | "default"`).
- `showNotification(title: string, options?: { body?: string, icon?: string, badge?: string, tag?: string }): void`: Dispara uma notificação nativa através de `Notification`.
- `setAppBadge(count?: i32): Promise<void>`: Atualiza o indicador numérico no ícone do aplicativo na barra de tarefas ou tela inicial (`navigator.setAppBadge`).
- `clearAppBadge(): Promise<void>`: Remove o indicador numérico do ícone (`navigator.clearAppBadge`).

### 10.4. Dispositivo, Sensores e Hardware

Acesso a capacidades físicas do hardware do cliente:

- `getCurrentPosition(): Promise<GeoPosition>`: Obtém as coordenadas geográficas atuais via `navigator.geolocation` (`latitude`, `longitude`, `accuracy`).
- `watchPosition(callback: (pos: GeoPosition) => void): i32`: Monitora continuamente a localização geográfica do dispositivo e retorna um identificador de monitoramento.
- `clearWatch(id: i32): void`: Cancela o monitoramento de geolocalização ativo.
- `getBattery(): Promise<BatteryInfo>`: Consulta o status da bateria do dispositivo (`level`, `charging`, `chargingTime`).
- `getScreenInfo(): ScreenInfo`: Consulta dimensões físicas e profundidade de cor da tela do monitor (`width`, `height`, `availWidth`, `availHeight`, `colorDepth`).
- `getNetworkInfo(): NetworkInfo`: Consulta telemetria e velocidade da conexão de rede do cliente (`effectiveType`, `downlink`, `rtt`, `saveData`).
- `getUserAgent(): string`: Obtém a string de identificação do navegador do usuário.
- `getLanguage(): string`: Obtém o idioma preferencial configurado no navegador.
- `isDocumentVisible(): boolean`: Indica se a aba/janela está visível ou oculta em segundo plano (`document.visibilityState === "visible"`).
- `isDocumentFocused(): boolean`: Indica se o documento possui o foco ativo da janela (`document.hasFocus()`).
- `isOnline(): () => boolean`: Sinal reativo indicando o estado de conectividade de rede (`navigator.onLine`).
- `vibrate(pattern: i32 | i32[]): boolean`: Aciona o motor de vibração de dispositivos compatíveis via `navigator.vibrate`.
- `requestWakeLock(): Promise<boolean>`: Impede que a tela do dispositivo apague ou entre em repouso durante operações críticas (`navigator.wakeLock`).
- `releaseWakeLock(): Promise<void>`: Libera a trava de tela ativa do dispositivo.
- `requestFullscreen(): Promise<void>`: Coloca a janela ou contêiner em modo de tela cheia.
- `exitFullscreen(): Promise<void>`: Sai do modo de tela cheia.
- `isFullscreen(): () => boolean`: Sinal reativo indicando se a página está atualmente em modo de tela cheia.
- `cryptoRandomUUID(): string`: Gera identificadores UUID v4 criptograficamente seguros no navegador (`crypto.randomUUID()`).
- `queryPermission(name: string): Promise<string>`: Consulta permissões de recursos do sistema (`"granted" | "denied" | "prompt"` via `navigator.permissions.query`).
- `deviceOrientation(callback: (alpha: f64, beta: f64, gamma: f64) => void): () => void`: Monitora giroscópio e orientação física do dispositivo.
- `deviceMotion(callback: (accelX: f64, accelY: f64, accelZ: f64) => void): () => void`: Monitora acelerômetro e vetores de movimento tridimensionais.
- `onVisibilityChange(callback: (visible: boolean) => void): () => void`: Monitora alterações no estado de visibilidade da aba com descarte automático.
- `onOnlineChange(callback: (online: boolean) => void): () => void`: Monitora transições de conectividade online e offline no navegador.
- `getHardwareConcurrency(): i32`: Consulta o número de núcleos lógicos disponíveis na CPU (`navigator.hardwareConcurrency`).
- `getDeviceMemory(): f64`: Consulta a quantidade aproximada de memória RAM física do dispositivo em gigabytes (`navigator.deviceMemory`).
- `getScreenOrientation(): string`: Retorna a orientação da tela (`screen.orientation.type`).
- `lockScreenOrientation(orientation: string): Promise<boolean>`: Solicita travamento da orientação da tela (`screen.orientation.lock`).
- `unlockScreenOrientation(): void`: Libera o travamento da orientação da tela (`screen.orientation.unlock`).

### 10.5. Armazenamento Avançado, Cache e Suporte Offline (PWA)

Gestão de dados volumosos no cliente e suporte a aplicações operando sem conexão de rede:

- `localStorage` e `sessionStorage`: `getStorageItem`, `setStorageItem`, `removeStorageItem`, `clearStorage`, `getSessionItem`, `setSessionItem`, `removeSessionItem`, `clearSession`.
- `document.cookie`: `getCookie`, `setCookie`, `removeCookie`.
- `idbSet(key: string, value: string): Promise<boolean>`: Grava um par chave-valor no IndexedDB do navegador.
- `idbGet(key: string): Promise<string>`: Lê um valor armazenado por chave no IndexedDB.
- `idbDelete(key: string): Promise<boolean>`: Remove uma chave armazenada no IndexedDB.
- `idbClear(): Promise<boolean>`: Limpa todos os dados armazenados no repositório IndexedDB.
- `cachePut(cacheName: string, url: string, content: string): Promise<boolean>`: Armazena respostas na Cache Storage API (`caches.open`).
- `cacheMatch(cacheName: string, url: string): Promise<string>`: Recupera conteúdo textual armazenado na Cache Storage API.
- `cacheDelete(cacheName: string, url: string): Promise<boolean>`: Remove uma resposta específica do repositório Cache Storage.
- `getStorageEstimate(): Promise<StorageEstimate>`: Consulta a cota total e o uso atual de armazenamento local (`navigator.storage.estimate()`).
- `isStoragePersisted(): Promise<boolean>`: Verifica se o armazenamento persistente foi concedido (`navigator.storage.persisted()`).
- `requestStoragePersistence(): Promise<boolean>`: Solicita permissão de armazenamento persistente para evitar liberação automática de cache (`navigator.storage.persist()`).
- `copyToClipboard(text: string): Promise<boolean>`: Grava texto na área de transferência via Async Clipboard API (`navigator.clipboard.writeText`).
- `readFromClipboard(): Promise<string>`: Lê texto da área de transferência via Async Clipboard API (`navigator.clipboard.readText`).
- `registerServiceWorker(scriptUrl: string): Promise<boolean>`: Registra um Service Worker para cache em segundo plano e funcionamento offline.
- `unregisterServiceWorker(): Promise<boolean>`: Remove o Service Worker ativo.
- `downloadFile(filename: string, content: string, mimeType?: string): void`: Dispara download instantâneo de arquivo no navegador gerado no cliente via Blob virtual.
- `base64Encode(raw: string): string`: Converte uma string UTF-8 em representação Base64 (`btoa`).
- `base64Decode(encoded: string): string`: Decodifica uma string Base64 para texto simples (`atob`).
- `encodeUri(str: string): string`: Codifica componentes de URI (`encodeURIComponent`).
- `decodeUri(str: string): string`: Decodifica componentes de URI (`decodeURIComponent`).
- `createBlobUrl(content: string, mimeType?: string): string`: Cria uma URL de blob em memória (`URL.createObjectURL`).
- `revokeBlobUrl(url: string): void`: Libera a URL de blob após o consumo (`URL.revokeObjectURL`).

### 10.6. Comunicação em Tempo Real e Concorrência

Troca de mensagens assíncronas bidirecionais e processamento pesado fora da thread de UI:

- `broadcastPost(channel: string, message: string): void`: Publica uma mensagem para todas as abas e janelas da mesma origem via `BroadcastChannel`.
- `broadcastSubscribe(channel: string, handler: (message: string) => void): () => void`: Inscreve-se em um canal de difusão retornando função de cancelamento automático.
- `createWebSocket(url: string, onMessage: (msg: string) => void): (data: string) => void`: Inicia uma conexão persistente WebSocket e retorna função de emissão direta de mensagens.
- `createEventSource(url: string, onMessage: (msg: string) => void): () => void`: Conecta-se a um fluxo Server-Sent Events (SSE) e retorna rotina para encerramento do canal.
- `createWorker(scriptUrl: string, onMessage: (msg: string) => void): (data: string) => void`: Cria uma thread de processamento em segundo plano (Web Worker) e retorna função postMessage.

### 10.7. Mídia, Áudio, Câmera e Síntese de Voz

Captura e reprodução de fluxos multimídia e interação sonora:

- `getUserMedia(): Promise<boolean>`: Solicita permissão e ativa dispositivos de captura de mídia do usuário (câmera e microfone via `navigator.mediaDevices.getUserMedia`).
- `getDisplayMedia(): Promise<boolean>`: Abre o seletor do sistema operacional para gravação ou compartilhamento de tela (`navigator.mediaDevices.getDisplayMedia`).
- `beep(freq?: f64, durationMs?: f64): void`: Sintetiza um sinal sonoro em frequência definida usando a Web Audio API diretamente.
- `speak(text: string): void`: Converte texto em áudio vocal através da Web Speech Synthesis API (`window.speechSynthesis`).
- `cancelSpeech(): void`: Interrompe qualquer reprodução de fala em andamento.
- `getSpeechVoices(): string[]`: Lista todas as vozes sintéticas disponíveis no motor do navegador (`window.speechSynthesis.getVoices`).

### 10.8. Animação, Desempenho e Navegação

Sincronização de taxa de quadros, histórico de navegação e impressão:

- `historyBack(): void`: Retorna um passo no histórico de navegação do navegador (`history.back()`).
- `historyForward(): void`: Avança um passo no histórico de navegação do navegador (`history.forward()`).
- `historyGo(delta: i32): void`: Move passos relativos no histórico do navegador (`history.go(delta)`).
- `reloadPage(): void`: Recarrega a página atual no navegador (`location.reload()`).
- `printPage(): void`: Abre a janela nativa de impressão do sistema (`window.print()`).
- `focus(selector: string): void`: Aplica foco no elemento que satisfizer o seletor CSS.
- `blur(selector: string): void`: Remove foco do elemento que satisfizer o seletor CSS.
- `requestAnimationFrame(fn: () => void): i32`: Agenda rotina antes da próxima repintura do monitor.
- `cancelAnimationFrame(id: i32): void`: Cancela quadro de animação agendado.
- `requestIdleCallback(fn: () => void): i32`: Executa rotinas de baixa prioridade em momentos de ociosidade da thread.
- `cancelIdleCallback(id: i32): void`: Cancela tarefa de ociosidade agendada.
- `performanceNow(): f64`: Retorna o carimbo de alta precisão em milissegundos desde o início da navegação (`performance.now()`).
- `scrollIntoView(selector: string, smooth?: boolean): void`: Desloca o elemento especificado para a área visível do navegador.
- `measureText(text: string, font: string): f64`: Mede a largura exata de texto em pixels via Canvas 2D.
- `getSearchParam(name: string): string?`: Lê parâmetros de busca na URL atual.
- `setSearchParam(name: string, value: string): void`: Grava parâmetros de busca na URL sem recarregar a página.
- `getHash(): string`: Lê o hash fragment da URL.
- `setHash(hash: string): void`: Grava o hash fragment da URL.
- `canvasToDataUrl(selector: string, mimeType?: string): string`: Exporta o conteúdo visual de um elemento canvas para Data URL.
- `getSelectionText(): string`: Obtém o texto atualmente destacado pelo usuário no documento.
- `clearSelection(): void`: Remove a seleção de texto ativa no documento.
- `resetForm(selector: string): void`: Limpa e redefine os campos de um formulário HTML.
- `supportsCss(property: string, value: string): boolean`: Valida nativamente se o motor de estilos suporta uma declaração CSS (`CSS.supports`).
- `getElementRect(selector: string): DomRect`: Retorna o retângulo delimitador com coordenadas e dimensões precisas (`getBoundingClientRect`).
- `animateElement(selector: string, keyframesJson: string, optionsJson?: string): () => void`: Executa animações de alta performance com a Web Animations API (`element.animate`) e retorna cancelador reativo.

### 10.9. Preferências do Sistema, Acessibilidade e Estilo Dinâmico

Adaptação automática ao ambiente do usuário e garantia de conformidade WCAG:

- `prefersColorScheme(): () => string`: Sinal reativo que retorna `"dark"` ou `"light"` acompanhando o tema do sistema operacional (`prefers-color-scheme`).
- `prefersReducedMotion(): () => boolean`: Sinal reativo que indica se o usuário solicitou redução de movimentos e transições (`prefers-reduced-motion`).
- `setCssVariable(name: string, value: string): void`: Grava dinamicamente uma variável CSS customizada (`--var`) na raiz do documento.
- `getCssVariable(name: string): string`: Lê o valor computado de uma variável CSS.
- `announce(message: string): void`: Injeta texto em uma região viva ARIA (`aria-live="polite"`) para leitura imediata por leitores de tela.
- `onShortcut(keyCombo: string, handler: () => void): () => void`: Registra atalhos de teclado globais (ex: `"ctrl+k"`, `"escape"`, `"shift+alt+d"`) com descarte automático no ciclo de vida.

### 10.10. Gerenciamento de Estado Profundo e Injeção de Dependências

Compartilhamento hierárquico e gerenciamento de modelos de dados complexos com reatividade pura:

- `createContext<T>(defaultValue: T): [() => T, (value: T) => void]`: Cria um par de leitor e gravador de contexto, permitindo injeção de dependências através da árvore de componentes sem prop drilling.
- `createStore<T>(initialValue: T): [T, (updater: (prev: T) => T) => void]`: Cria um repositório reativo profundo com proxy reativo, viabilizando mutações granulares em árvores de objetos sem reconstruir o estado inteiro.
- `createSignal<T>(initial: T): [Signal<T>, (value: T) => void]`: Alias canônico compatível para a criação de sinais atômicos.
- `createEffect(fn: () => void): void`: Alias canônico compatível para efeitos reativos.
- `createMemo<T>(fn: () => T): Signal<T>`: Alias canônico compatível para sinais derivados computados.

### 10.11. Manipulação do DOM, Formulários, Síntese de Áudio, Profiling e Virtualização

APIs complementares de produtividade para manipulação direta e segura do DOM, formulários, métricas de performance e listas virtualizadas de alto volume:

- `watch<T>(accessor: () => T, callback: (current: T, prev: T) => void): () => void`: Observa a mudança de um sinal ou computação reativa e aciona o callback fornecendo o valor atual e o anterior.
- `createPrevious<T>(accessor: () => T): () => T?`: Cria um sinal derivado contendo o valor do ciclo anterior do acessor monitorado.
- `addClass(selector: string, className: string): void`: Adiciona uma classe CSS ao elemento correspondente ao seletor.
- `removeClass(selector: string, className: string): void`: Remove uma classe CSS do elemento correspondente ao seletor.
- `toggleClass(selector: string, className: string): boolean`: Alterna uma classe CSS no elemento correspondente e retorna se ela está presente.
- `hasClass(selector: string, className: string): boolean`: Verifica se o elemento correspondente possui a classe CSS informada.
- `getElementText(selector: string): string`: Obtém o conteúdo textual (`textContent`) do primeiro elemento que coincide com o seletor.
- `setElementText(selector: string, text: string): void`: Altera o conteúdo textual (`textContent`) do primeiro elemento que coincide com o seletor.
- `getElementValue(selector: string): string`: Lê o valor do campo de formulário (`value`) do elemento indicado.
- `setElementValue(selector: string, value: string): void`: Define o valor do campo de formulário (`value`) do elemento indicado.
- `getElementAttribute(selector: string, name: string): string?`: Obtém o valor de um atributo HTML do elemento correspondente ao seletor.
- `setElementAttribute(selector: string, name: string, value: string): void`: Define o valor de um atributo HTML no elemento correspondente ao seletor.
- `removeElementAttribute(selector: string, name: string): void`: Remove o atributo HTML indicado do elemento.
- `hasElementAttribute(selector: string, name: string): boolean`: Verifica se o elemento possui o atributo HTML indicado.
- `getFormData(selector: string): string`: Retorna campos de um `<form>` como JSON, preserva nomes repetidos em arrays e representa arquivos por metadados, sem incluir bytes.
- `serializeForm(selector: string): string`: Serializa campos de um `<form>` como query string codificada para URL (`URLSearchParams`), preservando nomes repetidos.
- `playTone(freq: f64, durationMs: f64, typeName?: string): void`: Sintetiza um tom de áudio customizado no navegador via Web Audio API (`OscillatorNode`).
- `performanceMark(markName: string): void`: Insere uma marca de tempo nomeada na timeline de desempenho do navegador.
- `performanceMeasure(measureName: string, startMark?: string, endMark?: string): f64`: Calcula a duração precisa em milissegundos entre duas marcas de tempo da Performance API.
- `clearPerformanceMarks(name?: string): void`: Remove marcas de medição de desempenho registradas na timeline.
- `clearPerformanceMeasures(name?: string): void`: Remove medidas de medição de desempenho calculadas na timeline.
- `calculateVirtualWindow(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32): VirtualWindow`: Computa índices e espaçadores com entradas inteiras limitadas, mantém o intervalo dentro da coleção após scroll além do fim e satura métricas em pixels no limite i32.
- `buildUrl(base: string, paramsJson: string): string`: Constrói dinamicamente uma URL contendo os parâmetros informados em formato JSON.
- `matchRoute(pattern: string, path: string): string?`: Testa um padrão de rota com parâmetros nomeados (ex: `"/users/:id"`) contra um caminho real e extrai os parâmetros em formato JSON.

### 10.12. Estilos Dinâmicos, Criptografia Web, Internacionalização, Compressão e Sensores de Hardware

Primitivas de baixo nível e alta performance para aplicações web modernas, jogos em canvas e PWAs avançados:

- `setElementStyle(selector: string, property: string, value: string): void`: Define diretamente o valor de uma propriedade CSS no elemento correspondente.
- `getElementStyle(selector: string, property: string): string`: Retorna o valor computado de uma propriedade de estilo CSS do elemento.
- `insertHtml(selector: string, position: string, html: string): void`: Insere código HTML em posições relativas (`"beforebegin"`, `"afterbegin"`, `"beforeend"`, `"afterend"`).
- `removeElement(selector: string): void`: Remove o elemento correspondente diretamente da árvore do DOM.
- `cryptoDigest(algorithm: string, data: string): Promise<string>`: Gera hash criptográfico (ex: `"SHA-256"`, `"SHA-512"`) em formato hexadecimal via Web Crypto API.
- `cryptoRandomBytes(length: i32): string`: Produz sequência de bytes aleatórios criptograficamente seguros em string hexadecimal.
- `formatNumber(value: f64, locale?: string, currency?: string): string`: Formata valores numéricos e monetários com localização via Intl.NumberFormat.
- `formatDateTime(epochMs: f64, locale?: string, dateStyle?: string): string`: Formata timestamps em data e hora localizadas via Intl.DateTimeFormat.
- `formatRelativeTime(value: f64, unit: string, locale?: string): string`: Formata tempos relativos (ex: `"há 2 dias"`, `"amanhã"`) via Intl.RelativeTimeFormat.
- `getDevicePixelRatio(): f64`: Obtém a proporção de pixels físicos por pixel CSS da tela (`window.devicePixelRatio`).
- `isTouchDevice(): boolean`: Identifica se o dispositivo possui suporte a toque na tela.
- `idbGetAllKeys(): Promise<string[]>`: Recupera todas as chaves primárias armazenadas no repositório IndexedDB.
- `idbCount(): Promise<i32>`: Retorna a contagem total de itens persistidos no IndexedDB.
- `compressString(data: string, format?: string): Promise<string>`: Comprime strings usando streams nativas (CompressionStream) em formato gzip/deflate codificado em base64.
- `decompressString(base64Data: string, format?: string): Promise<string>`: Descomprime dados em base64 com DecompressionStream retornando o texto original.
- `requestPointerLock(selector: string): Promise<boolean>`: Solicita captura e travamento exclusivo do ponteiro do mouse (Pointer Lock API).
- `exitPointerLock(): void`: Libera o travamento do ponteiro do mouse.
- `isPointerLocked(): boolean`: Verifica se o ponteiro do mouse está travado em algum elemento.
- `getGamepadCount(): i32`: Retorna o número de controles/gamepads conectados ao navegador.
- `scrollToElement(selector: string, behavior?: string): void`: Rola a página suavemente até o elemento selecionado.

### 10.13. Detecção de Recursos do Navegador, Áudio, Delays e Conexão de Rede

Recursos essenciais para aplicações ricas que precisam inspecionar compatibilidade de hardware e engine web sem dependências externas:

- `encodeUriComponent(val: string): string`: Codifica um componente de URI tratando todos os caracteres especiais de escape.
- `decodeUriComponent(val: string): string`: Decodifica uma cadeia de caracteres previamente codificada como componente de URI.
- `getReferrer(): string`: Obtém a URL do documento de referência (`document.referrer`) que direcionou o usuário à página.
- `sleep(ms: i32): Promise<void>`: Pausa a execução assíncrona por um período de tempo em milissegundos via Promise.
- `playAudio(url: string): Promise<void>`: Reproduz um arquivo de áudio diretamente a partir de sua URL através da API de Áudio HTML.
- `scrollToTop(): void`: Desloca suavemente a janela do navegador até o topo absoluto (`scrollY: 0`).
- `scrollToBottom(): void`: Desloca suavemente a janela do navegador até o rodapé da página.
- `setDocumentFavicon(url: string): void`: Define ou atualiza dinamicamente o ícone de atalho (`favicon`) do documento no cabeçalho.
- `getConnectionEffectiveType(): string`: Retorna a velocidade estimada da conexão de rede (`"4g"`, `"3g"`, `"2g"`, `"slow-2g"`).
- `getConnectionSaveData(): boolean`: Indica se o usuário habilitou o modo de economia de dados em sua conexão de rede.
- `isWebGlSupported(): boolean`: Verifica se o navegador possui suporte ativo para renderização gráfica com WebGL.
- `isWebGpuSupported(): boolean`: Identifica suporte para a moderna API de computação e gráficos WebGPU.
- `isWasmSupported(): boolean`: Verifica se o runtime possui suporte nativo à execução de binários WebAssembly.
- `isServiceWorkerSupported(): boolean`: Indica disponibilidade de Service Workers para suporte a PWAs e cache offline.
- `isWebAudioSupported(): boolean`: Verifica suporte ao contexto de áudio em tempo real via Web Audio API.
- `isIndexedDbSupported(): boolean`: Identifica se o banco de dados cliente IndexedDB está disponível.
- `isLocalStorageSupported(): boolean`: Verifica se o armazenamento local persistente está acessível.
- `isSessionStorageSupported(): boolean`: Verifica se o armazenamento de sessão por aba está acessível.
- `isNotificationsSupported(): boolean`: Identifica se o navegador suporta notificações desktop e mobile.
- `isGeolocationSupported(): boolean`: Verifica se sensores de geolocalização por satélite e rede estão disponíveis.

### 10.14. Interações de Gestos, Sanitização HTML, Cores e Scroll Dinâmico

Utilitários essenciais para UIs interativas, componentes flutuantes, paginação contínua e manipulação de estilos:

- `onClickOutside(selector: string, handler: () => void): () => void`: Ouve cliques fora do elemento correspondente e executa callback de fechamento, retornando função de limpeza.
- `onHover(selector: string, onEnter: () => void, onLeave: () => void): () => void`: Ouve eventos de entrada e saída do ponteiro do mouse no elemento.
- `createInfiniteScroll(selector: string, onLoadMore: () => void, distance?: i32): () => void`: Observa a proximidade do rodapé da rolagem para disparar carregamento paginado automático.
- `escapeHtml(raw: string): string`: Converte caracteres especiais HTML para prevenir vulnerabilidades XSS.
- `unescapeHtml(escaped: string): string`: Decodifica entidades HTML escapadas de volta ao texto legível.
- `stripHtml(html: string): string`: Remove todas as tags HTML de uma string, preservando apenas o texto limpo.
- `truncate(text: string, maxLength: i32, suffix?: string): string`: Trunca strings longas acrescentando reticências configuráveis.
- `slugify(text: string): string`: Transforma títulos e sentenças em slugs alfanuméricos minúsculos seguros para URLs.
- `hexToRgb(hex: string): string`: Converte representações de cores em hexadecimal para o formato `rgb(r, g, b)`.
- `rgbToHex(r: i32, g: i32, b: i32): string`: Converte valores RGB inteiros para código hexadecimal.
- `isDarkColor(hex: string): boolean`: Avalia a luminância percebida da cor para determinar contraste de legibilidade.
- `adjustBrightness(hex: string, percent: i32): string`: Altera a intensidade luminosa de uma cor hexadecimal em percentual positivo ou negativo.
- `downloadBlob(content: string, filename: string, mimeType?: string): void`: Dispara download imediato de arquivo gerado em memória no navegador.
- `setElementStyles(selector: string, stylesJson: string): void`: Aplica lote de propriedades de estilo CSS no elemento via mapa JSON.
- `getElementScroll(selector: string): string`: Retorna as coordenadas de rolagem `x` e `y` do elemento em formato JSON.
- `setElementScroll(selector: string, x: i32, y: i32, behavior?: string): void`: Executa rolagem programada no contêiner com opção de comportamento suave.
- `isPictureInPictureSupported(): boolean`: Checa suporte do navegador à exibição de vídeos flutuantes em Picture-in-Picture.
- `isPictureInPictureActive(): boolean`: Verifica se existe algum elemento de vídeo rodando ativamente em Picture-in-Picture.
- `copyElementText(selector: string): Promise<boolean>`: Lê o texto do elemento correspondente e copia diretamente para a área de transferência.
- `stopAllAudio(): void`: Pausa e reseta a reprodução de todos os elementos de áudio ativos na página.

### 10.15. Física Reativa, Animações Suaves, Gestos Avançados e Primitivas de UI

Ferramentas avançadas para experiências ricas em UIs modernas, física de molas, atalhos de teclado, contenção de foco e métricas de execução:

- `createSpring(initial: f64, stiffness?: f64, damping?: f64): [f64, (target: f64) => void]`: Cria uma mola física reativa que interpola suavemente em direção ao valor alvo com rigidez e amortecimento configuráveis.
- `createTween(initial: f64, durationMs?: f64, easing?: string): [f64, (target: f64) => void]`: Interpola valores numéricos com curvas de transição suaves (linear, easeIn, easeOut, easeInOut, bounce).
- `createDraggable(selector: string, onDrag: (x: f64, y: f64) => void): () => void`: Vincula controle de arrasto por ponteiro com captura de coordenadas relativas e função de cancelamento.
- `createSwipe(selector: string, threshold: f64, onSwipe: (direction: string) => void): () => void`: Reconhece gestos de deslize na tela em quatro direções com limiar de distância mínimo.
- `createFocusTrap(selector: string): () => void`: Prende a navegação por teclado (Tab e Shift+Tab) dentro de um elemento modal, restaurando o foco original ao desmontar.
- `createFloating(refSelector: string, floatSelector: string, placement?: string): void`: Calcula e aplica posicionamento dinâmico para menus, popovers e tooltips com detecção de limites da tela.
- `lockScroll(): void`: Trava o scroll do body da página para abertura de gavetas e modais, prevenindo saltos de layout causados pela barra de rolagem.
- `unlockScroll(): void`: Destrava o scroll do body e recupera o espaçamento original do documento.
- `measureElement(selector: string): string`: Extrai coordenadas e dimensões detalhadas do elemento (x, y, width, height, top, left, bottom, right) em formato JSON.
- `getAudioFrequencyData(fftSize?: i32): string`: Coleta dados de espectro de frequência em tempo real via AnalyserNode da Web Audio API para visualizadores de áudio.
- `getNetworkType(): string`: Identifica a tecnologia de conexão de rede em uso (wifi, cellular, ethernet, unknown).
- `createHistoryState(key: string, value: string): void`: Atualiza chaves no objeto de estado do histórico do navegador via replaceState.
- `createPinchZoom(selector: string, onScale: (scale: f64) => void): () => void`: Monitora gestos multitouch de pinça e emite o fator de escala proporcional.
- `createHotkeys(combo: string, handler: () => void): () => void`: Associa atalhos de teclado globais ou locais (ex: Ctrl+K, Cmd+S, Alt+P) com função de desregistro.
- `createFps(onFps: (fps: i32) => void): () => void`: Mede a taxa real de quadros por segundo da aplicação através de requestAnimationFrame contínuo.
- `createIdleTimer(timeoutMs: i32, onIdle: () => void, onActive?: () => void): () => void`: Dispara alertas de inatividade do usuário com reinício automático mediante mouse, teclado ou toque.
- `createLongPress(selector: string, delayMs: i32, onLongPress: () => void): () => void`: Detecta toques ou cliques longos contínuos sobre um elemento alvo.
- `createPageLeave(onLeave: () => void): () => void`: Monitora a saída do cursor em direção à barra de navegação para detecção de intenção de saída.
- `createSound(freq: f64, durationMs: f64, waveType?: string): void`: Sintetiza tons sonoros analógicos com frequências e ondas sonoras senoidais, quadradas ou triangulares.
- `isPrerender(): boolean`: Checa se a página está rodando em segundo plano sob a fase de pré-renderização do navegador.
- `getPreferredLanguages(): string[]`: Lista todos os idiomas de preferência configurados no navegador do cliente em ordem de prioridade.

### 10.16. Time-Travel Reativo, Microinterações 3D, Gravação e Sincronização

Recursos avançados exclusivos do Tyrus Web para diferenciação e experiências ricas no frontend:

- `createSignalHistory<T>(initial: T, capacity?: i32): [T, (val: T) => void, () => void, () => void, () => boolean, () => boolean]`: Histórico nativo de desfazer (undo) e refazer (redo) embutido no runtime de sinais reativos.
- `createTilt(selector: string, maxAngle?: f64): () => void`: Efeito paralaxe tridimensional de inclinação de cartões em CSS perspective sincronizado com a posição do mouse.
- `createRipple(selector: string, color?: string): () => void`: Ondulação de tinta visual (ink ripple) gerada dinamicamente no ponto exato do toque ou clique.
- `createAudioOscillator(freq: f64, waveType?: string): (newFreq: f64) => void`: Oscilador sintetizador Web Audio com modulação contínua de frequência em tempo real.
- `prefetchOnHover(selector: string, url: string, delayMs?: i32): () => void`: Pré-carregador preditivo disparado por intenção de clique para zerar latência percebida de navegação.
- `createInteractionTelemetry(componentName: string, onSample: (metricJson: string) => void): () => void`: Monitoramento RUM de telemetria de interação e tempos de resposta do usuário.
- `createCanvasRecorder(canvasSelector: string, mimeType?: string): (action: string) => Promise<string>`: Gravação direta de renderizações em canvas para arquivo de vídeo via fluxo MediaRecorder.
- `createAdaptiveRate(baseIntervalMs: i32, onTick: () => void): () => void`: Agendador adaptativo que atenua a frequência de processamento quando em modo bateria ou alta carga de CPU.
- `isLowPowerMode(): boolean`: Detecta se o dispositivo está em modo de economia de energia através das preferências de movimento e status de energia.
- `cryptoHmacSha256(key: string, message: string): Promise<string>`: Geração de assinatura criptográfica HMAC SHA-256 via Web Crypto Subtle API.
- `secureErase(selector: string): void`: Limpeza e sobreposição de memória para campos de formulários sensíveis prevenindo extrações indevidas.
- `computeMetrics(numbersJson: string): string`: Computação analítica ultra-rápida de métricas estatísticas (média, variância, desvio padrão, min, max, mediana, percentis 95 e 99).
- `createSyncedStore(key: string, initialJson: string, onSync: (data: string) => void): (data: string) => void`: Estado sincronizado entre múltiplas abas via BroadcastChannel e persistência local combinados.
- `serializeSignalSnapshot(): string`: Congela o estado de todos os sinais registrados na aplicação em formato JSON portátil.
- `restoreSignalSnapshot(snapshotJson: string): void`: Restaura valores dos sinais reativos a partir de snapshot em uma única transação atômica.
- `createScrollProgress(onProgress: (percent: f64) => void, selector?: string): () => void`: Leitura contínua da porcentagem de rolagem do documento ou contêiner específico.

### 10.17. Máquinas de Estado Finitas, Formulários Reativos, WebRTC P2P e Visão Computacional

Conjunto massivo de primitivas revolucionárias de arquitetura, formulários, animações declarativas e integração com hardware avançado:

- `createMachine(configJson: string): (event: string) => string`: Máquina de estados finitos reativa com estados, transições declarativas e despacho de eventos.
- `createForm(initialValuesJson: string): (action: string, payload?: string) => string`: Controlador reativo com valores e erros seguros, touched, validade, estado modificado, estado de envio, reset, touchAll e clearErrors.
- `createFieldValidator(ruleName: string, param?: string): (val: string) => string`: Construtor de validadores client-side combináveis (required, email, minLength, maxLength, min, max, regex), com tratamento explícito de valores numéricos inválidos e limites zero.
- `createSortableList(containerSelector: string, onReorder: (from: i32, to: i32) => void): () => void`: Lista reordenável nativa por arrastar e soltar (drag and drop) com cálculo de índices e limpeza automática.
- `createKeyframeAnimation(selector: string, keyframesJson: string, optionsJson?: string): (cmd: string) => void`: Controlador de animações WAAPI com comandos play, pause, reverse, finish e cancel.
- `createPanZoom(containerSelector: string, optionsJson?: string): () => void`: Canvas infinito com suporte a translação interativa por arrasto e zoom por roda do mouse.
- `createPeerConnection(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void): (action: string, payload?: string) => Promise<string>`: Conexão WebRTC P2P peer-to-peer de áudio, vídeo e canais de dados com negociação SDP e ICE.
- `getDeviceHeading(): f64`: Bússola magnética com leitura de orientação e rumo em graus de 0.0 a 360.0.
- `calculateGeoDistance(lat1: f64, lon1: f64, lat2: f64, lon2: f64): f64`: Distância geodésica precisa em metros entre dois pares de coordenadas via fórmula de Haversine.
- `createFileDropZone(selector: string, onFiles: (manifestJson: string) => void): () => void`: Área de soltar arquivos com manifestos detalhados de nomes, tamanhos e tipos MIME.
- `clipboardWriteBlob(blobData: string, mimeType: string): Promise<boolean>`: Escrita de conteúdo rico (como imagens PNG e dados estruturados) diretamente na área de transferência.
- `takePhoto(videoSelector: string): string`: Captura instantânea de snapshot de câmera a partir de elemento de vídeo para PNG data URL.
- `getAudioInputVolume(streamSelector?: string): f64`: Medidor de volume VU em tempo real da entrada de áudio do microfone de 0.0 a 1.0.
- `isFoldableDevice(): boolean`: Detecção de hardware dobrável e telas duplas via media queries CSS screen-spanning.
- `isHdrSupported(): boolean`: Verificação de capacidade de exibição HDR do monitor ou display.
- `getDisplayRefreshRate(): Promise<i32>`: Amostragem precisa da taxa de atualização do monitor em Hertz (60Hz, 120Hz, 144Hz, 240Hz).
- `resizeImage(dataUrl: string, maxW: i32, maxH: i32, quality?: f64): Promise<string>`: Redimensionamento de imagens no cliente via canvas preservando proporção de aspecto.
- `cropImage(dataUrl: string, x: i32, y: i32, w: i32, h: i32): Promise<string>`: Recorte retangular de imagem no lado do cliente gerando PNG data URL.
- `getVisualViewportHeight(): f64`: Altura exata da viewport visual considerando teclado virtual aberto em navegadores móveis.
- `isVirtualKeyboardOpen(): boolean`: Detecção imediata de exibição de teclado virtual móvel na tela.
- `observeElementSize(selector: string, onResize: (w: f64, h: f64) => void): () => void`: Observador reativo de dimensões do elemento via ResizeObserver com função de descarte.
- `observeElementVisibility(selector: string, onVisibility: (visible: boolean) => void): () => void`: Observador reativo de interseção e visibilidade com a janela via IntersectionObserver.
- `getMemoryUsageInfo(): string`: Métricas do heap de memória JavaScript (usado, total e limite) em formato JSON.
- `showModalDialog(selector: string): void`: Abertura de elemento nativo HTML5 dialog com foco restrito e escurecimento de fundo.
- `closeModalDialog(selector: string): void`: Fechamento de elemento nativo HTML5 dialog.
- `isModalDialogOpen(selector: string): boolean`: Inspeção do estado de abertura de elemento nativo HTML5 dialog.

### 10.18. Virtualização de Listas, Síntese de Voz, Web Workers em Pool e Áudio Espacial

Conjunto de primitivas para experiências web de altíssimo desempenho, acessibilidade e computação concorrente:

- `createVirtualList(containerSelector: string, totalCount: i32, itemHeight: i32, onRangeChange: (start: i32, end: i32) => void): () => void`: Virtualização de alta performance para listas extensas renderizando apenas os nós visíveis na janela de rolagem.
- `createLazyImage(selector: string, placeholderUrl?: string): () => void`: Carregamento postergado de imagens visíveis no viewport com suporte a placeholder desfocado.
- `createSkeleton(selector: string, animationType?: string): () => void`: Injeção de esqueletos de carregamento visual com animação shimmer ou pulse.
- `runWorkerTask(workerScriptUrl: string, payloadJson: string): Promise<string>`: Execução pontual e assíncrona de computação em thread Web Worker isolada com retorno em JSON.
- `createWorkerPool(workerScriptUrl: string, poolSize?: i32): (taskPayload: string) => Promise<string>`: Pool de múltiplos Web Workers com distribuição de tarefas em round-robin e balanceamento de carga.
- `createSpeechRecognizer(lang: string, onResult: (text: string, isFinal: bool) => void): (cmd: string) => void`: Reconhecimento de fala contínuo speech-to-text com comandos de start, stop e abort via Web Speech API.
- `speakText(text: string, lang?: string, pitch?: f64, rate?: f64): void`: Síntese de voz falada text-to-speech com controle fino de tom e velocidade de reprodução.
- `createSpatialAudio(audioSelector: string, x: f64, y: f64, z: f64): (newX: f64, newY: f64, newZ: f64) => void`: Posicionamento tridimensional de áudio espacializado em coordenadas cartesianas virtuais.
- `createBarcodeScanner(videoSelector: string, onDetected: (code: string) => void): () => void`: Leitor automático e contínuo de QR codes e códigos de barras em transmissões de vídeo.
- `extractDominantColor(dataUrl: string): Promise<string>`: Análise de pixels em canvas para extração da cor RGB dominante em formato hexadecimal.
- `createGamepad(gamepadIndex?: i32): () => string`: Leitura contínua dos eixos analógicos e botões de gamepads conectados via Gamepad API.
- `vibrateDevicePattern(patternCsv: string): bool`: Vibração tátil com padrões rítmicos complexos em dispositivos móveis compatíveis.
- `createWheelZoom(selector: string, onZoom: (factor: f64) => void): () => void`: Controle de zoom por roda do mouse com fator multiplicativo suavizado.
- `createBroadcastChannel(channelName: string, onMessage: (msg: string) => void): (msg: string) => void`: Canal de transmissão e recepção de mensagens entre abas e janelas de mesma origem.
- `createSharedWorker(scriptUrl: string, onMessage: (msg: string) => void): (msg: string) => void`: Comunicação com thread SharedWorker única compartilhada entre múltiplas abas do navegador.
- `getBatteryStatus(): Promise<string>`: Informações sobre nível de bateria, status de carregamento e tempo restante em formato JSON.
- `getEffectiveBandwidth(): f64`: Estimativa da largura de banda de downlink da conexão de rede em megabits por segundo (Mbps).
- `getRoundTripTime(): i32`: Latência estimada de ida e volta (RTT) da conexão de rede em milissegundos.
- `createA11yAnnouncer(): (message: string, politeness?: string) => void`: Região aria-live dedicada para anúncios dinâmicos a leitores de tela e tecnologias assistivas.
- `trapFocusWithin(selector: string): () => void`: Confinamento estrito de navegação por foco de teclado dentro de contêineres modais.
- `createClickRipple(selector: string): () => void`: Efeito de ondulação de clique estilo Material Design com animação expansiva.
- `supportsCssSelector(selector: string): bool`: Verificação nativa da compatibilidade do motor CSS do navegador com o seletor informado.
- `getScrollbarWidth(): f64`: Medição precisa da largura da barra de rolagem do sistema operacional em pixels.
- `scrollIntoViewSmooth(selector: string, block?: string): void`: Rolagem suave e animada para posicionamento de elemento no topo, centro ou base da tela.
- `createScrollSpy(headingsSelector: string, onActive: (activeId: string) => void): () => void`: Rastreamento inteligente de cabeçalhos durante a rolagem para sincronização de sumários.

### 10.19. Visualizador de Áudio, EyeDropper, Wake Lock, Debounce/Throttle e IndexedDB Reativo

Conjunto avançado de primitivas para experiências multimídia, controle de fluxo e persistência de dados de alta escala:

- `createVirtualScrollWindow(totalCount: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32): string`: Cálculo funcional e rápido de janelas de rolagem virtual com offsets e limites em JSON.
- `createMediaQueryList(query: string, onChange: (matches: bool) => void): () => void`: Observador reativo de consultas de mídia CSS com descarte automático de eventos.
- `createEyeDropperPicker(): Promise<string>`: Pipeta digital nativa do navegador para captura de cor de qualquer pixel da tela em formato RGB hexadecimal.
- `isEyeDropperAvailable(): bool`: Verificação nativa da disponibilidade da EyeDropper API no ambiente atual.
- `createAudioVisualizer(audioSelector: string, canvasSelector: string, mode?: string): () => void`: Renderizador visual de espectro de áudio e frequências conectado em tempo real a canvas.
- `captureElementScreenshot(selector: string): Promise<string>`: Captura de tela client-side de qualquer subárvore do DOM gerando imagem PNG data URL.
- `keepScreenAwake(enable: bool): Promise<bool>`: Ativação ou liberação da Screen Wake Lock API mantendo a tela do dispositivo ligada durante reprodução ou interação.
- `isScreenWakeLockSupported(): bool`: Detecção de suporte nativo à Screen Wake Lock API.
- `sendBeaconData(url: string, payload: string): bool`: Transmissão de telemetria assíncrona garantida no descarregamento da página via navigator.sendBeacon.
- `createSystemNotification(title: string, body?: string, iconUrl?: string): Promise<bool>`: Notificação desktop integrada ao sistema operacional com resolução de permissões.
- `createWebShareTarget(title: string, text?: string, url?: string): Promise<bool>`: Acionamento da folha nativa de compartilhamento de conteúdo com outros aplicativos.
- `isWebShareSupported(): bool`: Inspeção de disponibilidade da Web Share API nativa.
- `setDocumentCssVariable(name: string, value: string, selector?: string): void`: Atribuição dinâmica de variáveis CSS personalizadas no elemento raiz ou nó específico.
- `createDebounceDispatcher(delayMs: i32, onTrigger: (arg: string) => void): (arg: string) => void`: Limitador de frequência debounce com intervalo configurável para digitação e buscas.
- `createThrottleDispatcher(intervalMs: i32, onTrigger: (arg: string) => void): (arg: string) => void`: Limitador de taxa throttle assegurando execução com cadência máxima estável.
- `createWebSocketClient(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void): (msg: string) => void`: Cliente WebSocket nativo com ciclo de vida reativo e despachador de mensagens.
- `isTouchScreenDevice(): bool`: Detecção de hardware touch físico em dispositivos móveis ou híbridos.
- `createIndexedDbClient(dbName: string, storeName: string): (action: string, key?: string, value?: string) => Promise<string>`: Armazenamento chave-valor assíncrono sobre IndexedDB com ações get, set, delete e clear.
- `createPointerLock(selector: string, onMove: (dx: f64, dy: f64) => void): () => void`: Travamento do ponteiro do mouse para navegação 3D fluida e controle em tela cheia.
- `isPointerLockActive(): bool`: Checagem do estado atual de captura do ponteiro do mouse.
- `createIdleCallback(onIdle: (timeRemaining: f64) => void, timeoutMs?: i32): () => void`: Agendamento de computações secundárias durante períodos ociosos via requestIdleCallback.
- `createNetworkBandwidthSampler(onSample: (mbps: f64) => void): () => void`: Amostragem contínua de largura de banda de rede em megabits por segundo.
- `createUrlSearchParams(queryString: string): (action: string, key?: string, value?: string) => string`: Gerenciador completo de parâmetros de busca de URL com manipulação reativa.
- `createScrollToOffset(selector: string, top: i32, left?: i32, smooth?: bool): void`: Posicionamento imediato ou suave de rolagem em coordenadas de pixel exatas.
- `createHighlightSearch(selector: string, term: string, highlightClass?: string): () => void`: Realce dinâmico de termos pesquisados no texto com função de restauração automática.

### 10.20. Observação Proporcional, Workers em Fila, Fontes Dinâmicas, Orientação e Acessibilidade Fina

Primitivas de nível industrial para observação contínua de renderização, filas de processamento concorrente em background, gerenciamento de fontes, travas de tela e armazenamento atômico:

- `createIntersectionObserverRatio(selector: string, onRatio: (ratio: f64) => void): () => void`: Observação contínua da taxa de interseção do elemento com descarte e notificação da visibilidade normalizada de 0.0 a 1.0.
- `createClipboardListener(onPaste: (text: string) => void): () => void`: Monitoramento global de colagem de texto na área de transferência com retorno de manipulador de limpeza.
- `createFileDropReader(selector: string, onRead: (fileName: string, content: string) => void): () => void`: Manipulação direta de arrastar e soltar arquivos de texto no elemento DOM.
- `createBeforeUnloadPrompt(message: string, isDirty: () => bool): () => void`: Interceptação de fechamento ou recarregamento da janela quando houver dados não salvos.
- `isOnlineConnection(): bool`: Detecção instantânea do status de conexão ativa com a internet.
- `createFontLoader(fontFamily: string, fontUrl: string): Promise<bool>`: Carregamento assíncrono e injeção dinâmica de fontes web no gerenciador de fontes do navegador.
- `isFontAvailable(fontFamily: string): bool`: Verificação imediata se uma família tipográfica está carregada e disponível para renderização.
- `createCookieStore(cookieName: string): (action: string, value?: string, maxAgeSecs?: i32) => string`: Manipulador reativo de cookies com escopo e suporte a get, set, delete e has.
- `createDomMutationWatcher(selector: string, onMutation: (mutatedCount: i32) => void): () => void`: Observador de mutações de filhos e atributos no nó DOM selecionado.
- `getDeviceCpuCores(): i32`: Consulta direta ao número de núcleos lógicos de processamento do hardware.
- `createWorkerTaskQueue(workerUrl: string, concurrency?: i32): (taskPayload: string) => Promise<string>`: Fila de despacho paralelo com controle de concorrência e retorno assíncrono sobre Web Workers.
- `createPageVisibilityTracker(onVisible: () => void, onHidden: () => void): () => void`: Rastreamento inteligente de visibilidade da aba com gatilhos de ativação e suspensão.
- `createScreenOrientationLock(orientation: string): Promise<bool>`: Travamento programmatico da orientação da tela em modo retrato ou paisagem.
- `unlockScreenOrientationLock(): void`: Liberação da trava de orientação de tela retornando à rotação automática do dispositivo.
- `createCssClassToggle(selector: string, className: string, when: bool): void`: Ativação ou desativação declarativa de classe CSS baseada em condição booleana.
- `createHoverCard(targetSelector: string, cardSelector: string, delayMs?: i32): () => void`: Gestão automatizada de hover cards com atraso configurável de abertura e fechamento.
- `createLongPressListener(selector: string, delayMs: i32, onLongPress: () => void): () => void`: Detecta pressionamentos prolongados de mouse ou toque, aceita atraso zero e cancela ao mover, soltar ou cancelar o gesto; listeners e temporizadores são descartados com o owner.
- `createClickAwayListener(targetSelector: string, onClickAway: () => void): () => void`: Notifica quando o usuário clica fora do alvo e respeita o caminho composto de eventos em Shadow DOM aberto.
- `createSessionStorageStore(key: string, initialValue: string): (action: string, val?: string) => string`: Armazenamento isolado de sessão com ações get, set, delete e clear.
- `createLocalStorageStore(key: string, initialValue: string): (action: string, val?: string) => string`: Armazenamento persistente local com ações get, set, delete e clear.
- `createFpsMeter(onFpsUpdate: (fps: i32) => void): () => void`: Medidor de taxa de quadros por segundo em tempo real via requestAnimationFrame.
- `createFocusTrapContainer(containerSelector: string): () => void`: Move o foco para o contêiner, mantém Tab e Shift+Tab entre os elementos focáveis, trata contêineres vazios, restaura o foco anterior e remove o listener no descarte.
- `createSmoothScrollTop(smooth?: bool): void`: Rolagem imediata ou suave até o topo absoluto do documento.
- `createSmoothScrollBottom(smooth?: bool): void`: Rolagem imediata ou suave até a base absoluta do documento.
- `createDynamicFavicon(emojiOrUrl: string): void`: Alteração dinâmica do favicon da aba com ícone de imagem ou emoji renderizado em canvas.

---

## 11. Status de Conclusão e Próximos Passos

1. **APIs e Capacidades Nativas de Navegador Concluídas**:
   Todas as primitivas de ciclo de vida, observadores, geolocalização contínua, websockets, workers, captura de tela e câmera, armazenamento seguro em cache e indexedDB estão 100% integradas, tipadas no compilador e executáveis em tempo de execução.
2. **Hydration e Server-Side Rendering (SSR)**:
   Renderização antecipada de nós HTML em tempo de compilação ou no backend `tyrus:http` com hidratação de reatividade fina no navegador.
3. **Suspense e Transições Assíncronas**:
   Coordenação de carregamento assíncrono com fallback de carregamento automático para recursos remotos e módulos WebAssembly pesados.
4. **Animações e Transições CSS Reativas**:
   Diretivas de entrada e saída automática de elementos com transições CSS fluidas.

## 12. Revisão da implementação

Data da revisão: 2026-11-16. Esta seção revisa a implementação em `crates/tyrus-core/src/web/web.rs`, o runtime JavaScript e o emissor em `src/main/build/web.rs`, a ponte do codegen Web em `crates/tyrus-codegen/src/expressions/web_calls/web_calls.rs` e o projeto de exemplo em `../tyrus-web`.

### Avaliação

`tyrus:web` tem uma superfície ampla e agora inclui owners hierárquicos, reconciliação keyed de listas e descarte de vários recursos do navegador. Permanecem lacunas em renderização de VNodes, contexto assíncrono de owners e testes em navegador real para as APIs dependentes do DOM.

Considere SSR, o diff interno de VNodes e a completude das APIs do navegador como recursos em andamento. `createRoot` e `Suspense` já têm implementação e contratos documentados; `For` preserva e move slots keyed, mas recria o conteúdo de itens alterados e dos renderers que recebem um índice alterado; `Show` e `Switch` descartam o ramo atual e criam o selecionado novamente.

A revisão inicial foi estática; durante a implementação, achados corrigidos foram reclassificados como resolvidos e acompanhados por testes focados. Os itens ainda pendentes abaixo continuam sendo hipóteses derivadas da implementação até receberem os testes de navegador e os exemplos de conformidade previstos no plano.

### Achados por prioridade

#### Resolvido: computações reativas não removiam dependências antigas

`effect` agora remove a computação de todas as dependências anteriores antes de recalcular e descarta o escopo associado quando ela é substituída ou removida. A troca de dependências condicionais, a limpeza dos callbacks, o descarte repetido e a liberação do registro global de signals são cobertos por `reactive_runtime_tests` em `src/main/build/web.rs`.

A solução implementada usa escopos proprietários, dependências explícitas por efeito, descarte idempotente e remoção dos leitores do registro global quando o proprietário termina.

Componentes funcionais recebem owners filhos; `Show` e `Switch` descartam o ramo anterior; `For` mantém slots por `keyBy`; e navegação de rota e remoção de portal agora têm testes de descarte. Callbacks de animação, EventSource, áudio espacial, anúncios acessíveis e operações principais de worker também encerram recursos com seus owners.

#### Resolvido: o helper interno `render()` não é uma API pública de montagem

`render(vnode)` é um detalhe interno do runtime JavaScript e não é exportado pelo módulo `tyrus:web`. A API pública para inserir uma árvore no DOM é `mount`, que cria um owner raiz e retorna um descartador idempotente; `createRoot` cobre escopos reativos que não montam DOM. Assim, o chamador não pode criar acidentalmente uma árvore pública sem disposer via `render()`.

Não é necessário expor o helper interno. `mount` e `createRoot` possuem testes focados de descarte; os itens pendentes de DOM real e APIs restantes continuam na Fase 1.

#### Resolvido: handlers DOM não restauravam o contexto proprietário

Antes desta correção, o renderer chamava os handlers de eventos sem restaurar o owner, o limite de erros ou o contexto de Suspense capturados ao criar o elemento. Consequentemente, um `deviceOrientation`, observer, timer ou outro recurso iniciado por um clique podia ficar sem owner e sobreviver à troca de rota; os listeners gerados por `onClick` e `bind:*` também não eram removidos pelo descarte do owner.

A solução adiciona uma fronteira de execução para eventos renderizados: ela restaura os três contextos durante a chamada síncrona, ignora callbacks cujo owner já foi descartado e registra a remoção do listener no owner. O mesmo teste verifica `bind:value`, a instalação lazy e compartilhada do listener de bússola, a atualização do rumo, a remoção dos recursos no descarte e a inércia de um callback pendente (`src/main/build/web.rs`). `getDeviceHeading()` chamado fora de um owner permanece uma leitura de snapshot sem criar um listener global.

#### Resolvido: getters de viewport criavam listeners duplicados

Cada chamada a `windowSize()` e `windowScroll()` instalava um listener próprio, multiplicando callbacks globais conforme componentes e owners se acumulavam. Agora as assinaturas ativas compartilham um listener por evento, cada getter mantém seu próprio signal, o descarte remove somente os subscribers do owner encerrado e o listener global desaparece após o último descarte. A mesma infraestrutura agora é usada por `onOnlineChange`: callbacks compartilham os listeners `online`/`offline`, executam sob o owner e os contextos capturados, e recursos registrados dentro deles são descartados com o owner. `owner_disposal_releases_public_event_and_observer_subscriptions` cobre assinaturas duplicadas, atualizações de getters em dois owners, callback de rede que registra limpeza, descarte parcial e remoção final (`src/main/build/web.rs`).

#### P1: `onCleanup` não mantém o proprietário atual após um `await`

`onMount` executa o trecho síncrono do callback sob o proprietário capturado e registra nesse proprietário a função de limpeza retornada, mesmo se o callback for assíncrono. Porém, `onCleanup` chamado depois de um `await` não consegue recuperar com segurança o proprietário em um runtime JavaScript sem armazenamento de contexto assíncrono; mantenha essa chamada antes do primeiro `await` ou retorne a limpeza pelo callback. `createRoot` retorna o descartador do proprietário e `effect` registra sua própria limpeza no proprietário atual (`src/main/build/web.rs`).

Solução: forneça contexto de proprietário assíncrono suportado pelo runtime Tyrus ou uma API que receba explicitamente o proprietário; enquanto isso não existir, callbacks assíncronos devem retornar suas funções de limpeza e chamar `onCleanup` antes do primeiro `await`.

Timers e callbacks registrados sincronamente em `onMount` agora pertencem ao proprietário capturado e são descartados quando ele termina. A navegação por rota já descarta o componente anterior, validada por `route_changes_dispose_previous_component_owners`; `DynamicPage.tyr` ainda precisa ser revista para confirmar que seus effects e resources são criados sob o owner correto.

#### Resolvido: armazenar funções diretamente em signals

`setSignalValue(setter, value)` grava diretamente o valor sem interpretá-lo como função atualizadora. `DynamicPage.tyr` já usa esse helper para escolher componentes, a documentação em três idiomas cobre o contrato e `reactive_runtime_tests` verifica que a função selecionada fica armazenada no signal.

O helper explícito `setSignalValue` implementa essa distinção sem mudar a forma de atualização funcional do setter.

#### P1: `computed` é imediato (eager), não sob demanda (lazy), e não tem contrato de descarte

`computed` cria imediatamente um efeito que avalia o callback e grava o resultado em um signal (`src/main/build/web.rs:94-100`). Por isso, ele recalcula de forma imediata (eager) quando as dependências mudam, ao contrário do comportamento sob demanda (lazy) com cache afirmado em `../tyrus-web/src/pages/ComputedPage.tyr` e descrito antes neste documento. Também herda o vazamento de efeitos e não pode parar de recalcular quando seu proprietário é removido.

Solução: implemente invalidação sob demanda (lazy) com leituras em cache e descarte pelo escopo proprietário, ou especifique e nomeie explicitamente o comportamento imediato (eager). Mantenha a documentação pública e os textos do exemplo alinhados com a decisão.

#### P1: `For` ainda não aplica diff interno geral aos VNodes de itens keyed

`For` aceita `keyBy`, preserva e move slots DOM de itens retidos e descarta owners quando os itens são removidos. Quando a raiz keyed é o mesmo componente de função e a lista de filhos não muda, a atualização substitui suas props (inclusive `index`) e mantém owner, signals locais, nós DOM e handlers. O teste cobre reordenação, atualização dos dados e callback, estado local, descarte e fallback. Outras raízes, componentes diferentes e componentes com filhos alterados ainda são descartados e montados novamente; `Show`, `Switch` e `Dynamic` também recriam o ramo selecionado.

Próxima solução: generalize o diff para árvores VNode de elementos e componentes, conciliando propriedades, texto e filhos sem perder foco, seleção ou estado local; trate mudanças de tipo e listas de filhos explicitamente e cubra cada transição com testes.

A página `ListPage` usa IDs de item e `keyBy="id"` (`../tyrus-web/src/pages/ListPage.tyr`), demonstrando que as checkboxes continuam associadas ao estado local do item após inverter a ordem e que o índice visível acompanha a nova posição.

#### P1: `startTransition` não agenda nem adia trabalho

`startTransition` executa a tarefa imediatamente e mantém um contador global de pendências até o valor ou thenable retornado se resolver. `transition()` oferece o mesmo contrato com contador local. Ambos retornam `Promise<void>` e propagam a rejeição; o contador continua ativo até todas as tarefas concorrentes concluírem. A API não interrompe nem agenda trabalho: callbacks síncronos executam na pilha atual e sua pendência pode ser curta demais para aparecer.

Solução: implemente um agendador com prioridades, suspensão, cancelamento e duração de pendência definidos, ou renomeie/documente isso como indicador de tarefas assíncronas em andamento. Não descreva o recurso como não bloqueante até que um teste mostre que o navegador consegue renderizar e responder a entradas durante o trabalho.

#### P1: `Suspense` e `resource` ainda precisam de contratos completos de estado e ciclo de vida

Resolvido nesta fatia: `resource` agora dá precedência à solicitação mais recente, aborta a requisição anterior em `refetch`, aborta a requisição ativa ao descartar o escopo e permite que `Suspense` acompanhe a carga inicial e chamadas explícitas a `refetch`; a conclusão ou rejeição é registrada sem criar uma rejeição secundária não tratada (`src/main/build/web.rs`, teste `resource_ignores_stale_results_and_results_after_owner_disposal`). O componente que cria o recurso precisa estar dentro do limite para que o contexto de `Suspense` seja capturado.

Resolvido nesta fatia: `resource` expõe `status` reativo com os estados `pending`, `success` e `error`, preserva os últimos dados durante `refetch` e após uma rejeição, e possui teste focado cobrindo todas as transições. Uma Promise cumprida com `Result::Err` continua sendo status `success`; a aplicação deve inspecionar o `Result`. `Suspense` acompanha recursos, Promises retornadas por handlers descendentes, effects e `onMount`, inclusive após a renderização inicial, e descarta o owner do fallback quando o conteúdo reaparece.

Solução: alinhe os tipos declarados de `Resource` aos estados expostos pelo runtime, documente que trabalho assíncrono destacado precisa retornar sua Promise ao handler ou ser encapsulado em `resource()`, e mantenha o owner do conteúdo ativo enquanto o fallback está visível para preservar os recursos. O cancelamento físico usa o valor opaco passado ao fetcher, que pode ser repassado aos helpers HTTP; ambientes sem `AbortController` ainda ignoram resultados obsoletos, mas não conseguem cancelar a operação subjacente.

Testes pendentes: contrato tipado de `Resource`, boundaries aninhados, resolução e rejeição de Promises retornadas por effects, desmontagem durante uma requisição e integração em navegador real. O teste `suspense_tracks_late_promises_and_disposes_fallback_and_content_owners` cobre Promises tardias de event handlers e `onMount`, contagem concorrente e descarte dos owners.

#### P2: Falhas destacadas e boundaries aninhados ainda exigem cobertura explícita

O boundary captura falhas síncronas durante renderização, effects e manipuladores de eventos, promises rejeitadas retornadas por manipuladores e promises rejeitadas por fetchers de `resource()` criados na subárvore filha. O fallback substitui o conteúdo e seu callback de reset limpa o erro e reconstrói a subárvore. Valores `Err`, como falhas HTTP retornadas por `tyrus:web`, não são exceções e continuam sendo tratados explicitamente com `onfail` ou `match`. Trabalho assíncrono destacado, que não retorna uma Promise ao manipulador, e callbacks posteriores sem vínculo com o escopo não são observados.

Pendente: testes de boundaries aninhados e a integração de falhas que não sejam promises retornadas ainda precisam de cobertura. Mantenha explícito que trabalho assíncrono destacado exige tratamento pelo próprio código e que resultados `Err` não acionam o boundary.

#### P1: `rawHtml` é um ponto de injeção de HTML sem escape

`rawHtml` guarda uma string que `render` atribui diretamente a `innerHTML`, e `renderToString` a emite sem escape (`src/main/build/web.rs:5610-5615,5667-5671,5464-5466`). Isso pode executar marcação ou atributos de evento controlados por um atacante quando a entrada contém conteúdo não confiável.

Solução: torne explícita a fronteira insegura no nome e na documentação da API, ou aceite somente um tipo marcado como HTML sanitizado produzido por um sanitizador. Nunca trate silenciosamente qualquer `string` como HTML confiável. Adicione testes de segurança para elementos `script`, atributos de evento, payloads SVG e payloads em URLs.

#### P1: SSR é apenas um renderizador de strings, não é hidratação

`renderToString` serializa uma árvore de VNodes, mas o runtime revisado não tem integração com requisições do servidor, marcadores de hidratação ou um caminho de hidratação no cliente (`src/main/build/web.rs:5445-5586`). Portanto, não fornece o fluxo de renderização no servidor e hidratação descrito na seção 3.7 e na seção de próximos passos deste documento.

Solução: chame esta API de serialização estática de HTML até existir um renderizador de servidor e um protocolo de hidratação. Se SSR for um objetivo, defina IDs determinísticos, regras de serialização, comportamento de streaming/erros e como o cliente adota o DOM existente sem substituí-lo; teste a paridade entre servidor e cliente.

#### P2: O roteador e os controles de fluxo não têm escopo de rota nem contrato robusto de correspondência

O roteador agora compartilha os listeners `popstate` e `hashchange` entre owners ativos e os remove quando o último owner é descartado. Caminhos de rota removem query/hash e normalizam barras repetidas/finais; segmentos dinâmicos com escapes malformados tornam-se não correspondentes em vez de lançar. A troca de rotas continua descartando o owner do componente anterior, coberto por teste focado.

Pendente: validar rotas aninhadas e wildcard, caminhos base e navegação voltar/avançar em um navegador real; os testes do runtime cobrem descarte de listeners, descarte do owner de rota, normalização, query/hash e escape malformado.

#### P2: `createContext` e `createStore` oferecem muito menos do que seus nomes sugerem

`createContext` retorna um getter e setter em torno de uma única closure; seu conjunto `listeners` nunca é preenchido, portanto as atualizações não são reativas e não existe uma árvore de providers/consumers (`src/main/build/web.rs:1045-1054`). `createStore` faz uma cópia e uma junção superficiais do objeto raiz; não é um proxy profundo e mutações aninhadas não são rastreadas (`src/main/build/web.rs:1056-1069`).

Solução: implemente providers/consumers de contexto associados aos escopos proprietários e rastreamento do store por caminho, ou renomeie esses helpers para explicitar sua semântica simples. Remova as afirmações sobre injeção de contexto ou stores profundamente reativos até que funcionem.

#### P2: O escopo de CSS colide com nomes de arquivo iguais e usa um parser parcial

Os estilos dos componentes são indexados pelo nome-base do arquivo, não pelo caminho do módulo; assim, dois componentes chamados `Header` sobrescrevem o CSS um do outro e recebem o mesmo escopo `data-tyr` (`src/main/build/web.rs:7701-7712,6775-6783`). O escopador separa listas de seletores em toda vírgula e trata somente alguns at-rules, o que pode corromper seletores com pseudo-classes funcionais e lidar incorretamente com outros recursos válidos de CSS (`src/main/build/web.rs:7718-7840`).

Solução: derive um ID de escopo estável a partir do caminho normalizado do módulo do componente e use um parser CSS ou uma gramática deliberadamente limitada que informe sintaxes não suportadas em vez de reescrevê-las incorretamente. Adicione testes para nomes-base repetidos, seletores com vírgulas dentro de `:is()`/`:not()`, at-rules aninhados, comentários, keyframes, seletores globais e source maps ou diagnósticos.

#### P2: A API do módulo nativo, o mapeamento de targets e o runtime JavaScript são mantidos em inventários separados

`web.rs` declara 381 constantes de target do runtime e milhares de linhas de tabelas de tipos/exportações, enquanto o runtime gerado exporta separadamente centenas de nomes `__tyrus_web_*` (`crates/tyrus-core/src/web/web.rs`, `src/main/build/web.rs:6267-6411`). Um nome ausente ou divergente pode passar pela checagem de tipos e só falhar no bundle gerado. A árvore visível de testes não contém uma suíte dedicada ao runtime no navegador que valide cada exportação e sua implementação.

Solução: defina um manifesto de API legível por máquina com nomes, assinaturas, targets do runtime, requisitos de capacidade e estabilidade; gere ou valide a tabela de tipos e o mapa de exports do runtime a partir dele. Adicione um teste de conformidade que resolva cada exportação pública, verifique seu target JavaScript e exercite valores representativos em um navegador com DOM real.

#### P2: As APIs do navegador precisam de semântica explícita para capacidades, permissões e falhas

O catálogo inclui câmera, geolocalização, área de transferência, notificações, wake locks, sensores de dispositivos, workers, armazenamento e outros recursos do navegador. Essas APIs variam conforme navegador, contexto seguro, gesto do usuário, permissão e dispositivo, mas as assinaturas frequentemente expõem apenas um valor ou `Promise<T>` (`crates/tyrus-core/src/web/web.rs:3549-9131`).

Solução: documente os requisitos de capacidade e segurança de cada API, retorne valores estruturados `Result` para falhas recuperáveis do navegador, diferencie recurso não suportado, permissão negada e erro transitório, e torne explícitos os handles de limpeza/cancelamento de operações duradouras. Mantenha uma matriz de suporte e teste nos mecanismos de navegador compatíveis.

#### P2: Arquivos centrais da implementação ultrapassam o limite de 3.000 linhas do repositório

`crates/tyrus-core/src/web/web.rs` tem 9.131 linhas e `src/main/build/web.rs` tem 7.861 linhas. Ambos excedem o limite do repositório para arquivos Rust, o que dificulta a revisão da API, o raciocínio sobre propriedade e ciclo de vida, os testes e as mudanças futuras.

Solução: divida as definições de tipos/exports em módulos coesos, como reatividade central, DOM, roteamento, serviços do navegador e helpers avançados; divida o runtime JS e o emissor em módulos testáveis de forma independente. Mantenha inventários gerados como artefatos gerados, sem adicionar mais tabelas manuais.

### Revisão do projeto de exemplo

O exemplo é uma vitrine interativa útil, mas apresenta demonstrações como se comprovassem garantias do runtime. Separe páginas de demonstração de testes de conformidade, remova afirmações incompatíveis com o comportamento atual e adicione alguns casos mínimos de regressão para cada contrato suportado.

`../tyrus-web/src/pages/ComputedPage.tyr` anteriormente descrevia valores computed como lazy, embora o runtime os avaliasse imediatamente. O contrato agora é explicitamente eager, está coberto por um teste de regressão e foi alinhado no exemplo e na documentação nos três idiomas.

`../tyrus-web/src/pages/ListPage.tyr` afirma que a renderização de listas é granular e que as transições não bloqueiam, mas as atualizações reconstroem a lista inteira e as transições executam de forma síncrona. Corrija essas descrições até existirem atualizações por chave e um agendador.

`../tyrus-web/src/pages/DynamicPage.tyr` já usa `setSignalValue` para armazenar funções de componente sem executar essas funções como atualizadores. A seção de `createRoot`, porém, ainda descarta uma raiz vazia, enquanto o efeito exibido está fora dela. Mova o efeito para o proprietário da raiz e teste que o descarte interrompa novas execuções.

`../tyrus-web/src/pages/LifecyclePage.tyr` registra o intervalo e sua limpeza enquanto o proprietário capturado por `onMount` está ativo; o timer agora também recebe descarte automático desse proprietário. O roteador agora descarta os listeners do navegador junto do owner e as trocas de rota descartam o owner do componente anterior; `route_changes_dispose_previous_component_owners` verifica a limpeza.

`../tyrus-web/src/pages/WasmPage.tyr` usa `ErrorBoundary` em torno de uma chamada assíncrona a `loadWasm` feita por um efeito e por um manipulador de eventos. Essas falhas assíncronas não estão cobertas pela captura síncrona atual do boundary; use um `Result` explícito ou um signal de erro até que exista propagação de falhas assíncronas ao boundary.

`../tyrus-web/src/pages/DevicePage.tyr` e `../tyrus-web/src/pages/DomPage.tyr` combinam muitas APIs em demonstrações grandes. Elas devem mostrar os caminhos de recurso não suportado/permissão negada, e operações que registram listeners ou adquirem recursos devem demonstrar a limpeza quando a página for desmontada.

`../tyrus-web/src/components/Counter.tyr` inclui `setCount(count++)`, uma forma pouco clara que esconde o contrato pretendido do setter. Prefira uma única forma canônica de atualização nos exemplos introdutórios e mostre atualizações por função em um exemplo específico que comprove sua semântica.

`../tyrus-web/index.html` aponta para arquivos gerados em `target/web`, enquanto o projeto também contém arquivos `dist` versionados. Documente qual comando gera cada saída, qual diretório o servidor de desenvolvimento serve e se os arquivos em `dist` devem ser versionados; caso contrário, arquivos gerados desatualizados podem dar a impressão de que um build quebrado está funcionando.

### Ordem de implementação recomendada

1. Defina os contratos do runtime para valores de signal versus funções de atualização, rastreamento de dependências, propriedade, descarte e montagem de componentes.
2. Implemente limpeza de efeitos e propriedade das raízes; depois faça `mount`, renderização condicional, listas, rotas, portais, temporizadores e observadores descartarem seus recursos.
3. Adicione testes em navegador para reatividade e ciclo de vida antes de implementar ou anunciar agendamento avançado, `Suspense`, error boundaries ou hidratação.
4. Corrija as assinaturas e a documentação de `tyrus:web` para refletir o comportamento implementado; adicione APIs `Result` estruturadas para falhas recuperáveis do navegador e fronteiras explícitas de segurança para HTML bruto.
5. Crie um inventário de conformidade de APIs e uma matriz de suporte; depois divida os arquivos de implementação grandes por subsistema.
6. Atualize os textos do exemplo e adicione exemplos focados que correspondam individualmente aos contratos testados.

### Conclusão da revisão

A implementação já alinha atribuições de signals, dependências dinâmicas de effects, propriedade de escopos e limpeza de callbacks. `mount` agora devolve um descartador idempotente que libera o escopo raiz e os nós do DOM, timers ativos são cancelados junto de seus proprietários, e testes focados cobrem desmontagem, remontagem, falha de renderização e descarte de timers. O exemplo também recebeu correções de layout responsivo e tipagem inferida. Ainda faltam ambiente de testes com DOM real, cobertura de navegação em navegador para rotas aninhadas e caminhos base, e os contratos completos de listas, `Suspense` e carregamento de rotas em chunks.

## 13. Plano de implementação

Este plano organiza as correções necessárias e as funcionalidades que podem diferenciar o `tyrus:web`. Todos os itens começam desmarcados; marque cada item somente depois que a implementação estiver concluída e a verificação indicada passar. As fases posteriores dependem dos contratos e da infraestrutura estabelecidos nas fases anteriores.

Os itens `[x]` abaixo representam trabalho implementado e verificado. Nesta continuação, o exemplo de `Suspense` foi corrigido para criar o `resource` dentro do limite, e o comportamento de solicitações mais recentes, descarte lógico e `refetch` acompanhado continua marcado como concluído. O teste confirmou que o layout ABI de `BatteryInfo` de `tyrus:os` permanece intacto; a identidade de tipos homônimos quando ambos precisarem coexistir no codegen ainda está pendente.

### Fase 0: Definir contratos e criar a base de validação

- [x] Definir a semântica do setter de signal para distinguir atribuição de um valor funcional de atualização funcional, e documentar a API escolhida.
- [ ] Definir como componentes, effects, computeds, recursos assíncronos, listeners e operações do navegador pertencem a escopos de vida.
- [ ] Escolher e configurar um ambiente de testes em navegador com DOM real para testar o pacote produzido por `tyrus build`.
- [ ] Criar testes mínimos de conformidade para signal, effect, computed, montagem, desmontagem e navegação de rotas.
- [ ] Definir as promessas públicas de `For`, `Show`, `Switch`, `Suspense`, `ErrorBoundary` e `transition` para que implementação, tipos e documentação descrevam o mesmo comportamento.
- [x] Definir e implementar os contratos de `Link` e `NavLink`: preservar cliques modificados, downloads, destinos externos e fragmentos do navegador; respeitar `preventDefault`, encaminhar atributos nativos, aplicar `noopener` a destinos `_blank` e refletir a rota ativa em `aria-current`, com tipagem, testes e documentação sincronizadas.
- [x] Preservar o layout ABI de `BatteryInfo` de `tyrus:os` na tabela global do codegen sem remover os campos web dos metadados de exportação, com regressão coberta por `a_native_interface_keeps_the_field_order_the_runtime_agrees_on`.
- [ ] Dar identidades não ambíguas a interfaces homônimas quando os dois tipos precisarem coexistir na mesma unidade nativa de codegen.

### Fase 1: Propriedade reativa e descarte determinístico

- [x] Remover assinaturas antigas de cada effect antes de recalculá-lo e coletar novamente as dependências realmente lidas.
- [x] Implementar escopos proprietários hierárquicos e descartadores idempotentes para efeitos, valores computed e callbacks de limpeza.
- [x] Criar um owner filho por componente funcional renderizado e descartar o owner e seus effects aninhados quando `Show` substitui o ramo; validar callbacks de limpeza e ausência de novas execuções após a remoção.
- [x] Fazer cada componente renderizado ter um escopo de vida; descartar seus filhos e recursos quando a árvore, o ramo ou a rota forem removidos, com testes focados de `Show`, `Switch`, `For`, rotas e portais.
- [x] Vincular os listeners compartilhados de `popstate` e `hashchange` aos owners ativos do `Router`, removê-los após o descarte do último owner, normalizar caminhos ignorando query/hash e tratar segmentos dinâmicos malformados como não correspondentes; cobrir esses comportamentos e a limpeza da rota anterior com testes focados.
- [x] Fazer `mount` retornar uma função de descarte idempotente, limpar a árvore montada e descartar a montagem anterior antes de substituí-la; validar falhas de renderização e remontagem com teste focado.
- [x] Executar o trecho síncrono de `onMount` sob o proprietário capturado e registrar nele a função de limpeza retornada por callbacks síncronos ou assíncronos.
- [x] Cancelar automaticamente timers registrados enquanto um escopo está ativo, remover timers cancelados manualmente da lista de limpeza e liberar a propriedade de timeouts executados; validar descarte repetido e cancelamento explícito com teste focado.
- [x] Registrar no proprietário ativo os disposers de `broadcastSubscribe`, observers, listeners de ciclo de vida e listeners de DOM; permitir descarte manual antecipado e repetido, validado por teste focado.
- [x] Restaurar owner, limite de erros e Suspense nos handlers DOM renderizados; vincular listeners de eventos e `bind:*` ao descarte do owner e ignorar callbacks atrasados após descarte, com teste focado.
- [x] Associar `createWebSocket`, `createWorker` e `createWorkerPool` ao proprietário ativo; encerrar conexões e workers, incluindo os ocupados, tornar inativo o sender de worker e rejeitar tarefas do pool no descarte ou quando nenhum worker puder ser criado, com teste focado.
- [x] Vincular callbacks pendentes de `requestAnimationFrame` e `requestIdleCallback`, conexões `createEventSource`, animações `animateElement`, contextos `createSpatialAudio` e anúncios acessíveis ao owner; encerrar recursos ao descartar e liberar registros quando callbacks terminarem, com teste focado.
- [ ] Auditar as APIs restantes de eventos, workers e sockets e associar seus recursos ao proprietário ativo; portais e os demais recursos verificados nesta fase já têm descarte coberto.
- [x] Fazer `createLongPressListener` aceitar atraso zero, cancelar o temporizador em movimento e cancelamentos de toque/ponteiro, e remover listeners no descarte do owner; validar com teste focado do runtime.
- [x] Fazer `createClickAwayListener` respeitar caminhos de evento compostos em Shadow DOM e resolver o alvo uma vez; validar cliques internos, externos e descarte.
- [x] Fazer `createFocusTrapContainer` focar inicialmente um descendente, manter Tab/Shift+Tab dentro do contêiner, tratar a ausência de descendentes focáveis e restaurar foco e atributos temporários no descarte; validar com teste focado do runtime.
- [x] Fazer `windowSize` e `windowScroll` assinar eventos somente dentro de owners ativos, compartilhar um listener de `resize` e um de `scroll` entre todos os getters, preservar atualizações reativas por owner e remover cada listener após o último descarte; testar assinaturas duplicadas, atualização concorrente e descarte parcial/final, e documentar a semântica nos três locales.
- [x] Compartilhar os listeners `online` e `offline` entre subscriptions de `onOnlineChange`, restaurar o owner e os contextos capturados nos callbacks, preservar o disposer manual fora de owners e verificar que `onCleanup` registrado dentro do callback roda no descarte; cobrir múltiplos owners e documentar nos três locales.
- [x] Remover `__tyrus_signal_registry` se não houver uso definido, ou limitar sua retenção e documentar sua finalidade.
- [x] Cobrir com testes a troca de dependências condicionais, descarte de itens `For`, desmontagem de rota e portal, descarte repetido e ausência de novas execuções em um ramo removido.
- [ ] Cobrir testes de navegador real para ciclo de vida e APIs dependentes do DOM.

### Fase 2: Semântica reativa consistente e controle de fluxo

- [x] Definir `computed` como eager, com avaliação inicial e atualizações síncronas, e cobrir esse contrato com teste de regressão e documentação nos três idiomas.
- [x] Implementar reconciliação keyed em `For` com `keyBy` de propriedade própria, preservação e movimentação de slots, validação de chaves únicas, descarte de owners removidos/alterados e fallback vazio, com teste focado.
- [x] Fazer `Resource.mutate(value)` cancelar a requisição em andamento quando possível, gravar o valor como sucesso, limpar o erro, encerrar o estado pendente e ignorar a resposta antiga; tornar chamadas após descarte inertes e cobrir concorrência, refetch posterior e descarte com teste focado.
- [ ] Implementar diff interno de VNodes para preservar estado local, foco, seleção e manipuladores dos componentes keyed quando os dados ou a ordem mudarem.
- [x] Preservar owner, signals locais, nós DOM e handlers para linhas keyed cuja raiz é o mesmo componente de função e cujos filhos não mudam; atualizar props reativamente, incluindo `index`, com regressão de reordenação e descarte.
- [x] Definir e testar o contrato de descarte e recriação dos ramos ativos de `Show` e `Switch`; garantir limpeza correta dos owners em cada troca.
- [x] Modelar `Resource<T>` no type checker e no borrow checker como accessor copiável e chamável, expor `loading`, `error`, `status`, `refetch` e `mutate`, preservar os últimos dados durante `refetch` e após rejeição, documentar os estados nos três locales e validar o contrato com teste semântico e build do exemplo.
- [x] Migrar toda a família HTTP (`fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson` e `fetchText`) para `Promise<Result<T, WebError>>`, mapear falhas de rede, HTTP, cancelamento, serialização e leitura do corpo para códigos estáveis, baixar `Result` no `onfail` do alvo web e cobrir o armazenamento async de arrays não `Copy` com testes focados.
- [x] Fazer com que somente a solicitação mais recente de `resource` possa atualizar dados e erros, abortar a anterior em `refetch` e abortar a ativa no descarte do owner quando há `AbortController`.
- [x] Manter o exemplo de `<Suspense>` em `web.md` consistente com o contrato: criar o `resource` num componente filho renderizado dentro do limite e documentar o acompanhamento de `refetch` e o descarte lógico.
- [x] Permitir o aborto efetivo de requisições de `resource` ao iniciar uma nova busca ou descartar o escopo proprietário, passando valor opaco ao fetcher e aos helpers `fetchJson`/`postJson`, com teste focado e documentação nos três idiomas.
- [x] Fazer `Suspense` acompanhar a criação inicial de recursos e suas chamadas posteriores de `refetch`, consumindo rejeições sem criar rejeições não tratadas; documentar que o componente que cria o recurso deve ser filho do limite.
- [x] Fazer `Suspense` acompanhar Promises retornadas por handlers descendentes, effects e `onMount` iniciadas após a renderização inicial, manter o owner do conteúdo vivo enquanto o fallback está visível, descartar o owner do fallback ao restaurar o conteúdo e descartar ambos ao desmontar o limite; cobrir operações concorrentes e ciclo de vida com teste focado.
- [x] Definir e testar os limites de captura e reset de `ErrorBoundary` para renderização, effects, manipuladores síncronos, promises retornadas por manipuladores e rejeições de fetchers de recursos; documentar que trabalho destacado e valores `Err` exigem tratamento explícito.
- [x] Definir `transition` e `startTransition` para aceitar callbacks com resultado síncrono ou Promise e retornar `Promise<void>`; alinhar os tipos especiais do codegen, retornar um placeholder LLVM com o tipo correto no alvo web e cobrir o IR, a concorrência e rejeições com testes focados.
- [x] Expor `sanitizeHtml` com cópia por allowlist de elementos e atributos, remoção de elementos executáveis, handlers, estilos inline e URLs inseguras; documentar o uso com `rawHtml`, integrar ao exemplo e cobrir os filtros de HTML com teste focado.
- [x] Tornar `createForm` seguro contra chaves de protótipo, completar ações para envio, tocar todos os campos e limpar erros, preservar nomes repetidos e metadados de arquivos em `getFormData`, corrigir limites numéricos de validadores e cobrir os contratos com testes focados e documentação nos três locales.
- [x] Implementar `<VirtualFor>` com janela de altura fixa, identidade keyed obrigatória, overscan, espaçadores de scroll, índice original, descarte de listeners e cobertura de scroll em 10.000 itens; documentar props e limitações nos três locales.
- [x] Endurecer `calculateVirtualWindow` contra scroll além do conteúdo, valores negativos, fracionários e aritmética acima de i32; validar coleções vazias e limites de pixel com testes de runtime e documentar a saturação.
- [x] Tornar o contêiner de `<VirtualFor>` navegável por teclado com setas, Page Up/Down e Home/End; limitar o manejo ao próprio contêiner e remover scroll/keydown listeners no descarte, com testes de DOM e documentação nos três locales.
- [x] Integrar `.env` ao bundle web com substituição em build-time somente para variáveis declaradas `TYRUS_PUBLIC_*`, precedência do ambiente do build respeitando `security.envSealed`, validação de tipo/decorators, rejeição de acessos privados e teste no projeto `../tyrus-web`; documentar que todo valor público fica visível no bundle.

### Fase 3: Carregamento de rotas sob demanda e divisão em chunks

- [x] Preservar no `Program` os módulos Tyrus visitados, caminhos relativos ao projeto, arestas de imports estáticos, classificação de imports só de tipo, intervalos contíguos dos itens de cada módulo no programa achatado e mapeamentos determinísticos de exports para símbolos renomeados; cobrir resolução, segmentação, exports e classificação com teste focado.
- [x] Gerar `module-graph.json` determinístico em `target/web/`, no diretório de artefatos do build e em `dist/`, com o entry, imports resolvidos, faixas de itens e exports de cada módulo; cobrir conteúdo, ordenação estável e ausência de caminhos absolutos.
- [ ] Manter um grafo de módulos web com informação de quais imports são estáticos e quais são pontos de carregamento sob demanda, sem perder a análise semântica compartilhada do compilador.
- [ ] Definir uma API de rota sob demanda com tipos para carregamento, valor exportado, estado pendente, falha e nova tentativa; não tratar a API como disponível até que o compilador e o build a suportem.
- [ ] Preservar componentes importados por rota como fronteiras de chunk em vez de achatar todo o programa em `target/web/app.js`.
- [ ] Emitir chunks JavaScript com nomes versionados e um manifesto que associe rotas e módulos aos arquivos produzidos.
- [ ] Dividir ou compartilhar o runtime e dependências comuns para que uma rota carregada sob demanda não baixe uma cópia duplicada do runtime.
- [ ] Emitir CSS por chunk ou por módulo e carregar estilos sob demanda junto da rota correspondente, evitando incluir todo o CSS de páginas na carga inicial.
- [ ] Exibir fallback durante o download e erro recuperável com ação de nova tentativa se um chunk falhar ou estiver indisponível.
- [ ] Adicionar pré-carregamento opcional de rota ao passar o cursor, focar um link ou detectar intenção de navegação, sem baixar rotas que o usuário não visitar quando essa opção estiver desativada.
- [ ] Fazer o servidor de desenvolvimento servir, atualizar e invalidar chunks corretamente durante mudanças de código.
- [ ] Respeitar caminhos-base, subdiretórios de publicação, cache e atualização de versões do manifesto e dos chunks.
- [ ] Testar que a carga inicial não inclui chunks de rotas não visitadas, que navegar carrega cada chunk uma vez e que falhas, cache e nova tentativa funcionam.
- [ ] Atualizar o projeto `../tyrus-web` com páginas de exemplo com carregamento sob demanda e uma forma verificável de observar quais chunks foram carregados.

### Fase 4: Inspetor reativo no navegador para desenvolvimento

- [ ] Expor o inspetor somente em builds de desenvolvimento iniciados por `tyrus dev`; remover seu código e suas conexões de builds de produção.
- [ ] Implementar o painel como painel flutuante isolado, preferencialmente em Shadow DOM, com atalho para abrir/fechar sem alterar o layout da aplicação.
- [ ] Mostrar signals, valores computed e efeitos ativos com seus valores formatados, estado e escopo proprietário.
- [ ] Visualizar o grafo de dependências e indicar quais leituras fizeram um efeito ou valor computed ser reexecutado.
- [ ] Registrar uma linha do tempo de atualizações com origem, valor anterior, valor novo, duração e localização no código-fonte quando disponível.
- [ ] Permitir inspecionar o ciclo de vida de componentes e escopos, incluindo criação, descarte e recursos que ainda estão ativos.
- [ ] Sinalizar leituras dinâmicas, loops reativos, valores computed recalculados sem mudança observável e efeitos que continuam ativos após a remoção do componente.
- [ ] Adicionar filtros por componente, rota e tipo de nó, além de busca por nome e localização no código.
- [ ] Transportar eventos de depuração com baixo custo e limites de retenção; não armazenar ou transmitir valores sensíveis por padrão.
- [ ] Oferecer um modo sem painel flutuante, por exemplo uma página/painel separado do servidor de desenvolvimento, para depurar aplicações que usem a tela inteira.
- [ ] Testar que o inspetor encontre e explique uma cadeia de atualização conhecida e que não altere a ordem nem a semântica da aplicação observada.

### Fase 5: Documentar e demonstrar os contratos implementados

- [ ] Atualizar `web.md` e os exemplos para remover promessas que ainda não tenham cobertura de teste.
- [ ] Adicionar ao `../tyrus-web` uma página pequena de depuração que mostre o inspetor, uma computação derivada, uma lista por chave e uma rota carregada sob demanda.
- [ ] Mostrar visualmente o estado pendente, erro de carregamento e nova tentativa de uma rota carregada sob demanda sem depender de uma falha externa instável.
- [ ] Documentar o formato de publicação dos chunks, configuração de caminho-base, cache e comportamento offline.
- [ ] Publicar uma matriz de suporte para APIs de navegador e navegadores testados, incluindo permissões, contexto seguro e gestos de usuário exigidos.
- [ ] Marcar o catálogo de APIs como concluído somente quando cada exportação pública tiver assinatura, implementação e teste de conformidade correspondentes.

