```tyrus
const st = SegmentTreeLazy([10, 20, 30]);

st.updateRange(1, 3, -5);

console.log(st.query(0, 3));  // 50

const empty: i32[] = [];
const emptyTree = SegmentTreeLazy(empty);
console.log(emptyTree.isEmpty());  // true
console.log(emptyTree.len());      // 0
```
