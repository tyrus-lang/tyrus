```tyrus
import { NetError, TcpListener, TcpStream, tcpListen } from "tyrus:net";

async function acceptOne(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress()); // "127.0.0.1:random-port"
    const stream: TcpStream = await listener.accept(1000);
    console.log(stream.peerAddress()); // "127.0.0.1:random-port"
    stream.close();
    listener.close();
}
```
