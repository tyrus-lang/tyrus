```tyrus
const bf = BloomFilter(3, 256);
bf.insert("apple");
bf.insert("banana");
bf.insert("cherry");
bf.insert("date");

console.log(bf.contains("apple"));   // true
console.log(bf.contains("banana"));  // true
console.log(bf.contains("egg"));     // false
console.log(bf.contains("fig"));     // false
console.log(bf.contains("grape"));   // false
console.log(bf.contains("honey"));   // false

```
