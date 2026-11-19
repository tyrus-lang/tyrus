---
title: Suspense
description: Coordene recursos assíncronos e exiba interface de fallback durante o carregamento em tyrus:web.
---

# Suspense

`<Suspense>` coordena recursos criados por `resource()` e Promises retornadas por manipuladores de eventos, effects e callbacks `onMount` descendentes. Exibe o fallback enquanto houver trabalho acompanhado pendente. Boundaries aninhados acompanham seus próprios descendentes; um recurso interno não mantém o boundary externo pendente.

<SignatureBlock label="Assinatura">&lt;Suspense fallback={fallbackNode}&gt;{children}&lt;/Suspense&gt;</SignatureBlock>

## Uso

Envolva subárvores assíncronas dentro de `<Suspense>` e forneça um elemento `fallback` para exibição enquanto os dados são carregados:

```tyrus
import { Suspense, WebError, fetchJson, resource } from "tyrus:web";

interface UserProfileData {
    name: string;
    role: string;
}

const UserCardContent = () => {
    const [userResult] = resource((signal: unknown) => {
        return fetchJson<UserProfileData>("/api/user", signal);
    });
    const user: UserProfileData = userResult() onfail {
        return <p class="error">{user.message}</p>;
    };

    return (
        <div class="user-card">
            <h3>{user.name}</h3>
            <p>{user.role}</p>
        </div>
    );
};

export const UserCard = () => {
    return (
        <Suspense fallback={<p class="loading">Loading user profile...</p>}>
            <UserCardContent />
        </Suspense>
    );
};
```

## Como Funciona

1. Durante a inicialização dos filhos, `resource()` registra sua requisição inicial no limite `<Suspense>` mais próximo.
2. Promises retornadas por manipuladores de eventos, effects e callbacks `onMount` descendentes também são acompanhadas, inclusive operações iniciadas depois da renderização inicial. Uma Promise rejeitada retornada por um effect é encaminhada ao `ErrorBoundary` mais próximo e encerra a operação acompanhada pelo `Suspense`.
3. O limite exibe `fallback` enquanto qualquer operação acompanhada estiver pendente e restaura a árvore filha existente quando todas terminarem. O owner filho permanece ativo enquanto está oculto para que a transição do fallback não destrua recursos; o owner do fallback é descartado quando ele é removido, e o owner filho é descartado quando o limite é removido.

Crie o componente que chama `resource()` como filho de `<Suspense>`, como no exemplo, para que o limite esteja ativo durante a criação do recurso. As chamadas de atualização (`refetch`) também são rastreadas. Promises destacadas que não sejam retornadas por um manipulador de eventos, effect ou callback `onMount` e que não sejam registradas por `resource()` não podem ser observadas pelo limite e precisam ser tratadas explicitamente. Quando há requisições simultâneas, somente a mais recente pode atualizar o valor ou o erro do recurso; a requisição anterior recebe um sinal de cancelamento. Chamar `resource.mutate(value)` cancela a requisição ativa quando possível, confirma o valor local como dado bem-sucedido, limpa o erro e ignora qualquer resultado tardio da requisição cancelada. Descartar o escopo dono do recurso envia um sinal de cancelamento à requisição ativa quando `AbortController` está disponível e impede que resultados posteriores atualizem seus sinais. Fetchers que retornam `Promise<Result<T, WebError>>`, incluindo `fetchJson` e `postJson`, cumprem o recurso com um `Result`; use `onfail` no acessor do recurso para exibir uma falha de requisição. Esse é um `Result::Err` cumprido, não uma Promise rejeitada, portanto encerra o acompanhamento normalmente e deve ser tratado com `onfail` ou `match`. Leia `resource.status` como `"pending"`, `"success"`, `"error"` ou `"cancelled"` para renderizar cada estado explicitamente. Chame `resource.cancel()` para interromper a requisição ativa sem reportar um erro; o valor mais recente continua legível e `refetch()` pode iniciar outra requisição. `refetch` mantém disponível o último valor bem-sucedido durante o carregamento e após uma falha, permitindo exibir dados anteriores junto de um indicador de atualização ou erro. Fetchers existentes sem parâmetros continuam compatíveis; declare um parâmetro `unknown` para passar o sinal a `fetchJson`, `postJson` ou a trabalhos assíncronos personalizados que oferecem cancelamento. Se `AbortController` não estiver disponível, o valor enviado ao fetcher não contém sinal e resultados obsoletos ainda são ignorados, mas a operação não pode ser cancelada.

## Referência de Interface

Consulte [`SuspenseProps`](./types.md#suspenseprops) e [`Resource`](./types.md#resource) para detalhes completos de interface.
