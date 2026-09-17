```tyrus
const ll = LinkedList<i32>();

ll.pushBack(1);
ll.pushBack(2);
ll.pushBack(3);

const p1: i32? = ll.popFront();
if (p1) {
    console.log(p1);  // 1
}

const p2: i32? = ll.popFront();
if (p2) {
    console.log(p2);  // 2
}

console.log(ll.len());  // 1

```
