```tyrus
const bh = BinomialHeap<i32>();

bh.push(10);
bh.push(3);

const top: i32? = bh.peek();
if (top) {
    console.log(top);  // 10
}

```
