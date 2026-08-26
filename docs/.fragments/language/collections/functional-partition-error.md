```tyrus
interface Ticket {
    completed: boolean;
}

const tickets: Ticket[] = [{ completed: true }];
const [completed, pending] = tickets.partition("archived"); // [!code error]
```

```text
error[E0609]: `partition` key `archived` is not a field of `Ticket`
  --> src/main.tyr:6:47
   |
 6 | const [completed, pending] = tickets.partition("archived");
   |                                               ^^^^^^^^^^ `archived` is not a field of `Ticket`
   |
help: check the field name and the element type
```
