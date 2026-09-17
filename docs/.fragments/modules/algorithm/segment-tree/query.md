```tyrus
const st = SegmentTree([1, 3, 5, 7, 9, 11]);

console.log(st.query(0, 6));  // 1 + 3 + 5 + 7 + 9 + 11
console.log(st.query(0, 3));  // 1 + 3 + 5
console.log(st.query(2, 5));  // 5 + 7 + 9
console.log(st.query(1, 2));  // 3
```
