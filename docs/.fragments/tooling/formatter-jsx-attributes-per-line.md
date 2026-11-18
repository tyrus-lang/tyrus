With `true`, each attribute starts on a new line and JSX children use the expanded layout. This makes long URLs and event handlers easier to review without confusing `//` inside a string with a source comment.

```tyr
const DocsCard = () => {
    return (
        <a
            class="docs-card"
            href="https://tyruslang.org/modules/web/"
            target="_blank"
            rel="noreferrer"
        >
            Documentation
        </a>
    );
};
```
