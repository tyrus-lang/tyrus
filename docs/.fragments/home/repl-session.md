```text
$ tyrus repl
Tyrus REPL (LLVM JIT) - Type :help for commands

tyrus> const double = (x: i32): i32 => x * 2;
tyrus> [10, 20, 30].map(double)
[20, 40, 60]

tyrus> :type double
(x: i32) => i32

tyrus> :save demo.tyr
Session saved to ~/.tyrus/repl/demo.tyr
```

