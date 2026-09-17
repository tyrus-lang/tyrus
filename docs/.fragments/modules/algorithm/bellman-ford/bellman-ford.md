```tyrus
import { AlgorithmError, bellmanFord } from "tyrus:algorithm";

try {
    const result = bellmanFord([[[1, 2]], [[2, -1]], []], 0);
    print(result[0]); // [0, 2, 1]
} catch (error: AlgorithmError) {
    print(error.code);
}
```
