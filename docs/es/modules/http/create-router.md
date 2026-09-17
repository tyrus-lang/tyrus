---
title: createRouter
description: Crea un router HTTP mediante tyrus:http.
---

# createRouter

`createRouter` crea un router HTTP nativo. Las rutas se declaran con un objeto de ruta: `response` mapea cada status code a la interface que describe su payload, y `handler` recibe `(request, reply)`. Los schemas de solicitud y respuesta aceptan campos escalares, interfaces anidadas declaradas y arrays de ambos; los campos de respuesta pueden ser opcionales y, en ese caso, un campo ausente se omite del objeto JSON. Los schemas de solicitud siguen siendo estrictos y rechazan propiedades que no están declaradas en cualquier nivel del objeto.

Una ruta puede responder con texto en vez de un objeto JSON declarando `TextBody` como su respuesta, importado de `tyrus:http` como cualquier otro tipo que el módulo exporta. `send` pasa a recibir un `string`, y el cuerpo es esa cadena tal como se escribió, con `content-type: text/plain; charset=utf-8` salvo que `reply.type(...)` diga otra cosa. Quien decide es la declaración, no el valor: una ruta `TextBody` rechaza un objeto y una ruta de objeto rechaza una cadena, así que lo que responde una ruta sigue siendo legible en la ruta y no en la última línea del handler. `TextBody` no tiene campos, porque no hay nada que describir: quien da forma al texto es la aplicación.

Una ruta puede responder con bytes en vez de texto o JSON declarando `BytesBody`, y puede leerlos del mismo modo con `body: BytesBody`. `send` pasa a recibir un `u8[]`, `request.body` es un `u8[]`, y los bytes cruzan el cable exactamente como son: sin codificación, sin caracteres de reemplazo para lo que no es texto, y con `content-type: application/octet-stream` salvo que `reply.type(...)` nombre el formato. `body: TextBody` es el equivalente para texto, entregando al handler el cuerpo como un `string` en vez de un objeto. Ambos se declaran en la ruta y no se infieren de un content type que el remitente eligió, y ambos se rechazan en cualquier lugar que no sea `body` y `response`: describen un cuerpo, y `params`, `query`, `headers` y `cookies` son pares nombre-valor sin una única cadena de texto o de bytes que ser. Una ruta que lee un cuerpo sin forma acepta cualquier content type, ya que no hay formato sobre el cual el remitente pueda discrepar.

Una ruta lee un cuerpo `multipart/form-data` declarando `body: MultipartBody`, y `request.body` pasa a ser un `MultipartPart[]`. Cada parte lleva `name`, los opcionales `fileName` y `contentType`, y `bytes`. Los opcionales son opcionales porque la ausencia es un estado real: un campo de texto de un formulario no tiene nombre de archivo, y el remitente puede no decir qué contiene la parte. El nombre de archivo se reduce a su último segmento antes de que el programa lo vea, así que un remitente no puede hacer que escape de un directorio que el programa elige. Un cuerpo que no es multipart, o cuyo content type falta, se rechaza con `415`, ya que el boundary vive en esa cabecera; uno que no parsea es `400`; y uno que trae más partes, o una parte mayor, de las que la ruta acepta es `413`. Las partes se mantienen en memoria y están limitadas por `bodyLimit` antes de leer un byte, así que `MultipartBody` es un tipo solo de petición: nunca aparece en un `response`.

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>

## HttpRouter

`HttpRouter` es el valor nativo de router devuelto por `createRouter()`. Registra rutas y expone las funciones de método HTTP (`get`, `post`, `put`, `patch`, `delete`, `head`, `options`, `connect`, `query` y `trace`), `fallback`, `cors` y `listen`. Una solicitud `HEAD` conserva el estado y los headers de la respuesta, pero nunca transfiere un cuerpo.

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
## Patrones de ruta

El router soporta métodos HTTP estándar y parámetros de ruta:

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

## Canales de la petición

Un campo inesperado se rechaza solo en el `body`, que lo escribe quien envía para esta ruta. Los otros canales siempre llevan más de lo que un esquema nombra: toda petición tiene `host`, `user-agent` y `accept`, y un navegador añade cookies propias, así que `params`, `query`, `headers` y `cookies` leen los campos que declaran e ignoran el resto.

Una ruta que declara `body` lee JSON, así que una petición cuyo `Content-Type` es otro media type se rechaza con `415` y una cabecera `Accept: application/json`. Un tipo de proveedor que aún lleva JSON, como `application/vnd.api+json`, sí se lee. Una petición que no declara content type se lee como antes, y una ruta sin esquema de `body` no inspecciona el media type.

Una petición cuyo cuerpo no puede delimitarse se rechaza antes de leer ese cuerpo. Llevar `content-length` y `transfer-encoding` a la vez da al mensaje dos finales posibles, y cada salto entre el cliente y el servidor es libre de creer uno distinto, que es lo que explota el request smuggling; una petición así se responde con `400` y `ambiguous_framing`, en vez de resolverse adivinando. Un cuerpo delimitado pero ilegible, como datos chunked que no se pueden analizar, es `400` y `malformed_body`: solo un cuerpo que superó el límite de tamaño es `413`.

Probar un campo demuestra que está presente en el resto de esa rama, así que `if (request.body.nickname)` lo lee como `string` donde el esquema declara `string?`. Esto vale para cualquier ruta sobre un binding inmutable: una raíz mutable podría reasignarse entre la prueba y la lectura, así que allí el campo sigue siendo opcional.

Un campo de esquema de petición puede ser opcional. `nickname?: string` se lee como tres resultados en vez de dos: presente, ausente y erróneo. Un campo ausente produce el valor vacío, que `??` y `?.` leen con normalidad, mientras que un campo de tipo equivocado sigue siendo `400`. Los campos opcionales de petición hoy guardan escalares, porque la ausencia la distingue el lector de valor y los lectores de objeto anidado y de array aún no tienen equivalente; un esquema de respuesta puede omitir un campo de cualquier tipo soportado, ya que escribir uno solo tiene que dejarlo fuera. Estrechar un campo opcional entrega el valor que guarda, con todo lo que ese valor tiene: dentro de `if (request.query.tag)` el campo es un `string`, así que `request.query.tag.length` y `request.query.tag.toUpperCase()` se leen como en cualquier otra cadena.

Un campo de esquema puede ser un enum. El valor que cruza la red es el valor que declara el miembro: `Role.Admin = "admin"` es la cadena JSON `"admin"`, y `Level.High = 9` es el número `9`. Nada convierte un número en el nombre de su miembro a la salida, porque entonces el valor en el programa y el valor en la red serían dos cosas distintas y solo una de ellas sería la que compara un `switch`. La lectura es donde esto se paga: un valor del tipo correcto que no es un miembro declarado se rechaza con `400`, igual que un valor de tipo equivocado. Sin esa comprobación la red podría entregar al programa un `Level` con `5`, que no es ningún miembro que el programa declaró, y todo `switch` sobre él se caería. Un enum cuyos miembros llevan payload no se acepta, porque no tiene un único valor que ser; el rechazo nombra el campo y dice por qué.

Un campo de esquema de respuesta también puede ser una unión discriminada: cada variante un objeto, con un campo compartido que lleva un literal distinto en cada una. Sale como el objeto que su variante viva ya es, así que `{ kind: "done"; value: i32 } | { kind: "failed"; reason: string }` escribe `{"kind": "done","value": 42}` y nada más. No hay envoltorio, porque el campo discriminante es lo que le dice al lector qué variante recibió. Un esquema de petición la lee de vuelta del mismo modo, eligiendo la variante por su discriminante. Un cuerpo cuyo discriminante no nombra ninguna variante declarada se rechaza con `400`, exactamente como un valor de tipo equivocado: el cable no puede entregarle al programa una variante que nunca declaró.

Solo `body` es JSON escrito por quien envía. Los path params, la query, las cabeceras y las cookies llevan texto: `?limit=25` son dos caracteres en la red, y `/users/123` no dice si `123` es un identificador o un recuento. El esquema declarado decide cómo se lee ese texto, así que `id: string` acepta `/users/123` y `limit: i32` lee `?limit=25` como número. Un valor que el esquema no puede leer se rechaza con `400`, nombrando el canal que falló, como `Invalid request query`. Un cuerpo JSON sigue siendo estricto: `{"limit": "25"}` no satisface `limit: i32`.

<!-- @include: ../../../.fragments/modules/http/request-channels.md -->

## Peticiones rechazadas

Una petición que no encaja con sus esquemas se responde con `400` y un cuerpo que lleva `statusCode`, `code`, `message` e `issues`. El mensaje nombra el canal que falló, y cada issue nombra el `field`, el `validator` que la rechazó y el motivo. Una petición rechazada antes de que se ejecutara cualquier decoration, como una cuyo cuerpo no es JSON, tiene `issues` vacío.

<!-- @include: ../../../.fragments/modules/http/validation-issues.md -->

## Handlers en otro módulo

Un handler declarado en otro lugar se referencia por nombre. El módulo que registra la ruta resuelve el handler por su propia firma, así que todo tipo que esa firma nombra debe importarse allí también, incluido un alias de request que el archivo de rutas nunca escribe. Cuando una ruta declara más de un estado de respuesta, el handler anota la unión de los esquemas declarados, en cualquier orden.

<!-- @include: ../../../.fragments/modules/http/named-handler.md -->

## Dirección del cliente y proxies de confianza

El rate limit de una ruta se indexa por la dirección del cliente, y esa dirección es el peer de la conexión. `app.trustedProxies([...], identityHeader?)` lista los peers cuyas cabeceras de reenvío el servidor cree, como direcciones (`10.0.0.1`) o redes en formato CIDR (`10.0.0.0/8`).

<!-- @include: ../../../.fragments/modules/http/trusted-proxies.md -->

Detrás de un proxy listado el servidor lee `Forwarded`, o `X-Forwarded-For`, en su lugar: recorre la cadena desde la derecha y salta los saltos que también son de confianza, así que la primera dirección que no lo es será la más cercana por la que respondió la cadena de confianza. Pase `identityHeader` cuando el proxy use otra cabecera de dirección, como `"x-client-ip"`; reemplaza las cabeceras estándar y acepta la misma cadena de direcciones separada por comas. Solo se lee después de que el peer coincide con la lista de confianza, y una dirección malformada vuelve al peer en lugar de convertirse en una identidad nueva. Desde cualquier otro peer esas cabeceras se ignoran, porque un cliente puede escribirlas, y creerlas dejaría a un llamante presentar una dirección nueva por petición y nunca alcanzar un límite. Una entrada malformada rechaza la lista entera en vez de descartar una red en silencio, y el servidor se detiene en vez de arrancar con la política equivocada.

## Ciclo de vida

`app.listen(port)` bloquea hasta que el servidor se detiene. Hacer bind en un puerto falla por motivos que el programa puede prever (la dirección está ocupada, el puerto es privilegiado), así que un arranque fallido lanza `HttpError` en vez de terminar el proceso: quien llama decide entre otro puerto y rendirse. Importa `HttpError` para capturarlo. Una configuración de `app.cors(...)` rechazada sigue terminando el proceso, porque servir sin ninguna capa de CORS no es un estado que quien llama pueda elegir.

<!-- @include: ../../../.fragments/modules/http/listen-catch.md -->

`code` es un identificador estable para comparar; `message` es la mitad legible y nunca se analiza. Ambos son texto fijo, así que ninguno reserva memoria en la ruta de fallo. El mismo `HttpError` es lo que rechaza un `close` fallido, así que la tabla de abajo cubre los fallos operativos del módulo y no solo los que `listen` puede producir.

<!-- @include: ../../../.fragments/modules/http/listen-error-codes.md -->

`app.listen(port, options)` recibe un literal de `ServerOptions`. `host` es la dirección del bind, cuyo valor por defecto son todas las interfaces. `requestTimeout` limita una petición de extremo a extremo, cubriendo la lectura del cuerpo y el handler; pasado ese tiempo el cliente recibe `503` y el handler se abandona. `maxConcurrentRequests` limita cuántas peticiones se ejecutan a la vez, y una petición que llega espera un permiso en vez de ser rechazada, con `requestTimeout` manteniendo esa espera finita. `maxConnections` limita cuántas conexiones están abiertas a la vez, que es otro número: una conexión cuesta un descriptor, un búfer de lectura y una task desde el momento en que se acepta, antes de haber enviado nada que un límite de peticiones pudiera contar, y un cliente que abre sockets y no envía nada se detiene con esto y con nada más. Pasado el límite el servidor deja de aceptar, así que las conexiones en espera quedan en la cola del sistema operativo y no en el servidor. Viene desactivado por defecto, a diferencia del reloj y del tope de cabeceras: aquellos tienen un valor que sirve para todo despliegue, y este no, porque el número que es generoso en una máquina agota el límite de descriptores de otra. `shutdownTimeout` limita cuánto tiempo espera un cierre por las peticiones que siguen en curso. `logger` es false por defecto; defínalo como true para escribir un evento de acceso estructurado por respuesta terminada en stderr. Las opciones se escriben inline porque su formato de duración se analiza en tiempo de compilación.

El rate limit del servidor no es una de estas opciones. Es una política del servidor y no de la conexión, así que se define en el router con `app.rateLimit({ max: 100, timeWindow: "1 minute" })`, junto a `app.cors(...)` y `app.trustedProxies(...)`: quien lee el router ve en un solo lugar todo lo que el servidor aplica, mientras que `listen` se queda con la dirección y la conexión. Una ruta que declara `config.rateLimit` sigue contando contra el suyo.

`headerTimeout` y `maxHeaderSize` pertenecen a la conexión, no a la petición, y ambas están activas sin necesidad de escribirlas: 10 segundos y 64 KiB. Acotan la ventana que un timeout de petición no ve. Un cliente que abre una conexión y envía sus cabeceras byte a byte nunca produce una petición, así que nada que una ruta o `requestTimeout` alcance llega a ejecutarse, mientras la plaza de conexión sigue ocupada; unos cientos de esas agotan un servidor que responde tráfico real en milisegundos. El reloj cubre solo el bloque de cabeceras, porque un cuerpo lento ya está acotado por `requestTimeout`, y el límite de tamaño cubre la línea de petición y las cabeceras juntas, para que el cliente no haga que el servidor retenga megabytes por conexión antes de que una ruta se ejecute.

Ninguna de las dos acepta un valor que las desactive: `maxHeaderSize: "off"` se rechaza, y un `headerTimeout` de cero también, porque el estado desactivado de cada una es justo el ataque que existe para impedir. `maxHeaderSize` además tiene un suelo de `"8kib"`, que es el bloque de cabeceras más pequeño con el que el parser acepta funcionar.

`keepAlive` decide si una conexión puede llevar más de una petición, y viene activado sin escribirlo. Desactivarlo responde cada petición con `Connection: close`, lo que conviene para un servidor detrás de un proxy que mantiene su propio pool de conexiones, donde la reutilización de este lado no aporta nada y cuesta un socket ocupado. No hay un timeout de inactividad aparte: `headerTimeout` cubre cada petición de la conexión y no solo la primera, así que ya es lo que limita una conexión inactiva, y un segundo reloj sobre la misma ventana sería solo un segundo número que equivocar.

`tls` sirve HTTPS con la cadena de certificados y la clave privada en las rutas que indica, ambas obligatorias y ambas leídas cuando el servidor arranca. Un archivo que no existe, que no se puede leer, que no contiene lo que debería, o una clave que no pertenece a su certificado, detienen el servidor con `ERR_HTTP_TLS` antes de vincular el puerto: el error está en cómo se arrancó el servidor, y un servidor que arrancara igualmente estaría sirviendo en claro en un puerto que debía ir cifrado. El piso de protocolo es TLS 1.2, y eso no es una configuración; las versiones por debajo no están implementadas, así que no hay nada que pueda reactivarlas. La conexión anuncia HTTP/2 y HTTP/1.1, y el cliente elige.

Cuando `tyrus.json` define `"development": { "https": true }` y el programa se ejecuta con `TYRUS_ENV=development`, un servidor arrancado sin `tls` sirve HTTPS de todos modos, con un certificado para `localhost`, `127.0.0.1` y `::1` firmado por una autoridad certificadora local de desarrollo. La autoridad se crea en el primer arranque de ese tipo, en el directorio de configuración del usuario (`tyrus/dev-https`), se anuncia una vez en stderr y se reutiliza después, así que confiar en ella una vez en el navegador o en el sistema basta; el certificado de `localhost` se emite de nuevo en cada arranque. Instalar la autoridad como confiable queda a cargo del desarrollador, porque un programa no debe añadir por su cuenta un certificado raíz al sistema. `TYRUS_DEV_HTTPS_DIR` guarda la autoridad en otro directorio. Un certificado que no se puede crear o leer detiene el servidor con `ERR_HTTP_TLS`. Un servidor que pasa `tls` siempre sirve su propio certificado, y en cualquier otro entorno la configuración no hace nada, así que una ejecución de producción nunca sirve un certificado de desarrollo.

<!-- @include: ../../../.fragments/modules/http/server-options.md -->

### Arrancar sin bloquear

`app.start(port, options?)` hace el bind igual que `listen`, y falla igual, pero devuelve un `HttpServer` en vez de bloquear. Ese handle es lo que permite detener el servidor desde dentro del programa.

<!-- @include: ../../../.fragments/modules/http/server-handle.md -->

`server.port()` es el puerto realmente vinculado, y es la única forma de conocerlo tras pedir `0`. `server.close()` deja de aceptar conexiones nuevas y se resuelve cuando terminan las peticiones que ya estaban en curso. `server.closed()` se resuelve igual sin pedir el cierre, así una parte del programa puede esperar una parada que decide otra.

`shutdownTimeout` limita cuánto espera `close`, y limita también las peticiones mismas: pasado el plazo, las conexiones aún abiertas se terminan, lo que trunca lo que estuvieran enviando. Ese corte es deliberado. Una petición que pasó el plazo es, por definición, una que no terminó en el tiempo que el programa permitió, y la alternativa a cortarla no es una respuesta íntegra, sino un proceso que un único handler atascado puede mantener vivo para siempre. Sin un `shutdownTimeout` la espera es ilimitada y nada se corta.

Un cierre que tuvo que cortar peticiones **falla**: la promesa se rechaza con `HttpError` llevando `ERR_HTTP_SHUTDOWN_TIMEOUT`, porque un apagado que terminó peticiones vivas no es la parada elegante que el programa pidió, y un programa que fija un código de salida, vuelca un log o informa a un orquestador no tiene otra manera de saber la diferencia. Un programa que no lo captura se detiene ahí, con el código y el mensaje en stderr y un estado de salida distinto de cero, que es lo mismo que hace cualquier rechazo no capturado. Cerrar un handle que nunca se creó se rechaza con `ERR_HTTP_SHUTDOWN`; informar éxito para un cierre que no cerró nada dejaría al programa creyendo que su servidor está caído.

Liberar el handle no detiene el servidor. Detenerlo es algo que el programa pide, así que un handle que sale de ámbito deja el proceso sirviendo, igual que hace `listen`.

`HEAD` responde lo que respondería el `GET` equivalente: el mismo estado, las mismas cabeceras, incluida una `Content-Length` que describe el cuerpo que se construyó y se retuvo, y ningún cuerpo.

Un servidor en ejecución también se detiene solo cuando el proceso recibe SIGINT (Ctrl+C) o SIGTERM, sin escribir nada para ello: todo servidor se cierra como lo hace `server.close()`, respondiendo las peticiones ya en curso, avisando a los WebSockets abiertos de que se van y cortando lo que supere `shutdownTimeout`, y luego el proceso termina, con estado `0` cuando todas las peticiones terminaron y `1` cuando el plazo tuvo que cortar alguna. Un `listen` no retorna mientras eso ocurre, así que el código posterior no se ejecuta ni puede terminar el proceso antes de tiempo. Una segunda señal termina el proceso de inmediato, con estado `130` para SIGINT y `143` para SIGTERM, para quien no quiere esperar. Un programa que no sirve nada mantiene el comportamiento por defecto, en el que la señal simplemente lo termina.

## Configuración de ruta

Las opciones de ruta pueden incluir `config`, un objeto tipado de ajustes por ruta. Tanto `config` como cada una de sus claves son opcionales, pero una clave presente debe estar completa.

<!-- @include: ../../../.fragments/modules/http/route-config.md -->

`bodyLimit` es un tamaño en bytes escrito como cadena que sustituye el valor por defecto del servidor, de 2 MB. Las unidades decimales (`kb`, `mb`, `gb`) son potencias de 1000 y las binarias (`kib`, `mib`, `gib`) son potencias de 1024, y `"off"` desactiva el límite por completo, lo que acepta cualquier tamaño de cuerpo y es una concesión frente a la denegación de servicio que solo conviene en una ruta interna de confianza. Un cuerpo por encima del límite efectivo se rechaza con `413`.

`rateLimit` declara `max`, un recuento entero de peticiones por identidad de cliente, y `timeWindow`, una cadena de duración como `"1m"`, `"30s"`, `"500ms"` o la forma verbosa `"10 seconds"`; ambas son obligatorias cuando `rateLimit` está presente. `globalMax` es un tope entero opcional compartido por todas las identidades que usan ese límite. `ban` es un recuento opcional no negativo de peticiones consecutivas que superan el límite de la propia identidad; después de ese recuento, la identidad recibe `403` con `rate_limit_banned` hasta que `banWindow` expire. `ban: 0` bloquea en la primera petición excedida y `banWindow` usa `timeWindow` por defecto. Agotar `globalMax` nunca suma una ocurrencia de bloqueo, así que un servidor ocupado no puede bloquear a un cliente que se comporta correctamente. El límite es un token bucket por identidad de cliente, aplicado antes de leer el cuerpo. Empieza con `max` tokens y se recarga continuamente durante `timeWindow`, así que una ráfaga no puede usar dos ventanas completas en su límite. Cuando `globalMax` está presente, un segundo token bucket empieza con esa cantidad de tokens y se comparte entre todas las identidades; una petición solo continúa cuando ambos buckets tienen crédito. Un cubo agotado responde `429` con `Retry-After`. La tabla de cubos de identidad está acotada, y una tabla llena descarta la identidad usada menos recientemente en vez de rechazar a un cliente que nunca ha visto, así que llenarla desde muchas direcciones no convierte al limitador en la denegación de servicio que existe para evitar.

El `rateLimit` de una ruta sustituye a `app.rateLimit(...)` para esa ruta, en vez de sumarse a él, así que una ruta puede ser tan más laxa como más estricta que el valor por defecto del servidor. Definir el límite en el router es su lugar habitual: un límite que hay que repetir en cada ruta es un límite que alguna ruta acabará sin tener.

Los formatos de `bodyLimit` y `timeWindow` se validan en tiempo de compilación, así que se escriben inline.

## CORS

`app.cors(options)` instala el middleware de CORS sobre todo el router y atiende las peticiones de preflight `OPTIONS` antes del despacho de ruta. `origin`, `allowedHeaders` y `exposedHeaders` son arrays de cadenas; `methods` está restringido a los literales de método HTTP en mayúsculas, así que una errata es un error de tipos. `allowedHeaders` sigue siendo un array de cadenas corriente a propósito, porque una aplicación puede autorizar una cabecera que ella misma inventó. `maxAge` va en segundos, y `0` la deja sin valor.

## CSRF

`app.csrf({ cookie, header })` habilita una comprobación double-submit opcional para rutas autenticadas por cookie. Antes de que una petición insegura llegue a un handler, el runtime compara la cookie y la cabecera configuradas en tiempo constante; un valor ausente o diferente devuelve `403` con `csrf_invalid`. La generación del token y su vínculo con la sesión siguen siendo política de la aplicación. Consulta [CsrfOptions](./csrf-options.md).

`"*"` se acepta en `origin` y `allowedHeaders`, pero no junto a `credentials: true`. El navegador rechaza ese par por completo en vez de estrecharlo, así que toda petición con credenciales fallaría; el compilador señala el `"*"` que lo causó.

::: danger error
<!-- @include: ../../../.fragments/modules/http/cors-credentials.md -->
:::

Los orígenes se comprueban mientras siguen siendo literales. El navegador envía `Origin: <esquema>://<host>[:<puerto>]` y nada más, así que una entrada escrita con ruta, query, barra final o sin esquema se compara con un valor que nunca puede contenerlas, y en silencio no coincide con nada. Ese fallo es invisible en tiempo de ejecución, y por eso aquí es un error de compilación. Una entrada que lleva una ruta recibe un Quick Fix que la recorta; la falta de esquema no, porque `http` y `https` son orígenes distintos y adivinar produciría una regla que parece correcta y no coincide con nada.

Una lista `origin` vacía también se rechaza: no coincide con ningún origen, lo que rechaza toda petición cross-origin, y un router que quisiera eso sencillamente no llamaría a `cors`.

Las mismas reglas se aplican de nuevo al arrancar, para valores que no son literales. Una configuración que el runtime rechaza termina el proceso en vez de lanzar, porque servir sin capa de CORS no es un estado que quien llama pueda elegir.

## Peticiones salientes

`app.fetchPolicy(options)` indica adónde puede ir `fetch`. Nada se rechaza hasta que el programa lo escribe: hablar con `10.0.0.5` o con `localhost` es habitual, y un runtime que lo rechazara por defecto enseñaría a su autor a desactivar la protección por completo.

<!-- @include: ../../../.fragments/modules/http/fetch-policy.md -->

`denyPrivate` rechaza destinos accesibles solo desde dentro: loopback, los rangos privados, link-local y el resto del espacio en el que ningún host de internet pública responde. `allow` es una lista de excepciones, no una lista de permitidos. Nombra hosts que pueden alcanzarse aunque su dirección fuera rechazada, así que añadir una entrada solo amplía lo que el programa alcanza, nunca lo restringe.

La política existe para una forma concreta de programa: una ruta que entrega a `fetch` una URL elegida por el cliente. La petición sale desde dentro de la red y por eso alcanza aquello que la red protegía. `169.254.169.254` es el servicio de metadatos de la nube, que responde credenciales a quien logre alcanzarlo y trata la accesibilidad como autenticación; una caché o un panel de administración en una dirección privada está protegido igual.

Un destino se juzga por la dirección a la que resuelve, no por cómo se escribe. Comprobar el nombre del host no sería comprobación alguna: nada impide que un nombre público resuelva a una dirección privada, y una política que confiara en la grafía aprobaría el servicio de metadatos en cuanto alguien apuntara un dominio hacia él. Por el mismo motivo, cada salto de una redirección se comprueba como el primero, porque una redirección nombra un destino que el programa nunca escribió.

Un destino rechazado rechaza la promise con `ERR_HTTP_FETCH_BLOCKED`, que es un código propio y no el mismo de un nombre que no resuelve: a quien se le dice que su nombre de host está mal buscaría en el lugar equivocado algo que decidió su propia política.

## Cabeceras de seguridad

Las cabeceras de seguridad se escriben como cualquier otra cabecera de respuesta, con `reply.header(name, value)`. No hay un conjunto predefinido que las añada: lo que el navegador recibe es lo que el handler escribió, y el editor ofrece las cuatro por nombre, con sus valores, dentro de `reply.header("`.

<!-- @include: ../../../.fragments/modules/http/security-headers.md -->

<!-- @include: ../../../.fragments/modules/http/security-headers-table.md -->

Cada una es una instrucción estrecha para el navegador, y un cliente que la ignora no se ve afectado.

El editor también ofrece `content-security-policy` y `strict-transport-security`, y deja el valor de ambas a la aplicación. Una política lo bastante genérica para toda aplicación o es tan laxa que no protege nada o es tan estricta que rompe la página, así que lo que debe decir es decisión de la aplicación. `strict-transport-security` es una promesa sobre TLS: envíala solo desde detrás de TLS, porque sobre HTTP plano pide al navegador que rechace la conexión que funciona.

Nada de esto hace que una aplicación sea segura frente a cross-site scripting. Estas cabeceras reducen lo que el navegador hace con una respuesta; no dicen nada sobre lo que la aplicación pone en ella.

Una respuesta que el propio router produjo, como un `404` para una ruta sin coincidencia, no pasó por ningún handler y por eso no lleva ninguna de ellas.

## Respuestas que no encajan con su schema

Cuando un handler produce una respuesta que no satisface el schema declarado por la ruta, el cliente recibe un `500` genérico con `code: "internal_server_error"` y nada más. El cliente no causó el fallo y no puede actuar sobre él, y los nombres de campo implicados describen el schema del propio servidor, no algo que el cliente enviara.

El campo y la regla que fallaron van a stderr, donde los verá quien opera y puede corregirlo. Esto es deliberadamente distinto del contrato del `400`: una petición rechazada sí nombra el campo y la regla en su cuerpo, porque allí el fallo es del cliente y es él quien lo corrige.

## Pre-handlers

Las opciones de ruta pueden incluir `preHandler`, un array literal de funciones síncronas nombradas. Importe `HttpRequest` y `HttpResponse` al declarar un pre-handler. Recibe el `HttpRequest` sin procesar y devuelve `HttpResponse | true`: `true` continúa al siguiente pre-handler o controller, mientras que un `HttpResponse` detiene la cadena y se envía inmediatamente. La cadena queda fija en tiempo de compilación y está disponible tanto en las rutas como en `fallback`.

## Documentación de la API

`app.docs({ path?, title?, version?, description?, auth?, css?, preHandler? })` publica un documento OpenAPI 3.1 en `<path>/openapi.json` y una página Swagger UI en `<path>`, que es `/docs` salvo que `path` indique otra cosa. Nada se publica hasta que el programa lo llama. El documento se construye durante la compilación a partir del contrato declarado de cada ruta: parámetros de ruta, los schemas de `params`, `query`, `headers` y `cookies`, el cuerpo por tipo de contenido y el tipo de cada status en `response`, con interfaces y enums como schemas nombrados. Una ruta registrada después de la llamada también aparece. `preHandler` protege la página, el documento y los archivos de Swagger UI por igual, y esos archivos los sirve el propio programa, así que la página funciona sin acceso a internet. Los validators de los campos de los schemas aparecen en el documento como los límites que imponen: `@min`, `@max`, `@range`, `@minLength`, `@maxLength`, `@length`, `@minItems`, `@maxItems`, `@unique`, `@regex`, `@email`, `@uuid`, `@url`, `@in` y similares se convierten en palabras clave de JSON Schema, y las reglas que JSON Schema no puede expresar, como `@cpf`, `@cnpj`, `@e164` o `@powerOfTwo`, se listan en `x-tyrus-validator` tal como se escribieron.

Todo cuerpo JSON del documento incluye un ejemplo construido a partir de su schema, así que la página muestra un valor que respeta los límites declarados. Una ruta WebSocket aparece como un `GET` respondido con `101 Switching Protocols` y marcado con `x-tyrus-websocket`. Dos interfaces con el mismo nombre en módulos distintos conservan schemas propios: la segunda pasa a `Name2`, y toda referencia de su ruta la sigue. `auth` indica cómo se autoriza la API, escrito como literal porque el documento se construye durante la compilación: `bearer: true` (con `bearerFormat`, como `"JWT"`), `apiKey: { name, in }` con `in` igual a `"header"`, `"query"` o `"cookie"`, y `oauth2: { authorizationUrl?, tokenUrl, scopes? }`. Cada esquema se convierte en una alternativa que la página ofrece en su botón Authorize, y la autorización se conserva entre recargas. `auth` describe cómo se autorizan los clientes; las rutas siguen imponiéndolo con su `preHandler`. `css` añade estilos a la página después de la hoja de estilos de Swagger UI.

<!-- @include: ../../../.fragments/modules/http/create-router/api-docs.md -->

## Manejo de errores

Declara el cuerpo de error en la aplicación y mapea un error de dominio en el límite del controller al status HTTP elegido. El status HTTP ya está disponible al cliente como status de la respuesta y no necesita duplicarse en JSON.

Un handler no puede dejar escapar un error: el servidor lo llama sin ningún `catch` alrededor, así que un handler que lanza, inline o referenciado por nombre, se rechaza con `E3298`. Captura el error dentro del handler y responde con el status que representa.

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
