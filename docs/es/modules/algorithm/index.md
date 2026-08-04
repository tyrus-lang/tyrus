---
title: Algorithm
description: "Primitivas de algoritmos nativos: conjuntos disjuntos, colas de prioridad, contadores de frecuencia, colas de doble extremo, árboles de Fenwick, árboles de segmentos, tablas dispersas, conjuntos de bits y listas enlazadas."
---

# Algorithm

Importe estructuras de datos algorítmicas de `tyrus:algorithm`. El módulo proporciona implementaciones nativas y de alto rendimiento de estructuras de datos clásicas. Todos los tipos son genéricos excepto `FenwickTree`, `SegmentTree`, `SparseTable`, `SegmentTreeLazy` y `BitSet`. Los handles nativos se liberan automáticamente cuando la variable sale del ámbito.

| Algoritmo | Descripción | Página |
|-----------|-------------|--------|
| `UnionFind<T>` | Conjunto disjunto (union-find) con compresión de camino y unión por rango | [UnionFind](./union-find) |
| `BinaryHeap<T>` | Cola de prioridad max-heap binaria | [BinaryHeap](./binary-heap) |
| `Counter<T>` | Contador de frecuencia con preservación de orden de inserción | [Counter](./counter) |
| `Deque<T>` | Cola de doble extremo | [Deque](./deque) |
| `FenwickTree` | Árbol de Fenwick (binary indexed tree) para sumas de prefijo | [FenwickTree](./fenwick-tree) |
| `SegmentTree` | Árbol de segmentos para consultas por intervalo y actualizaciones puntuales | [SegmentTree](./segment-tree) |
| `SparseTable` | Tabla RMQ inmutable para consultas de mínimo por intervalo | [SparseTable](./sparse-table) |
| `SegmentTreeLazy` | Árbol de segmentos para consultas y sumas por intervalo | [SegmentTreeLazy](./segment-tree-lazy) |
| `BitSet` | Conjunto de bits compacto con operaciones de conjunto | [BitSet](./bit-set) |
| `LinkedList<T>` | Lista simplemente enlazada | [LinkedList](./linked-list) |
| `DoubleLinkedList<T>` | Lista doblemente enlazada | [DoubleLinkedList](./double-linked-list) |
