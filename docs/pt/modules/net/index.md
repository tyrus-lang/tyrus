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
| `parseIpAddress` | `(value: string) => IpAddress?` | Faz parsing de um endereço IPv4 ou IPv6 sem realizar I/O. |
| `parseSocketAddress` | `(value: string) => SocketAddress?` | Faz parsing de um endereço com porta, incluindo a notação IPv6 entre colchetes. |
| `resolve` | `(host: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Resolve um host pelo resolvedor do sistema. |
| `reverseLookup` | `(address: string, timeoutMs?: u64) => Promise<string> throws NetError` | Realiza resolução reversa de nome para um endereço. |

Texto de endereço inválido retorna um opcional ausente nas funções de parsing. Falhas de resolução rejeitam com `NetError`, cujo `code` estável identifica a falha e cuja `message` é legível.

## TCP

`tcpConnect(address, timeoutMs?)` retorna `Promise<TcpStream>`. `tcpListen(address, timeoutMs?)` retorna `Promise<TcpListener>`. O timeout opcional é expresso em milissegundos.

| Item | Assinatura | Finalidade |
|------|------------|------------|
| `TcpStream.read` | `(maxBytes: u32, timeoutMs?: u64) => Promise<u8[]>` | Lê até a quantidade solicitada de bytes; EOF é um array vazio. |
| `TcpStream.write` | `(data: u8[], timeoutMs?: u64) => Promise<u64>` | Escreve bytes e retorna a quantidade escrita, que pode ser menor que a entrada. |
| `TcpStream.shutdown` | `() => Promise<void>` | Desliga o lado de escrita do stream. |
| `TcpStream.localAddress` | `() => string` | Retorna o endereço local do socket. |
| `TcpStream.peerAddress` | `() => string` | Retorna o endereço remoto do socket. |
| `TcpStream.close` | `() => void` | Fecha o stream e acorda I/O pendente. |
| `TcpListener.accept` | `(timeoutMs?: u64) => Promise<TcpStream>` | Aceita a próxima conexão. |
| `TcpListener.localAddress` | `() => string` | Retorna o endereço do socket em escuta. |
| `TcpListener.close` | `() => void` | Fecha o listener e acorda um accept pendente. |

Fechar um stream ou listener faz operações posteriores rejeitarem com `ERR_NET_CLOSED` e interrompe leituras ou accepts pendentes sem bloquear o executor. Um timeout rejeita com `ERR_NET_TIMEOUT`; as demais falhas usam um código `ERR_NET_*` dedicado.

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

`supportsIcmp()` informa se o backend ICMP é permitido pela plataforma e pelo ambiente de execução atuais. `ping` e `traceroute` rejeitam com `ERR_NET_UNSUPPORTED` quando o resultado é `false`; eles nunca substituem ICMP por uma conexão TCP.

| Item | Assinatura | Finalidade |
|------|------------|------------|
| `supportsIcmp` | `() => boolean` | Informa se sondagens ICMP estão disponíveis. |
| `ping` | `(address: string, timeoutMs?: u64) => Promise<u64> throws NetError` | Mede uma sondagem ICMP e retorna o tempo de ida e volta em milissegundos quando há suporte. |
| `traceroute` | `(address: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Informa os saltos que respondem quando há suporte. |

## Exemplo

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function openListener(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress());
    listener.close();
}
```
