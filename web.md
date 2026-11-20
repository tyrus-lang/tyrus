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

Cria um escopo de computação reativa desacoplado do ciclo de vida de componentes pais. O callback recebe um descarte e um registrador de limpeza ligado ao owner, que continua seguro após `await` e executa imediatamente uma limpeza registrada depois do descarte:

```tyrus
import { createRoot, effect, signal } from "tyrus:web";

type CleanupRegistrar = (cleanup: () => void) => void;

const initializeRoot = (disposeRoot: () => void, registerCleanup: CleanupRegistrar): (() => void) => {
    let [count, setCount] = signal<i32>(0);
    effect((): void => {
        print("Valor isolado: " + String(count()));
    });
    registerCleanup((): void => print("Recurso liberado"));
    return disposeRoot;
};
const dispose = createRoot(initializeRoot);

// Mais tarde, quando não for mais necessário:
dispose();
```

---

## 3. Componentes Declarativos de Controle de Fluxo

Em vez de usar ternários aninhados ou `Array.prototype.map` verbosos no JSX, o `tyrus:web` fornece componentes declarativos otimizados para reatividade fina:

### 3.1. `<Show>`

Renderização condicional declarativa sem desmontar nem recriar nós desnecessariamente:

```tyrus
import { Show, signal } from "tyrus:web";

let [isLoggedIn, setIsLoggedIn] = signal<boolean>(false);

export const AuthStatus = () => {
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
import { Match, Switch, signal } from "tyrus:web";

let [tab, setTab] = signal<string>("overview");

export const TabPanel = () => {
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
import { ErrorBoundary } from "tyrus:web";

export const SafeView = () => {
    return (
        <ErrorBoundary
            fallback={(err: unknown, reset: () => void) => (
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

No navegador, `startTransition` define `isPending` imediatamente e adia o callback até a próxima tarefa de timer, dando ao browser uma oportunidade de processar atualizações pendentes antes do trabalho. O callback não é interrompido nem recebe prioridade, e o navegador não garante que um frame seja pintado antes da chamada. Se o owner for descartado enquanto o callback aguarda, o timer é cancelado e a Promise se resolve sem executar o callback; fora do browser, o callback executa imediatamente:

```tyrus
import { transition, signal, Show } from "tyrus:web";

export const NavigationTabs = () => {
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

### 3.7. Serialização estática de HTML com `renderToString`

Serializa sincronamente uma árvore de componentes ou VNode para uma string HTML. A função é útil para snapshots, testes headless e fragmentos estáticos quando o chamador controla a resposta do documento; ela não integra com `tyrus:http`, não aguarda recursos e não implementa hidratação:

```tyrus
import { renderToString } from "tyrus:web";

export const PageHeader = () => {
    return (
        <header class="app-header">
            <h1>Static HTML fragment</h1>
        </header>
    );
};

export const htmlOutput: string = renderToString(<PageHeader />);
```

### 3.8. Modais e Diálogos com `<Portal>`

Renderiza nós filhos diretamente em um contêiner DOM externo (por padrão `document.body` ou um seletor CSS via `mount`), permitindo que modais, menus suspensos, tooltips e notificações escapem das restrições de overflow e z-index dos contêineres pais:

```tyrus
import { Portal, Show, signal } from "tyrus:web";

export const ModalView = () => {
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
import { Dynamic, signal } from "tyrus:web";

export const Overview = () => {
    return <section>Conteudo da Visao Geral</section>;
};

export const Details = () => {
    return <section>Metricas e Registros Detalhados</section>;
};

export const DynamicPanel = () => {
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
import { signal } from "tyrus:web";

let [activeTab, setActiveTab] = signal<string>("all");

export const Tabs = () => {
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
import { signal } from "tyrus:web";

let [inputElement, setInputElement] = signal<unknown>(0);

export const FormView = () => {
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
import { signal } from "tyrus:web";

let [username, setUsername] = signal<string>("");
let [agreed, setAgreed] = signal<boolean>(false);

export const UserForm = () => {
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
import { Link, NavLink, Route, Router, Routes, mount } from "tyrus:web";
import { HomePage } from "#/pages/HomePage.tyr";
import { UserPage } from "#/pages/UserPage.tyr";

export const App = () => {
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

Requisições assíncronas no navegador utilizam métodos HTTP tipados nativos (`fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson` e `fetchText`), sem dependência de bibliotecas de terceiros. Todos os helpers de requisição retornam `Promise<Result<T, WebError>>` e tratam falhas recuperáveis com `onfail`:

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
        const doc: string = await fetchText("/robots.txt") onfail {
            return;
        };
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
import { loadWasm, onMount, signal, WebError } from "tyrus:web";

interface MathModule {
    fib: (n: i32) => i32;
    sum: (n: i32) => i32;
}

export const WasmDemo = () => {
    let [result, setResult] = signal<i32>(0);

    onMount(async (): Promise<void> => {
        const loaded: Result<MathModule, WebError> = await loadWasm<MathModule>("math");
        match (loaded) {
            Ok(wasm) => { setResult(wasm.fib(20)); }
            Err(error) => { console.error(error.code, error.message); }
        }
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
| `renderToString` | Função | Serialização síncrona de árvores virtual DOM para strings HTML estáticas, sem SSR nem hidratação. |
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
| `unsafeRawHtml` | Função | Injeção deliberada de HTML sem escape; o nome sinaliza a fronteira insegura e exige sanitização explícita de entrada não confiável. |
| `fetchJson` | `<T>(url: string, signal?: unknown) => Promise<Result<T, WebError>>` | Requisição HTTP GET no navegador com resposta JSON ou erro estruturado. |
| `postJson` | `<T>(url: string, body: unknown, signal?: unknown) => Promise<Result<T, WebError>>` | Requisição HTTP POST com corpo JSON e resposta JSON ou erro estruturado. |
| `loadWasm` | `<T>(url: string, imports?: unknown) => Promise<Result<T, WebError>>` | Carregamento e instanciação de binários WebAssembly com erros recuperáveis estruturados. |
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

O `tyrus:web` oferece uma camada de interface e runtime frontend nativa do Tyrus, com APIs selecionadas do navegador sem recorrer a hooks no estilo React (`use*`). A cobertura não é completa nem uniforme entre navegadores; cada API depende das capacidades e permissões do ambiente e deve ser conferida em sua assinatura e comportamento documentados. As capacidades compatíveis podem operar através de Signals, callbacks reativos e chamadas assíncronas tipadas:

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

- `clipboardWriteText(text: string): Promise<Result<void, WebError>>`: Grava texto na área de transferência e retorna `Err(WebError)` quando o navegador bloqueia ou não suporta a operação.
- `clipboardReadText(): Promise<Result<string, WebError>>`: Lê texto da área de transferência e retorna `Err(WebError)` quando o navegador bloqueia ou não suporta a operação.
- `copyToClipboard(text: string): Promise<Result<boolean, WebError>>`: Escreve texto na área de transferência e informa falhas de contexto seguro, suporte, permissão, cancelamento ou operação por meio de `WebError`.
- `readFromClipboard(): Promise<Result<string, WebError>>`: Lê texto da área de transferência e informa falhas de contexto seguro, suporte, permissão, cancelamento ou operação por meio de `WebError`.
- As APIs `copyToClipboard` e `readFromClipboard` exigem contexto seguro e podem exigir ativação transitória; chame-as diretamente em resposta a um gesto do usuário.
- `share(title: string, text: string, url: string): Promise<Result<void, WebError>>`: Abre o menu nativo de compartilhamento do dispositivo móvel ou desktop; cancelamento, falta de suporte e falhas recuperáveis são retornados como `Err(WebError)`.
- `canShare(data?: unknown): boolean`: Verifica se o dispositivo suporta compartilhamento dos dados especificados (`navigator.canShare`).

### 10.3. Notificações e Badges do Sistema

Envio de avisos na central de notificações do sistema operacional e contadores no ícone da aplicação (PWA):

- `requestNotificationPermission(): Promise<Result<string, WebError>>`: Solicita autorização ao usuário para emissão de notificações; um estado resolvido (`"granted" | "denied" | "default"`) vem em `Ok`, e falhas do navegador vêm em `Err`.
- `showNotification(title: string, options?: { body?: string, icon?: string, badge?: string, tag?: string }): void`: Dispara uma notificação nativa através de `Notification`.
- `setAppBadge(count: i32): Promise<Result<void, WebError>>`: Atualiza o indicador numérico no ícone do aplicativo na barra de tarefas ou tela inicial (`navigator.setAppBadge`) e retorna falhas recuperáveis como `Err(WebError)`.
- `clearAppBadge(): Promise<Result<void, WebError>>`: Remove o indicador numérico do ícone (`navigator.clearAppBadge`).

### 10.4. Dispositivo, Sensores e Hardware

Acesso a capacidades físicas do hardware do cliente:

- `getCurrentPosition(): Promise<Result<GeoPosition, WebError>>`: Obtém as coordenadas geográficas atuais via `navigator.geolocation` (`latitude`, `longitude`, `accuracy`).
- `watchPosition(callback: (pos: GeoPosition) => void): i32`: Monitora continuamente a localização geográfica do dispositivo e retorna um identificador de monitoramento.
- `clearWatch(id: i32): void`: Cancela o monitoramento de geolocalização ativo.
- `getBattery(): Promise<Result<BatteryInfo, WebError>>`: Consulta o status da bateria do dispositivo (`level`, `charging`, `chargingTime`).
- `getScreenInfo(): ScreenInfo`: Consulta dimensões físicas e profundidade de cor da tela do monitor (`width`, `height`, `availWidth`, `availHeight`, `colorDepth`).
- `getNetworkInfo(): NetworkInfo`: Consulta telemetria e velocidade da conexão de rede do cliente (`effectiveType`, `downlink`, `rtt`, `saveData`).
- `getUserAgent(): string`: Obtém a string de identificação do navegador do usuário.
- `getLanguage(): string`: Obtém o idioma preferencial configurado no navegador.
- `isDocumentVisible(): boolean`: Indica se a aba/janela está visível ou oculta em segundo plano (`document.visibilityState === "visible"`).
- `isDocumentFocused(): boolean`: Indica se o documento possui o foco ativo da janela (`document.hasFocus()`).
- `isOnline(): () => boolean`: Sinal reativo indicando o estado de conectividade de rede (`navigator.onLine`).
- `vibrate(pattern: i32 | i32[]): boolean`: Aciona o motor de vibração de dispositivos compatíveis via `navigator.vibrate`.
- `requestWakeLock(): Promise<Result<boolean, WebError>>`: Impede que a tela do dispositivo apague ou entre em repouso durante operações críticas (`navigator.wakeLock`).
- `releaseWakeLock(): Promise<Result<void, WebError>>`: Libera a trava de tela ativa do dispositivo.
- `requestFullscreen(): Promise<Result<void, WebError>>`: Coloca a janela ou contêiner em modo de tela cheia.
- `exitFullscreen(): Promise<Result<void, WebError>>`: Sai do modo de tela cheia.
- `isFullscreen(): () => boolean`: Sinal reativo indicando se a página está atualmente em modo de tela cheia.
- `cryptoRandomUUID(): string`: Gera identificadores UUID v4 criptograficamente seguros no navegador (`crypto.randomUUID()`).
- `queryPermission(name: string): Promise<Result<string, WebError>>`: Consulta permissões de recursos do sistema; o estado (`"granted" | "denied" | "prompt"`) vem em `Ok`, enquanto API ausente, contexto inseguro ou consulta inválida vêm em `Err`.
- `deviceOrientation(callback: (alpha: f64, beta: f64, gamma: f64) => void): () => void`: Monitora giroscópio e orientação física do dispositivo.
- `deviceMotion(callback: (accelX: f64, accelY: f64, accelZ: f64) => void): () => void`: Monitora acelerômetro e vetores de movimento tridimensionais.
- `onVisibilityChange(callback: (visible: boolean) => void): () => void`: Monitora alterações no estado de visibilidade da aba com descarte automático.
- `onOnlineChange(callback: (online: boolean) => void): () => void`: Monitora transições de conectividade online e offline no navegador.
- `getHardwareConcurrency(): i32`: Consulta o número de núcleos lógicos disponíveis na CPU (`navigator.hardwareConcurrency`).
- `getDeviceMemory(): f64`: Consulta a quantidade aproximada de memória RAM física do dispositivo em gigabytes (`navigator.deviceMemory`).
- `getScreenOrientation(): string`: Retorna a orientação da tela (`screen.orientation.type`).
- `lockScreenOrientation(orientation: string): Promise<Result<boolean, WebError>>`: Solicita o bloqueio da orientação da tela (`screen.orientation.lock`) e informa falhas recuperáveis com `WebError`.
- `unlockScreenOrientation(): void`: Libera o travamento da orientação da tela (`screen.orientation.unlock`).

### 10.5. Armazenamento Avançado, Cache e Suporte Offline (PWA)

Gestão de dados volumosos no cliente e suporte a aplicações operando sem conexão de rede:

- `localStorage` e `sessionStorage`: `getStorageItem`, `setStorageItem`, `removeStorageItem`, `clearStorage`, `getSessionItem`, `setSessionItem`, `removeSessionItem`, `clearSession`.
- `document.cookie`: `getCookie`, `setCookie`, `removeCookie`.
- `idbSet(key: string, value: string): Promise<Result<boolean, WebError>>`: Grava um par chave-valor no IndexedDB do navegador e retorna falhas de suporte ou transação como `Err(WebError)`.
- `idbGet(key: string): Promise<Result<string, WebError>>`: Lê um valor armazenado por chave no IndexedDB e retorna falhas recuperáveis como `Err(WebError)`.
- `idbDelete(key: string): Promise<Result<boolean, WebError>>`: Remove uma chave armazenada no IndexedDB e retorna falhas recuperáveis em `Err(WebError)`.
- `idbClear(): Promise<Result<boolean, WebError>>`: Limpa todos os dados armazenados no repositório IndexedDB e retorna falhas recuperáveis em `Err(WebError)`.
- `cachePut(cacheName: string, url: string, content: string): Promise<Result<boolean, WebError>>`: Armazena respostas na Cache Storage API (`caches.open`).
- `cacheMatch(cacheName: string, url: string): Promise<Result<string, WebError>>`: Recupera conteúdo textual armazenado na Cache Storage API.
- `cacheDelete(cacheName: string, url: string): Promise<Result<boolean, WebError>>`: Remove uma resposta específica do repositório Cache Storage.
- `getStorageEstimate(): Promise<Result<StorageEstimate, WebError>>`: Consulta a cota total e o uso atual de armazenamento local (`navigator.storage.estimate()`) ou retorna erro estruturado.
- `isStoragePersisted(): Promise<Result<boolean, WebError>>`: Verifica se o armazenamento persistente foi concedido (`navigator.storage.persisted()`) ou retorna erro estruturado.
- `requestStoragePersistence(): Promise<Result<boolean, WebError>>`: Solicita permissão de armazenamento persistente para evitar liberação automática de cache (`navigator.storage.persist()`); `Ok(false)` significa que o navegador recusou o pedido.
- `copyToClipboard(text: string): Promise<Result<boolean, WebError>>`: Grava texto na área de transferência via Async Clipboard API (`navigator.clipboard.writeText`) e retorna suporte ausente, contexto inseguro, permissão negada ou falha como `Err(WebError)`.
- `readFromClipboard(): Promise<Result<string, WebError>>`: Lê texto da área de transferência via Async Clipboard API (`navigator.clipboard.readText`) e retorna suporte ausente, contexto inseguro, permissão negada ou falha como `Err(WebError)`.
- `registerServiceWorker(scriptUrl: string): Promise<Result<void, WebError>>`: Registra um Service Worker para cache em segundo plano e funcionamento offline.
- `unregisterServiceWorker(): Promise<Result<boolean, WebError>>`: Remove o Service Worker ativo.
- `downloadFile(filename: string, content: string, mimeType?: string): void`: Dispara download instantâneo de arquivo no navegador gerado no cliente via Blob virtual.
- `base64Encode(raw: string): string`: Codifica os bytes UTF-8 de uma string em Base64 e retorna string vazia se a API estiver indisponível ou falhar.
- `base64Decode(encoded: string): string`: Decodifica bytes Base64 como UTF-8 e retorna string vazia para entrada inválida ou APIs ausentes.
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

- `getUserMedia(video: boolean, audio: boolean): Promise<Result<boolean, WebError>>`: Solicita câmera e microfone, encerra as tracks obtidas antes de retornar, informa em `Ok` se um fluxo foi adquirido e retorna suporte, permissão ou falha como `Err(WebError)`. O booleano não concede acesso ao fluxo de mídia.
- `getDisplayMedia(): Promise<Result<boolean, WebError>>`: Abre o seletor de tela, encerra as tracks obtidas antes de retornar, informa em `Ok` se um fluxo foi adquirido e retorna suporte, cancelamento ou falha como `Err(WebError)`. O booleano não concede acesso ao fluxo capturado.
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

- `createContext<T>(defaultValue: T): [() => T, (value: T) => void]`: Cria um getter e setter reativos para um valor, equivalentes a um par de signal; não implementa provedores/consumidores ligados à árvore de componentes.
- `createStore<T>(initialValue: T): [T, (value: T) => void]`: Aceita objeto simples ou array e retorna um proxy profundo que rastreia leituras e mutações aninhadas; o setter aplica atualizações superficiais em batch.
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
- `cryptoDigest(algorithm: string, data: string): Promise<Result<string, WebError>>`: Gera hash criptográfico (ex: `"SHA-256"`, `"SHA-512"`) em formato hexadecimal via Web Crypto API; contextos sem suporte e falhas retornam erro estruturado.
- `cryptoRandomBytes(length: i32): string`: Produz sequência de bytes aleatórios criptograficamente seguros em string hexadecimal.
- `formatNumber(value: f64, locale?: string, currency?: string): string`: Formata valores numéricos e monetários com localização via Intl.NumberFormat.
- `formatDateTime(epochMs: f64, locale?: string, dateStyle?: string): string`: Formata timestamps em data e hora localizadas via Intl.DateTimeFormat.
- `formatRelativeTime(value: f64, unit: string, locale?: string): string`: Formata tempos relativos (ex: `"há 2 dias"`, `"amanhã"`) via Intl.RelativeTimeFormat.
- `getDevicePixelRatio(): f64`: Obtém a proporção de pixels físicos por pixel CSS da tela (`window.devicePixelRatio`).
- `isTouchDevice(): boolean`: Identifica se o dispositivo possui suporte a toque na tela.
- `idbGetAllKeys(): Promise<Result<string[], WebError>>`: Recupera todas as chaves primárias armazenadas no repositório IndexedDB.
- `idbCount(): Promise<Result<i32, WebError>>`: Retorna a contagem total de itens persistidos no IndexedDB.
- `compressString(data: string, format?: string): Promise<Result<string, WebError>>`: Comprime strings usando streams nativas (CompressionStream) em formato gzip/deflate codificado em base64; APIs, formatos e falhas de operação retornam erro estruturado.
- `decompressString(base64Data: string, format?: string): Promise<Result<string, WebError>>`: Descomprime dados em base64 com DecompressionStream; dados inválidos, APIs ou formatos sem suporte e falhas retornam erro estruturado.
- `requestPointerLock(selector: string): Promise<Result<boolean, WebError>>`: Solicita captura exclusiva do ponteiro; API sem suporte, seletor inválido, alvo ausente e falta de ativação do usuário retornam `WebError` com código estável.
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
- `playAudio(url: string): Promise<Result<void, WebError>>`: Reproduz um arquivo de áudio pela URL; suporte ausente, URL inválida, autoplay negado, formato incompatível e falhas de reprodução retornam `WebError` com código estável.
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
- `unescapeHtml(escaped: string): string`: Decodifica uma única passagem das entidades `amp`, `lt`, `gt`, `quot` e `#039`.
- `stripHtml(html: string): string`: Remove todas as tags HTML de uma string, preservando apenas o texto limpo.
- `truncate(text: string, maxLength: i32, suffix?: string): string`: Trunca o resultado a no máximo `maxLength` unidades UTF-16, incluindo o sufixo.
- `slugify(text: string): string`: Transforma texto em slug minúsculo seguro para URLs e remove diacríticos latinos comuns.
- `hexToRgb(hex: string): string`: Converte cores hexadecimais válidas de três ou seis dígitos para `rgb(r, g, b)`; entrada inválida retorna preto.
- `rgbToHex(r: i32, g: i32, b: i32): string`: Converte valores RGB inteiros para código hexadecimal.
- `isDarkColor(hex: string): boolean`: Calcula a luminância percebida de cores hexadecimais válidas de três ou seis dígitos; entrada inválida retorna `false`.
- `adjustBrightness(hex: string, percent: i32): string`: Ajusta o brilho de cores hexadecimais válidas de três ou seis dígitos; entrada inválida retorna preto.
- `downloadBlob(content: string, filename: string, mimeType?: string): void`: Dispara download imediato de arquivo gerado em memória no navegador.
- `setElementStyles(selector: string, stylesJson: string): void`: Aplica lote de propriedades de estilo CSS no elemento via mapa JSON.
- `getElementScroll(selector: string): string`: Retorna as coordenadas de rolagem `x` e `y` do elemento em formato JSON.
- `setElementScroll(selector: string, x: i32, y: i32, behavior?: string): void`: Executa rolagem programada no contêiner com opção de comportamento suave.
- `isPictureInPictureSupported(): boolean`: Checa suporte do navegador à exibição de vídeos flutuantes em Picture-in-Picture.
- `isPictureInPictureActive(): boolean`: Verifica se existe algum elemento de vídeo rodando ativamente em Picture-in-Picture.
- `copyElementText(selector: string): Promise<Result<boolean, WebError>>`: Lê o texto do elemento correspondente e copia para a área de transferência; falhas de seletor, suporte, segurança, permissão e navegador são retornadas como `WebError`.
- `stopAllAudio(): void`: Pausa elementos de áudio da página e encerra os osciladores sintetizados e os recursos de áudio iniciados por `tyrus:web`.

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
- `getAudioFrequencyData(fftSize?: i32): string`: Retorna as primeiras 16 faixas do analisador ativo como JSON; o tamanho é normalizado para uma potência de dois entre 32 e 2048 e analisadores indisponíveis retornam `[]`.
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
- `createCanvasRecorder(canvasSelector: string, mimeType?: string): (action: string) => Promise<Result<string, WebError>>`: Gravação direta de renderizações em canvas para arquivo de vídeo via fluxo MediaRecorder.
- `createAdaptiveRate(baseIntervalMs: i32, onTick: () => void): () => void`: Usa 2,5 vezes o intervalo base quando a bateria está abaixo de 20% e não está carregando; o descarte cancela timers pendentes e impede que uma consulta de bateria em andamento os recrie.
- `isLowPowerMode(): boolean`: Detecta se o dispositivo está em modo de economia de energia através das preferências de movimento e status de energia.
- `cryptoHmacSha256(key: string, message: string): Promise<Result<string, WebError>>`: Geração de assinatura HMAC SHA-256 via Web Crypto API; capacidade ausente e falhas de assinatura retornam `WebError`.
- `secureErase(selector: string): void`: Limpeza e sobreposição de memória para campos de formulários sensíveis prevenindo extrações indevidas.
- `computeMetrics(numbersJson: string): string`: Calcula métricas estatísticas, ignora valores não finitos e usa nearest-rank para p95/p99; entrada inválida ou vazia retorna `{}`.
- `createSyncedStore(key: string, initialJson: string, onSync: (data: string) => void): (data: string) => void`: Inicializa com o valor persistido ou `initialJson`, sincroniza atualizações via BroadcastChannel com o evento `storage` como alternativa e libera os listeners e canais associados ao owner no descarte.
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
- `createPeerConnection(configJson: string, onIceCandidate: (c: string) => void, onTrack: (t: string) => void): (action: string, payload?: string) => Promise<Result<string, WebError>>`: Conexão WebRTC para ofertas, respostas, descrições remotas e candidatos ICE; configuração, payload, ação ou negociação inválida retornam `Err(WebError)`.
- `getDeviceHeading(): f64`: Bússola magnética com leitura de orientação e rumo em graus de 0.0 a 360.0.
- `calculateGeoDistance(lat1: f64, lon1: f64, lat2: f64, lon2: f64): f64`: Distância geodésica precisa em metros entre dois pares de coordenadas via fórmula de Haversine.
- `createFileDropZone(selector: string, onFiles: (manifestJson: string) => void): () => void`: Área de soltar arquivos com manifestos detalhados de nomes, tamanhos e tipos MIME.
- `clipboardWriteBlob(blobData: string, mimeType: string): Promise<Result<boolean, WebError>>`: Escrita de conteúdo rico (como imagens PNG e dados estruturados) diretamente na área de transferência; navegadores sem suporte e falhas são retornados como `WebError`.
- `takePhoto(videoSelector: string): string`: Captura instantânea de snapshot de câmera a partir de elemento de vídeo para PNG data URL.
- `getAudioInputVolume(meterId: string): f64`: Retorna a última amostra RMS do medidor de microfone ativo com esse identificador, entre 0.0 e 1.0; retorna zero antes da primeira amostra ou após o descarte.
- `createAudioInputMeter(meterId: string, onVolume: (volume: f64) => void, onError?: (errorName: string) => void): () => void`: Solicita acesso ao microfone, publica amostras RMS e devolve uma função que encerra as faixas, a animação e o AudioContext; informa erros do navegador como `NotSupportedError` e deve ser iniciado por um gesto do usuário em contexto seguro.
- `stopAudioInputMeter(meterId: string): void`: Encerra e libera o medidor de microfone ativo com esse identificador; seguro chamar quando não houver medidor correspondente.
- `isFoldableDevice(): boolean`: Detecção de hardware dobrável e telas duplas via media queries CSS screen-spanning.
- `isHdrSupported(): boolean`: Verificação de capacidade de exibição HDR do monitor ou display.
- `getDisplayRefreshRate(): Promise<i32>`: Mede a taxa de atualização do monitor por amostragem de quadros e retorna `60` quando o navegador não fornece `requestAnimationFrame`.
- `resizeImage(dataUrl: string, maxW: i32, maxH: i32, quality?: f64): Promise<Result<string, WebError>>`: Redimensionamento de imagens no cliente via canvas preservando proporção de aspecto.
- `cropImage(dataUrl: string, x: i32, y: i32, w: i32, h: i32): Promise<Result<string, WebError>>`: Recorte retangular de imagem no lado do cliente gerando PNG data URL.
- `extractDominantColor(dataUrl: string): Promise<Result<string, WebError>>`: Extrai a cor RGB dominante de uma imagem e retorna erros estáveis para origem inválida, decodificação ou leitura de pixels bloqueada pelo navegador.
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
- `runWorkerTask(workerScriptUrl: string, payloadJson: string): Promise<Result<string, WebError>>`: Execução pontual e assíncrona de computação em thread Web Worker isolada com retorno em JSON.
- `createWorkerPool(workerScriptUrl: string, poolSize?: i32): (taskPayload: string) => Promise<Result<string, WebError>>`: Pool de múltiplos Web Workers com distribuição de tarefas em round-robin e balanceamento de carga.
- `createSpeechRecognizer(lang: string, onResult: (text: string, isFinal: bool) => void): (cmd: string) => void`: Reconhecimento de fala contínuo speech-to-text com comandos de start, stop e abort via Web Speech API.
- `speakText(text: string, lang?: string, pitch?: f64, rate?: f64): void`: Síntese de voz falada text-to-speech com controle fino de tom e velocidade de reprodução.
- `createSpatialAudio(audioSelector: string, x: f64, y: f64, z: f64): (newX: f64, newY: f64, newZ: f64) => void`: Posicionamento tridimensional de áudio espacializado em coordenadas cartesianas virtuais.
- `createBarcodeScanner(videoSelector: string, onDetected: (code: string) => void): () => void`: Leitor automático e contínuo de QR codes e códigos de barras em transmissões de vídeo.
- `createGamepad(gamepadIndex?: i32): () => string`: Leitura contínua dos eixos analógicos e botões de gamepads conectados via Gamepad API.
- `vibrateDevicePattern(patternCsv: string): bool`: Vibração tátil com padrões rítmicos complexos em dispositivos móveis compatíveis.
- `createWheelZoom(selector: string, onZoom: (factor: f64) => void): () => void`: Controle de zoom por roda do mouse com fator multiplicativo suavizado.
- `createBroadcastChannel(channelName: string, onMessage: (msg: string) => void): (msg: string) => void`: Canal de transmissão e recepção de mensagens entre abas e janelas de mesma origem.
- `createSharedWorker(scriptUrl: string, onMessage: (msg: string) => void): (msg: string) => void`: Comunicação com thread SharedWorker única compartilhada entre múltiplas abas do navegador.
- `getBatteryStatus(): Promise<Result<string, WebError>>`: Informações sobre nível de bateria, status de carregamento e tempo restante em formato JSON; erros de suporte e leitura são estruturados.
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
- `createEyeDropperPicker(): Promise<Result<string, WebError>>`: Pipeta digital nativa do navegador para captura de cor em formato RGB hexadecimal, com erros estruturados para suporte, contexto seguro, cancelamento e falhas.
- `isEyeDropperAvailable(): bool`: Verificação nativa da disponibilidade da EyeDropper API no ambiente atual.
- `createAudioVisualizer(audioSelector: string, canvasSelector: string, mode?: string): () => void`: Renderizador visual de espectro de áudio e frequências conectado em tempo real a canvas.
- `captureElementScreenshot(selector: string): Promise<Result<string, WebError>>`: Captura client-side de uma subárvore do DOM em PNG data URL, com erros estruturados de seletor, alvo, canvas e renderização.
- `keepScreenAwake(enable: bool): Promise<Result<bool, WebError>>`: Ativa ou libera a Screen Wake Lock API e informa falhas de suporte, contexto seguro, solicitação ou liberação com `WebError`.
- `isScreenWakeLockSupported(): bool`: Detecção de suporte nativo à Screen Wake Lock API.
- `sendBeaconData(url: string, payload: string): bool`: Transmissão de telemetria assíncrona garantida no descarregamento da página via navigator.sendBeacon.
- `createSystemNotification(title: string, body?: string, iconUrl?: string): Promise<Result<bool, WebError>>`: Exibe uma notificação desktop e informa falhas de suporte, permissão, título inválido ou navegador com `WebError`.
- `createWebShareTarget(title: string, text?: string, url?: string): Promise<Result<bool, WebError>>`: Abre o compartilhamento nativo e informa falhas de suporte, cancelamento ou navegador com `WebError`.
- `isWebShareSupported(): bool`: Inspeção de disponibilidade da Web Share API nativa.
- `setDocumentCssVariable(name: string, value: string, selector?: string): void`: Atribuição dinâmica de variáveis CSS personalizadas no elemento raiz ou nó específico.
- `createDebounceDispatcher(delayMs: i32, onTrigger: (arg: string) => void): (arg: string) => void`: Limitador de frequência debounce com intervalo configurável para digitação e buscas.
- `createThrottleDispatcher(intervalMs: i32, onTrigger: (arg: string) => void): (arg: string) => void`: Limitador de taxa throttle assegurando execução com cadência máxima estável.
- `createWebSocketClient(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void): (msg: string) => void`: Cliente WebSocket nativo com ciclo de vida reativo e despachador de mensagens.
- `isTouchScreenDevice(): bool`: Detecção de hardware touch físico em dispositivos móveis ou híbridos.
- `createIndexedDbClient(dbName: string, storeName: string): (action: string, key?: string, value?: string) => Promise<Result<string, WebError>>`: Cliente chave-valor assíncrono; leituras e mutações bem-sucedidas retornam `Ok`, incluindo `Ok("")` quando não há valor, e configuração/ação inválida ou falhas do navegador retornam `Err(WebError)`.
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
- `createFontLoader(fontFamily: string, fontUrl: string): Promise<Result<boolean, WebError>>`: Carrega e registra uma fonte web; suporte ausente, entrada inválida e falha de carregamento retornam `WebError`.
- `isFontAvailable(fontFamily: string): bool`: Verificação imediata se uma família tipográfica está carregada e disponível para renderização.
- `createCookieStore(cookieName: string): (action: string, value?: string, maxAgeSecs?: i32) => string`: Manipulador reativo de cookies com escopo e suporte a get, set, delete e has.
- `createDomMutationWatcher(selector: string, onMutation: (mutatedCount: i32) => void): () => void`: Observador de mutações de filhos e atributos no nó DOM selecionado.
- `getDeviceCpuCores(): i32`: Consulta `navigator.hardwareConcurrency` e retorna `0` quando o navegador não informa esse valor.
- `createWorkerTaskQueue(workerUrl: string, concurrency?: i32): (taskPayload: string) => Promise<Result<string, WebError>>`: Fila de despacho paralelo com controle de concorrência e retorno assíncrono sobre Web Workers.
- `createPageVisibilityTracker(onVisible: () => void, onHidden: () => void): () => void`: Rastreamento inteligente de visibilidade da aba com gatilhos de ativação e suspensão.
- `createScreenOrientationLock(orientation: string): Promise<Result<boolean, WebError>>`: Bloqueia a orientação da tela em modo retrato ou paisagem e informa falhas recuperáveis com `WebError`.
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

1. **APIs e Capacidades Nativas de Navegador**: O catálogo possui assinaturas e targets verificados, testes comportamentais e contratos `Result` para falhas recuperáveis; APIs que exigem permissões, ativação do usuário ou hardware ainda precisam da matriz manual de release em navegadores e dispositivos compatíveis.
2. **Renderização no servidor**: `renderToString` fornece serialização HTML síncrona e estática; integração com `tyrus:http`, espera de recursos e hidratação não fazem parte do contrato implementado.
3. **Suspense e trabalho assíncrono**: `Suspense`, `Resource` e `Task` têm contratos e testes de ciclo de vida; `startTransition` cede uma tarefa do navegador antes de executar o callback e acompanha trabalhos sobrepostos, sem preempção ou prioridade.
4. **Animações e transições CSS reativas**: APIs de animação do navegador estão disponíveis, mas diretivas automáticas de entrada/saída com transições CSS ainda não foram implementadas.

## 12. Revisão da implementação

Data da revisão: 2026-11-17. Esta seção revisa a implementação em `crates/tyrus-core/src/web/web.rs`, o runtime JavaScript e o emissor em `src/main/build/web.rs`, a ponte do codegen Web em `crates/tyrus-codegen/src/expressions/web_calls/web_calls.rs` e o projeto de exemplo em `../tyrus-web`.

### Avaliação

Esta revisão começou em 2026-11-17; os itens concluídos nas fases posteriores abaixo atualizam os achados originais. O runtime usa owners hierárquicos, reconciliação keyed e descarte de recursos do navegador; registro de cleanup após `await` usa o callback explícito de `createRoot`, sem depender de contexto assíncrono implícito. `Suspense`, `Task`, roteamento aninhado, APIs recuperáveis em `Result`, testes de browser e escopo de keyframes foram implementados e verificados em fases posteriores.

As lacunas atuais registradas são a gramática CSS intencionalmente limitada, a matriz manual de APIs dependentes de permissões/hardware em navegadores e dispositivos compatíveis e a ausência de diretivas automáticas de entrada/saída CSS. Hidratação não faz parte do contrato de `renderToString`; `startTransition` cede uma tarefa do navegador, mas não divide nem interrompe trabalho custoso.

A revisão começou com inspeção estática; achados corrigidos foram reclassificados como resolvidos e acompanhados por testes focados. Os itens pendentes abaixo descrevem limitações que continuam presentes, não tarefas já encerradas em fases posteriores.

### Achados por prioridade

#### Resolvido: computações reativas não removiam dependências antigas

`effect` agora remove a computação de todas as dependências anteriores antes de recalcular e descarta o escopo associado quando ela é substituída ou removida. A troca de dependências condicionais, a limpeza dos callbacks, o descarte repetido e a liberação do registro global de signals são cobertos por `reactive_runtime_tests` em `src/main/build/web.rs`.

A solução implementada usa escopos proprietários, dependências explícitas por efeito, descarte idempotente e remoção dos leitores do registro global quando o proprietário termina.

Componentes funcionais recebem owners filhos; `Show` e `Switch` descartam o ramo anterior; `For` mantém slots por `keyBy`; e navegação de rota e remoção de portal agora têm testes de descarte. Callbacks de animação, EventSource, áudio espacial, anúncios acessíveis e operações principais de worker também encerram recursos com seus owners.

#### Resolvido: o helper interno `render()` não é uma API pública de montagem

`render(vnode)` é um detalhe interno do runtime JavaScript e não é exportado pelo módulo `tyrus:web`. A API pública para inserir uma árvore no DOM é `mount`, que cria um owner raiz e retorna um descartador idempotente; `createRoot` cobre escopos reativos que não montam DOM. Assim, o chamador não pode criar acidentalmente uma árvore pública sem disposer via `render()`.

Não é necessário expor o helper interno. `mount` e `createRoot` possuem testes de descarte no runtime e validação de DOM no navegador; APIs que dependem de permissões e hardware ainda requerem validação em ambiente compatível.

#### Resolvido: handlers DOM não restauravam o contexto proprietário

Antes desta correção, o renderer chamava os handlers de eventos sem restaurar o owner, o limite de erros ou o contexto de Suspense capturados ao criar o elemento. Consequentemente, um `deviceOrientation`, observer, timer ou outro recurso iniciado por um clique podia ficar sem owner e sobreviver à troca de rota; os listeners gerados por `onClick` e `bind:*` também não eram removidos pelo descarte do owner.

A solução adiciona uma fronteira de execução para eventos renderizados: ela restaura os três contextos durante a chamada síncrona, ignora callbacks cujo owner já foi descartado e registra a remoção do listener no owner. O mesmo teste verifica `bind:value`, a instalação lazy e compartilhada do listener de bússola, a atualização do rumo, a remoção dos recursos no descarte e a inércia de um callback pendente (`src/main/build/web.rs`). `getDeviceHeading()` chamado fora de um owner permanece uma leitura de snapshot sem criar um listener global.

#### Resolvido: getters de viewport criavam listeners duplicados

Cada chamada a `windowSize()` e `windowScroll()` instalava um listener próprio, multiplicando callbacks globais conforme componentes e owners se acumulavam. Agora as assinaturas ativas compartilham um listener por evento, cada getter mantém seu próprio signal, o descarte remove somente os subscribers do owner encerrado e o listener global desaparece após o último descarte. A mesma infraestrutura agora é usada por `onOnlineChange`: callbacks compartilham os listeners `online`/`offline`, executam sob o owner e os contextos capturados, e recursos registrados dentro deles são descartados com o owner. `owner_disposal_releases_public_event_and_observer_subscriptions` cobre assinaturas duplicadas, atualizações de getters em dois owners, callback de rede que registra limpeza, descarte parcial e remoção final (`src/main/build/web.rs`).

#### Resolvido: registrar uma limpeza assíncrona exigia contexto de owner implícito

`onMount` executa o trecho síncrono do callback sob o proprietário capturado e registra nesse proprietário a função de limpeza retornada, mesmo se o callback for assíncrono. `onCleanup` chamado depois de um `await` não recupera com segurança o proprietário em um runtime JavaScript sem armazenamento de contexto assíncrono; o segundo parâmetro do callback de `createRoot` oferece um registrador explicitamente ligado àquela raiz.

Solução implementada: o segundo parâmetro do callback de `createRoot` é `registerCleanup`, uma função estável ligada àquela raiz. Ela pode ser chamada após `await` sem contexto global compartilhado; se a raiz já foi descartada, a limpeza registrada roda imediatamente. `onMount` também associa ao owner capturado a função de limpeza que o callback retorna.

Timers e callbacks registrados sincronamente em `onMount` agora pertencem ao proprietário capturado e são descartados quando ele termina. A navegação por rota já descarta o componente anterior, validada por `route_changes_dispose_previous_component_owners`; `DynamicPage.tyr` ainda precisa ser revista para confirmar que seus effects e resources são criados sob o owner correto.

#### Resolvido: armazenar funções diretamente em signals

`setSignalValue(setter, value)` grava diretamente o valor sem interpretá-lo como função atualizadora. `DynamicPage.tyr` já usa esse helper para escolher componentes, a documentação em três idiomas cobre o contrato e `reactive_runtime_tests` verifica que a função selecionada fica armazenada no signal.

O helper explícito `setSignalValue` implementa essa distinção sem mudar a forma de atualização funcional do setter.

#### Resolvido: `computed` tem contrato imediato e descarte associado ao owner

`computed` avalia inicialmente e recalcula sincronamente quando as dependências mudam. Seu contrato eager está alinhado à documentação e ao exemplo; seu efeito interno acompanha o owner e deixa de recalcular quando o escopo é descartado. Testes focados cobrem a avaliação inicial, atualizações e descarte.

#### Resolvido: `For` aplica diff recursivo à árvore DOM de itens keyed

`For` aceita `keyBy`, preserva e move slots DOM de itens retidos e descarta owners quando os itens são removidos. Quando a raiz keyed é o mesmo componente de função, a atualização substitui suas props (inclusive `index`) e mantém owner e signals locais. O diff recursivo reutiliza elementos HTML compatíveis sem propriedades reativas, atualiza propriedades estáticas, texto e handlers, e substitui slots reativos, refs, bindings e nós incompatíveis para que os effects continuem ligados ao elemento correto. Foco e seleção são restaurados quando um nó precisa ser substituído. O teste cobre reordenação, atualização dos dados e callback, estado local em elemento aninhado, identidade DOM recursiva, descarte e fallback. Componentes keyed com raiz de função diferente são descartados e montados novamente; `Show`, `Switch` e `Dynamic` também recriam o ramo selecionado.

Componentes de função aninhados dentro de uma linha keyed agora são retidos por posição de percurso e identidade da função, com uma computação reativa própria por componente. A atualização do componente pai atualiza a saída DOM e preserva os owners e signals locais dos filhos mantidos; os signals próprios atualizam o filho sem depender das props do pai. Mudar tipo ou posição descarta a instância anterior, e a remoção do item keyed descarta cada owner uma única vez. Um teste de runtime verifica identidade do DOM, atualização das props, estado e handler locais, troca de tipo, reordenação e cleanup na remoção; o harness Chrome confirma identidade DOM, signal local direto, reordenação e cleanup no navegador real. A identidade da posição é baseada na ordem de percurso dos componentes funcionais, não em chaves declaradas para cada componente filho.

A página `ListPage` usa IDs de item e `keyBy="id"` (`../tyrus-web/src/pages/ListPage.tyr`), demonstrando que as checkboxes continuam associadas ao estado local do item após inverter a ordem e que o índice visível acompanha a nova posição.

#### Resolvido: `transition` acompanha tarefas e cede controle ao navegador

`startTransition` define o estado pendente e agenda o callback para a próxima tarefa do timer do navegador; `transition()` oferece o mesmo contrato com contador local. Ambos retornam `Promise<void>`, acompanham tarefas concorrentes e propagam rejeições. A chamada restaura o owner, o limite de erro e o limite de Suspense capturados; descartar o owner antes da execução cancela o timer e resolve a Promise sem chamar o callback. Fora do browser, a execução continua imediata. A API não divide nem interrompe o trabalho e não garante uma pintura antes do callback.

#### P1: `Suspense` e `resource` ainda precisam de contratos completos de estado e ciclo de vida

Resolvido nesta fatia: `resource` agora dá precedência à solicitação mais recente, aborta a requisição anterior em `refetch`, aborta a requisição ativa ao descartar o escopo e permite que `Suspense` acompanhe a carga inicial e chamadas explícitas a `refetch`; a conclusão ou rejeição é registrada sem criar uma rejeição secundária não tratada (`src/main/build/web.rs`, teste `resource_ignores_stale_results_and_results_after_owner_disposal`). O componente que cria o recurso precisa estar dentro do limite para que o contexto de `Suspense` seja capturado.

Resolvido nesta fatia: `resource` expõe `status` reativo com os estados `pending`, `success` e `error`, preserva os últimos dados durante `refetch` e após uma rejeição, e possui teste focado cobrindo todas as transições. Uma Promise cumprida com `Result::Err` continua sendo status `success`; a aplicação deve inspecionar o `Result`. `Suspense` acompanha recursos, Promises retornadas por handlers descendentes, effects e `onMount`, inclusive após a renderização inicial, e descarta o owner do fallback quando o conteúdo reaparece. Rejeições de effects chegam ao `ErrorBoundary` capturado, e boundaries aninhados mantêm o estado independente.

Solução: alinhe os tipos declarados de `Resource` aos estados expostos pelo runtime, documente que trabalho assíncrono destacado precisa retornar sua Promise ao handler ou ser encapsulado em `resource()`, e mantenha o owner do conteúdo ativo enquanto o fallback está visível para preservar os recursos. O cancelamento físico usa o valor opaco passado ao fetcher, que pode ser repassado aos helpers HTTP; ambientes sem `AbortController` ainda ignoram resultados obsoletos, mas não conseguem cancelar a operação subjacente.

Testes focados cobrem o contrato de estado do `Resource`, boundaries aninhados, resolução e rejeição de Promises de effects, desmontagem durante uma requisição e descarte dos owners. `suspense_tracks_late_promises_and_disposes_fallback_and_content_owners` cobre Promises tardias de handlers e `onMount`, contagem concorrente e descarte; o harness Chrome também confirma as transições do fallback e do conteúdo, a espera simultânea por Promises de evento, `onMount` e effect, e o descarte dos owners do fallback e do conteúdo.

#### Resolvido: boundaries aninhados não preservavam a atualização mais recente

O boundary captura falhas síncronas durante renderização, effects e manipuladores de eventos, promises rejeitadas retornadas por manipuladores e effects e promises rejeitadas por fetchers de `resource()` criados na subárvore filha. O fallback substitui o conteúdo e seu callback de reset limpa o erro e reconstrói a subárvore. Uma geração por passagem de renderização impede que um slot reentrante sobrescreva o fallback atualizado por um boundary aninhado. Valores `Err`, como falhas HTTP retornadas por `tyrus:web`, não são exceções e continuam sendo tratados explicitamente com `onfail` ou `match`. Trabalho assíncrono destacado, que não retorna uma Promise ao manipulador, e callbacks posteriores sem vínculo com o escopo não são observados.

Testes de runtime agora cobrem boundaries de erro aninhados, effects com Promise rejeitada e boundaries de Suspense aninhados; o exemplo e o teste existente também fixam que `Result::Err` é dado, não exceção. A integração das boundaries em navegador real ainda requer validação manual.

#### P1: `unsafeRawHtml` é um ponto de injeção de HTML sem escape

`unsafeRawHtml` guarda uma string que o runtime atribui a `innerHTML` e `renderToString` emite sem escape. O nome antigo `rawHtml` não comunicava claramente a fronteira; o novo nome explicita que qualquer string pode inserir marcação e atributos de evento, então conteúdo não confiável deve passar por `sanitizeHtml`.

Solução implementada: renomear a API pública para `unsafeRawHtml`, atualizar o compilador, o exemplo e a documentação nos três locales. `sanitizeHtml` remove elementos executáveis, atributos de evento, marcação SVG e esquemas perigosos, com testes de script, handlers, SVG e URLs. A string sanitizada ainda tem o mesmo tipo estático de uma string comum, por isso a responsabilidade do chamador permanece explícita no nome e no contrato documentado.

#### Resolvido: `renderToString` era descrito como SSR sem oferecer hidratação

`renderToString` serializa uma árvore de VNodes sincronamente. Ele não integra com requisições do servidor, não aguarda recursos, não emite marcadores de hidratação e não adota DOM existente no cliente.

Solução implementada: alinhar o nome e a descrição da seção como serialização estática HTML, registrar os limites da assinatura atual e cobrir por teste que `<Suspense>` não aguarda recursos. SSR e hidratação permanecem fora da API atual e exigem uma proposta separada antes de serem anunciados.

#### P2: O roteador e os controles de fluxo não têm escopo de rota nem contrato robusto de correspondência

O roteador agora compartilha os listeners `popstate` e `hashchange` entre owners ativos e os remove quando o último owner é descartado. Caminhos de rota removem query/hash e normalizam barras repetidas/finais; segmentos dinâmicos com escapes malformados tornam-se não correspondentes em vez de lançar. A troca de rotas continua descartando o owner do componente anterior, coberto por teste focado.

Pendente: validar rotas aninhadas e wildcard, caminhos base e navegação voltar/avançar em um navegador real; os testes do runtime cobrem descarte de listeners, descarte do owner de rota, normalização, query/hash e escape malformado.

#### Resolvido parcialmente: `createContext` e `createStore` agora são reativos

`createContext` usa a primitiva `signal`, portanto suas leituras e atualizações participam do rastreamento reativo. Seu contrato é um getter e setter reativo para um valor; ele não implementa provedores e consumidores associados à árvore de componentes. `createStore` aceita objetos simples e arrays, envolve recursivamente esses valores em proxies e invalida computações quando há leituras ou mutações aninhadas. O setter recebe um valor e aplica uma atualização superficial em batch; valores aninhados que não sejam objetos simples ou arrays permanecem sem proxy. O rastreamento usa uma versão única por store, então mutações podem executar computações que leram outras propriedades da mesma store. O borrow checker agora trata bindings de store como estado reativo ao capturá-los em closures, permitindo mutações aninhadas em handlers; `store_bindings_allow_nested_mutations_from_escaping_closures` cobre esse contrato. Testes de runtime cobrem aninhamento de objetos e arrays, atualizações, rejeição de valores iniciais incompatíveis, proteção contra alteração do protótipo, getter de contexto e descarte das computações. A página `DevicePage.tyr` demonstra a mutação profunda diretamente no handler.

Próximo passo: se o uso real exigir granularidade por propriedade ou provedores associados à árvore, especificar esses contratos separadamente antes de expandir a API.

#### Resolvido parcialmente: escopo CSS único por módulo e gramática limitada

Os estilos são indexados pelo caminho de módulo normalizado, e o atributo `data-tyr` usa uma codificação estável e sem colisões desse caminho, então componentes com o mesmo nome-base não substituem mais o CSS um do outro. O novo módulo `src/main/build/web/css.rs` preserva vírgulas dentro de funções, seletores de atributo, strings e comentários, escopa regras agrupadas aninhadas e retorna erro com o caminho do arquivo para at-rules desconhecidas ou CSS fora da gramática limitada. Testes focados cobrem componentes de mesmo nome, `:is()`, `:not()`, atributos, strings, comentários, `@media`, keyframes e falhas de sintaxe; o build do `../tyrus-web` e o harness Chrome também passaram.

O escopo de nomes de keyframes agora usa identificadores derivados do caminho do componente e atualiza referências locais em `animation` e `animation-name`, com teste para nomes iguais em componentes diferentes. Valores de propriedades customizadas preservam blocos balanceados entre chaves, inclusive blocos aninhados e ponto e vírgula. Regras de estilo aninhadas agora expandem `&` e seletores descendentes implícitos, preservam os grupos `@media`, `@supports`, `@container`, `@layer` e `@starting-style`, e limitam o aninhamento a 64 níveis e 4.096 seletores expandidos por regra; at-rules de declaração aninhadas, at-rules desconhecidas, seletores globais e source maps/diagnósticos de CSS continuam fora do suporte seguro atual.

#### Resolvido: inventário de exports e validação de runtime de `tyrus:web`

O inventário agora valida as assinaturas e os targets de todos os exports públicos, e os testes comportamentais cobrem as 402 funções exportadas. Os checks de navegador cobrem os fluxos DOM, roteamento, chunks lazy, prefetch, retry e inspetor; APIs sujeitas a permissões e hardware seguem explicitamente na matriz de capacidades e exigem validação em dispositivos compatíveis. O trabalho está registrado nos itens concluídos da Fase 5.

#### Resolvido: os helpers IndexedDB consultavam bancos e lojas diferentes

`idbSet`, `idbGet`, `idbDelete` e `idbClear` usavam `tyrus_storage_db/keyval`, enquanto `idbGetAllKeys` e `idbCount` consultavam `tyrus_store/kv`, impedindo que listagem e contagem vissem os dados gravados pelos demais helpers. Agora os seis usam a mesma abertura de banco e loja, fecham a conexão após conclusão, erro ou aborto da transação e retornam os fallbacks documentados quando IndexedDB não está disponível. `indexeddb_helpers_share_one_store_close_connections_and_fallback_when_unsupported` valida CRUD, chaves, contagem, limpeza, nome da loja, fechamento, erros, abortos e ausência de suporte. O cartão IndexedDB de `../tyrus-web/src/pages/DevicePage.tyr` demonstra CRUD, listagem e contagem, e o harness Chrome confirma os fluxos reais de gravação, leitura, remoção e limpeza.

`createIndexedDbClient` rejeita ações desconhecidas antes de abrir o banco, fecha cada conexão quando a transação termina e retorna `Err(WebError)` em falhas de configuração, abertura, erro ou aborto; cache miss permanece `Ok("")`. A abertura não presume mais que o banco esteja na versão `1`: quando a store solicitada ainda não existe, fecha a conexão de leitura, atualiza a versão e cria a store, com novas tentativas limitadas para conflitos de migração concorrente. `configurable_indexeddb_client_closes_connections_and_handles_invalid_actions` também cobre um banco preexistente que recebe uma store nova.

Os helpers de metadados do navegador não apresentam mais valores fictícios quando uma API está ausente: medidas numéricas desconhecidas usam zero, o tipo de rede usa `unknown`, as strings e listas desconhecidas ficam vazias e conectividade/visibilidade retornam `false`. `isLowPowerMode` foi documentado como um indicador baseado na preferência de movimento reduzido, sem alegar acesso ao modo de bateria do sistema.

Os utilitários textuais também foram endurecidos: Base64 converte bytes UTF-8 sem falhar em caracteres Unicode, `truncate` respeita o tamanho máximo total, `slugify` preserva letras latinas acentuadas após normalização, as cores hexadecimais exigem dígitos válidos e `unescapeHtml` decodifica só uma passagem. O teste de utilitários cobre os limites e os fallbacks dessas operações.

#### P2: As APIs do navegador precisam de semântica explícita para capacidades, permissões e falhas

O catálogo inclui câmera, geolocalização, área de transferência, notificações, wake locks, sensores, workers, armazenamento e outros recursos do navegador, declarados agora em `crates/tyrus-core/src/web/builtins_*.rs` e `types_*.rs`. `cryptoDigest`, `cryptoHmacSha256`, `compressString`, `decompressString`, `requestPointerLock`, `playAudio`, `extractDominantColor`, `getBatteryStatus`, `createEyeDropperPicker`, `captureElementScreenshot`, `runWorkerTask`, `createWorkerPool` e `createWorkerTaskQueue` retornam falhas recuperáveis em `Result<WebError>`; `createIndexedDbClient` retorna `Promise<Result<string, WebError>>` pela ação produzida; `keepScreenAwake`, `createSystemNotification`, `createWebShareTarget`, `createPeerConnection` e `createFontLoader` também retornam falhas recuperáveis em `Result<WebError>`. A auditoria das Promises restantes foi concluída: `sleep` e `getDisplayRefreshRate` são utilitários que resolvem com sucesso ou fallback, enquanto `resource`, `transition` e `startTransition` propagam rejeições originadas pelo código do usuário. Falta apenas executar a matriz manual de suporte por navegador e dispositivo para APIs sujeitas a permissões ou hardware.

Solução: mantenha os contratos `Result<WebError>` para operações recuperáveis, diferencie recurso não suportado, permissão negada e erro transitório, e torne explícitos os handles de limpeza/cancelamento de operações duradouras. Conclua uma matriz de suporte por navegador e automatize testes nos mecanismos compatíveis.

#### P2: O runtime JavaScript ainda está concentrado em um arquivo grande

O inventário de APIs web foi separado em arquivos coesos (`builtins_advanced.rs`, `builtins_components.rs`, `builtins_core.rs`, `builtins_dom.rs`, `builtins_listeners.rs`, `builtins_utils.rs`, `interfaces.rs`, `targets.rs` e `types_*.rs`); `crates/tyrus-core/src/web/web.rs` está com 148 linhas e `src/main/build/web.rs` com 2.433, ambos dentro do limite de 3.000 linhas. `src/main/build/web/runtime.js` ainda concentra 9.114 linhas e merece uma divisão futura em partes coesas que preservem a geração determinística e os testes atuais.

O contrato de `loadWasm<T>` agora é `Promise<Result<T, WebError>>`: carregamento HTTP e instanciação retornam `Err` com códigos estáveis em vez de rejeitar a Promise. O runtime e o teste cobrem carregamento bem-sucedido, HTTP 404, falha de rede e binário inválido; a documentação e o hover do LSP exibem o mesmo contrato.

Solução: preserve a separação já aplicada aos exports e tipos Rust; divida o runtime JavaScript em módulos coesos de forma incremental, mantendo exports, ordem de inicialização e artefatos gerados determinísticos. Mantenha inventários gerados como artefatos gerados, sem adicionar mais tabelas manuais.

### Revisão do projeto de exemplo

O exemplo é uma vitrine interativa útil, mas apresenta demonstrações como se comprovassem garantias do runtime. Separe páginas de demonstração de testes de conformidade, remova afirmações incompatíveis com o comportamento atual e adicione alguns casos mínimos de regressão para cada contrato suportado.

`../tyrus-web/src/pages/ComputedPage.tyr` anteriormente descrevia valores computed como lazy, embora o runtime os avaliasse imediatamente. O contrato agora é explicitamente eager, está coberto por um teste de regressão e foi alinhado no exemplo e na documentação nos três idiomas.

`../tyrus-web/src/pages/ListPage.tyr` demonstra identidade de linha keyed, estado local após reordenação, condições e acompanhamento de tarefas. A atualização de `For` é síncrona; `transition` cede uma tarefa do navegador antes do callback, mas não implementa reconciliação incremental nem preempção; a descrição da página evita prometer granularidade ou prioridade.

`../tyrus-web/src/pages/DynamicPage.tyr` registra `onCleanup` dentro do owner criado por `createRoot`; o botão chama o disposer e executa a limpeza, enquanto a página atualiza o estado de descarte.

`../tyrus-web/src/pages/LifecyclePage.tyr` registra o intervalo e sua limpeza enquanto o proprietário capturado por `onMount` está ativo; o timer agora também recebe descarte automático desse proprietário. O roteador agora descarta os listeners do navegador junto do owner e as trocas de rota descartam o owner do componente anterior; `route_changes_dispose_previous_component_owners` verifica a limpeza.

`../tyrus-web/src/pages/WasmPage.tyr` agora consome `loadWasm` com `match` em `Ok`/`Err` e exibe o código e a mensagem de `WebError` no status da página; o `ErrorBoundary` foi removido desse fluxo assíncrono.

`../tyrus-web/src/pages/DevicePage.tyr` solicita a permissão antes de mostrar notificações, apresenta falhas de permissão/capacidade no estado da página e libera wake lock, gravação, listeners e URLs ao desmontar. `../tyrus-web/src/pages/DomPage.tyr` agora interrompe o medidor de microfone e a reprodução de áudio no cleanup do owner; o callback de erro do medidor expõe falhas de capacidade e permissão.

`../tyrus-web/src/components/Counter.tyr` agora demonstra apenas as operações explícitas de diminuir, aumentar e resetar o signal, removendo `setCount(count++)` e a duplicação de formas de atualização.

`../tyrus-web/index.html` e o servidor de desenvolvimento usam os artefatos em `target/web`; `tyrus build` também atualiza `dist`, que está ignorado pelo `.gitignore` do exemplo. Os scripts `build` e `dev` estão declarados em `tyrus.json`, então os arquivos de `dist` não são a fonte servida nem devem ser versionados.

### Ordem de implementação recomendada

1. Defina os contratos do runtime para valores de signal versus funções de atualização, rastreamento de dependências, propriedade, descarte e montagem de componentes.
2. Implemente limpeza de efeitos e propriedade das raízes; depois faça `mount`, renderização condicional, listas, rotas, portais, temporizadores e observadores descartarem seus recursos.
3. Adicione testes em navegador para reatividade e ciclo de vida antes de implementar ou anunciar agendamento avançado, `Suspense`, error boundaries ou hidratação.
4. Corrija as assinaturas e a documentação de `tyrus:web` para refletir o comportamento implementado; adicione APIs `Result` estruturadas para falhas recuperáveis do navegador e fronteiras explícitas de segurança para HTML bruto.
5. Crie um inventário de conformidade de APIs e uma matriz de suporte; depois divida os arquivos de implementação grandes por subsistema.
6. Atualize os textos do exemplo e adicione exemplos focados que correspondam individualmente aos contratos testados.

### Conclusão da revisão

A implementação já alinha atribuições de signals, dependências dinâmicas de effects, propriedade de escopos e limpeza de callbacks. `mount` agora devolve um descartador idempotente que libera o escopo raiz e os nós do DOM, timers ativos são cancelados junto de seus proprietários, e testes focados cobrem desmontagem, remontagem, falha de renderização e descarte de timers. O harness de navegador real valida DOM, rotas aninhadas, chunks, prefetch, retry, inspetor, reconciliação de componentes funcionais aninhados em itens keyed e transições de `Suspense` com Promises concorrentes; CSS de rota já é carregado sob demanda. Continuam pendentes a matriz manual de APIs dependentes de permissões/hardware e as lacunas do escopo CSS registradas na revisão abaixo.

## 13. Plano de implementação

Este plano organiza as correções necessárias e as funcionalidades que podem diferenciar o `tyrus:web`. Todos os itens começam desmarcados; marque cada item somente depois que a implementação estiver concluída e a verificação indicada passar. As fases posteriores dependem dos contratos e da infraestrutura estabelecidos nas fases anteriores.

Os itens `[x]` abaixo representam trabalho implementado e verificado. Nesta continuação, o exemplo de `Suspense` foi corrigido para criar o `resource` dentro do limite, o comportamento de solicitações mais recentes, descarte lógico e `refetch` acompanhado continua coberto, `BatteryInfo` de `tyrus:web` ganhou identidade interna distinta da estrutura ABI homônima de `tyrus:os`, com testes dos aliases e dos dois layouts, e o starter de `tyrus new --target web` recebeu uma apresentação responsiva validada pelo build de um projeto gerado.

### Fase 0: Definir contratos e criar a base de validação

- [x] Definir a semântica do setter de signal para distinguir atribuição de um valor funcional de atualização funcional, e documentar a API escolhida.
- [x] Definir nos três locales e cobrir com testes o contrato de ownership: componentes possuem subárvores, effects possuem inscrições e limpezas, computed acompanha o owner de criação, resources abortam no descarte, e listeners/helpers owner-aware registram disposers idempotentes.
- [x] Configurar `npm run web:browser:test` com Chrome/Chromium headless, servidor local e Chrome DevTools Protocol para validar o bundle produzido em `../tyrus-web/target/web/`; exigir build prévio do exemplo e permitir outro caminho como argumento.
- [x] Criar testes focados de conformidade para signal, effect, computed, montagem, desmontagem e navegação de rotas, cobrindo atualização, descarte e preservação do comportamento do navegador.
- [x] Definir e alinhar nos testes, tipos e documentação os contratos públicos de `For`, `Show`, `Switch`, `Suspense`, `ErrorBoundary` e `transition`, incluindo keyed reconciliation, limites de captura, concorrência e descarte.
- [x] Definir e implementar os contratos de `Link` e `NavLink`: preservar cliques modificados, downloads, destinos externos e fragmentos do navegador; respeitar `preventDefault`, encaminhar atributos nativos, aplicar `noopener` a destinos `_blank` e refletir a rota ativa em `aria-current`, com tipagem, testes e documentação sincronizadas.
- [x] Preservar o layout ABI de `BatteryInfo` de `tyrus:os` na tabela global do codegen sem remover os campos web dos metadados de exportação, com regressão coberta por `a_native_interface_keeps_the_field_order_the_runtime_agrees_on`.
- [x] Dar identidade interna não ambígua a `BatteryInfo` de `tyrus:web` quando coexistir com `BatteryInfo` de `tyrus:os`, preservando os nomes públicos, a resolução de campos por alias e o layout ABI do sistema; cobrir os layouts do codegen e a análise de ambas as interfaces com testes focados.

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
- [x] Associar `createWebSocket`, `createWorker` e `createWorkerPool` ao proprietário ativo; encerrar conexões e workers, incluindo os ocupados, tornar inativo o sender de worker e resolver tarefas do pool como `Err(WebError)` no descarte ou quando nenhum worker puder ser criado, com teste focado.
- [x] Restaurar owner, limite de erros e contexto de suspense nos callbacks de mensagens de WebSocket, SSE e Worker, ignorar mensagens depois do descarte e associar `onCleanup` chamado nesses callbacks ao owner de criação, com teste focado.
- [x] Encerrar as tracks retornadas por `getUserMedia` e `getDisplayMedia` antes de retornar o booleano de aquisição, evitando deixar câmera, microfone ou captura ativos sem entregar o fluxo ao chamador; documentar o contrato e cobrir os dois caminhos com teste de runtime.
- [x] Vincular callbacks pendentes de `requestAnimationFrame` e `requestIdleCallback`, conexões `createEventSource`, animações `animateElement`, contextos `createSpatialAudio` e anúncios acessíveis ao owner; encerrar recursos ao descartar e liberar registros quando callbacks terminarem, com teste focado.
- [x] Auditar e vincular `createBroadcastChannel`, `createSharedWorker`, `createWebSocketClient`, `runWorkerTask`, `createWorkerTaskQueue`, observers de interseção, redimensionamento e mutação e trackers de visibilidade ao owner ativo; encerrar recursos, resolver tarefas pendentes com `Err(WebError)`, restaurar contextos dos callbacks, ignorar eventos tardios e validar descarte manual e do owner com testes focados.
- [x] Fazer `createLongPressListener` aceitar atraso zero, cancelar o temporizador em movimento e cancelamentos de toque/ponteiro, e remover listeners no descarte do owner; validar com teste focado do runtime.
- [x] Fazer `createClickAwayListener` respeitar caminhos de evento compostos em Shadow DOM e resolver o alvo uma vez; validar cliques internos, externos e descarte.
- [x] Fazer `createFocusTrapContainer` focar inicialmente um descendente, manter Tab/Shift+Tab dentro do contêiner, tratar a ausência de descendentes focáveis e restaurar foco e atributos temporários no descarte; validar com teste focado do runtime.
- [x] Fazer `windowSize` e `windowScroll` assinar eventos somente dentro de owners ativos, compartilhar um listener de `resize` e um de `scroll` entre todos os getters, preservar atualizações reativas por owner e remover cada listener após o último descarte; testar assinaturas duplicadas, atualização concorrente e descarte parcial/final, e documentar a semântica nos três locales.
- [x] Compartilhar os listeners `online` e `offline` entre subscriptions de `onOnlineChange`, restaurar o owner e os contextos capturados nos callbacks, preservar o disposer manual fora de owners e verificar que `onCleanup` registrado dentro do callback roda no descarte; cobrir múltiplos owners e documentar nos três locales.
- [x] Remover `__tyrus_signal_registry` se não houver uso definido, ou limitar sua retenção e documentar sua finalidade.
- [x] Cobrir com testes a troca de dependências condicionais, descarte de itens `For`, desmontagem de rota e portal, descarte repetido e ausência de novas execuções em um ramo removido.
- [x] Cobrir no Chrome real atualização DOM por click handler e signal, descarte da DOM e do estado local de uma rota ao navegar, inércia de eventos sobre nós removidos e montagem com estado local novo ao retornar; APIs sujeitas a permissões permanecem descritas na matriz da Fase 5 e fora do harness.

### Fase 2: Semântica reativa consistente e controle de fluxo

- [x] Definir `computed` como eager, com avaliação inicial e atualizações síncronas, e cobrir esse contrato com teste de regressão e documentação nos três idiomas.
- [x] Implementar reconciliação keyed em `For` com `keyBy` de propriedade própria, preservação e movimentação de slots, validação de chaves únicas, descarte de owners removidos/alterados e fallback vazio, com teste focado.
- [x] Avaliar o getter `each` de `For` dentro do effect de reconciliação para que listas alimentadas por signals assinem e atualizem a ordem, com teste de getter reativo e regressão de navegação em Chrome.
- [x] Fazer `Resource.mutate(value)` cancelar a requisição em andamento quando possível, gravar o valor como sucesso, limpar o erro, encerrar o estado pendente e ignorar a resposta antiga; tornar chamadas após descarte inertes e cobrir concorrência, refetch posterior e descarte com teste focado.
- [x] Implementar diff recursivo da árvore DOM de VNodes keyed para preservar identidade de nós HTML compatíveis, estado local do componente keyed, foco, seleção e handlers quando os dados ou a ordem mudarem; substituir slots reativos, refs, bindings e nós incompatíveis para manter os effects associados ao elemento correto, com testes focados de runtime e Chrome.
- [x] Reexecutar linhas keyed quando as props do item ou do índice mudarem, preservando owner e signals locais por instância, reutilizando raízes compatíveis sem refs/bindings/propriedades reativas, atualizando handlers e mantendo foco/seleção também quando a raiz é substituída; exigir a mesma ordem de chamadas a `signal()` e cobrir o descarte com regressão.
- [x] Preservar o foco e a seleção do controle ativo ao substituir uma raiz de tag diferente, restaurando o nó pelo caminho dos filhos e o intervalo quando o novo nó aceita seleção; cobrir o fallback de compatibilidade no teste keyed.
- [x] Verificar em Chrome a rota de listas do exemplo: marcar uma linha keyed, inverter a ordem e confirmar a preservação do signal local, do handler, do índice atualizado e da ordem dos itens.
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
- [x] Fazer `transition` e `startTransition` cederem uma tarefa do event loop do navegador antes de invocar callbacks, manter o estado pendente ativo durante callbacks síncronos e Promises, restaurar owner/boundaries capturados, cancelar a execução agendada no descarte do owner e resolver sua Promise sem efeitos tardios; preservar execução imediata fora do browser e cobrir dispatch, rejeições e descarte com testes.
- [x] Expor `sanitizeHtml` com cópia por allowlist de elementos e atributos, remoção de elementos executáveis, handlers, estilos inline e URLs inseguras; documentar o uso com `unsafeRawHtml`, integrar ao exemplo e cobrir os filtros de HTML com teste focado.
- [x] Tornar `createForm` seguro contra chaves de protótipo, completar ações para envio, tocar todos os campos e limpar erros, preservar nomes repetidos e metadados de arquivos em `getFormData`, corrigir limites numéricos de validadores e cobrir os contratos com testes focados e documentação nos três locales.
- [x] Implementar `<VirtualFor>` com janela de altura fixa, identidade keyed obrigatória, overscan, espaçadores de scroll, índice original, descarte de listeners e cobertura de scroll em 10.000 itens; documentar props e limitações nos três locales.
- [x] Endurecer `calculateVirtualWindow` contra scroll além do conteúdo, valores negativos, fracionários e aritmética acima de i32; validar coleções vazias e limites de pixel com testes de runtime e documentar a saturação.
- [x] Tornar o contêiner de `<VirtualFor>` navegável por teclado com setas, Page Up/Down e Home/End; limitar o manejo ao próprio contêiner e remover scroll/keydown listeners no descarte, com testes de DOM e documentação nos três locales.
- [x] Integrar `.env` ao bundle web com substituição em build-time somente para variáveis declaradas `TYRUS_PUBLIC_*`, precedência do ambiente do build respeitando `security.envSealed`, validação de tipo/decorators, rejeição de acessos privados e teste no projeto `../tyrus-web`; documentar que todo valor público fica visível no bundle.

### Fase 3: Carregamento de rotas sob demanda e divisão em chunks

- [x] Preservar no `Program` os módulos Tyrus visitados, caminhos relativos ao projeto, arestas de imports estáticos, classificação de imports só de tipo, intervalos contíguos dos itens de cada módulo no programa achatado e mapeamentos determinísticos de exports para símbolos renomeados; cobrir resolução, segmentação, exports e classificação com teste focado.
- [x] Gerar `module-graph.json` determinístico em `target/web/`, no diretório de artefatos do build e em `dist/`, com o entry, imports resolvidos, faixas de itens e exports de cada módulo; cobrir conteúdo, ordenação estável e ausência de caminhos absolutos.
- [x] Manter no manifesto o grafo de imports estáticos por módulo e uma lista `dynamicImports` da entrada `app.js` aos módulos e chunks de rota sob demanda, preservando a análise semântica compartilhada do compilador; validar conteúdo e destinos com teste focado.
- [x] Definir a divisão automática de módulos exportados por rotas como API do build, com estados internos de carregamento, valor exportado, falha e nova tentativa; expor preload opt-in por `prefetch` booleano de `LinkProps` e `NavLinkProps`, com tipagem, testes focados e documentação nos três locales.
- [x] Preservar componentes exportados por módulos importados e usados em `Route.component` como fronteiras de chunk, removendo seus itens do bundle inicial.
- [x] Emitir chunks JavaScript com nomes versionados pelo caminho, export e conteúdo do módulo, escrever em `target/web/chunks/`, artefatos e `dist/chunks/`, e listar módulos, exports, arquivos, CSS associado e imports dinâmicos no manifesto versão 3.
- [x] Manter o runtime reativo e os módulos compartilhados em `app.js`; chunks importam os símbolos compartilhados do entry e não duplicam o runtime.
- [x] Emitir CSS escopado de páginas de rota em arquivos de conteúdo versionado junto dos chunks JavaScript e carregar ambos apenas quando a rota for renderizada; manter estilos globais e de módulos compartilhados no CSS inicial.
- [x] Exibir fallback durante o download e erro recuperável com ação de nova tentativa se um chunk falhar ou estiver indisponível.
- [x] Adicionar `prefetch={true}` opcional em `Link` e `NavLink` para carregar a rota ao passar o ponteiro ou receber foco, compartilhar a Promise com a navegação e manter o preload desativado por padrão, com teste de runtime e documentação nos três locales.
- [x] Fazer `tyrus dev` servir chunks e folhas CSS de `target/web/` e reconstruir o conjunto quando arquivos `.tyr` ou `.css` mudarem, com teste de resolução de artefatos e watcher atualizado.
- [x] Publicar revisões de `app.js` e `app.css` somente após um build bem-sucedido de `tyrus dev`: recarregar a página quando o JavaScript mudar (inclusive classes Tailwind no `.tyr`), atualizar só o link da folha quando apenas o CSS mudar e recarregar a página como fallback se o link não existir; verificar os três caminhos com testes comportamentais.
- [x] Documentar o formato do manifesto, referências relativas para publicação em subdiretórios, nomes de chunks com fingerprint, revalidação recomendada para app/manifesto e ausência atual de configuração de base e cache offline; confirmar os caminhos relativos nos emissores e sincronizar os três locales.
- [x] Testar no Chrome real a atualização de um nó DOM por click handler e signal, confirmar que a carga inicial não inclui chunks de rotas não visitadas, que hover prefetch e navegação compartilham cada chunk JavaScript e CSS e que falhas de download mostram retry e uma nova tentativa renderiza a rota; HTTP cache de produção permanece fora deste harness.
- [x] Verificar o projeto `../tyrus-web`: suas páginas de rota existentes geraram 11 chunks separados em `dist/chunks/`, e o manifesto permite conferir cada arquivo; nenhum código adicional é necessário para ativar o carregamento sob demanda.

### Fase 4: Inspetor reativo no navegador para desenvolvimento

- [x] Expor o runtime instrumentado e o endpoint do inspetor somente quando `tyrus dev` solicita instrumentação, mantendo a instrumentação fora do bundle e o endpoint indisponível em produção, com teste de emissão dos dois perfis.
- [x] Implementar o painel flutuante em Shadow DOM, com atalho `Alt+Shift+Y` e sem ocupar o layout normal da aplicação.
- [x] Mostrar signals, valores computed, effects ativos, valores redigidos por padrão, execuções, duração, dependências e owner no inspetor; cobrir valores e estado com teste de execução do runtime instrumentado.
- [x] Registrar IDs de signals lidos por cada execução de effect e exibir a cadeia de dependências e os eventos de execução no painel; validar uma cadeia `signal` → `computed` → `effect` em teste de runtime.
- [x] Registrar em linha do tempo atualizações de signals com origem identificada, valor anterior e novo redigidos, e execuções de effects com duração.
- [x] Exibir caminho do bundle, linha e coluna de criação para signals e effects no inspetor quando a stack do navegador estiver disponível; validar a coleta em runtime e a apresentação segura no painel.
- [x] Expor owners e eventos de criação/descarte de escopos e listar resources ativos com estado, valor redigido e owner.
- [x] Sinalizar mudanças nas dependências dinâmicas, loops reativos, valores computed recalculados sem mudança observável e effects que permanecem ativos sem owner válido, com avisos visíveis na linha do tempo e teste da troca de dependências.
- [x] Adicionar filtros por componente, rota, tipo de nó e busca textual por IDs, nomes, rotas e dependências; testar as opções e seletores do painel.
- [x] Gerar source maps versionados para `app.js` e chunks lazy, mapear posições do bundle para arquivos, linhas e colunas de origem Tyrus no inspetor e publicar os mapas apenas no build instrumentado; validar emissão, resolução no runtime e os dois caminhos no Chrome.
- [x] Desativar coleta e leitura de source mappings em builds sem instrumentação, com teste garantindo que o caminho normal não acumule posições.
- [x] Manter a coleta apenas no browser, limitar a linha do tempo a 500 eventos e redigir strings e objetos em vez de armazenar seu conteúdo completo.
- [x] Oferecer um modo sem painel flutuante em uma janela separada servida apenas pelo servidor de desenvolvimento, mantendo a conexão de snapshot com a janela da aplicação; verificar janela, conexão e viewport no Chrome real.
- [x] Testar a cadeia conhecida `signal` → `computed` → `effect`, dependências e valores observados, além de confirmar que o descarte continua impedindo execuções posteriores.

### Fase 5: Documentar e demonstrar os contratos implementados

- [x] Tornar `createContext` reativo via signal e implementar `createStore` como proxy profundo para objetos simples e arrays, com tracking de leituras, mutações, setter por valor em batch e proteção contra valores iniciais incompatíveis e poluição de protótipo; permitir mutação profunda de bindings capturados por closures no borrow checker; cobrir nested state, arrays, context, descarte e captura em testes, corrigir os tipos e documentar limitações nos três locales.
- [x] Separar `For` como funcionalidade com assinatura e exemplo, documentar `ForProps` como tipo próprio e transformar o catálogo em índice para páginas individuais de tipo nos três locales.
- [x] Garantir que `tyrus build --release` compacte JavaScript e CSS de `dist/` sem alterar literais, com testes focados para comentários, separadores, regex, template literals e strings CSS.
- [x] Revisar a linguagem dos exemplos e de `web.md` para não prometer transições agendadas nem modo offline criado apenas por Cache Storage; compilar o projeto de exemplo e manter pendentes as afirmações que ainda carecem de cobertura específica.
- [x] Adicionar ao `../tyrus-web` uma página pequena de depuração que mostra o inspetor, uma computação derivada, uma lista por chave e uma rota carregada sob demanda; validar a geração do chunk dedicado e dos estilos da página.
- [x] Emitir no runtime os estados visíveis de carregamento e erro da rota com ação local de nova tentativa, sem usar serviços externos; verificar no Chrome falha recuperável e nova tentativa.
- [x] Documentar manifesto, layout `app.js`/`chunks/`, referências relativas para subdiretórios, fingerprints e política recomendada de cache; registrar que Tyrus ainda não oferece configuração de caminho-base nem service worker/cache offline.
- [x] Publicar nos três locales uma matriz inicial para APIs de navegador sujeitas a permissões, contexto seguro e ativação do usuário, com referências à documentação da plataforma; identificar o Chrome 157.0.8103.78 como navegador usado no harness e declarar quais capacidades não foram testadas.
- [x] Adicionar um teste de inventário que percorre todas as funções públicas de `tyrus:web` e verifica assinatura tipada e target exportado pelo runtime; concluir a cobertura comportamental das funções públicas e registrar separadamente os limites das APIs que exigem permissões e hardware.
- [x] Cobrir comportamentalmente utilitários públicos de URL/rota, DOM, formatação, criptografia e capacidades do dispositivo em um teste de runtime; fazer `matchRoute` tratar escapes percentuais malformados como ausência de correspondência e documentar o contrato nos três locales.
- [x] Cobrir os helpers `idbSet`, `idbGet`, `idbDelete`, `idbClear`, `idbGetAllKeys` e `idbCount` com teste de runtime para uso da mesma loja, encerramento das conexões, CRUD, chaves, contagem e fallbacks sem IndexedDB.
- [x] Migrar `cryptoDigest`, `compressString` e `decompressString` para `Promise<Result<string, WebError>>`, distinguir API/formato sem suporte de dados inválidos e falhas, documentar códigos estáveis nos três locales e testar sucesso, round-trip, payload inválido e formato não suportado.
- [x] Migrar `requestPointerLock` para `Promise<Result<boolean, WebError>>`, distinguir suporte ausente, seletor inválido, alvo ausente e ativação negada, documentar códigos estáveis nos três locales e cobrir sucesso e falhas com teste de runtime e de tipo.
- [x] Migrar `playAudio` para `Promise<Result<void, WebError>>`, distinguir suporte ausente, URL inválida, autoplay negado, formato incompatível e falhas de reprodução, preservar o cleanup do owner e `stopAllAudio`, e cobrir sucesso, falha e tipagem nos testes e na documentação trilíngue.
- [x] Migrar `cryptoHmacSha256` para `Promise<Result<string, WebError>>`, retornar código estável quando Web Crypto estiver ausente ou a assinatura falhar, documentar a assinatura e os códigos nos três locales e testar o vetor HMAC conhecido, ausência da API e tipagem.
- [x] Cobrir localStorage, sessionStorage, stores persistentes, cookies codificados, Cache Storage e cota com testes comportamentais para CRUD, nomes especiais, escapes inválidos, falhas de quota e APIs ausentes.
- [x] Cobrir metadados e detecção de capacidades do navegador para APIs presentes e ausentes; substituir valores inventados de tela, rede, memória, CPU, idioma e user agent por sentinelas de desconhecido e documentar que `isLowPowerMode` só reflete a preferência de movimento reduzido.
- [x] Testar os estados conectados e ausentes de `isOnline` e `isOnlineConnection`, além dos metadados de tela, rede, idioma, foco, memória, CPU e capacidades, incluindo os sentinelas documentados.
- [x] Testar utilitários textuais e de cor para Base64 UTF-8, escapes inválidos, decodificação de entidade em uma passagem, limite total de truncamento, acentos em slugs e validação estrita de cores hexadecimais.
- [x] Testar `createIndexedDbClient` em CRUD, ações inválidas sem abrir conexão, falhas ao abrir/transacionar como `Err(WebError)`, fechamento das conexões em sucesso/erro/aborto, upgrade de banco preexistente sem a store solicitada e retry após conflito de versão concorrente.
- [x] Migrar Wake Lock, notificações, Web Share e WebRTC de fallbacks ambíguos para `Promise<Result<..., WebError>>`, com códigos estáveis e testes de sucesso, cancelamento, payload inválido e ação inválida.
- [x] Demonstrar `idbSet`, `idbGet`, `idbDelete`, `idbClear`, `idbGetAllKeys` e `idbCount` na página Device do exemplo e verificar no Chrome o round-trip, a listagem, a contagem, a remoção, a limpeza e o estado vazio.
- [x] Corrigir o escopo de cookies para comparar nomes codificados literalmente, codificar valores, implementar a ação `has` como `"true"`/`"false"` e retornar fallbacks em valores malformados ou storage negado.
- [x] Implementar medidor de microfone com amostras RMS, espectro conectado à entrada, parada explícita por ID e descarte de faixas e AudioContext; testar permissão negada, resposta após descarte, limites do FFT e idempotência, documentar nos três locales e demonstrar na página DOM de `../tyrus-web`.
- [x] Cobrir os helpers DOM de classes, atributos, texto, valores, CSS variables, geometria e scroll com mocks de elementos, verificando mutações, valores observados e fallbacks quando o DOM está ausente.
- [x] Cobrir clipboard, compartilhamento, notificações, badges, vibração e wake lock em sucesso, negação de permissão e ausência das APIs do navegador.
- [x] Cobrir histórico, parâmetros de URL, fragmento, recarga, foco, blur, impressão e entrada/saída de fullscreen com efeitos observáveis e fallbacks quando DOM/window não existem.
- [x] Cobrir medições, captura, redimensionamento e recorte de imagens/canvas, cores dominantes, screenshots e fallbacks para imagens inválidas, canvas ausente e pixels contaminados por origem cruzada.
- [x] Cobrir permissões, registro e remoção de service worker, estado de bateria e sendBeacon em sucesso, rejeição, falha síncrona e ausência das APIs.
- [x] Cobrir percentis nearest-rank, valores não finitos, distância geográfica, escapes de URI, HTML, cores, CSS e metadados da página com testes de borda e fallbacks sem DOM.
- [x] Reutilizar um único AudioContext para síntese, rastrear e encerrar osciladores pelo `stopAllAudio`, liberar a reprodução criada por `playAudio` no descarte do owner e testar reuso, retomada, falha de autoplay e parada completa.
- [x] Demonstrar em `../tyrus-web` a parada explícita da reprodução e dos osciladores sintetizados.
- [x] Cobrir aliases reativos, atualização de stores, contexto, histórico com undo/redo, snapshots restauráveis e transições de máquina de estados com um teste de runtime comportamental.
- [x] Cobrir descarte de listeners de clique externo, hover e atalhos; inicialização de `createSyncedStore` pelo valor persistido ou inicial; sincronização por BroadcastChannel e pelo evento `storage`; e callbacks inertes após o descarte do owner.
- [x] Cobrir lazy images, diálogos modais, skeletons, download de Blob, revogação de URL temporária e atualização de favicon com mocks observáveis de DOM.
- [x] Fixar por teste os contratos de `batch`, `untrack`, `watch` e `createPrevious`, incluindo agrupamento de notificações, leitura sem dependência e valores anterior/atual.
- [x] Corrigir e testar `createAdaptiveRate` para não recriar timers depois do descarte enquanto uma consulta de bateria está pendente, e documentar sua regra real de intervalo de 2,5 vezes quando a bateria está abaixo de 20% e descarregando.
- [x] Cobrir as APIs de viewport, seleção, reset de formulário, scroll, pointer lock, largura de scrollbar e fallback de refresh rate; fazer `getDeviceCpuCores` retornar o sentinela documentado `0` quando `navigator.hardwareConcurrency` está ausente.
- [x] Cobrir anúncios acessíveis, speech synthesis, lista de vozes, cópia e listener do clipboard, `beforeunload`, ciclo de visibilidade, atalhos e BroadcastChannel, incluindo descarte e callbacks tardios.
- [x] Testar `loadWasm` com módulo executável real, resolução de nomes simples e caminhos relativos, alias limpo e nome bruto do export Tyrus, HTTP 404, falha de rede e binário inválido; erros recuperáveis são entregues como `Err(WebError)`.
- [x] Cobrir posição geográfica, orientação de tela, UUID e HMAC, carregamento e detecção de fontes, capacidades de Picture-in-Picture, Screen Wake Lock, Web Share e EyeDropper, leitura de uso de memória e limpeza segura de campos.
- [x] Cobrir geometria de popover, drag, zoom por roda e pinch, pan/zoom, destaque de texto, ripples e alternância de classe, incluindo remoção dos handlers.
- [x] Cobrir ResizeObserver, IntersectionObserver, MutationObserver, media queries, scroll progress, scroll spy, movimento do dispositivo, URLSearchParams e estado do histórico, verificando eventos e descarte.
- [x] Cobrir leitura de arquivos arrastados, zona de drop, prevenção de eventos padrão, download com URL temporária e serialização de formulários com campos repetidos.
- [x] Cobrir dispatchers debounce/throttle, ciclo idle/active, long press, swipe, saída pelo topo da página, telemetria de interação e contenção de foco por Tab, verificando cancelamento de timers e listeners.
- [x] Cobrir medições de FPS por animação, fallback e cancelamento de `requestIdleCallback`, amostras de largura de banda, carregamento infinito sem chamadas concorrentes e exibição/ocultação de hover cards com descarte completo.
- [x] Cobrir primeira atualização de spring, conclusão determinística de tween linear, cálculo de janelas virtualizadas, transformações tilt, eventos de movimento sob pointer lock e cancelamento de animações ao descartar o owner.
- [x] Evitar callbacks tardios após descartar reconhecimento de fala ou scanner de códigos de barras; testar abertura do EyeDropper, solicitação de permissão para notificações e compartilhamento nativo em sucesso e cancelamento.
- [x] Encerrar as tracks do stream capturado por `createCanvasRecorder` ao concluir a gravação, com teste do Blob resultante, da URL e da parada das tracks.
- [x] Cobrir `inViewport` com notificação do observer e descarte, prefetch no hover com cancelamento de listeners, contenção de foco por Tab, execução de worker com serialização e encerramento, além dos aliases `useLocation` e `useParams`.
- [x] Cobrir `createKeyframeAnimation` nos comandos play/pause/reverse/finish/cancel, ordenação por drag-and-drop, leitura estruturada de controles de gamepad e lock/unlock/rejeição de orientação de tela.
- [x] Cobrir `createAudioVisualizer` com leitura de frequências, desenho e fechamento do AudioContext; cobrir `createFpsMeter` com atualização em frame e cancelamento; cobrir `createPeerConnection` em oferta, resposta, eventos ICE/track, aplicação de descrições e fechamento.
- [x] Concluir a auditoria do catálogo: todas as 402 funções exportadas têm teste comportamental com referência direta, e o teste de inventário verifica assinaturas tipadas e targets de runtime para os 433 exports públicos.
- [x] Marcar o catálogo como concluído após a auditoria das 433 exportações públicas, com assinaturas e targets validados pelo inventário e testes comportamentais presentes para as 402 funções.

### Fase 6: Prioridade imediata: corrigir o CSS escopado e modularizar a implementação

O CSS escopado, a modularização inicial, a emissão de `match` e a migração das APIs recuperáveis de navegador para `Result` foram concluídos. Os arquivos extraídos permanecem abaixo do limite de 3.000 linhas e o harness Chromium cobre rotas, chunks, prefetch, retry e inspetor. Permanecem como validação manual de release a matriz de navegadores/dispositivos para APIs que exigem permissões ou hardware, além das limitações CSS registradas na revisão abaixo.

- [x] Corrigir o escopo CSS para gerar identificadores estáveis a partir do caminho normalizado do módulo, evitar colisões entre componentes com o mesmo nome-base e manter uma gramática limitada que rejeita sintaxes não suportadas com diagnóstico; cobrir `:is()`, `:not()`, listas de seletores aninhadas, at-rules, comentários, keyframes, referências de `animation`/`animation-name` e seletores globais com testes, documentar os limites nos três locales e validar o resultado no `../tyrus-web`.
- [x] Dividir `crates/tyrus-core/src/web/web.rs` e `src/main/build/web.rs` em módulos coesos por subsistema, preservando a API pública, os targets de runtime, a ordem e o conteúdo dos artefatos; manter cada arquivo Rust dentro do limite de 3.000 linhas, manter funções dentro do limite de 300 linhas salvo exceções registradas, migrar os testes relevantes junto dos módulos e validar o workspace e o projeto `../tyrus-web`.
- [x] Emitir `match` com padrões `Ok` e `Err` no target web, preservar bindings e guards e executar os dois ramos depois de `await` em teste do JavaScript gerado e no harness de navegador do exemplo.
- [x] Emitir e executar no target web padrões de tupla, objeto, array com rest no meio, faixa numérica e `Ok`/`Err`; declarar bindings antes de avaliar guards e garantir que um guard falso permita avaliar o braço seguinte.
- [x] Emitir enums algébricos no target web como valores tagged, preservar construtores unitários, posicionais e struct, e extrair payloads posicionais ou nomeados em `match`; cobrir execução do JavaScript gerado para as três formas de variante.
- [x] Completar a emissão no target web para padrões de tupla, objeto, array, enum algébrico, faixa e alternância; alternativas sem bindings são emitidas como condições combinadas e alternativas que declaram bindings são rejeitadas com `E0658`, sem permitir ramos silenciosamente falsos; cobrir os casos suportados com testes de runtime.
- [x] Preservar blocos balanceados entre chaves em valores de propriedades CSS customizadas, incluindo aninhamento e ponto e vírgula sem quebrar a reescrita de declarações `animation`; cobrir também regras de estilo aninhadas com expansão de `&`, descendentes implícitos, listas de seletores, grupos de mídia, limite de profundidade e limite de expansão, corrigindo a classificação de `@starting-style` para que receba escopo tanto na raiz quanto dentro de regras de componente, preservando comentários CSS e ignorando dois-pontos em comentários durante a reescrita de `animation`/`animation-name`, e mantendo explícitos os erros para at-rules de declaração aninhadas não suportadas.

### Fase 7: Segurança e consistência do runtime assíncrono

A auditoria do contrato assíncrono alinhou o alias `Resource<T>` com o acessor chamável e seus estados, cobriu requisições obsoletas e descarte, e agora testa boundaries aninhados e Promises rejeitadas em effects. `ErrorBoundary` interno preserva o fallback durante atualizações reentrantes do slot reativo.

- [x] Tornar explícita a fronteira de segurança do HTML cru renomeando a API pública para `unsafeRawHtml`; integrar a assinatura ao compilador, atualizar o exemplo e os três locales, e testar a sanitização de scripts, atributos de evento, SVG e URLs. A API aceita `string` comum por compatibilidade de representação, mas o prefixo `unsafe` e a documentação tornam a fronteira visível, enquanto `sanitizeHtml` permanece a etapa necessária para conteúdo não confiável.
- [x] Completar os contratos de `Resource` e `Suspense`: alinhar tipos públicos e estados com o runtime, definir com testes boundaries aninhados, descarte durante requisição e o comportamento de resolução/rejeição de Promises de effects, validar no navegador e documentar a diferença entre Promise rejeitada e `Result::Err` nos três locales.
- [x] Expor `Resource.cancel()` como cancelamento manual explícito: abortar quando `AbortController` estiver disponível, invalidar resultados tardios, limpar `loading`, publicar o estado `"cancelled"`, preservar o último valor e permitir nova chamada a `refetch`; validar runtime e tipagem, documentar nos três locales e preservar a semântica de descarte do owner.
- [x] Dar suporte seguro ao registro de cleanup após `await` por API explícita de owner; o segundo argumento de `createRoot` registra no owner capturado sem contexto global compartilhado e executa imediatamente limpezas tardias após o descarte, com testes de owners concorrentes e descarte, e documentação nos três locales.
- [x] Fixar por testes de runtime que componentes keyed de `<For>` preservam identidade DOM, estado local, handlers e owners enquanto atualizam props e índice, e que `<Show>`, `<Switch>` e `<Dynamic>` descartam effects e cleanups ao trocar de ramo; documentar nos três locales que os ramos condicionais remontam com estado local novo e itens sem chave usam a posição como identidade.
- [x] Preservar instâncias, signals locais e owners de componentes de função aninhados dentro de itens keyed de `<For>` quando as props do componente pai mudarem; remontar quando o tipo/posição de percurso mudar, descartar exatamente uma vez ao remover o item e cobrir identidade DOM, handlers, cleanup e estado local em testes de runtime e no harness Chrome.
- [x] Completar a validação da política de owners no browser real, cobrindo troca e retorno de ramos de `<Show>`, `<Switch>` e `<Dynamic>`, além de reordenação e remoção de itens keyed, identidade DOM, estado local, atualização de props e descarte de listeners, e registrar a execução no harness do projeto de exemplo.

### Fase 8: Renderização, navegação e capacidades do navegador

- [x] Definir `renderToString` como serialização HTML estática síncrona, sem integração com requisições `tyrus:http`, espera de recursos, marcadores de hidratação ou adoção de DOM; alinhar a documentação nos três locales e fixar por teste que `<Suspense>` não espera recursos pendentes.
- [x] Implementar captura do restante de segmentos por wildcard terminal, caminhos-base de `Router`, preservar query/hash em `location()` e validar por teste de runtime navegação voltar/avançar, parâmetros wildcard, URLs de links, descarte de owners e listeners; documentar esses contratos nos três locales.
- [x] Completar o roteador com outlets em múltiplos níveis; cobrir rotas aninhadas, combinações de parâmetros, serialização estática e descarte dos owners em teste de runtime, validar três níveis de outlets, parâmetros herdados e desmontagem no Chrome real do projeto de exemplo, e documentar configuração e limites nos três locales.
- [x] Migrar `clipboardWriteText`, `clipboardReadText`, `copyToClipboard`, `readFromClipboard`, `requestNotificationPermission` e `queryPermission` para `Promise<Result<..., WebError>>`; distinguir API ausente, contexto inseguro, permissão negada, cancelamento, nome inválido e falha transitória, validar os contratos por testes de runtime e tipo, atualizar o exemplo quando aplicável e documentar ativação do usuário e contexto seguro nos três locales.
- [x] Migrar `copyElementText` e `clipboardWriteBlob` para `Promise<Result<boolean, WebError>>`; retornar erros estáveis para seletor inválido, elemento ausente, falta de suporte, contexto inseguro, permissão negada, cancelamento e falha transitória, cobrir os principais caminhos de sucesso e erro por testes de runtime e tipo, e documentar os códigos nos três locales.
- [x] Migrar `getCurrentPosition`, `getBattery`, `requestWakeLock`, `releaseWakeLock`, `registerServiceWorker` e `unregisterServiceWorker` para `Promise<Result<..., WebError>>`; remover sucessos falsos e valores padrão que escondiam falhas, classificar suporte ausente, contexto inseguro, permissão, timeout, cancelamento e falhas transitórias, cobrir sucesso e erro nos testes de runtime e de tipo, e documentar os códigos estáveis nos três locales.
- [x] Migrar `requestFullscreen` e `exitFullscreen` para `Promise<Result<void, WebError>>`; distinguir API indisponível, contexto inseguro, cancelamento e falha de entrada/saída, e cobrir e documentar os resultados nos três locales.
- [x] Migrar `share`, `setAppBadge` e `clearAppBadge` para `Promise<Result<void, WebError>>`; retornar falhas de suporte, contexto seguro, permissão, cancelamento e execução com códigos estáveis, e validar sucesso, cancelamento, suporte ausente e falha de escrita nos testes de runtime e na documentação dos três locales.
- [x] Migrar `cachePut`, `cacheMatch` e `cacheDelete` para `Promise<Result<..., WebError>>`; preservar `""` para cache miss e `false` para delete miss, distinguir API ausente, contexto inseguro e falhas de abertura/leitura/gravação/remoção, e validar no runtime, no type checker, nos três locales e no exemplo.
- [x] Migrar `idbSet`, `idbGet`, `idbDelete`, `idbClear`, `idbGetAllKeys` e `idbCount` para `Promise<Result<..., WebError>>`; preservar cache miss como `Ok("")`, expor códigos estáveis para suporte ausente, falha ao abrir e falha/aborto de transação, e validar sucesso, erro, assinatura, documentação e o exemplo.
- [x] Migrar `getUserMedia` e `getDisplayMedia` para `Promise<Result<boolean, WebError>>`; diferenciar suporte ausente, contexto inseguro, permissão negada, cancelamento e falha da solicitação, parar todas as tracks adquiridas, preservar os requisitos de ativação do usuário e testar resultados e liberação das tracks.
- [x] Migrar `getStorageEstimate`, `isStoragePersisted` e `requestStoragePersistence` para `Promise<Result<..., WebError>>`; distinguir contexto inseguro, suporte ausente e falhas de consulta/solicitação, preservar `Ok(false)` como recusa válida do navegador, testar sucesso e erro, e atualizar a documentação e os tipos.
- [x] Migrar `lockScreenOrientation` e `createScreenOrientationLock` para `Promise<Result<boolean, WebError>>`; distinguir suporte ausente, contexto inseguro, orientação inválida, restrições do contexto de navegação e falhas transitórias, testar os resultados e documentar requisitos de gesto do usuário/tela cheia.
- [x] Migrar `resizeImage` e `cropImage` para `Promise<Result<string, WebError>>`, classificar falhas de suporte, decodificação, dimensões, limites do recorte, criação do canvas, transformação e codificação, impor limites de memória previsíveis, testar sucesso e falhas e documentar os contratos nos três locales.
- [x] Migrar a ação retornada por `createCanvasRecorder` para `Promise<Result<string, WebError>>`, validar seletor, MIME, ação e transições de estado, compartilhar o resultado entre chamadas concorrentes de `stop`, rejeitar novos inícios durante a finalização, encerrar recorder e tracks no descarte do owner, testar sucesso/falhas/descarte e documentar códigos e revogação de URLs blob nos três locales.
- [x] Padronizar as falhas recuperáveis das APIs de navegador em `Result` e `WebError` com códigos estáveis para suporte ausente, contexto inseguro, permissão, cancelamento, validação e falhas transitórias; documentar ativação do usuário e requisitos por API, expor handles de cancelamento onde necessários e cobrir sucesso, erro e descarte por testes de runtime e tipo.
- [x] Alinhar `loadWasm<T>` a `Promise<Result<T, WebError>>`, expor o argumento opcional de imports personalizado, garantir que falhas de URL, suporte, HTTP, cancelamento, rede e instanciação cumpram a Promise com códigos estáveis, preservar os imports `env` padrão junto dos customizados e cobrir o contrato no runtime, type checker, LSP, documentação trilíngue e projeto `../tyrus-web`.
- [x] Preservar interfaces nomeadas e seus membros chamáveis ao extrair payloads `Ok`/`Err` de `Result`, em vez de reduzir a interface para um objeto estrutural sem assinaturas; cobrir chamadas de função em teste semântico e compilar o exemplo WebAssembly real.
- [x] Atualizar `../tyrus-web`: solicitar permissão antes de disparar notificações, exibir erros de capacidade/permissão e descartar wake locks, gravações, listeners, URLs temporárias, medidor de microfone e reprodução de áudio ao desmontar as páginas; simplificar o contador e demonstrar cleanup em `createRoot`.
- [x] Confirmar no build de produção que JavaScript e CSS web passam pelo minificador, incluindo os chunks de rota; o build `--release` do exemplo produziu `dist/app.js` com 309.817 bytes frente aos 394.487 bytes do build debug.
- [x] Validar a integração real em Chromium com o smoke test do projeto `../tyrus-web` e executar os 22 testes de browser APIs com capacidades simuladas, cobrindo permissões, clipboard, mídia, orientação, persistência, IndexedDB, service worker, recorder, cancelamento e descarte; a matriz em navegadores e dispositivos adicionais fica como verificação manual de release.

### Fase 9: Diferenciais próprios do tyrus:web

Estas propostas devem aproveitar o compilador, o sistema de tipos, o runtime nativo e os owners reativos do Tyrus. A meta é oferecer contratos mais fortes e uma integração de primeira classe; antes de anunciar exclusividade mundial, pesquisar bibliotecas e frameworks existentes para cada proposta.

- [x] Implementar tarefas assíncronas com escopo reativo e cancelamento estruturado: cada tarefa pertence ao owner que a criou, cancela trabalho descendente quando o owner é descartado, impede resultados obsoletos de atualizar a interface e declara política de concorrência como `latest`, `parallel` ou `queue`; aceitar `Promise<Result<T, E>>`, integrar com `ErrorBoundary` e `Suspense`, e cobrir concorrência, cancelamento, erros e descarte com testes, documentação nos três locales e exemplo executável em `../tyrus-web`.
- [x] Criar o componente `<Task>` sobre tarefas assíncronas proprietárias, com ramos de estado `pending`, `success`, `failure` e `cancelled` via `Switch`/`Match`, acesso tipado ao valor e ao erro, preservação do último valor durante refetch, política explícita de concorrência em `createTask()` e descarte determinístico; integrar o componente ao runtime, compilador, LSP, docs nos três locales e exemplo, com testes dos estados e transições.
- [x] Criar o tipo opaco `SafeHtml` e fazer `sanitizeHtml` produzi-lo; restringir `unsafeRawHtml` para receber somente `SafeHtml`, oferecer `escapeHtmlToSafeHtml` para renderizar texto como texto, validar o contrato no DOM e em `renderToString`, integrar a saída com Trusted Types quando disponível, e cobrir atribuição, propagação, rejeição de strings comuns e objetos forjados com testes, docs nos três locales e exemplo.
- [x] Implementar avisos E3313 de acessibilidade de templates no compilador e no LSP para nomes acessíveis ausentes em controles, associações inválidas entre labels e controles, referências estáticas `aria-*` sem destino dentro da mesma raiz JSX e handlers de interação sem alternativa de teclado; emitir avisos com ranges precisos e help, não inventar Quick Fixes quando o texto ou ID depende da intenção do app, cobrir JSX estático, fragments e referências entre siblings com testes e documentar limites e exemplos nos três locales.
- [x] Avaliar `<Permission>` como boundary reativa para capacidades do navegador; decisão: não fixar um componente público neste ciclo, porque a Permissions API consulta estados, mas a solicitação continua específica de cada capacidade e depende de ativação do usuário, enquanto `queryPermission` e os helpers por capacidade já cobrem a camada de runtime; ver [MDN Permissions API](https://developer.mozilla.org/en-US/docs/Web/API/Permissions_API) e [MDN Using the Permissions API](https://developer.mozilla.org/en-US/docs/Web/API/Permissions_API/Using_the_Permissions_API).
- [x] Avaliar `<SyncBoundary>` para operações offline duráveis; decisão: não incluir uma boundary genérica no núcleo, pois uma outbox precisa de persistência, regras de replay, chave idempotente e política de conflito específicas do servidor, responsabilidades já expostas por ferramentas como [Workbox Background Sync](https://developer.chrome.com/docs/workbox/modules/workbox-background-sync) e [TanStack DB Offline Transactions](https://tanstack.com/db/latest/docs/guides/offline-transactions); qualquer integração futura deve ser um módulo de sync com adaptador explícito, não uma promessa automática de replay seguro.

# Implementação: template web e integração Tailwind

- [x] Manter `web` como target de `tyrus new` e ampliar o template para um starter pequeno com `.env` contendo `TYRUS_ENV=development`, pasta `public/` com o logotipo oficial, página inicial com contador reativo (`+`, `-`, reset), estilos globais e link para a documentação do `tyrus:web`.
- [x] Refinar a página inicial gerada com apresentação responsiva, logo ampliado, layout mais compacto para caber no viewport comum sem scroll, card de contador e card de documentação reduzido, indicadores acessíveis de ambiente/estado e estados de foco; validar JSX e CSS escopado compilando um projeto web gerado.
- [x] Adicionar a pergunta interativa em inglês `Configure Tailwind CSS?` para projetos web, com opção explícita não interativa para testes e automação, e registrar `tailwind: true|false` no `tyrus.json` somente para esse target.
- [x] Baixar o CLI standalone oficial do Tailwind CSS 4.3.5 após `tyrus new --target web` com `tailwind: true` ou automaticamente antes do build de um projeto web configurado manualmente, armazenar no cache do usuário e validar SHA-256, HTTPS, plataforma, tamanho e execução do binário.
- [x] Em falhas recuperáveis de download, exibir o erro e repetir a tentativa após cinco segundos até concluir ou o usuário interromper com Ctrl+C.
- [x] Executar o CLI oficial no build para processar classes de arquivos `.tyr` e HTML, emitir CSS de produção minificado e manter os seletores de CSS escopado no mesmo bundle sem substituir o mecanismo `data-tyr`.
- [x] Manter `../tyrus-web` compilável com `TYRUS_PUBLIC_API_BASE_URL=/`, normalizar seus caminhos de fetch e demonstrar o registro de cleanup depois de `await`; validar o build do exemplo e o smoke test real do navegador.
- [x] Cobrir opções do gerador, conteúdo/layout do starter, compilação do projeto gerado com cache Lucide temporário verificado e offline, validação de `tyrus.json`, invocação Tailwind, retry, checksum e coexistência do CSS escopado com testes focados.
- [x] Documentar `tyrus new --target web`, o campo `tailwind`, preparação automática e retry nos três locales de `docs/`, atualizar README e manter o exemplo gerado executável.

### Fase 10: Coleções de ícones em `tyrus:icons`

- [x] Criar a seção de documentação `tyrus:icons`, separada de `tyrus:web`, com uma página de visão geral e uma página Lucide nos três locales para permitir a inclusão futura de outras coleções.
- [x] Adicionar o módulo nativo `tyrus:icons/lucide` com exports `Minus`, `Plus` e `ScreenShare`, usar `Minus` e `Plus` no scaffold web e emitir somente as definições importadas no bundle.
- [x] Fazer `size` definir largura e altura dos ícones SVG por padrão, manter `width` e `height` explícitos como substituições independentes, usar ícones de tamanho 32 no scaffold, centralizar os botões com CSS e Tailwind e igualar a largura dos cards de contador e documentação.
- [x] Manter os avisos ISC e MIT correspondentes aos ícones derivados do Feather na distribuição do Tyrus, sem copiá-los para o scaffold nem para o `dist` da aplicação.
- [x] Renderizar elementos SVG com `createElementNS`, propagar o namespace para os elementos SVG filhos e definir `class` como atributo SVG, com teste de runtime para namespace e atributos.
- [x] Corrigir os caminhos dos includes do tipo `SafeHtml` nos três locales para que o VitePress resolva `.fragments` a partir da raiz correta de `docs/`.
- [x] Documentar Lucide na seção `tyrus:icons` nos três locales, com link para o catálogo oficial, licença upstream, exemplo de `size` e conversão de nomes kebab-case para PascalCase.
- [x] Definir e tipar os props públicos dos componentes Lucide (`size`, `width`, `height`, `color`, `strokeWidth`, `class`, `ariaLabel` e `ariaHidden`), aplicar defaults e precedência de dimensões, encaminhar classe/cor/traço ao SVG, definir acessibilidade oculta por padrão e documentar o contrato nos três locales com testes.
- [x] Obter e fixar a versão oficial `1.75.0` do pacote `lucide-static`, ler o inventário de metadados do CDN oficial por HTTPS e mapear identificadores Tyrus em PascalCase como `SquareArrowLeftEnter` para `square-arrow-left-enter.svg`, rejeitando slugs ausentes nessa versão.
- [x] Baixar sob demanda somente os SVGs importados, com cache local por versão e permissões restritas no Unix, HTTPS limitado a hosts confiáveis, verificação de pacote, versão, MIME, tamanho e SHA-256 conforme o índice HTTPS, limite de resposta e tentativas recuperáveis; não fazer requests em tempo de execução no browser.
- [x] Transformar SVGs Lucide importados em componentes Tyrus durante o build com parsing XML limitado, preservar elementos e atributos vetoriais permitidos, rejeitar conteúdo ativo/externo e garantir que somente os ícones usados entrem no bundle e nos chunks lazy correspondentes; ampliar a allowlist conforme versões futuras do catálogo forem fixadas.
- [x] Manter os avisos ISC e MIT do Lucide e do Feather na distribuição do Tyrus sem copiá-los para o scaffold gerado nem para o `dist` de cada aplicação; cobrir a ausência do arquivo de licença no teste do scaffold.
- [x] Cobrir sem requests de rede cache offline íntegro e corrompido, classificação de falhas temporárias e permanentes, slug inexistente, import alias, deduplicação por bundle/chunk, rejeição de SVG hostil, ausência de arquivos de licença no scaffold, preservação de SVGs na minificação e ausência de sugestões de import de tipo para nomes de ícones; o build incremental continua usando o mesmo pipeline testado pelo build normal e pelos testes de ciclo de vida do watcher.
- [x] Documentar versão fixada, download seletivo, cache, licenças, catálogo, mapeamento automático de nomes, importação por árvore e limites do sanitizador nos três locales, atualizar o README e demonstrar `Minus` e `Plus` no scaffold web.

- [x] Migrar `extractDominantColor` para `Promise<Result<string, WebError>>`, distinguir origem inválida, ausência de suporte, falha de decodificação e leitura bloqueada de pixels, cobrir sucesso e erros de canvas no runtime, validar a assinatura no type checker e sincronizar os três locales e o README.

- [x] Migrar `getBatteryStatus`, `createEyeDropperPicker` e `captureElementScreenshot` para `Promise<Result<string, WebError>>`; preservar os dados de sucesso, classificar API/contexto/cancelamento/seletor/alvo/canvas/renderização, cobrir os fluxos de sucesso e falha no runtime, validar os tipos e documentar os códigos nos três locales e no README.

- [x] Migrar `runWorkerTask`, `createWorkerPool` e `createWorkerTaskQueue` para `Promise<Result<string, WebError>>`, mapear suporte ausente, criação/execução, serialização, pool indisponível e descarte para códigos estáveis, preservar a limpeza por owner e atualizar testes, tipos e docs nos três locales.
