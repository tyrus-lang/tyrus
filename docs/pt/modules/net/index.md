---
title: tyrus:net
description: APIs nativas de endereços, resolução de nomes, TCP e UDP assíncronos e sondagens de rede condicionais à capacidade.
---

# tyrus:net

`tyrus:net` oferece parsing validado de endereços, resolução de nomes do sistema, comunicação TCP e UDP assíncrona e sondagens de rede condicionais à capacidade para programas nativos.

## Imports

<SignatureBlock>import { NetError, TcpListener, TcpStream, UdpPacket, UdpSocket, tcpConnect, tcpListen, udpBind, ping, traceroute, supportsIcmp, parseIpAddress, parseSocketAddress, resolve, reverseLookup } from "tyrus:net";</SignatureBlock>

## Parsing e resolução de endereços

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`parseIpAddress`](./parse-ip-address.md) | `(value: string) => IpAddress?` | Faz parsing de um endereço IPv4 ou IPv6 sem realizar I/O. |
| [`parseSocketAddress`](./parse-socket-address.md) | `(value: string) => SocketAddress?` | Faz parsing de um endereço com porta, incluindo a notação IPv6 entre colchetes. |
| [`resolve`](./resolve.md) | `(host: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Resolve um host pelo resolvedor do sistema. |
| [`reverseLookup`](./reverse-lookup.md) | `(address: string, timeoutMs?: u64) => Promise<string> throws NetError` | Realiza resolução reversa de nome para um endereço. |

Texto de endereço inválido retorna um opcional ausente nas funções de parsing. Falhas de resolução rejeitam com `NetError`, cujo `code` estável identifica a falha e cuja `message` é legível.

## Contrato e suporte

Os handles de rede são tipos importados explícitos. Os métodos emprestam o handle, portanto o socket continua utilizável até `close()`; fechá-lo interrompe I/O pendente e as operações posteriores rejeitam com `ERR_NET_CLOSED`. Operações TCP e UDP podem ocorrer concorrentemente, mas cada operação do socket é serializada pelo handle. `NetworkInterface` continua sendo fornecida por `tyrus:os` para evitar um tipo duplicado de interface de rede.

| Código | Significado |
|------|---------|
| `ERR_NET_INVALID_ADDRESS` | O texto do endereço é inválido. |
| `ERR_NET_TIMEOUT` | A operação excedeu seu timeout. |
| `ERR_NET_PERMISSION` | O sistema operacional ou sandbox negou a operação. |
| `ERR_NET_CLOSED` | O socket foi fechado. |
| `ERR_NET_UNSUPPORTED` | A plataforma atual não possui implementação para a operação. |

A matriz inicial de suporte é Linux para parsing de endereços, resolução, TCP, UDP, ping e traceroute; macOS e Windows suportam parsing de endereços, resolução, TCP e UDP, enquanto sondagens ICMP rejeitam com `ERR_NET_UNSUPPORTED` até que seus backends nativos estejam disponíveis.

## TCP

`tcpConnect(address, timeoutMs?)` retorna `Promise<TcpStream>`. `tcpListen(address, timeoutMs?)` retorna `Promise<TcpListener>`. O timeout opcional é expresso em milissegundos.

| Item | Assinatura | Finalidade |
|------|------------|------------|
| `TcpStream.read` | `(maxBytes: u32, timeoutMs?: u64) => Promise<u8[]>` | Lê até a quantidade solicitada de bytes; EOF é um array vazio. |
| `TcpStream.write` | `(data: u8[], timeoutMs?: u64) => Promise<u64>` | Escreve bytes e retorna a quantidade escrita, que pode ser menor que a entrada. |
| `TcpStream.shutdown` | `() => Promise<void>` | Desliga o lado de escrita do stream. |
| `TcpStream.localAddress` | `() => string` | Retorna o endereço local do socket. |
| `TcpStream.peerAddress` | `() => string` | Retorna o endereço remoto do socket. |
| `TcpStream.stream` | `() => Promise<DuplexStream<u8[], u8[]>>` | Entrega a conexão a um duplex de bytes limitado. |
| `TcpStream.close` | `() => void` | Fecha o stream e acorda I/O pendente. |
| `TcpListener.accept` | `(timeoutMs?: u64) => Promise<TcpStream>` | Aceita a próxima conexão. |
| `TcpListener.localAddress` | `() => string` | Retorna o endereço do socket em escuta. |
| `TcpListener.close` | `() => void` | Fecha o listener e acorda um accept pendente. |

Fechar um stream ou listener faz operações posteriores rejeitarem com `ERR_NET_CLOSED` e interrompe leituras ou accepts pendentes sem bloquear o executor. Um timeout rejeita com `ERR_NET_TIMEOUT`; as demais falhas usam um código `ERR_NET_*` dedicado. `stream()` entrega a conexão a um `DuplexStream<u8[], u8[]>` cujos lados aplicam backpressure; fechar o lado de escrita encerra só a direção de escrita, então o outro lado lê fim de arquivo enquanto este ainda pode ler a resposta. A partir daí o duplex é dono do socket, e `read`, `write` e `shutdown` do próprio stream rejeitam com `ERR_NET_STREAMED`.

## UDP

`udpBind(address)` retorna `Promise<UdpSocket>`. `sendTo` envia um datagrama e retorna a quantidade de bytes enviados. `receiveFrom` retorna os bytes recebidos e o endereço do remetente; um datagrama maior que `maxBytes` é truncado nesse limite. O payload máximo de um datagrama é de 65.507 bytes.

| Item | Assinatura | Finalidade |
|------|------------|------------|
| `UdpSocket.sendTo` | `(data: u8[], address: string, timeoutMs?: u64) => Promise<u64>` | Envia um datagrama ao endereço de destino. |
| `UdpSocket.receiveFrom` | `(maxBytes: u32, timeoutMs?: u64) => Promise<UdpPacket>` | Recebe um datagrama, truncando-o em `maxBytes`. |
| `UdpSocket.setBroadcast` | `(enabled: boolean) => Promise<void> throws NetError` | Habilita ou desabilita o envio por broadcast. |
| `UdpSocket.setTtl` | `(ttl: u32) => Promise<void> throws NetError` | Define o valor de time-to-live do IP. |
| `UdpSocket.localAddress` | `() => string` | Retorna o endereço associado ao socket. |
| `UdpSocket.close` | `() => void` | Fecha o socket e acorda um receive pendente. |
| `UdpPacket.data` | `u8[]` | Contém o payload do datagrama. |
| `UdpPacket.address` | `string` | Contém o endereço do socket remetente. |

Fechar um socket UDP faz as operações seguintes rejeitarem com `ERR_NET_CLOSED`. Um timeout rejeita com `ERR_NET_TIMEOUT`; entrada inválida, falhas de bind, alocação, opções e recebimento usam códigos `ERR_NET_*` dedicados. TTL aceita valores de 1 a 255 e rejeita os demais com `ERR_NET_INVALID_TTL`. Alterações de broadcast e TTL rejeitam com `ERR_NET_PERMISSION` quando o sistema operacional negar a operação e com `ERR_NET_OPTION` para outras falhas da plataforma.

## Sondagens de rede

No Linux, `supportsIcmp()` informa se o ambiente de execução atual permite sockets para ping e traceroute ICMP. `ping` envia uma requisição ICMP Echo; `traceroute` envia sondagens UDP com TTL crescente e informa os saltos IPv4 que respondem, usando `"*"` para um salto que não responder até o timeout. As outras plataformas retornam `false` e rejeitam sondagens com `ERR_NET_UNSUPPORTED`; as sondagens nunca substituem ICMP por uma conexão TCP.

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`supportsIcmp`](./supports-icmp.md) | `() => boolean` | Informa se sondagens ICMP estão disponíveis. |
| [`ping`](./ping.md) | `(address: string, timeoutMs?: u64) => Promise<u64> throws NetError` | Mede uma sondagem ICMP e retorna o tempo de ida e volta em milissegundos quando há suporte. |
| [`traceroute`](./traceroute.md) | `(address: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Informa até 30 saltos IPv4 quando há suporte. |

## Exemplo

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function openListener(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress()); // "127.0.0.1:random-port"
    listener.close();
}
```
