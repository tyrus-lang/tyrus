```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function useClosedSocket(): Promise<void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    socket.close();
    try {
        await socket.receiveFrom(32, 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_CLOSED"
    }
}
```
