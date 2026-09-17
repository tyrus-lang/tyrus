```tyrus
const readings: i32[] = [1, 2, 3, 4, 5, 6, 7, 8];
const [selected, remaining] = readings.partition((reading, index) => {
    return reading > 1 && index < 3;
});
console.log(selected); // [2, 3]
console.log(remaining); // [1, 4, 5, 6, 7, 8]
console.log(readings); // [1, 2, 3, 4, 5, 6, 7, 8]
```
