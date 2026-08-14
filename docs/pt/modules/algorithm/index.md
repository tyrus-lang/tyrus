---
title: Algorithm
description: "Primitivas de algoritmos nativos: conjuntos disjuntos, filas de prioridade, heaps binomiais, contadores de frequência, filas de duas pontas, árvores de Fenwick, árvores de segmentos, tabelas esparsas, conjuntos de bits, filtros de Bloom, árvores de prefixo, suffix arrays, suffix trees e listas encadeadas."
---

# Algorithm

Importe estruturas de dados, funções diretas e resultados de estudo imutáveis de `tyrus:algorithm`. O módulo fornece implementações nativas e de alto desempenho de estruturas de dados clássicas, além de métricas determinísticas de algoritmos. Todos os tipos de handle são genéricos exceto `FenwickTree`, `SegmentTree`, `SparseTable`, `SegmentTreeLazy`, `BitSet`, `BloomFilter` e `Trie`. Handles nativos são liberados automaticamente quando a variável sai de escopo.

| Algoritmo | Descrição | Página |
|-----------|-----------|--------|
| `UnionFind<T>` | Conjunto disjunto (union-find) com compressão de caminho e união por rank | [UnionFind](./union-find) |
| `BinaryHeap<T>` | Fila de prioridade max-heap binária | [BinaryHeap](./binary-heap) |
| `BinomialHeap<T>` | Fila de prioridade max-heap binomial com meld O(log n) | [BinomialHeap](./binomial-heap) |
| `Counter<T>` | Contador de frequência com preservação de ordem de inserção | [Counter](./counter) |
| `Deque<T>` | Fila de duas pontas | [Deque](./deque) |
| `FenwickTree` | Árvore de Fenwick (binary indexed tree) para somas de prefixo | [FenwickTree](./fenwick-tree) |
| `SegmentTree` | Árvore de segmentos para consultas por intervalo e atualizações pontuais | [SegmentTree](./segment-tree) |
| `SparseTable` | Tabela RMQ imutável para consultas de mínimo por intervalo | [SparseTable](./sparse-table) |
| `SegmentTreeLazy` | Árvore de segmentos para consultas e adições por intervalo | [SegmentTreeLazy](./segment-tree-lazy) |
| `BitSet` | Conjunto de bits compacto com operações de conjunto | [BitSet](./bit-set) |
| `BloomFilter` | Pertinência probabilística em conjuntos com taxa de falso positivo configurável | [BloomFilter](./bloom-filter) |
| `Graph<N, W>` | Grafo direcionado com pesos, criação automática de nós e renderização DOT | [Graph](./graph) |
| `bfs` | Travessia de grafo em largura que retorna a ordem de visita dos nós | [bfs](./bfs) |
| `dfs` | Travessia de grafo em profundidade iterativa que retorna a ordem de visita dos nós | [dfs](./dfs) |
| `iddfs` | Travessia em profundidade com aprofundamento iterativo | [iddfs](./iddfs) |
| `dijkstra` | Menor caminho com pesos não negativos | [dijkstra](./dijkstra) |
| `aStar` | Busca de menor caminho com heurística | [aStar](./a-star) |
| `bellmanFord` | Menores caminhos a partir de uma origem com pesos negativos | [bellmanFord](./bellman-ford) |
| `floydWarshall` | Menores caminhos entre todos os pares para grafos densos | [floydWarshall](./floyd-warshall) |
| `spfa` | Menores caminhos baseados em fila com pesos negativos | [spfa](./spfa) |
| `johnson` | Menores caminhos entre todos os pares para grafos esparsos | [johnson](./johnson) |
| `kruskal` | Floresta geradora mínima com conjuntos disjuntos | [kruskal](./kruskal) |
| `prim` | Árvore geradora mínima com fila de prioridade | [prim](./prim) |
| `boruvka` | Floresta geradora mínima para grafos densos | [boruvka](./boruvka) |
| `steinerTree` | Árvore de conexão ponderada de terminais | [steinerTree](./steiner-tree) |
| `edmondsKarp` | Fluxo máximo com caminhos aumentantes em largura | [edmondsKarp](./edmonds-karp) |
| `dinic` | Fluxo máximo com grafos de níveis | [dinic](./dinic) |
| `pushRelabel` | Fluxo máximo com alturas de vértices | [pushRelabel](./push-relabel) |
| `minCut` | Corte mínimo obtido do fluxo máximo | [minCut](./min-cut) |
| `minCostMaxFlow` | Fluxo máximo de custo mínimo | [minCostMaxFlow](./min-cost-max-flow) |
| `topologicalSortKahn` | Ordenação topológica por graus de entrada | [topologicalSortKahn](./topological-sort-kahn) |
| `topologicalSortDfs` | Ordenação topológica por DFS | [topologicalSortDfs](./topological-sort-dfs) |
| `tarjanScc` | Componentes fortemente conexos com Tarjan | [tarjanScc](./tarjan-scc) |
| `kosarajuScc` | Componentes fortemente conexos com Kosaraju | [kosarajuScc](./kosaraju-scc) |
| `fleuryEulerian` | Caminho Euleriano com Fleury | [fleuryEulerian](./fleury-eulerian) |
| `hierholzerEulerian` | Caminho Euleriano com Hierholzer | [hierholzerEulerian](./hierholzer-eulerian) |
| `findBridges` | Detecção de pontes | [findBridges](./find-bridges) |
| `findCutVertices` | Detecção de pontos de articulação | [findCutVertices](./find-cut-vertices) |
| `biconnectedComponents` | Decomposição em componentes biconexos | [biconnectedComponents](./biconnected-components) |
| `edmondsBlossom` | Emparelhamento máximo em grafo geral | [edmondsBlossom](./edmonds-blossom) |
| `hungarian` | Atribuição de custo mínimo | [hungarian](./hungarian) |
| `mergeSort` | Merge sort estável | [mergeSort](./merge-sort) |
| `quickSort` | Quick sort de caso médio | [quickSort](./quick-sort) |
| `heapSort` | Heap sort in-place | [heapSort](./heap-sort) |
| `countingSort` | Counting sort para inteiros não negativos limitados | [countingSort](./counting-sort) |
| `radixSort` | Radix sort LSD para inteiros com sinal | [radixSort](./radix-sort) |
| `bucketSort` | Bucket sort para distribuições inteiras | [bucketSort](./bucket-sort) |
| `timSort` | Ordenação híbrida por comparação | [timSort](./tim-sort) |
| `insertionSort` | Insertion sort para arrays pequenos | [insertionSort](./insertion-sort) |
| `shellSort` | Insertion sort baseado em gaps | [shellSort](./shell-sort) |
| `selectionSort` | Selection sort | [selectionSort](./selection-sort) |
| `bubbleSort` / `bubbleSortInfo` | Bubble sort imediato ou resultado de estudo imutável com métricas semânticas | [Bubble sort](./bubble-sort) |
| `shakerSort` | Bubble sort bidirecional | [shakerSort](./shaker-sort) |
| `quickselect` | Seleciona o k-ésimo menor valor sem ordenar o array inteiro | [quickselect](./quickselect) |
| `binarySearch` | Busca binária em um array crescente de inteiros | [binarySearch](./binary-search) |
| `interpolationSearch` | Busca sensível à distribuição em um array de inteiros uniformemente distribuído | [interpolationSearch](./interpolation-search) |
| `exponentialSearch` | Busca em um array crescente expandindo o intervalo exponencialmente | [exponentialSearch](./exponential-search) |
| `kmpSearch` | Busca exata de substring com pré-processamento de prefixos | [kmpSearch](./kmp-search) |
| `zAlgorithm` | Pré-processamento de correspondência de prefixos de uma string | [zAlgorithm](./z-algorithm) |
| `rabinKarp` | Busca de substring com rolling hash | [rabinKarp](./rabin-karp) |
| `boyerMoore` | Busca de substring com a regra do mau caractere | [boyerMoore](./boyer-moore) |
| `ahoCorasick` | Busca de múltiplos padrões retornando as correspondências | [ahoCorasick](./aho-corasick) |
| `levenshtein` | Distância de edição entre duas strings | [levenshtein](./levenshtein) |
| `Trie` | Árvore de prefixo para palavras de string | [Trie](./trie) |
| `suffixArray` | Construção de suffix array lexicográfico para strings | [suffixArray](./suffix-array) |
| `SuffixTree` | Suffix tree construída com o algoritmo de Ukkonen, com extração de suffix array lexicográfico | [suffixTreeUkkonen](./suffix-tree) |
| `Lca` | Tabelas de menor ancestral comum sobre uma árvore com consultas em O(log n) | [lcaBinaryLifting](./lca) |
| `Hld` | Decomposição heavy-light com consultas de caminho em cadeias O(log n) | [heavyLightDecomposition](./hld) |
| `Centroid` | Decomposição centroid com profundidade O(log n) na árvore centroid | [centroidDecomposition](./centroid) |
| `LinkedList<T>` | Lista simplesmente encadeada | [LinkedList](./linked-list) |
| `DoubleLinkedList<T>` | Lista duplamente encadeada | [DoubleLinkedList](./double-linked-list) |
| `AvlTree<T>` | Árvore AVL autobalanceada (conjunto ordenado) | [AvlTree](./avl-tree) |
| `RedBlackTree<T>` | Árvore rubro-negra autobalanceada (conjunto ordenado) | [RedBlackTree](./red-black-tree) |
| `SplayTree<T>` | Árvore de splay autoadjustável (conjunto ordenado) | [SplayTree](./splay-tree) |
| `Treap<T>` | Treap aleatório (conjunto ordenado) | [Treap](./treap) |
| `SortedSet<T>` | Conjunto ordenado sobre uma árvore binária de busca balanceada | [SortedSet](./sorted-set) |
| `SkipList<T>` | Skip list aleatória (conjunto ordenado) | [SkipList](./skip-list) |
| `SortedMap<K, V>` | Mapa ordenado de chave → valor sobre uma árvore binária de busca balanceada | [SortedMap](./sorted-map) |
