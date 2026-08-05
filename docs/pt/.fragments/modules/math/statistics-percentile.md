```tyrus
const values: f64[] = [1.0, 2.0, 3.0, 4.0, 5.0];
const result: f64 = percentile(50.0, values);
console.log(result); // 3.0
```

```tyrus
const values: f64[] = [];
const result: f64 = percentile(50.0, values);
console.log(result); // 0.0
```
