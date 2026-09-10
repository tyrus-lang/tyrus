```tyrus
import { ChildProcess, ProcessError, exec } from "tyrus:process";
import { ReadableStream, WritableStream } from "tyrus:stream";

const child: ChildProcess = exec("tool", ["--input"]);
const input: WritableStream<u8[]> = child.stdin;
const output: ReadableStream<u8[]> = child.stdout;
const diagnostics: ReadableStream<u8[]> = child.stderr;

await input.close();
const exitCode: i32 = await child.wait();
```
