```tyrus
const main = (): void => {
    console.log(`pid ${process.pid}, ppid ${process.ppid}`);
    console.log(`running from ${process.cwd()}`);
    console.log(`up for ${process.uptime()}ms`);

    const memory = process.memoryUsage();
    console.log(`rss ${memory.rss} bytes`);

    const cpu = process.cpuUsage();
    console.log(`cpu ${cpu.user}us user, ${cpu.system}us system`);
};
```
