```tyrus
import { NetError, UdpPacket, UdpSocket, udpBind } from "tyrus:net";

async function receive(): Promise<void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    const packet: UdpPacket = await socket.receiveFrom(1024, 1000);
    console.log(packet.data.length, packet.address); // 5, "127.0.0.1:50000"
    socket.close();
}
```
