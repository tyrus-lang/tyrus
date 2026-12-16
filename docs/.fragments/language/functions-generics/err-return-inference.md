```tyrus
interface Point {
    x: i32;
}

const origin = () => ({ x: 0 }); // [!code error]
```
