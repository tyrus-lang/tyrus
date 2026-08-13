---
title: tyrus:net
description: APIs nativas de endereços, resolução de nomes e TCP assíncrono.
---

# tyrus:net

`tyrus:net` oferece parsing validado de endereços, resolução de nomes do sistema e comunicação TCP assíncrona para programas nativos.

## Imports

<SignatureBlock>import { NetError, TcpListener, TcpStream, tcpConnect, tcpListen, parseIpAddress, parseSocketAddress, resolve, reverseLookup } from "tyrus:net";</SignatureBlock>

## Parsing e resolução de endereços

| Item | Assinatura | Finalidade |
|------|------------|------------|
| `parseIpAddress` | `(value: string) => IpAddress?` | Faz parsing de um endereço IPv4 ou IPv6 sem realizar I/O. |
| `parseSocketAddress` | `(value: string) => SocketAddress?` | Faz parsing de um endereço com porta, incluindo a notação IPv6 entre colchetes. |
| `resolve` | `(host: string) => Promise<string[]> throws NetError` | Resolve um host pelo resolvedor do sistema. |
| `reverseLookup` | `(address: string) => Promise<string> throws NetError` | Realiza resolução reversa de nome para um endereço. |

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

## Exemplo

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function openListener(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress());
    listener.close();
}
```
