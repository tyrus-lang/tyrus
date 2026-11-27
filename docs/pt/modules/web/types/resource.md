---
title: Tipo Resource
description: Dados reativos assíncronos com estado de carregamento e erro.
---

# Resource

`Resource<T>` representa um recurso reativo assíncrono gerenciado por `resource()`. Seu acessor chamável expõe as propriedades reativas `loading`, `error` e `status`; `status` pode ser `"pending"`, `"success"`, `"error"` ou `"cancelled"`. Uma `Promise<Result<T, E>>` cumprida tem status `"success"` mesmo quando seu valor é `Err`; inspecione esse `Result` separadamente. Durante um novo carregamento, os dados anteriores continuam legíveis enquanto o status é `"pending"`; após uma rejeição, eles permanecem disponíveis com status `"error"` e o erro mais recente. Seu fetcher recebe um valor opaco `unknown` que pode ser passado como sinal de cancelamento. O valor opcional `initial` fica disponível enquanto a primeira solicitação está pendente e continua disponível se ela for rejeitada. `refetch` aborta a requisição anterior quando possível. Chamar `cancel()` aborta a requisição ativa quando possível, invalida o resultado, define `loading` como `false` e muda o status para `"cancelled"` sem tratar o cancelamento como erro; um `refetch()` posterior inicia uma nova requisição. Chamar `mutate(value)` aborta a requisição ativa, armazena `value`, limpa o erro, define `loading` como `false` e `status` como `"success"`; resultados da requisição cancelada são ignorados. Depois que o escopo proprietário é descartado, `cancel` e `mutate` não fazem nada.

| Membro | Tipo | Descrição |
|--------|------|-----------|
| `()` | `() => T` | Lê reativamente o valor mais recente do recurso. |
| `loading` | `boolean` | Indica se a requisição atual está pendente. |
| `error` | `unknown?` | O erro da requisição rejeitada mais recente, se houver. |
| `status` | `string` | `"pending"`, `"success"`, `"error"` ou `"cancelled"` para a requisição atual. |
| `refetch` | `() => void` | Inicia uma nova requisição e aborta a anterior quando possível. |
| `cancel` | `() => void` | Cancela a requisição ativa e preserva o último valor confirmado. |
| `mutate` | `(value: T) => void` | Confirma um valor local como dado bem-sucedido e cancela a requisição ativa quando possível. |

Requisições simultâneas seguem a semântica de prevalência da solicitação mais recente, e resultados concluídos após o cancelamento ou o descarte do escopo reativo proprietário são ignorados. O descarte do owner envia um sinal de cancelamento quando `AbortController` está disponível; um fetcher ou uma operação de rede que ignore o sinal pode continuar, mas seu resultado não pode atualizar o recurso descartado.



<!-- @include: ../../../../.fragments/modules/web/types/resource.md -->
