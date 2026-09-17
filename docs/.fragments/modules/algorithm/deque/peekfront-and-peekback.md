```tyrus
const dq = Deque<i32>();

dq.pushBack(10);
dq.pushBack(20);

const f: i32? = dq.peekFront();
if (f) {
    console.log(f);  // 10
}

const b: i32? = dq.peekBack();
if (b) {
    console.log(b);  // 20
}

console.log(dq.len());  // 2

```
