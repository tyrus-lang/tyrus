```tyr
import { BatteryInfo } from "tyrus:web";

const battery: BatteryInfo = { level: 0.8, charging: true, chargingTime: 900.0 };
print(battery.charging); // true
```
