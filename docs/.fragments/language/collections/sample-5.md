```text
error[E0606]: sample count 4 is out of bounds: valid counts are 1 to 3 (length 3)
 --> src/main.tyr:2:30
  |
2 | const tooMany = teams.sample(4);
  |                              ^ sample count exceeds the array length
```
