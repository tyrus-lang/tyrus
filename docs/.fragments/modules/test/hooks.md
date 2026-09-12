```tyrus
import { describe, it, expect, beforeAll, afterAll, beforeEach, afterEach } from "tyrus:test";

describe("hooks", () => {
    beforeAll(() => {
        console.log("once, before the first test");
    });

    beforeEach(() => {
        console.log("before every test");
    });

    afterEach(() => {
        console.log("after every test");
    });

    afterAll(() => {
        console.log("once, after the last test");
    });

    it("runs between the hooks", () => {
        expect(1 + 1).toBe(2);
    });
});
```
