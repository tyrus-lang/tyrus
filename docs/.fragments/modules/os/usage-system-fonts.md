```tyrus
import { FontInfo, systemFonts } from "tyrus:os";

const fonts: FontInfo[] = systemFonts();
console.log(`${fonts.length} faces installed`);
if (fonts.length > 0) {
    console.log(`${fonts[0].name} (${fonts[0].style})`);
}
```
