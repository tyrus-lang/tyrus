---
title: Suspense
description: Coordene recursos assíncronos e exiba interface de fallback durante o carregamento em tyrus:web.
---

# Suspense

`<Suspense>` coordena recursos assíncronos criados por `resource()` em componentes filhos, exibindo uma interface de fallback até que todas as operações assíncronas pendentes sejam resolvidas.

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

1. Durante a inicialização da subárvore, qualquer chamada a `resource()` notifica o limite `<Suspense>` envolvente.
2. O limite rastreia promessas pendentes e exibe a interface de `fallback` enquanto a contagem de pendências for maior que zero.
3. Assim que todas as requisições assíncronas são concluídas, o limite exibe a árvore de componentes renderizada sem interrupções.

Crie o componente que chama `resource()` como filho de `<Suspense>`, como no exemplo, para que o limite esteja ativo durante a criação do recurso. As chamadas de atualização (`refetch`) também são rastreadas e a interface pendente é exibida novamente. Quando há requisições simultâneas, somente a mais recente pode atualizar o valor ou o erro do recurso; a requisição anterior recebe um sinal de cancelamento. Descartar o escopo dono do recurso aborta a requisição ativa e impede que resultados posteriores atualizem seus sinais. Fetchers que retornam `Promise<Result<T, WebError>>`, incluindo `fetchJson` e `postJson`, cumprem o recurso com um `Result`; use `onfail` no acessor do recurso para exibir uma falha de requisição. Fetchers existentes sem parâmetros continuam compatíveis; declare um parâmetro `unknown` para passar o sinal a `fetchJson`, `postJson` ou a trabalhos assíncronos personalizados que oferecem cancelamento. Se `AbortController` não estiver disponível, o valor enviado ao fetcher não contém sinal e resultados obsoletos ainda são ignorados, mas a operação não pode ser cancelada.

## Referência de Interface

Consulte [`SuspenseProps`](./types.md#suspenseprops) e [`Resource`](./types.md#resource) para detalhes completos de interface.
