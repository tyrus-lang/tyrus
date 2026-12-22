```tyrus
import { FormEvent, WebError, WebFile, readFileAsDataUrl, signal } from "tyrus:web";

export const PicturePicker = () => {
    let [source, setSource] = signal<string>("");
    const pick = async (event: FormEvent): Promise<void> => {
        const files: WebFile[] = event.target.files ?? [];
        for (const file of files) {
            match (await readFileAsDataUrl(file)) {
                Ok(url) => { setSource(url); }
                Err(error) => { printError(error.message); }
            }
        }
    };
    return (<label>Picture<input type="file" accept="image/*" onChange={pick} /><img src={source} alt="Preview" /></label>);
};
```
