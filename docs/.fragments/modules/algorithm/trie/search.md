```tyrus
const t = Trie();
t.insert("apple");
t.insert("app");

console.log(t.search("apple"));    // true
console.log(t.search("app"));      // true
console.log(t.search("apricot"));  // false

```
