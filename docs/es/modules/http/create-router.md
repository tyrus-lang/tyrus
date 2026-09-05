---
title: createRouter
description: Crea un router HTTP mediante tyrus:http.
---

# createRouter

`createRouter` crea un router HTTP nativo. Las rutas se declaran con un objeto de ruta: `response` mapea cada status code a la interface que describe su payload, y `handler` recibe `(request, reply)`. Los schemas de solicitud y respuesta aceptan campos escalares, interfaces anidadas declaradas y arrays de ambos; los campos de respuesta pueden ser opcionales y, en ese caso, un campo ausente se omite del objeto JSON. Los schemas de solicitud siguen siendo estrictos y rechazan propiedades que no están declaradas en cualquier nivel del objeto.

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

Un campo de esquema de petición puede ser opcional. `nickname?: string` se lee como tres resultados en vez de dos: presente, ausente y erróneo. Un campo ausente produce el valor vacío, que `??` y `?.` leen con normalidad, mientras que un campo de tipo equivocado sigue siendo `400`. Los campos opcionales de petición hoy guardan escalares, porque la ausencia la distingue el lector de valor y los lectores de objeto anidado y de array aún no tienen equivalente; un esquema de respuesta puede omitir un campo de cualquier tipo soportado, ya que escribir uno solo tiene que dejarlo fuera.

Solo `body` es JSON escrito por quien envía. Los path params, la query, las cabeceras y las cookies llevan texto: `?limit=25` son dos caracteres en la red, y `/users/123` no dice si `123` es un identificador o un recuento. El esquema declarado decide cómo se lee ese texto, así que `id: string` acepta `/users/123` y `limit: i32` lee `?limit=25` como número. Un valor que el esquema no puede leer se rechaza con `400`, nombrando el canal que falló, como `Invalid request query`. Un cuerpo JSON sigue siendo estricto: `{"limit": "25"}` no satisface `limit: i32`.

<!-- @include: ../../../.fragments/modules/http/request-channels.md -->

## Peticiones rechazadas

Una petición que no encaja con sus esquemas se responde con `400` y un cuerpo que lleva `statusCode`, `code`, `message` e `issues`. El mensaje nombra el canal que falló, y cada issue nombra el `field`, el `validator` que la rechazó y el motivo. Una petición rechazada antes de que se ejecutara cualquier decoration, como una cuyo cuerpo no es JSON, tiene `issues` vacío.

<!-- @include: ../../../.fragments/modules/http/validation-issues.md -->

## Handlers en otro módulo

Un handler declarado en otro lugar se referencia por nombre. El módulo que registra la ruta resuelve el handler por su propia firma, así que todo tipo que esa firma nombra debe importarse allí también, incluido un alias de request que el archivo de rutas nunca escribe. Cuando una ruta declara más de un estado de respuesta, el handler anota la unión de los esquemas declarados, en cualquier orden.

<!-- @include: ../../../.fragments/modules/http/named-handler.md -->

## Dirección del cliente y proxies de confianza

El rate limit de una ruta se indexa por la dirección del cliente, y esa dirección es el peer de la conexión. `app.trustedProxies([...])` lista los peers cuyas cabeceras de reenvío el servidor cree, como direcciones (`10.0.0.1`) o redes en formato CIDR (`10.0.0.0/8`).

<!-- @include: ../../../.fragments/modules/http/trusted-proxies.md -->

Detrás de un proxy listado el servidor lee `Forwarded`, o `X-Forwarded-For`, en su lugar: recorre la cadena desde la derecha y salta los saltos que también son de confianza, así que la primera dirección que no lo es será la más cercana por la que respondió la cadena de confianza. Desde cualquier otro peer esas cabeceras se ignoran, porque un cliente puede escribirlas, y creerlas dejaría a un llamante presentar una dirección nueva por petición y nunca alcanzar un límite. Una entrada malformada rechaza la lista entera en vez de descartar una red en silencio, y el servidor se detiene en vez de arrancar con la política equivocada.

## Ciclo de vida

`app.listen(port)` bloquea hasta que el servidor se detiene. Hacer bind en un puerto falla por motivos que el programa puede prever (la dirección está ocupada, el puerto es privilegiado), así que un arranque fallido lanza `HttpError` en vez de terminar el proceso: quien llama decide entre otro puerto y rendirse. Importa `HttpError` para capturarlo. Una configuración de `app.cors(...)` rechazada sigue terminando el proceso, porque servir sin ninguna capa de CORS no es un estado que quien llama pueda elegir.

<!-- @include: ../../../.fragments/modules/http/listen-catch.md -->

`code` es un identificador estable para comparar; `message` es la mitad legible y nunca se analiza. Ambos son texto fijo, así que ninguno reserva memoria en la ruta de fallo.

<!-- @include: ../../../.fragments/modules/http/listen-error-codes.md -->

`app.listen(port, options)` recibe un literal de `ServerOptions`. `host` es la dirección del bind, cuyo valor por defecto son todas las interfaces. `requestTimeout` limita una petición de extremo a extremo, cubriendo la lectura del cuerpo y el handler; pasado ese tiempo el cliente recibe `503` y el handler se abandona. `maxConcurrentRequests` limita cuántas peticiones se ejecutan a la vez, y una petición que llega espera un permiso en vez de ser rechazada, con `requestTimeout` manteniendo esa espera finita. `shutdownTimeout` limita cuánto tiempo espera un cierre por las peticiones que siguen en curso. Las opciones se escriben inline porque su formato de duración se analiza en tiempo de compilación.

<!-- @include: ../../../.fragments/modules/http/server-options.md -->

### Arrancar sin bloquear

`app.start(port, options?)` hace el bind igual que `listen`, y falla igual, pero devuelve un `HttpServer` en vez de bloquear. Ese handle es lo que permite detener el servidor desde dentro del programa.

<!-- @include: ../../../.fragments/modules/http/server-handle.md -->

`server.port()` es el puerto realmente vinculado, y es la única forma de conocerlo tras pedir `0`. `server.close()` deja de aceptar conexiones nuevas y se resuelve cuando terminan las peticiones que ya estaban en curso. `server.closed()` se resuelve igual sin pedir el cierre, así una parte del programa puede esperar una parada que decide otra.

`shutdownTimeout` limita cuánto espera `close`. Pasado ese plazo el cierre se resuelve igualmente; las peticiones que siguen en curso no se cortan, porque las conexiones pertenecen a la capa de servidor y no hay manera de terminarlas desde aquí. Un programa que no puede exceder su plazo termina el proceso por su cuenta.

Liberar el handle no detiene el servidor. Detenerlo es algo que el programa pide, así que un handle que sale de ámbito deja el proceso sirviendo, igual que hace `listen`.

`HEAD` responde lo que respondería el `GET` equivalente: el mismo estado, las mismas cabeceras, incluida una `Content-Length` que describe el cuerpo que se construyó y se retuvo, y ningún cuerpo.

## Configuración de ruta

Las opciones de ruta pueden incluir `config`, un objeto tipado de ajustes por ruta. Tanto `config` como cada una de sus claves son opcionales, pero una clave presente debe estar completa.

<!-- @include: ../../../.fragments/modules/http/route-config.md -->

`bodyLimit` es un tamaño en bytes escrito como cadena que sustituye el valor por defecto del servidor, de 2 MB. Las unidades decimales (`kb`, `mb`, `gb`) son potencias de 1000 y las binarias (`kib`, `mib`, `gib`) son potencias de 1024, y `"off"` desactiva el límite por completo, lo que acepta cualquier tamaño de cuerpo y es una concesión frente a la denegación de servicio que solo conviene en una ruta interna de confianza. Un cuerpo por encima del límite efectivo se rechaza con `413`.

`rateLimit` declara `max`, un recuento entero de peticiones, y `timeWindow`, una cadena de duración como `"1m"`, `"30s"`, `"500ms"` o la forma verbosa `"10 seconds"`; ambas son obligatorias cuando `rateLimit` está presente. El límite es una ventana fija por ruta, aplicada antes de leer el cuerpo, y una ventana agotada responde `429` con `Retry-After`. La tabla de cubos está acotada, y una tabla llena descarta la ventana más antigua en vez de rechazar a un cliente que nunca ha visto, así que llenarla desde muchas direcciones no convierte al limitador en la denegación de servicio que existe para evitar.

`rateLimit.key` es opcional y nombra la cabecera cuyo valor identifica a quien llama. Sin ella la ruta cuenta por dirección del cliente, lo que falla en dos casos: muchos llamantes tras una dirección comparten un cubo, y uno que rota direcciones escapa del suyo. Con `key: "authorization"` cada llamante se cuenta por separado. Una petición que no lleva la cabecera vuelve a contarse por su dirección, en vez de entrar en un cubo anónimo compartido que un solo llamante podría agotar para todos los demás. El valor se pasa por hash para formar la clave del cubo y nunca se almacena: la cabecera que identifica a quien llama normalmente es su credencial.

Los formatos de `bodyLimit`, `timeWindow` y `key` se validan en tiempo de compilación, así que se escriben inline.

## Cabeceras de seguridad

`app.securityHeaders()` añade un conjunto pequeño y fijo de cabeceras a toda respuesta, incluidas las que el propio router produce, como un `404`.

<!-- @include: ../../../.fragments/modules/http/security-headers.md -->

<!-- @include: ../../../.fragments/modules/http/security-headers-table.md -->

Cada una es una instrucción estrecha para el navegador, y un cliente que la ignora no se ve afectado: `nosniff` impide que el navegador adivine el tipo de contenido, que es lo que convierte una respuesta JSON en script ejecutado; `no-referrer` mantiene las rutas de las peticiones, que en una API llevan identificadores, fuera del `Referer` de aquello a lo que la respuesta enlaza; y las dos últimas rechazan el enmarcado y la incrustación desde otro origen, las dos formas de la misma defensa contra el clickjacking.

Un handler que define una de estas cabeceras por su cuenta conserva su valor, así que el conjunto es un suelo, no una imposición.

No hay `Content-Security-Policy` aquí, a propósito. Una lo bastante genérica para toda aplicación o es tan laxa que no protege nada o es tan estricta que rompe la página, y en ambos casos sería una política que el servidor inventó en lugar de la aplicación. Tampoco hay `Strict-Transport-Security`: es una promesa sobre TLS, y enviarla sobre HTTP plano pide al navegador que rechace la conexión que funciona.

Nada de esto hace que una aplicación sea segura frente a cross-site scripting. Estas cabeceras reducen lo que el navegador hace con una respuesta; no dicen nada sobre lo que la aplicación pone en ella.

El conjunto es opt-in porque solo importa para respuestas que ve un navegador. Un servidor que atiende a otros programas no gana nada con él.

## Pre-handlers

Las opciones de ruta pueden incluir `preHandler`, un array literal de funciones síncronas nombradas. Importe `HttpRequest` y `HttpResponse` al declarar un pre-handler. Recibe el `HttpRequest` sin procesar y devuelve `HttpResponse | true`: `true` continúa al siguiente pre-handler o controller, mientras que un `HttpResponse` detiene la cadena y se envía inmediatamente. La cadena queda fija en tiempo de compilación y está disponible tanto en las rutas como en `fallback`.

## Manejo de errores

Declara el cuerpo de error en la aplicación y mapea un error de dominio en el límite del controller al status HTTP elegido. El status HTTP ya está disponible al cliente como status de la respuesta y no necesita duplicarse en JSON.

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
