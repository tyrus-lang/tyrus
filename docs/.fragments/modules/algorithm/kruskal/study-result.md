```tyrus
interface KruskalInfo {
    edges: [usize, usize, i32][];
    totalWeight: i32;
    componentCount: usize;
    examinedEdgeCount: usize;
    acceptedEdgeCount: usize;
    unionAttemptCount: usize;
    successfulUnionCount: usize;
    sortedEdgeExaminationCount: usize;
}
```

```tyrus
import { KruskalInfo, SpanningTreeInfo, kruskalInfo } from "tyrus:algorithm";

const info: KruskalInfo = kruskalInfo([[0, 1, 4], [0, 2, 2], [1, 2, 1], [1, 3, 5], [3, 4, 2]], 5);
print(info.edges);
print(info.totalWeight);
print(info.componentCount);
print(info.examinedEdgeCount);
print(info.acceptedEdgeCount);
print(info.unionAttemptCount);
print(info.successfulUnionCount);
print(info.sortedEdgeExaminationCount);
```
