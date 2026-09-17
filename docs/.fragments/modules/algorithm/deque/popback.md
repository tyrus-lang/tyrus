```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

const p1: i32? = dq.popBack();
if (p1) {
    console.log(p1);  // 3
}

const p2: i32? = dq.popBack();
if (p2) {
    console.log(p2);  // 2
}

const p3: i32? = dq.popBack();
if (p3) {
    console.log(p3);  // 1
}

const p4: i32? = dq.popBack();
console.log(p4 ?? -1);  // -1

```
