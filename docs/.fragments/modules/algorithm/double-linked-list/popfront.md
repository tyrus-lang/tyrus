```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(1);
dll.pushBack(2);
dll.pushBack(3);

const p1: i32? = dll.popFront();
if (p1) {
    console.log(p1);  // 1
}

const p2: i32? = dll.popFront();
if (p2) {
    console.log(p2);  // 2
}

console.log(dll.len());  // 1

```
