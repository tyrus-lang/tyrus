---
title: createRouter
description: Crie um router HTTP por tyrus:http.
---

# createRouter

`createRouter` cria um router HTTP nativo. Rotas são declaradas com um objeto de rota: `response` mapeia cada status code para a interface que descreve seu payload, e `handler` recebe `(request, reply)`. Todo status que um handler envia precisa estar declarado em `response`, então `reply.status(...).send(...)` é validado contra o schema. Schemas de requisição e resposta aceitam campos escalares, interfaces aninhadas declaradas e arrays de ambos; campos de resposta podem ser opcionais e, nesse caso, um campo ausente é omitido do objeto JSON. Schemas de requisição continuam estritos e rejeitam propriedades que não são declaradas em qualquer nível do objeto.

Uma rota pode responder com texto em vez de um objeto JSON declarando `TextBody` como sua resposta, importado de `tyrus:http` como qualquer outro tipo que o módulo exporta. O `send` passa a receber uma `string`, e o corpo é essa string como foi escrita, com `content-type: text/plain; charset=utf-8` a menos que `reply.type(...)` diga outra coisa. Quem decide é a declaração, não o valor: uma rota `TextBody` recusa um objeto e uma rota de objeto recusa uma string, então o que a rota responde continua legível na rota e não na última linha do handler. `TextBody` não tem campos, porque não há o que descrever: quem dá forma ao texto é a aplicação.

Uma rota pode responder com bytes em vez de texto ou JSON declarando `BytesBody`, e pode lê-los do mesmo jeito com `body: BytesBody`. O `send` passa a receber um `u8[]`, o `request.body` é um `u8[]`, e os bytes cruzam o fio exatamente como são: sem codificação, sem caracteres de substituição para o que não é texto, e com `content-type: application/octet-stream` a menos que `reply.type(...)` nomeie o formato. O `body: TextBody` é o equivalente para texto, entregando ao handler o corpo como uma `string` em vez de um objeto. Os dois são declarados na rota e não inferidos de um content type que o remetente escolheu, e os dois são recusados em qualquer lugar que não seja `body` e `response`: eles descrevem um corpo, e `params`, `query`, `headers` e `cookies` são pares nome-valor sem uma única string de texto ou de bytes para ser. Uma rota que lê um corpo sem forma aceita qualquer content type, já que não há formato sobre o qual o remetente possa discordar.

Uma rota lê um corpo `multipart/form-data` declarando `body: MultipartBody`, e o `request.body` passa a ser um `MultipartPart[]`. Cada parte carrega `name`, os opcionais `fileName` e `contentType`, e `bytes`. Os opcionais são opcionais porque a ausência é um estado real: um campo de texto de um formulário não tem nome de arquivo, e o remetente pode não dizer o que a parte contém. O nome de arquivo é reduzido ao último segmento antes de o programa vê-lo, então um remetente não consegue fazê-lo escapar de um diretório que o programa escolheu. Um corpo que não é multipart, ou cujo content type está ausente, é recusado com `415`, já que o boundary vive nesse cabeçalho; um que não parseia é `400`; e um que traz mais partes, ou uma parte maior, do que a rota aceita é `413`. As partes ficam em memória e são limitadas pelo `bodyLimit` antes de um byte ser lido, então `MultipartBody` é um tipo só de requisição: nunca aparece num `response`.

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>

## HttpRouter

`HttpRouter` é o valor nativo de router retornado por `createRouter()`. Ele registra rotas e expõe as funções de método HTTP (`get`, `post`, `put`, `patch`, `delete`, `head`, `options`, `connect`, `query` e `trace`), `fallback`, `cors` e `listen`. Uma requisição `HEAD` preserva o status e os headers da resposta, mas nunca transfere um corpo.

```tyrus
import { CorsOptions, createRouter, HttpError, HttpRouter, HttpStatus } from "tyrus:http";

interface HealthResponse {
    ok: boolean;
}

const app: HttpRouter = createRouter();
const cors: CorsOptions = {
    origin: ["https://example.com"],
    methods: ["GET"],
    allowedHeaders: [],
    exposedHeaders: [],
    credentials: false,
    maxAge: 0,
};

app.cors(cors);

app.get("/health", {
    response: {
        200: HealthResponse
    },
    handler: (request, reply) => {
        reply.status(HttpStatus.Ok).send({ ok: true });
    }
});

try {
    app.listen(3333);
} catch (error: HttpError) {
    console.error(`${error.code}: ${error.message}`);
}
```
## Padrões de rota

O router suporta métodos HTTP padrão e parâmetros de path:

```tyrus
import { createRouter, HttpError, HttpRouter, HttpStatus } from "tyrus:http";

interface UserResponse {
    id: i64;
    name: string;
}

interface CreateUserInput {
    @minLength(2)
    name: string;

    @email()
    email: string;
}

interface ApiError {
    message: string;
}

const app: HttpRouter = createRouter();

// GET with path parameter
app.get("/users/:id", {
    response: { 200: UserResponse, 404: ApiError },
    handler: (request, reply) => {
        const userId: i64 = request.params.id;
        const user: UserResponse = { id: userId, name: "Ada" };
        reply.status(HttpStatus.Ok).send(user);
    },
});

// POST with validated body
app.post("/users", {
    response: { 201: UserResponse, 422: ApiError },
    handler: (request, reply) => {
        const input: CreateUserInput = request.body;
        const created: UserResponse = { id: 1, name: input.name };
        reply.status(HttpStatus.Created).send(created);
    },
});

// DELETE with no content
app.delete("/users/:id", {
    response: { 204: void },
    handler: (request, reply) => {
        reply.status(HttpStatus.NoContent).send();
    },
});

try {
    app.listen(3000);
} catch (error: HttpError) {
    console.error(`${error.code}: ${error.message}`);
}
```

## Canais da requisição

Um campo inesperado é recusado apenas no `body`, que é escrito por quem envia para esta rota. Os outros canais sempre carregam mais do que um schema nomeia: toda requisição tem `host`, `user-agent` e `accept`, e um navegador adiciona cookies próprios, então `params`, `query`, `headers` e `cookies` leem os campos que declaram e ignoram o resto.

Uma rota que declara `body` lê JSON, então uma requisição cujo `Content-Type` é outro media type é recusada com `415` e um header `Accept: application/json`. Um tipo de fornecedor que ainda carrega JSON, como `application/vnd.api+json`, é lido. Uma requisição que não declara content type é lida como antes, e uma rota sem schema de `body` não inspeciona o media type.

Uma requisição cujo corpo não pode ser delimitado é recusada antes que esse corpo seja lido. Carregar `content-length` e `transfer-encoding` ao mesmo tempo dá à mensagem dois fins possíveis, e cada hop entre o cliente e o servidor é livre para acreditar num deles, que é o que o request smuggling explora; uma requisição assim é respondida com `400` e `ambiguous_framing`, em vez de resolvida por adivinhação. Um corpo delimitado mas ilegível, como dados chunked que não são analisáveis, é `400` e `malformed_body`: só um corpo que passou do limite de tamanho é `413`.

Testar um campo prova que ele está presente no resto daquele ramo, então `if (request.body.nickname)` o lê como `string` onde o schema declara `string?`. Isso vale para qualquer caminho sobre um binding imutável: uma raiz mutável poderia ser reatribuída entre o teste e a leitura, então lá o campo continua opcional.

Um campo de schema de requisição pode ser opcional. `nickname?: string` é lido como três resultados em vez de dois: presente, ausente e errado. Um campo ausente produz o valor vazio, que `??` e `?.` leem normalmente, enquanto um campo de tipo errado continua sendo `400`. Campos opcionais de requisição hoje guardam escalares, porque a ausência é distinguida pelo leitor de valor e os leitores de objeto aninhado e de array ainda não têm equivalente; um schema de resposta pode omitir um campo de qualquer tipo suportado, já que escrever um só precisa deixá-lo de fora. Estreitar um campo opcional entrega o valor que ele guarda, com tudo o que esse valor tem: dentro de `if (request.query.tag)` o campo é uma `string`, então `request.query.tag.length` e `request.query.tag.toUpperCase()` são lidos como em qualquer outra string.

Um campo de schema pode ser um enum. O valor que atravessa a rede é o valor que o membro declara: `Role.Admin = "admin"` é a string JSON `"admin"`, e `Level.High = 9` é o número `9`. Nada mapeia um número para o nome do membro na saída, porque aí o valor no programa e o valor na rede seriam duas coisas diferentes e só uma delas seria a que um `switch` compara. A leitura é onde isso se paga: um valor do tipo certo que não é um membro declarado é recusado com `400`, exatamente como um valor de tipo errado. Sem essa checagem a rede poderia entregar ao programa um `Level` contendo `5`, que não é membro nenhum que o programa declarou, e todo `switch` sobre ele cairia fora. Um enum cujos membros carregam payload não é aceito, porque não tem um valor único para ser; a recusa nomeia o campo e diz o motivo.

Um campo de schema de resposta também pode ser uma união discriminada: toda variante um objeto, com um campo compartilhado carregando um literal distinto em cada uma. Ela sai como o objeto que a variante viva já é, então `{ kind: "done"; value: i32 } | { kind: "failed"; reason: string }` escreve `{"kind": "done","value": 42}` e mais nada. Não há envelope, porque o campo discriminante é o que diz ao leitor qual variante ele recebeu. Um schema de requisição a lê de volta do mesmo jeito, escolhendo a variante pelo discriminante. Um corpo cujo discriminante não nomeia nenhuma variante declarada é recusado com `400`, exatamente como um valor de tipo errado: o fio não pode entregar ao programa uma variante que ele nunca declarou.

Somente `body` é JSON escrito por quem envia. Path params, query, headers e cookies carregam texto: `?limit=25` são dois caracteres na rede, e `/users/123` não diz se `123` é um identificador ou uma contagem. O schema declarado decide como esse texto é lido, então `id: string` aceita `/users/123` e `limit: i32` lê `?limit=25` como número. Um valor que o schema não consegue ler é rejeitado com `400`, nomeando o canal que falhou, como `Invalid request query`. Um corpo JSON permanece estrito: `{"limit": "25"}` não satisfaz `limit: i32`.

<!-- @include: ../../../.fragments/modules/http/request-channels.md -->

## Requisições rejeitadas

Uma requisição que não se encaixa nos seus schemas é respondida com `400` e um corpo que carrega `statusCode`, `code`, `message` e `issues`. A mensagem nomeia o canal que falhou, e cada issue nomeia o `field`, o `validator` que a rejeitou e o motivo. Uma requisição rejeitada antes de qualquer decoration rodar, como uma cujo corpo não é JSON, tem `issues` vazio.

<!-- @include: ../../../.fragments/modules/http/validation-issues.md -->

## Handlers em outro módulo

Um handler declarado em outro lugar é referenciado por nome. O módulo que registra a rota resolve o handler pela assinatura dele, então todo tipo que essa assinatura nomeia precisa ser importado ali também, inclusive um alias de request que o arquivo de rotas nunca escreve. Quando uma rota declara mais de um status de resposta, o handler anota a união dos schemas declarados, em qualquer ordem.

<!-- @include: ../../../.fragments/modules/http/named-handler.md -->

## Endereço do cliente e proxies confiáveis

O rate limit de uma rota é chaveado pelo endereço do cliente, e esse endereço é o peer da conexão. `app.trustedProxies([...], identityHeader?)` lista os peers cujos headers de encaminhamento o servidor acredita, como endereços (`10.0.0.1`) ou redes em formato CIDR (`10.0.0.0/8`).

<!-- @include: ../../../.fragments/modules/http/trusted-proxies.md -->

Atrás de um proxy listado o servidor lê `Forwarded`, ou `X-Forwarded-For`, no lugar: ele percorre a cadeia da direita para a esquerda e pula hops que também são confiáveis, então o primeiro endereço que não é será o mais próximo pelo qual a cadeia confiável respondeu. Passe `identityHeader` quando o proxy usa outro header de endereço, como `"x-client-ip"`; ele substitui os headers padrão e aceita a mesma cadeia de endereços separada por vírgulas. Ele ainda só é lido depois que o peer corresponde à lista confiável, e um endereço malformado volta para o peer em vez de virar uma identidade nova. Vindos de qualquer outro peer, esses headers são ignorados, porque um cliente pode escrevê-los, e acreditar neles deixaria um chamador apresentar um endereço novo por requisição e nunca alcançar um limite. Uma entrada malformada rejeita a lista inteira em vez de descartar uma rede em silêncio, e o servidor para em vez de subir com a política errada.

## Ciclo de vida

`app.listen(port)` bloqueia até o servidor parar. Fazer bind numa porta falha por motivos que o programa consegue prever (o endereço está ocupado, a porta é privilegiada), então uma inicialização que falha lança `HttpError` em vez de encerrar o processo: quem chamou decide entre outra porta e desistir. Importe `HttpError` para capturá-lo. Uma configuração de `app.cors(...)` rejeitada continua encerrando o processo, porque servir sem nenhuma camada de CORS não é um estado que quem chamou possa escolher.

<!-- @include: ../../../.fragments/modules/http/listen-catch.md -->

`code` é um identificador estável para comparar; `message` é a metade legível e nunca é analisada. Ambos são texto fixo, então nenhum dos dois aloca no caminho de falha. O mesmo `HttpError` é o que um `close` malsucedido rejeita, então a tabela abaixo cobre as falhas operacionais do módulo e não só as que o `listen` pode produzir.

<!-- @include: ../../../.fragments/modules/http/listen-error-codes.md -->

`app.listen(port, options)` recebe um literal de `ServerOptions`. `host` é o endereço do bind, cujo padrão é todas as interfaces. `requestTimeout` limita uma requisição de ponta a ponta, cobrindo a leitura do corpo e o handler; passado esse tempo o cliente recebe `503` e o handler é abandonado. `maxConcurrentRequests` limita quantas requisições rodam ao mesmo tempo, e uma requisição que chega espera por uma vaga em vez de ser recusada, com `requestTimeout` mantendo essa espera finita. `maxConnections` limita quantas conexões ficam abertas ao mesmo tempo, que é outro número: uma conexão custa um descritor, um buffer de leitura e uma task desde o momento em que é aceita, antes de ter enviado qualquer coisa que um limite de requisições pudesse contar, e um cliente que abre sockets e não envia nada é barrado por isso e por mais nada. Passado o limite o servidor para de aceitar, então as conexões em espera ficam na fila do sistema operacional e não no servidor. Vem desligado por padrão, ao contrário do relógio e do teto de headers: aqueles têm um valor que serve para toda implantação, e este não tem, porque o número que é generoso numa máquina esgota o limite de descritores de outra. `shutdownTimeout` limita quanto tempo um fechamento espera pelas requisições ainda em andamento. `logger` vem como false; defina true para escrever um evento estruturado de acesso por resposta concluída em stderr. As opções são escritas inline porque o formato de duração delas é analisado em tempo de compilação.

O rate limit do servidor não é uma dessas opções. Ele é uma política do servidor e não da conexão, então é definido no router com `app.rateLimit({ max: 100, timeWindow: "1 minute" })`, ao lado de `app.cors(...)` e `app.trustedProxies(...)`: quem lê o router vê num lugar só tudo o que o servidor aplica, enquanto o `listen` fica com o endereço e a conexão. Uma rota que declara `config.rateLimit` continua contando contra o próprio.

`headerTimeout` e `maxHeaderSize` pertencem à conexão, não à requisição, e os dois já estão ativos sem serem escritos: 10 segundos e 64 KiB. Eles limitam a janela que um timeout de requisição não enxerga. Um cliente que abre uma conexão e envia os headers um byte por vez nunca produz uma requisição, então nada que uma rota ou o `requestTimeout` alcance chega a rodar, enquanto a vaga de conexão continua ocupada; algumas centenas dessas esgotam um servidor que responde tráfego real em milissegundos. O relógio cobre apenas o bloco de headers, porque um corpo lento já é limitado pelo `requestTimeout`, e o limite de tamanho cobre a linha de requisição e os headers juntos, para que o cliente não faça o servidor segurar megabytes por conexão antes de uma rota rodar.

Nenhuma das duas aceita um valor que as desligue: `maxHeaderSize: "off"` é recusado, e um `headerTimeout` zero também, porque o estado desligado de cada uma é justamente o ataque que ela existe para impedir. `maxHeaderSize` ainda tem um piso de `"8kib"`, que é o menor bloco de headers com o qual o parser aceita rodar.

`keepAlive` decide se uma conexão pode carregar mais de uma requisição, e vem ligado sem ser escrito. Desligá-lo responde toda requisição com `Connection: close`, o que vale a pena para um servidor atrás de um proxy que mantém o próprio pool de conexões, onde o reúso deste lado não compra nada e custa um socket ocupado. Não existe um timeout de ociosidade separado: o `headerTimeout` cobre toda requisição da conexão e não só a primeira, então ele já é o que limita uma conexão ociosa, e um segundo relógio sobre a mesma janela seria só um segundo número para errar.

`tls` serve HTTPS com a cadeia de certificados e a chave privada nos caminhos indicados, ambos obrigatórios e ambos lidos quando o servidor inicia. Um arquivo que não existe, que não pode ser lido, que não contém o que deveria, ou uma chave que não pertence ao seu certificado, param o servidor com `ERR_HTTP_TLS` antes de a porta ser vinculada: o erro está em como o servidor foi iniciado, e um servidor que subisse mesmo assim estaria servindo em texto claro numa porta que deveria ser criptografada. O piso de protocolo é TLS 1.2, e isso não é uma configuração; as versões abaixo dele não são implementadas, então não há o que possa reativá-las. A conexão anuncia HTTP/2 e HTTP/1.1, e o cliente escolhe.

Quando o `tyrus.json` define `"development": { "https": true }` e o programa roda com `TYRUS_ENV=development`, um servidor iniciado sem `tls` serve HTTPS mesmo assim, com um certificado para `localhost`, `127.0.0.1` e `::1` assinado por uma autoridade certificadora local de desenvolvimento. A autoridade é criada no primeiro início desse tipo, no diretório de configuração do usuário (`tyrus/dev-https`), anunciada uma vez no stderr e reutilizada depois, então confiar nela uma vez no navegador ou no sistema basta; o certificado de `localhost` é emitido de novo a cada início. Instalar a autoridade como confiável fica a cargo do desenvolvedor, porque um programa não deve adicionar sozinho um certificado raiz ao sistema. `TYRUS_DEV_HTTPS_DIR` guarda a autoridade em outro diretório. Um certificado que não pode ser criado ou lido para o servidor com `ERR_HTTP_TLS`. Um servidor que passa `tls` sempre serve o próprio certificado, e em qualquer outro ambiente a configuração não faz nada, então uma execução de produção nunca serve um certificado de desenvolvimento.

<!-- @include: ../../../.fragments/modules/http/server-options.md -->

### Subir sem bloquear

`app.start(port, options?)` faz o bind do mesmo jeito que `listen`, e falha do mesmo jeito, mas devolve um `HttpServer` em vez de bloquear. Esse handle é o que permite parar o servidor de dentro do programa.

<!-- @include: ../../../.fragments/modules/http/server-handle.md -->

`server.port()` é a porta de fato vinculada, e é a única forma de descobri-la depois de pedir `0`. `server.close()` para de aceitar novas conexões e se resolve quando as requisições já em andamento terminam. `server.closed()` se resolve do mesmo jeito sem pedir o fechamento, então uma parte do programa pode esperar por uma parada que outra decide.

`shutdownTimeout` limita quanto tempo o `close` espera, e limita também as próprias requisições: passado o prazo, as conexões ainda abertas são encerradas, o que trunca o que elas estivessem enviando. Esse corte é deliberado. Uma requisição que passou do prazo é, por definição, uma que não terminou no tempo que o programa permitiu, e a alternativa a cortá-la não é uma resposta íntegra, e sim um processo que um único handler travado consegue manter vivo para sempre. Sem um `shutdownTimeout` a espera é ilimitada e nada é cortado.

Um fechamento que precisou cortar requisições **falha**: a promise rejeita com `HttpError` carregando `ERR_HTTP_SHUTDOWN_TIMEOUT`, porque um shutdown que encerrou requisições vivas não é a parada graciosa que o programa pediu, e um programa que define código de saída, descarrega um log ou reporta a um orquestrador não tem outro jeito de saber a diferença. Um programa que não trata isso para ali, com o código e a mensagem no stderr e status de saída diferente de zero, que é o mesmo que toda rejeição não tratada faz. Fechar um handle que nunca foi criado rejeita com `ERR_HTTP_SHUTDOWN`; reportar sucesso para um fechamento que não fechou nada deixaria o programa acreditando que seu servidor está fora do ar.

Liberar o handle não para o servidor. Parar é algo que o programa pede, então um handle que sai de escopo deixa o processo servindo, exatamente como `listen` faz.

`HEAD` responde o que o `GET` equivalente responderia: mesmo status, mesmos headers, incluindo um `Content-Length` que descreve o corpo que foi construído e retido, e nenhum corpo.

Um servidor em execução também para sozinho quando o processo recebe SIGINT (Ctrl+C) ou SIGTERM, sem nada escrito para isso: todo servidor fecha do jeito que `server.close()` fecha, respondendo as requisições já em andamento, avisando os WebSockets abertos de que estão saindo e cortando o que passar de `shutdownTimeout`, e então o processo termina, com status `0` quando todas as requisições terminaram e `1` quando o prazo precisou cortar alguma. Um `listen` não retorna enquanto isso acontece, então o código depois dele não roda e não pode encerrar o processo antes da hora. Um segundo sinal encerra o processo na hora, com status `130` para SIGINT e `143` para SIGTERM, para quem não quer esperar. Um programa que não serve nada mantém o padrão, em que o sinal simplesmente o encerra.

## Configuração de rota

As opções de rota podem incluir `config`, um objeto tipado de ajustes por rota. Tanto `config` quanto cada uma de suas chaves são opcionais, mas uma chave presente precisa estar completa.

<!-- @include: ../../../.fragments/modules/http/route-config.md -->

`bodyLimit` é um tamanho em bytes escrito como string que substitui o padrão do servidor, de 2 MB. Unidades decimais (`kb`, `mb`, `gb`) são potências de 1000 e unidades binárias (`kib`, `mib`, `gib`) são potências de 1024, e `"off"` desativa o limite por completo, o que aceita qualquer tamanho de corpo e é uma troca por negação de serviço a se fazer apenas numa rota interna confiável. Um corpo acima do limite efetivo é recusado com `413`.

`rateLimit` declara `max`, uma contagem inteira de requisições por identidade de cliente, e `timeWindow`, uma string de duração como `"1m"`, `"30s"`, `"500ms"` ou a forma verbosa `"10 seconds"`; as duas são obrigatórias quando `rateLimit` está presente. `globalMax` é um teto inteiro opcional compartilhado por todas as identidades que usam esse limite. `ban` é uma contagem opcional não negativa de requisições consecutivas que excedem o limite da própria identidade; depois dessa contagem, a identidade recebe `403` com `rate_limit_banned` até `banWindow` expirar. `ban: 0` bane na primeira requisição excedida, e `banWindow` assume `timeWindow` como padrão. Esgotar `globalMax` nunca adiciona uma ocorrência de banimento, então um servidor ocupado não pode banir um cliente que se comporta corretamente. O limite é um token bucket por identidade de cliente, aplicado antes da leitura do corpo. Ele começa com `max` tokens e recarrega continuamente ao longo de `timeWindow`, então uma rajada não pode usar duas janelas completas em sua fronteira. Quando `globalMax` está presente, um segundo token bucket começa com essa quantidade de tokens e é compartilhado por todas as identidades; uma requisição só prossegue quando os dois buckets têm crédito. Um balde esgotado responde `429` com `Retry-After`. A tabela de baldes de identidade é limitada, e uma tabela cheia descarta a identidade usada há mais tempo em vez de recusar um cliente que nunca viu, então enchê-la a partir de muitos endereços não transforma o limitador na negação de serviço que ele existe para evitar.

O `rateLimit` de uma rota substitui o `app.rateLimit(...)` para aquela rota, em vez de somar-se a ele, então uma rota pode ser tão mais frouxa quanto mais estrita que o padrão do servidor. Definir o limite no router é o lugar usual dele: um limite que precisa ser repetido em toda rota é um limite que alguma rota vai acabar sem.

Os formatos de `bodyLimit` e `timeWindow` são validados em tempo de compilação, então são escritos inline.

## CORS

`app.cors(options)` instala o middleware de CORS sobre o router inteiro e trata as requisições de preflight `OPTIONS` antes do despacho de rota. `origin`, `allowedHeaders` e `exposedHeaders` são arrays de string; `methods` é restrito aos literais de método HTTP em maiúsculas, então um erro de digitação é erro de tipo. `allowedHeaders` continua sendo um array de string comum de propósito, porque a aplicação pode autorizar um header que ela mesma inventou. `maxAge` é em segundos, e `0` deixa a opção sem valor.

## CSRF

`app.csrf({ cookie, header })` habilita uma verificação double-submit opt-in para rotas autenticadas por cookie. Antes de uma requisição insegura alcançar um handler, o runtime compara o cookie e o header configurados em tempo constante; um valor ausente ou diferente retorna `403` com `csrf_invalid`. Geração do token e vínculo com a sessão continuam sendo política da aplicação. Veja [CsrfOptions](./csrf-options.md).

`"*"` é aceito em `origin` e `allowedHeaders`, mas não ao lado de `credentials: true`. O navegador recusa esse par por inteiro em vez de estreitá-lo, então toda requisição com credencial falharia; o compilador aponta o `"*"` que causou isso.

::: danger error
<!-- @include: ../../../.fragments/modules/http/cors-credentials.md -->
:::

As origens são verificadas enquanto ainda são literais. O navegador envia `Origin: <esquema>://<host>[:<porta>]` e nada mais, então uma entrada escrita com caminho, query, barra final ou sem esquema é comparada com um valor que nunca pode conter isso, e silenciosamente não casa com nada. Essa falha é invisível em tempo de execução, e é por isso que aqui ela é erro de compilação. Uma entrada que carrega um caminho ganha um Quick Fix que o corta; a falta de esquema não ganha, porque `http` e `https` são origens diferentes e um chute produziria uma regra que parece certa e não casa com nada.

Uma lista `origin` vazia também é recusada: ela não casa com origem nenhuma, o que recusa toda requisição cross-origin, e um router que quisesse isso simplesmente não chamaria `cors`.

As mesmas regras são aplicadas de novo na subida, para valores que não são literais. Uma configuração que o runtime recusa encerra o processo em vez de lançar, porque servir sem camada de CORS não é um estado que quem chamou possa escolher.

## Requisições de saída

`app.fetchPolicy(options)` diz para onde o `fetch` pode ir. Nada é recusado enquanto o programa não escrever isso: falar com `10.0.0.5` ou com `localhost` é comum, e um runtime que recusasse por padrão ensinaria o autor a desligar a proteção inteira.

<!-- @include: ../../../.fragments/modules/http/fetch-policy.md -->

`denyPrivate` recusa destinos alcançáveis apenas de dentro: loopback, as faixas privadas, link-local e o resto do espaço em que nenhum host da internet pública responde. `allow` é uma lista de exceções, não uma lista de permissões. Ela nomeia hosts que podem ser alcançados mesmo que o endereço deles fosse recusado, então acrescentar uma entrada só amplia o que o programa alcança, nunca restringe.

A política existe para uma forma específica de programa: uma rota que entrega ao `fetch` uma URL escolhida pelo cliente. A requisição sai de dentro da rede e por isso alcança o que a rede estava protegendo. `169.254.169.254` é o serviço de metadados da nuvem, que responde credenciais a quem conseguir alcançá-lo e trata a alcançabilidade como autenticação; um cache ou um painel administrativo num endereço privado está protegido do mesmo jeito.

Um destino é julgado pelo endereço para o qual resolve, não pela grafia. Verificar o nome do host não seria verificação nenhuma: nada impede um nome público de resolver para um endereço privado, e uma política que confiasse na grafia aprovaria o serviço de metadados no instante em que alguém apontasse um domínio para ele. Pelo mesmo motivo, cada salto de um redirecionamento é verificado como o primeiro, porque um redirecionamento nomeia um destino que o programa nunca escreveu.

Um destino recusado rejeita a promise com `ERR_HTTP_FETCH_BLOCKED`, que é um código próprio e não o mesmo de um nome que não resolve: um chamador informado de que o nome do host está errado iria procurar no lugar errado por algo que a política dele mesmo decidiu.

## Headers de segurança

Headers de segurança são escritos como qualquer outro header de resposta, com `reply.header(name, value)`. Não existe um conjunto pronto que os adicione: o que o navegador recebe é o que o handler escreveu, e o editor oferece os quatro pelo nome, com seus valores, dentro de `reply.header("`.

<!-- @include: ../../../.fragments/modules/http/security-headers.md -->

<!-- @include: ../../../.fragments/modules/http/security-headers-table.md -->

Cada um é uma instrução estreita para o navegador, e um cliente que a ignora não é afetado.

O editor também oferece `content-security-policy` e `strict-transport-security`, e deixa o valor dos dois para a aplicação. Uma política genérica o bastante para toda aplicação ou é tão frouxa que não protege nada ou é tão estrita que quebra a página, então o que ela deve dizer é decisão da aplicação. `strict-transport-security` é uma promessa sobre TLS: envie-a apenas por trás de TLS, porque sobre HTTP puro ela pede ao navegador que recuse a conexão que funciona.

Nada disso torna uma aplicação segura contra cross-site scripting. Esses headers reduzem o que o navegador faz com uma resposta; não dizem nada sobre o que a aplicação coloca dentro dela.

Uma resposta que o próprio router produziu, como um `404` para um caminho sem rota, não passou por handler nenhum e por isso não carrega nenhum deles.

## Respostas que não batem com o schema

Quando um handler produz uma resposta que não satisfaz o schema declarado pela rota, o cliente recebe um `500` genérico com `code: "internal_server_error"` e mais nada. O cliente não causou a falha e não pode agir sobre ela, e os nomes de campo envolvidos descrevem o schema do próprio servidor, não algo que o cliente enviou.

O campo e a regra que falharam vão para o stderr, onde quem opera e pode corrigir vai ver. Isso é deliberadamente diferente do contrato do `400`: uma requisição recusada nomeia o campo e a regra no corpo, porque ali a falha é do cliente e é ele quem corrige.

## Pré-handlers

As opções de rota podem incluir `preHandler`, um array literal de funções síncronas nomeadas. Importe `HttpRequest` e `HttpResponse` ao declarar um pre-handler. Ele recebe o `HttpRequest` bruto e retorna `HttpResponse | true`: `true` continua para o próximo pre-handler ou controller, enquanto um `HttpResponse` interrompe a cadeia e é enviado imediatamente. A cadeia é fixa em tempo de compilação e está disponível tanto nas rotas quanto em `fallback`.

## Documentação da API

`app.docs({ path?, title?, version?, description?, auth?, css?, preHandler? })` publica um documento OpenAPI 3.1 em `<path>/openapi.json` e uma página Swagger UI em `<path>`, que é `/docs` a menos que `path` diga outra coisa. Nada é publicado até o programa chamá-lo. O documento é montado durante a compilação a partir do contrato declarado de cada rota: parâmetros de caminho, os schemas de `params`, `query`, `headers` e `cookies`, o corpo por tipo de conteúdo e o tipo de cada status em `response`, com interfaces e enums como schemas nomeados. Uma rota registrada depois da chamada também aparece. `preHandler` protege a página, o documento e os arquivos do Swagger UI do mesmo jeito, e esses arquivos são servidos pelo próprio programa, então a página funciona sem acesso à internet. Os validators dos campos dos schemas aparecem no documento como os limites que impõem: `@min`, `@max`, `@range`, `@minLength`, `@maxLength`, `@length`, `@minItems`, `@maxItems`, `@unique`, `@regex`, `@email`, `@uuid`, `@url`, `@in` e afins viram palavras-chave do JSON Schema, e regras que o JSON Schema não expressa, como `@cpf`, `@cnpj`, `@e164` ou `@powerOfTwo`, são listadas em `x-tyrus-validator` exatamente como foram escritas.

Todo corpo JSON do documento vem com um exemplo montado a partir do seu schema, então a página mostra um valor que respeita os limites declarados. Uma rota WebSocket aparece como um `GET` respondido com `101 Switching Protocols` e marcado com `x-tyrus-websocket`. Duas interfaces com o mesmo nome em módulos diferentes mantêm schemas próprios: a segunda vira `Name2`, e toda referência da sua rota acompanha. `auth` diz como a API é autorizada, escrito como literal porque o documento é montado durante a compilação: `bearer: true` (com `bearerFormat`, como `"JWT"`), `apiKey: { name, in }` com `in` sendo `"header"`, `"query"` ou `"cookie"`, e `oauth2: { authorizationUrl?, tokenUrl, scopes? }`. Cada esquema vira uma alternativa que a página oferece no botão Authorize, e a autorização é mantida entre recarregamentos. `auth` descreve como os clientes se autorizam; as rotas continuam impondo isso pelo seu `preHandler`. `css` acrescenta estilos à página depois da folha de estilo do Swagger UI.

<!-- @include: ../../../.fragments/modules/http/create-router/api-docs.md -->

## Tratamento de erros

Declare o corpo de erro na aplicação e mapeie um erro de domínio na fronteira do controller para o status HTTP escolhido. O status HTTP já está disponível ao cliente como status da resposta e não precisa ser duplicado no JSON.

Um handler não pode deixar um erro escapar: o servidor o chama sem nenhum `catch` em volta, então um handler que lança, inline ou referenciado pelo nome, é recusado com `E3298`. Capture o erro dentro do handler e responda com o status que ele representa.

```tyrus
import { createRouter, HttpError, HttpRouter, HttpStatus } from "tyrus:http";

interface ApiError {
    message: string;
}

const app: HttpRouter = createRouter();

app.get("/items/:id", {
    response: { 404: ApiError },
    handler: (request, reply) => {
        const itemId: i64 = request.params.id;

        if (itemId > 100) {
            reply.status(HttpStatus.NotFound).send({ message: "Item not found" });
            return;
        }
    },
});

try {
    app.listen(3000);
} catch (error: HttpError) {
    console.error(`${error.code}: ${error.message}`);
}
```
