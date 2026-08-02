```tyrus
import { cpuTemp } from "tyrus:os";

const celsius: f32? = cpuTemp();
if (celsius) {
    console.log(`${celsius}°C`);
}

const fahrenheit: f32? = cpuTemp("fahrenheit");
if (fahrenheit) {
    console.log(`${fahrenheit}°F`);
}
```
