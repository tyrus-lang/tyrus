---
title: Trie
description: "Prefix tree data structure for string words from tyrus:algorithm."
---

# Trie

`Trie` implements a prefix tree for string words with O(m) search, prefix, insertion, and lookup, where m is the length of the word. It is non-generic: `Trie()` creates an empty trie storing arbitrary-length strings.

## Construction

| Syntax | Description |
|--------|-------------|
| `Trie()` | Create a new empty trie |

## Methods

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `insert` | `(word: string) => void` | `void` | Insert a copy of `word`; duplicate insertions are ignored |
| `search` | `(word: string) => boolean` | `boolean` | Whether `word` is stored as a complete word |
| `startsWith` | `(prefix: string) => boolean` | `boolean` | Whether any stored word has the given prefix |
| `len` | `() => usize` | `usize` | Number of distinct stored words |
| `isEmpty` | `() => boolean` | `boolean` | Whether the trie stores no words |
| `clear` | `() => void` | `void` | Remove all words |

## Complexity

| Operation | Time Complexity |
|-----------|-----------------|
| `insert` | O(m) — word length |
| `search` | O(m) — word length |
| `startsWith` | O(m) — prefix length |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) — number of stored nodes |

## Examples

### insert

```tyrus
import { Trie } from "tyrus:algorithm";

const t = Trie();
t.insert("apple");
t.insert("app");
t.insert("banana");

console.log(t.len());  // 3

```

### search

```tyrus
const t = Trie();
t.insert("apple");
t.insert("app");

console.log(t.search("apple"));    // true
console.log(t.search("app"));      // true
console.log(t.search("apricot"));  // false

```

### startsWith

```tyrus
const t = Trie();
t.insert("apple");

console.log(t.startsWith("app"));  // true
console.log(t.startsWith("ban"));  // false
console.log(t.startsWith("apple"));  // true

```

### len and isEmpty

```tyrus
const t = Trie();

console.log(t.isEmpty());  // true

t.insert("apple");

console.log(t.len());      // 1
console.log(t.isEmpty());  // false

```

### clear

```tyrus
const t = Trie();
t.insert("apple");

console.log(t.len());  // 1

t.clear();

console.log(t.len());      // 0
console.log(t.isEmpty());  // true

```
