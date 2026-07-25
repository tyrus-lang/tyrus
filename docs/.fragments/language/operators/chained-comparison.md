```tyrus
const temp: u32 = 25;
console.log(0 < temp < 100);
// true

const idade: i32 = 25;
console.log(18 <= idade < 65);
// true

const obterValor = (): i32 => 25;
console.log(10 < obterValor() <= 50);
// true -- obterValor() runs once, not twice
```
