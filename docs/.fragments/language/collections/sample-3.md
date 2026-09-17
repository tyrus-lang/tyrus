```text
error[E0606]: sample count 0 is out of bounds: valid counts are 1 to 3 (length 3)
 --> src/main.tyr:2:27
  |
2 | const none = teams.sample(0);
  |                           ^ sample count must be at least 1
```
