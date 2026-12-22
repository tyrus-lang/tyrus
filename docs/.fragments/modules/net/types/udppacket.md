```tyrus
import { NetError, UdpPacket, UdpSocket, udpBind } from "tyrus:net";

async function receive(): Promise<void> {
    const socket: UdpSocket = await udpBind("127.0.0.1:0") onfail {
        printError(socket.code);
        return;
    };
    const packet: UdpPacket = await socket.receiveFrom(1024, 1000) onfail {
        printError(packet.code);
        socket.close();
        return;
    };

    print(packet.data.length, packet.address); // 5 127.0.0.1:50000
    socket.close();
}
```
