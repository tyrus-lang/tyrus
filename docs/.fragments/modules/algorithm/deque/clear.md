```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

console.log(dq.len());  // 3

dq.clear();

console.log(dq.isEmpty());  // true
console.log(dq.len());      // 0

```
