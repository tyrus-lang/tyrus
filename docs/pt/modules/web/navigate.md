---
title: navigate
description: Dispare transições de rota de SPA programaticamente via código.
---

# navigate

`navigate` atualiza a localização do navegador e comuta as rotas da aplicação via código.

<SignatureBlock label="Assinatura">navigate(to: string): void</SignatureBlock>

Diferente de links âncora declarativos, `navigate` é invocado de forma imperativa a partir de tratadores de eventos, callbacks assíncronos ou submissões de formulário.

## Uso

```tyrus
import { navigate } from "tyrus:web";

export const LoginForm = () => {
    const handleLogin = () => {
        // Perform authentication...
        navigate("/dashboard");
    };

    return (
        <form onSubmit={handleLogin}>
            <button type="submit">Sign In</button>
        </form>
    );
};
```

`navigate` adiciona o novo caminho ao histórico do navegador, emite uma atualização no sinal interno do roteador e faz com que `<Routes>` troque as visões sem recarregar a página.
