```tyrus
import { cpus } from "tyrus:os";

const cores: CpuInfo[] = cpus();
console.log(`${cores.length} cores, ${cores[0].model}`);
```
