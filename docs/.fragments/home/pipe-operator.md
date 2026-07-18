```tyrus
const double = (n: i64): i64 => n * 2;
const increment = (n: i64): i64 => n + 1;

// Pipe chains read top-to-bottom
const result: i64 = 5
    |> double
    |> increment
    |> double;  // 5 -> 10 -> 11 -> 22

// Topic token % places the piped value exactly
const clamped: i64 = 80 |> clamp(30, %, 100);
```
