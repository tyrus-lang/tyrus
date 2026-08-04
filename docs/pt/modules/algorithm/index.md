---
title: Algorithm
description: "Primitivas de algoritmos nativos: conjuntos disjuntos, filas de prioridade, contadores de frequência, filas de duas pontas, árvores de Fenwick, árvores de segmentos, tabelas esparsas, conjuntos de bits e listas encadeadas."
---

# Algorithm

Importe estruturas de dados algorítmicas de `tyrus:algorithm`. O módulo fornece implementações nativas e de alto desempenho de estruturas de dados clássicas. Todos os tipos são genéricos exceto `FenwickTree`, `SegmentTree`, `SparseTable`, `SegmentTreeLazy` e `BitSet`. Handles nativos são liberados automaticamente quando a variável sai de escopo.

| Algoritmo | Descrição | Página |
|-----------|-----------|--------|
| `UnionFind<T>` | Conjunto disjunto (union-find) com compressão de caminho e união por rank | [UnionFind](./union-find) |
| `BinaryHeap<T>` | Fila de prioridade max-heap binária | [BinaryHeap](./binary-heap) |
| `Counter<T>` | Contador de frequência com preservação de ordem de inserção | [Counter](./counter) |
| `Deque<T>` | Fila de duas pontas | [Deque](./deque) |
| `FenwickTree` | Árvore de Fenwick (binary indexed tree) para somas de prefixo | [FenwickTree](./fenwick-tree) |
| `SegmentTree` | Árvore de segmentos para consultas por intervalo e atualizações pontuais | [SegmentTree](./segment-tree) |
| `SparseTable` | Tabela RMQ imutável para consultas de mínimo por intervalo | [SparseTable](./sparse-table) |
| `SegmentTreeLazy` | Árvore de segmentos para consultas e adições por intervalo | [SegmentTreeLazy](./segment-tree-lazy) |
| `BitSet` | Conjunto de bits compacto com operações de conjunto | [BitSet](./bit-set) |
| `LinkedList<T>` | Lista simplesmente encadeada | [LinkedList](./linked-list) |
| `DoubleLinkedList<T>` | Lista duplamente encadeada | [DoubleLinkedList](./double-linked-list) |
