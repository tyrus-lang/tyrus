```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushFront(0);

const p1: i32? = dq.popBack();
if (p1) {
    console.log(p1);  // 2
}

const p2: i32? = dq.popFront();
if (p2) {
    console.log(p2);  // 0
}

const p3: i32? = dq.popBack();
if (p3) {
    console.log(p3);  // 1
}

console.log(dq.isEmpty());  // true

```
