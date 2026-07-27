---
title: Algorithm
description: "Primitivas de algoritmos nativos: conjuntos disjuntos e filas de prioridade."
---

# Algorithm

Importe estruturas de dados algorítmicas de `tyrus:algorithm`. O módulo fornece implementações nativas e de alto desempenho de estruturas de dados clássicas. Todos os tipos são genéricos e devem ser explicitamente liberados com `dispose()` ou via limpeza automática de escopo.

| Algoritmo | Descrição | Página |
|-----------|-----------|--------|
| `UnionFind<T>` | Conjunto disjunto (union-find) com compressão de caminho e união por rank | [UnionFind](./union-find) |
| `BinaryHeap<T>` | Fila de prioridade max-heap binária | [BinaryHeap](./binary-heap) |
