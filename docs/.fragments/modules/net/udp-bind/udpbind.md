```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function openSocket(): Promise<void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    console.log(socket.localAddress()); // "127.0.0.1:random-port"
    socket.close();
}
```
