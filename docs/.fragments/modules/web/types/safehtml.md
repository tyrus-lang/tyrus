```tyr
import { SafeHtml, sanitizeHtml, unsafeRawHtml } from "tyrus:web";

const html: SafeHtml = sanitizeHtml("<strong>Safe markup</strong>");
export const Content = () => <section>{unsafeRawHtml(html)}</section>;
```
