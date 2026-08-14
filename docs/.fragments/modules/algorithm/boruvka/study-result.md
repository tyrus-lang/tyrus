```tyrus
interface BoruvkaInfo {
    edges: [usize, usize, i32][];
    totalWeight: i32;
    componentCount: usize;
    examinedEdgeCount: usize;
    acceptedEdgeCount: usize;
    phaseCount: usize;
    componentCountsAfterPhase: usize[];
}
```

```tyrus
import { BoruvkaInfo, SpanningTreeInfo, boruvkaInfo } from "tyrus:algorithm";

const info: BoruvkaInfo = boruvkaInfo([[0, 1, 4], [0, 2, 2], [1, 2, 1], [1, 3, 5], [2, 3, 8], [2, 4, 10], [3, 4, 2]], 5);
print(info.edges);
print(info.totalWeight);
print(info.componentCount);
print(info.examinedEdgeCount);
print(info.acceptedEdgeCount);
print(info.phaseCount);
print(info.componentCountsAfterPhase);
```
