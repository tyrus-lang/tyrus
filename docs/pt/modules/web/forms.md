---
title: Estado e validação de formulários
description: Gerencie valores reativos, erros, campos tocados e estado de envio em tyrus:web.
---

# Estado e validação de formulários

`createForm` fornece estado reativo para valores, erros, campos tocados, validade, alterações e estado de envio. Ele retorna um controlador chamável com ações explícitas.

## Criar um formulário

Passe os valores iniciais como uma string JSON. As atualizações são objetos JSON; payloads malformados são ignorados. O controlador usa registros sem protótipo e ignora as chaves `__proto__`, `prototype` e `constructor`.

```tyrus
import { createForm } from "tyrus:web";

const form = createForm("{\"email\":\"\",\"age\":0}");
form("setValue", "{\"email\":\"ada@example.com\"}");
form("setTouched", "email");
const email: string = form("getValue", "email");
const dirty: boolean = form("isDirty") === "true";
```

## Ações

| Ação | Payload | Resultado ou efeito |
|------|---------|---------------------|
| `getValue` | Nome do campo | Retorna o valor como texto ou uma string vazia quando ausente. |
| `setValue` | Objeto JSON | Mescla campos próprios aos valores atuais. |
| `getValues` | Nenhum | Retorna os valores atuais como JSON. |
| `getError` | Nome do campo | Retorna o erro do campo ou uma string vazia. |
| `setError` | Objeto JSON | Mescla erros de campo aos erros atuais. |
| `clearErrors` | Nenhum | Limpa todos os erros de campo. |
| `getTouched` | Nome do campo | Retorna `"true"` ou `"false"`. |
| `setTouched` | Nome do campo | Marca um campo como tocado. |
| `touchAll` | Nenhum | Marca como tocados todos os campos com valor atual. |
| `isValid` | Nenhum | Retorna `"true"` quando nenhum campo tem erro não vazio. |
| `isDirty` | Nenhum | Retorna `"true"` quando os valores diferem dos valores iniciais. |
| `setSubmitting` | `"true"` ou `"false"` | Atualiza o estado de envio. |
| `isSubmitting` | Nenhum | Retorna o estado de envio como `"true"` ou `"false"`. |
| `reset` | Nenhum | Restaura os valores iniciais e limpa erros, campos tocados e estado de envio. |

Todas as ações retornam uma string para manter estável o tipo chamável do controlador. Ações de leitura rastreiam os signals subjacentes quando usadas em JSX, effects e computed.

## Validação de campos

`createFieldValidator` oferece `required`, `email`, `minLength`, `maxLength`, `min`, `max` e `regex`. Regras numéricas rejeitam valores não numéricos e parâmetros inválidos. Zero é um limite válido nas quatro regras numéricas. Um padrão de expressão regular inválido não produz erro de validação.

```tyrus
import { createFieldValidator, createForm } from "tyrus:web";

const form = createForm("{\"email\":\"\",\"age\":\"\"}");
const validateEmail = createFieldValidator("email");
const validateAge = createFieldValidator("min", "18");
const emailError: string = validateEmail(form("getValue", "email"));
const ageError: string = validateAge(form("getValue", "age"));
form("setError", "{\"email\":\"Invalid email address\"}");
```

## Dados de formulário do navegador

`getFormData(selector)` retorna JSON para um formulário correspondente. Nomes de controles repetidos viram arrays. Controles de arquivo viram objetos com metadados `name`, `type`, `size` e `lastModified`; os bytes do arquivo não são incluídos. `serializeForm(selector)` retorna dados codificados para URL e preserva campos repetidos.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `createForm` | `(initialValuesJson: string) => (action: string, payload?: string) => string` | Controlador de formulário reativo com valores seguros, erros, campos tocados, validade, reset e estado de envio. |
| `createFieldValidator` | `(ruleName: string, param?: string) => (val: string) => string` | Regra de validacao componivel que retorna mensagem de erro ou string vazia. |
| `resetForm` | `(selector: string) => void` | Restaura valores padrao de formulario correspondente ao seletor. |
| `getFormData` | `(selector: string) => string` | Retorna entradas como JSON, preservando nomes repetidos como arrays e arquivos como objetos de metadados. |
| `serializeForm` | `(selector: string) => string` | Serializa campos para query string e preserva nomes repetidos. |
