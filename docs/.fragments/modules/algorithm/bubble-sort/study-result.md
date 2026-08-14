```tyrus
import { BubbleSortInfo, BubbleSortInfoMethods, SortInfo, SortInfoMethods, bubbleSortInfo } from "tyrus:algorithm";

const input: i32[] = [4, 1, 3, 2];
const info: BubbleSortInfo = bubbleSortInfo(input);
const original: readonly i32[] = info.original();
const sorted: readonly i32[] = info.sorted();

console.log(original[0], original[1], original[2], original[3]); // 4 1 3 2
console.log(sorted[0], sorted[1], sorted[2], sorted[3]); // 1 2 3 4
console.log(info.comparisons(), info.swaps(), info.passes()); // 6 4 3
const common: SortInfo = info;
console.log(common.comparisonCount, common.swapCount); // 6 4
```
