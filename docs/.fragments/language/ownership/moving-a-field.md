```tyrus
interface Place {
    pathname: string;
    hash: string;
}

const describe = (place: &Place): string => place.hash;

const main = (): void => {
    const current: Place = { pathname: "/home", hash: "#top" };
    const path = &current.pathname;
    print(path); // /home
    print(current.pathname); // /home
    print(describe(&current)); // #top
};
```
