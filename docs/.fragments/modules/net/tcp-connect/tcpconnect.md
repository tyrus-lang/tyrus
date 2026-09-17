```tyrus
import { NetError, TcpStream, tcpConnect } from "tyrus:net";

async function connect(): Promise<void> throws NetError {
    const stream: TcpStream = await tcpConnect("127.0.0.1:8080", 1000);
    stream.close();
}
```
