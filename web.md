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
import { For, signal, VNode } from "tyrus:web";

let [items, setItems] = signal<string[]>(["Tyrus", "Web", "Signals"]);

export const ItemList = (): VNode => {
    return (
        <ul>
            <For
                each={items}
                fallback={<li>Nenhum item cadastrado</li>}
            >
                {(item: string, index: usize): VNode => (
                    <li class="item">{item} (indice {index})</li>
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
import { Suspense, resource, fetchJson, VNode } from "tyrus:web";

interface UserProfileData {
    name: string;
    role: string;
}

export const UserCard = (): VNode => {
    const [user, refetch] = resource((): Promise<UserProfileData> => {
        return fetchJson<UserProfileData>("/api/user");
    });

    return (
        <Suspense fallback={<p class="loading">Carregando perfil...</p>}>
            <div class="user-card">
                <h3>{user.name}</h3>
                <p>{user.role}</p>
                <button onClick={refetch}>Recarregar</button>
            </div>
        </Suspense>
    );
};
```

### 3.6. Transições Reativas com `transition` e `startTransition`

Permitem adiar atualizações custosas de interface sem congelar o navegador, expondo um sinal reativo `isPending` para exibir feedback de carregamento suave:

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

Requisições assíncronas no navegador utilizam `fetchJson` e `postJson`, sem dependência de bibliotecas de terceiros:

```tyrus
import { fetchJson, onMount, postJson, signal, VNode } from "tyrus:web";

interface Post {
    id: usize;
    title: string;
    body: string;
}

export const PostsView = (): VNode => {
    let [posts, setPosts] = signal<Post[]>([]);

    onMount(async (): Promise<void> => {
        const data: Post[] = await fetchJson<Post[]>("/api/posts");
        setPosts(data);
    });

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
| `For` | Componente | Renderização de listas com fallback de lista vazia. |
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
| `mount` | Função | Montagem da aplicação virtual DOM no DOM real. |
| `rawHtml` | Função | Injeção deliberada de HTML confiável não-sanitizado. |
| `fetchJson` | Função genérica | Requisição HTTP GET no navegador com retorno JSON. |
| `postJson` | Função genérica | Requisição HTTP POST com corpo serializado em JSON. |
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
| `EventTarget` | Interface | Elemento alvo de evento com acesso a `value` e `checked`. |

---

## 10. Próximos Passos de Evolução

1. **Hydration e Server-Side Rendering (SSR)**:
   Renderização antecipada de nós HTML em tempo de compilação ou no backend `tyrus:http` com hidratação de reatividade fina no navegador.
2. **Suspense e Transições Assíncronas**:
   Coordenação de carregamento assíncrono com fallback de carregamento automático para recursos remotos e módulos WebAssembly pesados.
3. **Animações e Transições CSS Reativas**:
   Diretivas de entrada e saída automática de elementos com transições CSS fluidas.
