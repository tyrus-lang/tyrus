```tyrus
import { AlgorithmError, bellmanFord } from "tyrus:algorithm";

try {
    const graph: [usize, i32][][] = [[[1, 2]], [[2, -1]], []];
    const result = bellmanFord(graph, 0);
    print(result[0]); // [0, 2, 1]
} catch (error: AlgorithmError) {
    print(error.code);
}
```
