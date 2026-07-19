```tyrus
enum PaymentStatus {
    Pending,
    Paid,
    Refused,
}

const status: PaymentStatus = PaymentStatus.Paid;

switch (status) {
    case PaymentStatus.Pending: {
        console.log("pending");
        break;
    }
    case PaymentStatus.Paid: {
        console.log("paid");
        break;
    }
    case PaymentStatus.Refused: {
        console.log("refused");
        break;
    }
}
```
