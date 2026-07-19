```tyrus
const text: string = "order-123";
const result: string[]? = text.match(/^order-(\d+)$/);
if (result) {
    const orderId: string = result[0];         // "order-123"
    const digits: string = result[1];          // "123"
}
```
