---
title: Algorithm
description: "Primitivas de algoritmos nativos: conjuntos disjuntos, filas de prioridade, contadores de frequência e filas de duas pontas."
---

# Algorithm

Importe estruturas de dados algorítmicas de `tyrus:algorithm`. O módulo fornece implementações nativas e de alto desempenho de estruturas de dados clássicas. Todos os tipos são genéricos e devem ser explicitamente liberados com `dispose()` ou via limpeza automática de escopo.

| Algoritmo | Descrição | Página |
|-----------|-----------|--------|
| `UnionFind<T>` | Conjunto disjunto (union-find) com compressão de caminho e união por rank | [UnionFind](./union-find) |
| `BinaryHeap<T>` | Fila de prioridade max-heap binária | [BinaryHeap](./binary-heap) |
| `Counter<T>` | Contador de frequência com preservação de ordem de inserção | [Counter](./counter) |
| `Deque<T>` | Fila de duas pontas | [Deque](./deque) |
