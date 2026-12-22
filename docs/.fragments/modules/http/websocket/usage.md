```tyrus
import { connectWebSocket, createRouter, HttpError, HttpRouter, HttpServer, WebSocket, WebSocketMessage } from "tyrus:http";

async function echoMessages(socket: WebSocket): Promise<Result<void, HttpError>> {
    let open: boolean = true;
    while (open) {
        const message: WebSocketMessage? = await socket.receive()?;
        if (message) {
            if (message.binary) {
                await socket.sendBytes(message.bytes)?;
            } else {
                await socket.sendText(`echo ${message.text}`)?;
            }
        } else {
            open = false;
        }
    }
    return Ok();
}

async function echo(socket: WebSocket): Promise<void> {
    match (await echoMessages(socket)) {
        Ok() => {}
        Err(error) => { printError(error.code); }
    }
}

async function talk(url: string): Promise<Result<void, HttpError>> {
    const socket: WebSocket = await connectWebSocket(url, ["chat"])?;
    await socket.sendText("hello")?;
    const reply: WebSocketMessage? = await socket.receive()?;
    if (reply) {
        print(reply.text); // echo hello
    }
    await socket.close()?;
    return Ok();
}

async function main(): Promise<void> {
    const app: HttpRouter = createRouter();
    app.ws("/echo", { handler: echo, origins: ["https://app.example.com"], subprotocols: ["chat"], maxMessageBytes: 65536 });
    const server: HttpServer = app.listen(3000) onfail {
        printError(server.code);
        return;
    };
    match (await talk("ws://127.0.0.1:3000/echo")) {
        Ok() => {}
        Err(error) => { printError(error.code); }
    }
    await server.close();
}
```
