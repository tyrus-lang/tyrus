```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(1);
dll.pushBack(2);
dll.pushBack(3);

console.log(dll.len());  // 3

dll.clear();

console.log(dll.isEmpty());  // true
console.log(dll.len());      // 0

```
