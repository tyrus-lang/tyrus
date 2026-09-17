```tyrus
const vals: i32[] = [7, 8, 9];
const dll = DoubleLinkedList.fromArray(vals);

console.log(dll.len());  // 3

const f: i32? = dll.front();
if (f) {
    console.log(f);  // 7
}

const b: i32? = dll.back();
if (b) {
    console.log(b);  // 9
}
```
