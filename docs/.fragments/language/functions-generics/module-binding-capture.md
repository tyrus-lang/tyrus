```tyrus
const visits: Map<string, i32> = {};

const recorder = (page: string): (() => void) => {
    return (): void => {
        visits.set(page, (visits.get(page) ?? 0) + 1);
    };
};

const main = (): void => {
    const home = recorder("home");
    home();
    home();
    print(visits.get("home") ?? 0); // 2
};
```
