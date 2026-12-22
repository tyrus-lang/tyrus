/// A program that uses an export, with `{local}` where its imported name goes.
/// A test passes every one through the checker.
#[allow(clippy::too_many_lines)]
fn example_template(module: &str, name: &str) -> Option<&'static str> {
    Some(match (module, name) {
        ("tyrus:algorithm", "aStarInfo") => {
            "const info: AStarInfo = {local}([[[1, 2]], []], 0, 1, [2, 0]);"
        }
        ("tyrus:algorithm", "ahoCorasickInfo") => {
            "const info: AhoCorasickInfo = {local}(\"ababa\", [\"aba\", \"ba\"]);"
        }
        ("tyrus:algorithm", "bellmanFordInfo") => {
            "const info: BellmanFordInfo = {local}([[[1, 2]], []], 0);"
        }
        ("tyrus:algorithm", "boruvkaInfo") => "const info: BoruvkaInfo = {local}([[0, 1, 2]], 2);",
        ("tyrus:algorithm", "boyerMooreInfo") => {
            "const info: BoyerMooreInfo = {local}(\"ababa\", \"aba\");"
        }
        ("tyrus:algorithm", "bubbleSortInfo") => {
            "const info: BubbleSortInfo = {local}([4, 1, 3, 2]);"
        }
        ("tyrus:algorithm", "centroidDecomposition") => {
            "const ct: Centroid = {local}([[1], [0, 2], [1]]);"
        }
        ("tyrus:algorithm", "dijkstraInfo") => {
            "const info: DijkstraInfo = {local}([[[1, 2]], []], 0, 1);"
        }
        ("tyrus:algorithm", "fleuryEulerianInfo") => {
            "const info: FleuryEulerianInfo = {local}([[1, 2], [0, 2], [0, 1]]);"
        }
        ("tyrus:algorithm", "floydWarshallInfo") => {
            "const info: FloydWarshallInfo = {local}([[0, 2], [2, 0]]);"
        }
        ("tyrus:algorithm", "heavyLightDecomposition") => {
            "const hld: Hld = {local}([[1], [0, 2], [1]], 0);"
        }
        ("tyrus:algorithm", "hierholzerEulerianInfo") => {
            "const info: HierholzerEulerianInfo = {local}([[1, 2], [0, 2], [0, 1]]);"
        }
        ("tyrus:algorithm", "johnsonInfo") => {
            "const info: Result<JohnsonInfo, AlgorithmError> = {local}([[[1, 2]], []]);"
        }
        ("tyrus:algorithm", "kmpSearchInfo") => {
            "const info: KmpSearchInfo = {local}(\"ababa\", \"aba\");"
        }
        ("tyrus:algorithm", "kruskalInfo") => "const info: KruskalInfo = {local}([[0, 1, 2]], 2);",
        ("tyrus:algorithm", "lcaBinaryLifting") => {
            "const lca: Lca = {local}([[1], [0, 2], [1]], 0);"
        }
        ("tyrus:algorithm", "levenshteinInfo") => {
            "const info: EditDistanceInfo = {local}(\"kitten\", \"sitting\");"
        }
        ("tyrus:algorithm", "primInfo") => {
            "const info: PrimInfo = {local}([[[1, 2]], [[0, 2]]], 0);"
        }
        ("tyrus:algorithm", "rabinKarpInfo") => {
            "const info: RabinKarpInfo = {local}(\"ababa\", \"aba\");"
        }
        ("tyrus:algorithm", "spfaInfo") => {
            "const info: Result<SpfaInfo, AlgorithmError> = {local}([[[1, 2]], []], 0);"
        }
        ("tyrus:algorithm", "steinerTreeInfo") => {
            "const info: SteinerTreeInfo = {local}([[0, 1, 2]], 2, [0, 1]);"
        }
        ("tyrus:algorithm", "suffixArray") => "const indices: usize[] = {local}(\"banana\");",
        ("tyrus:algorithm", "suffixArrayInfo") => {
            "const info: SuffixArrayInfo = {local}(\"banana\");"
        }
        ("tyrus:algorithm", "suffixTreeUkkonen") => "const tree: SuffixTree = {local}(\"banana\");",
        ("tyrus:algorithm", "zAlgorithmInfo") => {
            "const info: ZAlgorithmInfo = {local}(\"aabcaabxaaaz\");"
        }
        ("tyrus:archive", "ArchiveEntry") => "const entries: {local}[] = await list(\"./a.zip\")?;",
        ("tyrus:archive", "ArchiveEntryKind") => "const kind: {local} = {local}.File;",
        ("tyrus:archive", "ArchiveError") => {
            "match (await unpack(\"./a.zip\", \"./out\")) { Ok(summary) => { print(summary.entries); } Err(error) => { const failure: {local} = error; printError(failure.code); } }"
        }
        ("tyrus:archive", "ArchiveFormat") => "const format: {local} = {local}.TarGz;",
        ("tyrus:archive", "ArchiveSummary") => {
            "const summary: {local} = await pack(\"./src\", \"./dist/src.zip\")?;"
        }
        ("tyrus:archive", "PackOptions") => {
            "const options: {local} = { level: 9, exclude: [\"**/*.map\"] };"
        }
        ("tyrus:archive", "UnpackOptions") => {
            "const options: {local} = { stripComponents: 1, maxEntries: 10_000 };"
        }
        ("tyrus:archive", "list") => {
            "const entries: ArchiveEntry[] = await {local}(\"./incoming/upload.zip\")?;"
        }
        ("tyrus:archive", "pack") => {
            "const summary: ArchiveSummary = await {local}(\"./release\", \"./dist/release.tar.gz\")?;"
        }
        ("tyrus:archive", "packStream") => {
            "await {local}(\"./site\", ArchiveFormat.TarGz).pipeTo(output);"
        }
        ("tyrus:archive", "unpack") => {
            "const summary: ArchiveSummary = await {local}(\"./incoming/upload.zip\", \"./workspace\")?;"
        }
        ("tyrus:archive", "unpackStream") => {
            "const summary: ArchiveSummary = await {local}(source, \"./site\")?;"
        }
        ("tyrus:cli", "confirm") => {
            "const ok: boolean = {local}({ message: \"Continue?\", default: true, yes: \"Yes\", no: \"No\" });"
        }
        ("tyrus:cli", "input") => {
            "const name: string = {local}({ message: \"Project name?\", pattern: /^[a-z][a-z0-9-]*$/, patternMessage: \"lowercase, start with a letter\" });"
        }
        ("tyrus:cli", "integer") => {
            "const port: i64 = {local}({ message: \"Port?\", default: 3000, min: 1, max: 65535 });"
        }
        ("tyrus:cli", "isTTY") => "const interactive: boolean = {local}();",
        ("tyrus:cli", "multiselect") => {
            "const features: string[] = {local}({ message: \"Features?\", choices: [\"a\", \"b\"] });"
        }
        ("tyrus:cli", "number") => {
            "const ratio: f64 = {local}({ message: \"Ratio?\", default: 1.5 });"
        }
        ("tyrus:cli", "password") => {
            "const secret: string = {local}({ message: \"Type a {local}\", confirm: true, confirmMessage: \"Confirm {local}\" });"
        }
        ("tyrus:cli", "select") => {
            "const target: string = {local}({ message: \"Target?\", choices: [\"script\", \"cli\"] });"
        }
        ("tyrus:compress", "CompressError") => {
            "match (await decompress(packed)) { Ok(bytes) => { print(bytes.length); } Err(error) => { const failure: {local} = error; printError(failure.code); } }"
        }
        ("tyrus:compress", "CompressFormat") => "const format: {local} = {local}.Brotli;",
        ("tyrus:compress", "CompressOptions") => "const options: {local} = { level: 9 };",
        ("tyrus:compress", "DecompressOptions") => {
            "const options: {local} = { format: CompressFormat.Brotli, maxRatio: 1_000 };"
        }
        ("tyrus:compress", "compress") => {
            "const packed: u8[] = await {local}(\"Hello, Tyrus!\", CompressFormat.Gzip)?;"
        }
        ("tyrus:compress", "compressionStream") => {
            "await source.pipeTo({local}(CompressFormat.Gzip).writable);"
        }
        ("tyrus:compress", "decompress") => {
            "const original: u8[] = await {local}(packed, { maxOutputBytes: 64_000_000 })?;"
        }
        ("tyrus:compress", "decompressionStream") => {
            "const unpacker: TransformStream<u8[], u8[]> = {local}({ maxOutputBytes: 64_000_000 });"
        }
        ("tyrus:crypto", "argon2") => {
            "const hash: string = await {local}.hash(\"password\")?;\nconst migrate: boolean = {local}.needsRehash(hash)?;"
        }
        ("tyrus:crypto", "cipher") => "const sealed: u8[] = {local}.aes.encrypt(\"text\", key)?;",
        ("tyrus:crypto", "digest") => "const hash: u8[] = {local}.sha256(\"data\")?;",
        ("tyrus:crypto", "hmac") => "const mac: u8[] = {local}.sha256(\"data\", \"key\")?;",
        ("tyrus:crypto", "jwt") => {
            "const token: string = {local}.sign(payload, \"0123456789abcdef0123456789abcdef\")?;"
        }
        ("tyrus:crypto", "rand") => "const id: string = {local}.uuidv7();",
        ("tyrus:crypto", "timingSafeEqual") => "const equal: boolean = {local}(a, b);",
        ("tyrus:encoding", "base32") => "const text: string = {local}.encode(bytes);",
        ("tyrus:encoding", "base64") => "const text: string = {local}.encode(bytes);",
        ("tyrus:encoding", "base64Url") => "const text: string = {local}.encode(bytes);",
        ("tyrus:encoding", "hex") => "const text: string = {local}.encode(bytes);",
        ("tyrus:encoding", "radix") => "const text: string = {local}.format(255, 16);",
        ("tyrus:encoding", "utf16") => "const units: u16[] = {local}.encode(\"hello\");",
        ("tyrus:encoding", "utf8") => "const bytes: u8[] = {local}.encode(\"hello\");",
        ("tyrus:fs", "readFileSync") => "const content: string = {local}(\"file.txt\")?;",
        ("tyrus:fs", "writeFileSync") => "{local}(\"file.txt\", \"Hello from tyrus\")?;",
        ("tyrus:http", "BytesBody") => {
            "app.get(\"/pixel\", {\n    response: { 200: {local} },\n    handler: (request, reply): void => {\n        reply.type(\"image/gif\").status(HttpStatus.Ok).send(bytes);\n    },\n});"
        }
        ("tyrus:http", "CookieOptions") => {
            "const options: {local} = { httpOnly: true, path: \"/\", sameSite: \"lax\" };"
        }
        ("tyrus:http", "CorsOptions") => {
            "const cors: {local} = { origin: [\"https://example.com\"], methods: [\"GET\", \"POST\"], allowedHeaders: [\"content-type\"], exposedHeaders: [], credentials: false, maxAge: 600 };"
        }
        ("tyrus:http", "CsrfOptions") => {
            "const csrf: {local} = { cookie: \"csrf_token\", header: \"x-csrf-token\" };"
        }
        ("tyrus:http", "FetchOptions") => {
            "const options: {local} = { timeout: \"10s\", redirects: 3 };"
        }
        ("tyrus:http", "FetchPolicyOptions") => {
            "const policy: {local} = { allow: [], denyPrivate: true };"
        }
        ("tyrus:http", "HttpAccessLog") => {
            "const logAccess = (entry: {local}): void => { print(entry.method, entry.path); };"
        }
        ("tyrus:http", "HttpCacheOptions") => {
            "const cache: {local} = { etag: \"users-v1\", control: \"private, max-age=60\" };"
        }
        ("tyrus:http", "HttpClientResponse") => {
            "const answer: {local} = await fetch(\"https://example.com\")?;"
        }
        ("tyrus:http", "HttpClientStreamResponse") => {
            "const answer: {local} = await fetch.stream(\"https://example.com/video\")?;"
        }
        ("tyrus:http", "HttpCookie") => {
            "const cookie: {local} = { name: \"session\", value: \"token\" };"
        }
        ("tyrus:http", "HttpError") => {
            "const describe = (error: {local}): string => `${error.code}: ${error.message}`;"
        }
        ("tyrus:http", "HttpHeader") => {
            "const headers: {local}[] = [{ name: \"accept\", value: \"application/json\" }];"
        }
        ("tyrus:http", "HttpReply") => {
            "const show = (request: HttpRequest, reply: {local}<string>): void => {\n    reply.send(\"Hello\");\n};"
        }
        ("tyrus:http", "HttpReplyOptions") => {
            "const options: {local} = { cache: { etag: \"users-v1\" } };"
        }
        ("tyrus:http", "HttpRequest") => {
            "const show = (request: {local}, reply: HttpReply<string>): void => {\n    reply.send(request.path);\n};"
        }
        ("tyrus:http", "HttpResponse") => {
            "const response: {local} = { statusCode: HttpStatus.Ok, body: \"OK\", cookies: \"\" };"
        }
        ("tyrus:http", "HttpRouter") => "const app: {local} = createRouter();",
        ("tyrus:http", "HttpServer") => {
            "const server: {local} = app.listen(3000) onfail { return; }; await server.close();"
        }
        ("tyrus:http", "HttpStatus") => "const status: {local} = {local}.Ok;",
        ("tyrus:http", "MultipartBody") => {
            "app.post(\"/uploads\", {\n    body: {local},\n    response: { 200: TextBody },\n    handler: (request, reply): void => {\n        reply.status(HttpStatus.Ok).send(`${request.body.length} parts`);\n    },\n});"
        }
        ("tyrus:http", "MultipartPart") => {
            "const describe = (part: {local}): string => `${part.name}: ${part.bytes.length} bytes`;"
        }
        ("tyrus:http", "RateLimit") => {
            "const limit: {local} = { max: 100, timeWindow: \"1 minute\" };"
        }
        ("tyrus:http", "ServerOptions") => {
            "const options: {local} = { host: \"127.0.0.1\", requestTimeout: \"30s\", maxConcurrentRequests: 1024 };"
        }
        ("tyrus:http", "StreamBody") => {
            "app.get(\"/numbers\", {\n    response: { 200: {local} },\n    handler: async (request, reply): Promise<void> => {\n        const body: WritableStream<u8[]> = reply.status(HttpStatus.Ok).stream();\n        await body.write([1, 2, 3]);\n        await body.close();\n    },\n});"
        }
        ("tyrus:http", "TextBody") => {
            "app.get(\"/robots.txt\", {\n    response: { 200: {local} },\n    handler: (request, reply): void => {\n        reply.status(HttpStatus.Ok).send(\"User-agent: *\");\n    },\n});"
        }
        ("tyrus:http", "TlsOptions") => {
            "const tls: {local} = { cert: \"certs/server.crt\", key: \"certs/server.key\" };"
        }
        ("tyrus:http", "WebSocket") => {
            "const socket: {local} = await connectWebSocket(\"wss://example.com/chat\")?;\nawait socket.sendText(\"hello\");"
        }
        ("tyrus:http", "WebSocketMessage") => "const message: {local}? = await socket.receive()?;",
        ("tyrus:http", "connectWebSocket") => {
            "const socket: WebSocket = await {local}(\"wss://example.com/chat\")?;"
        }
        ("tyrus:http", "createRouter") => "const app: HttpRouter = {local}();",
        ("tyrus:http", "fetch") => {
            "const answer: HttpClientResponse = await {local}(\"https://example.com\")?;"
        }
        ("tyrus:math", "E") => "const value: f64 = {local};",
        ("tyrus:math", "EPSILON") => "const value: f64 = {local};",
        ("tyrus:math", "LN10") => "const value: f64 = {local};",
        ("tyrus:math", "LN2") => "const value: f64 = {local};",
        ("tyrus:math", "LOG10E") => "const value: f64 = {local};",
        ("tyrus:math", "LOG2E") => "const value: f64 = {local};",
        ("tyrus:math", "PHI") => "const value: f64 = {local};",
        ("tyrus:math", "PI") => "const value: f64 = {local};",
        ("tyrus:math", "SQRT2") => "const value: f64 = {local};",
        ("tyrus:math", "TAU") => "const value: f64 = {local};",
        ("tyrus:os", "EOL") => "print(`line one${{local}}line two`);",
        ("tyrus:os", "NotifyUrgency") => "const urgency: {local} = {local}.Critical;",
        ("tyrus:os", "OsArch") => "const arch: {local} = {local}.X86_64;",
        ("tyrus:os", "OsPlatform") => "const platform: {local} = {local}.Linux;",
        ("tyrus:os", "SystemCapability") => "const cap: {local} = {local}.Clipboard;",
        ("tyrus:os", "accessibleColorContrast") => {
            "const readable: boolean = {local}({ r: 0, g: 0, b: 0, a: 255 }, { r: 255, g: 255, b: 255, a: 255 });"
        }
        ("tyrus:os", "allowSleep") => "{local}();",
        ("tyrus:os", "appDataDir") => "const dir: string = {local}(\"my-app\");",
        ("tyrus:os", "arch") => "const current: OsArch = {local}();",
        ("tyrus:os", "battery") => {
            "const status: BatteryInfo? = {local}();\nif (status) {\n    print(status.level);\n}"
        }
        ("tyrus:os", "cacheDir") => "const cache: string = {local}();",
        ("tyrus:os", "clipboardRead") => "const copied: string? = {local}()?;",
        ("tyrus:os", "clipboardWrite") => "{local}(\"copied text\")?;",
        ("tyrus:os", "configDir") => "const config: string = {local}();",
        ("tyrus:os", "cpuTemp") => "const celsius: f32? = {local}(\"celsius\");",
        ("tyrus:os", "cpus") => "const cores: CpuInfo[] = {local}();",
        ("tyrus:os", "dataDir") => "const data: string = {local}();",
        ("tyrus:os", "desktopDir") => "const desktop: string? = {local}();",
        ("tyrus:os", "documentsDir") => "const documents: string? = {local}();",
        ("tyrus:os", "freeMem") => "const free: u64 = {local}();",
        ("tyrus:os", "hasCapability") => {
            "const canClip: boolean = {local}(SystemCapability.Clipboard);"
        }
        ("tyrus:os", "homeDir") => "const home: string = {local}();",
        ("tyrus:os", "hostname") => "const name: string = {local}();",
        ("tyrus:os", "isDarkMode") => "const dark: boolean = {local}();",
        ("tyrus:os", "isScreenLocked") => "const locked: boolean = {local}();",
        ("tyrus:os", "isSessionLocked") => "const locked: boolean = {local}();",
        ("tyrus:os", "language") => "const current: string = {local}();",
        ("tyrus:os", "loadAvg") => "const load: f64[] = {local}();",
        ("tyrus:os", "locale") => "const current: string = {local}();",
        ("tyrus:os", "networkInterfaces") => "const interfaces: NetworkInterface[] = {local}()?;",
        ("tyrus:os", "notify") => {
            "{local}(\"Build complete\", \"All 42 tests passed.\", { urgency: NotifyUrgency.Normal })?;"
        }
        ("tyrus:os", "openUrl") => "{local}(\"https://example.com\");",
        ("tyrus:os", "platform") => "const current: OsPlatform = {local}();",
        ("tyrus:os", "preventSleep") => "{local}();",
        ("tyrus:os", "release") => "const kernel: string = {local}();",
        ("tyrus:os", "requestAttention") => "{local}(false);",
        ("tyrus:os", "revealInFolder") => "{local}(\"./report.txt\")?;",
        ("tyrus:os", "systemFonts") => "const fonts: FontInfo[] = {local}();",
        ("tyrus:os", "systemName") => "const name: string = {local}();",
        ("tyrus:os", "tempDir") => "const temp: string = {local}();",
        ("tyrus:os", "terminalSize") => {
            "const size: [u16, u16]? = {local}();\nif (size) {\n    print(size[0], size[1]);\n}"
        }
        ("tyrus:os", "totalMem") => "const total: u64 = {local}();",
        ("tyrus:os", "trash") => "{local}(\"./stale-report.txt\")?;",
        ("tyrus:os", "uptime") => "const seconds: u64 = {local}();",
        ("tyrus:os", "userInfo") => "const info: UserInfo = {local}();",
        ("tyrus:os", "userName") => "const user: string = {local}();",
        ("tyrus:os", "whoami") => "const name: string? = {local}();",
        ("tyrus:process", "ChildProcess") => {
            "const result: Result<{local}, ProcessError> = exec(\"tool\");"
        }
        ("tyrus:process", "ProcessError") => {
            "const describe = (error: {local}): string => `${error.code}: ${error.message}`;"
        }
        ("tyrus:process", "exec") => {
            "const result: Result<ChildProcess, ProcessError> = {local}(\"tool\", [\"--version\"]);"
        }
        ("tyrus:simd", "simdAdd") => {
            "const result: Result<i32[], SimdError> = {local}([1, 2], [3, 4]);"
        }
        ("tyrus:simd", "simdDiv") => {
            "const result: Result<i32[], SimdError> = {local}([8, 9], [2, 3]);"
        }
        ("tyrus:simd", "simdMul") => {
            "const result: Result<i32[], SimdError> = {local}([2, 3], [4, 5]);"
        }
        ("tyrus:simd", "simdSub") => {
            "const result: Result<i32[], SimdError> = {local}([4, 3], [1, 2]);"
        }
        ("tyrus:stream", "DuplexStream") => "type Connection = {local}<u8[], u8[]>;",
        ("tyrus:stream", "ReadableStream") => "type Input = {local}<u8[]>;",
        ("tyrus:stream", "StreamError") => {
            "const describe = (error: {local}): string => `${error.code}: ${error.message}`;"
        }
        ("tyrus:stream", "TransformStream") => "type Codec = {local}<string, u8[]>;",
        ("tyrus:stream", "WritableStream") => "type Output = {local}<u8[]>;",
        ("tyrus:task", "JoinHandle") => {
            "const handle: {local}<i32> = spawn(async (): Promise<i32> => 1);"
        }
        ("tyrus:task", "Receiver") => {
            "async function drain(rx: {local}<i32>): Promise<i32> { const value = await rx.recv(); return value ?? 0; }"
        }
        ("tyrus:task", "Sender") => {
            "async function produce(tx: {local}<i32>): Promise<void> { await tx.send(1); }"
        }
        ("tyrus:task", "cancel") => {
            "const cancelled: boolean = {local}(operation, \"Cancelled by caller\");"
        }
        ("tyrus:task", "sleep") => "{local}(500);",
        ("tyrus:task", "sleepAsync") => "await {local}(500);",
        ("tyrus:task", "spawn") => {
            "const handle = {local}(async (): Promise<i32> => { return 42; });"
        }
        ("tyrus:utils", "figlet") => "const banner: string = {local}(\"HELLO\", \"slant\");",
        ("tyrus:web", "Dynamic") => "<{local} component={activeComponent} />",
        ("tyrus:web", "For") => {
            "<{local} each={items} fallback={<span>Empty</span>}>{\n    (item: string) => <div>{item}</div>\n}</{local}>"
        }
        ("tyrus:web", "FormEvent") => "const onInput = (e: {local}) => { print(e.target.value); };",
        ("tyrus:web", "Link") => "<{local} to=\"/about\">About</{local}>",
        ("tyrus:web", "Match") => {
            "<Switch fallback={<span>Default</span>}><{local} when={count === 1}><span>One</span></{local}></Switch>"
        }
        ("tyrus:web", "NavLink") => "<{local} to=\"/signal\">Signals</{local}>",
        ("tyrus:web", "Router") => {
            "<{local}><Routes><Route path=\"/\" component={Home} /></Routes></{local}>"
        }
        ("tyrus:web", "Show") => {
            "<{local} when={count > 0} fallback={<span>Empty</span>}><span>Count: {count}</span></{local}>"
        }
        ("tyrus:web", "Switch") => {
            "<{local} fallback={<span>Default</span>}><Match when={count === 1}><span>One</span></Match></{local}>"
        }
        ("tyrus:web", "batch") => "{local}(() => { setCount(1); setFlag(true); });",
        ("tyrus:web", "clearInterval") => "{local}(timerId);",
        ("tyrus:web", "computed") => "const doubled = {local}(() => count * 2);",
        ("tyrus:web", "createRoot") => {
            "const dispose = {local}((dispose) => {\n    return dispose;\n});"
        }
        ("tyrus:web", "effect") => "{local}(() => { print(count); });",
        ("tyrus:web", "fetchJson") => {
            "match (await {local}<Post[]>(\"https://api.example.com/posts\")) {\n    Ok(posts) => { print(posts.length); }\n    Err(error) => { printError(error.message); }\n}"
        }
        ("tyrus:web", "getStorageItem") => "const theme = {local}(\"theme\");",
        ("tyrus:web", "loadWasm") => {
            "match (await {local}<MathModule>(\"math\")) {\n    Ok(wasm) => { print(wasm.add(1, 2)); }\n    Err(error) => { printError(error.message); }\n}"
        }
        ("tyrus:web", "mount") => "{local}(\"#app\", <App />);",
        ("tyrus:web", "navigate") => "{local}(\"/home\");",
        ("tyrus:web", "onCleanup") => "{local}(() => { print(\"clean\"); });",
        ("tyrus:web", "onMount") => "{local}(() => { print(\"mounted\"); });",
        ("tyrus:web", "postJson") => {
            "match (await {local}<Post>(\"https://api.example.com/posts\", newPost)) {\n    Ok(post) => { print(post.title); }\n    Err(error) => { printError(error.message); }\n}"
        }
        ("tyrus:web", "setInterval") => "const id = {local}(() => { print(\"tick\"); }, 1000);",
        ("tyrus:web", "setStorageItem") => "{local}(\"theme\", \"dark\");",
        ("tyrus:web", "setTitle") => "{local}(\"My Page | Tyrus Web\");",
        ("tyrus:web", "signal") => "let [count, setCount] = {local}<i32>(0);",
        _ => return None,
    })
}

pub(crate) fn native_import_example(module: &str, imported: &str, local: &str) -> Option<String> {
    example_template(module, imported).map(|template| template.replace("{local}", local))
}
