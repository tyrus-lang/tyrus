---
title: StreamBody
description: Transfira bytes HTTP de forma progressiva.
---

# StreamBody

`StreamBody` declara um corpo HTTP transferido como `ReadableStream<u8[]>`. Ele é opt-in: rotas sem ele mantêm seu `body` e suas respostas comuns em buffer.

<SignatureBlock>StreamBody</SignatureBlock>

## Uso

Use-o em um `body` de requisição, em um status de resposta, ou nos dois. O stream é limitado, então um consumidor lento aplica backpressure em vez de acumular toda a transferência na memória.

```tyrus
import { createRouter, HttpRouter, HttpStatus, StreamBody } from "tyrus:http";
import { ReadableStream } from "tyrus:stream";

const app: HttpRouter = createRouter();

app.post("/relay", {
    body: StreamBody,
    response: { 200: StreamBody },
    handler: (request, reply) => {
        reply.status(HttpStatus.Ok).send(request.body);
    },
});
```

Respostas `StreamBody` usam `application/octet-stream`, a menos que `reply.type(...)` forneça outro tipo de conteúdo. Elas não entram em buffer, não são comprimidas e não recebem um `Content-Length` sintético.

## Servindo um arquivo local

Um backend pode passar diretamente um stream de arquivo para uma resposta `StreamBody`.

```tyrus
const source: ReadableStream<u8[]> = readFileStream("media/recording-source.bin");
reply.type("video/mp4").status(HttpStatus.Ok).send(source);
```

`media/recording-source.bin` é o caminho local do arquivo. `video/mp4` é o tipo de mídia HTTP enviado ao cliente; os dois valores são independentes.

## Erros

`ReadableStream.read()`, `pipeTo()` e `close()` podem rejeitar com `StreamError`. Uma transferência de entrada que falha ou excede o limite faz o stream falhar, então trate esse erro quando o handler o lê de modo assíncrono.

::: danger error
```tyrus
const chunk: u8[]? = await request.body.read(); // [!code error]
```
:::

Importe e capture `StreamError` ao ler um stream que pode falhar.
