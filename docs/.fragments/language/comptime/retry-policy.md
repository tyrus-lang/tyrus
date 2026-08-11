```tyrus
interface RetryPolicy {
    service: string;
    delaysMs: i32[];
}

const serviceName: string = "payments-api";

comptime function buildRetryDelays(initialDelayMs: i32, maximumDelayMs: i32): i32[] {
    let delays: i32[] = [initialDelayMs, 0, 0, 0, 0, 0];

    for (let attempt: i32 = 1; attempt < 6; attempt++) {
        let nextDelayMs: i32 = delays[attempt - 1] * 2;

        if (nextDelayMs > maximumDelayMs) {
            nextDelayMs = maximumDelayMs;
        }

        delays[attempt] = nextDelayMs;
    }

    return delays;
}

comptime const buildRetryPolicy = (): RetryPolicy => {
    return {
        service: serviceName,
        delaysMs: buildRetryDelays(250, 8_000),
    };
};

const retryPolicy: RetryPolicy = comptime(buildRetryPolicy());

const main = (): void => {
    console.log(retryPolicy.service); // payments-api
    console.log(retryPolicy.delaysMs[3]); // 2000
};
```
