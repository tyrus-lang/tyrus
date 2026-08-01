---
title: Algorithm
description: "Primitivas de algoritmos nativos: conjuntos disjuntos, colas de prioridad, contadores de frecuencia, colas de doble extremo y árboles de Fenwick."
---

# Algorithm

Importe estructuras de datos algorítmicas de `tyrus:algorithm`. El módulo proporciona implementaciones nativas y de alto rendimiento de estructuras de datos clásicas. Todos los tipos son genéricos y deben ser explícitamente liberados con `dispose()` o mediante limpeza automática de ámbito.

| Algoritmo | Descripción | Página |
|-----------|-------------|--------|
| `UnionFind<T>` | Conjunto disjunto (union-find) con compresión de camino y unión por rango | [UnionFind](./union-find) |
| `BinaryHeap<T>` | Cola de prioridad max-heap binaria | [BinaryHeap](./binary-heap) |
| `Counter<T>` | Contador de frecuencia con preservación de orden de inserción | [Counter](./counter) |
| `Deque<T>` | Cola de doble extremo | [Deque](./deque) |
| `FenwickTree` | Árbol de Fenwick (binary indexed tree) para sumas de prefijo | [FenwickTree](./fenwick-tree) |
