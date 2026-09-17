```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(1);
dll.pushBack(2);
dll.pushBack(3);

const p: i32? = dll.popBack();
if (p) {
    console.log(p);  // 3
}

console.log(dll.len());  // 2

```
