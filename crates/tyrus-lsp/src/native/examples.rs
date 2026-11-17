pub(crate) fn native_import_example(module: &str, imported: &str, local: &str) -> Option<String> {
    match (module, imported) {
        ("tyrus:simd", "simdAdd") => Some(format!(
            "const result: Result<i32[], SimdError> = {local}([1, 2], [3, 4]);"
        )),
        ("tyrus:simd", "simdSub") => Some(format!(
            "const result: Result<i32[], SimdError> = {local}([4, 3], [1, 2]);"
        )),
        ("tyrus:simd", "simdMul") => Some(format!(
            "const result: Result<i32[], SimdError> = {local}([2, 3], [4, 5]);"
        )),
        ("tyrus:simd", "simdDiv") => Some(format!(
            "const result: Result<i32[], SimdError> = {local}([8, 9], [2, 3]);"
        )),
        ("tyrus:fs", "readFileSync") => Some(format!(
            "const content: string = {local}(\"file.txt\", \"utf8\");"
        )),
        ("tyrus:fs", "writeFileSync") => Some(format!(
            "{local}(\"file.txt\", \"Hello from tyrus\", \"utf8\");"
        )),
        ("tyrus:http", "createRouter") => Some(format!("const app: HttpRouter = {local}();")),
        ("tyrus:http", "HttpStatus") => {
            Some(format!("const status: {local} = {local}.Ok;"))
        }
        ("tyrus:stream", "ReadableStream") => Some(format!("type Input = {local}<u8[]>;")),
        ("tyrus:task", "JoinHandle") => Some(format!("const handle: {local}<i32> = spawn(async (): Promise<i32> => 1);")),
        ("tyrus:task", "Sender") => Some(format!("async function produce(tx: {local}<i32>): Promise<void> {{ await tx.send(1); }}")),
        ("tyrus:task", "Receiver") => Some(format!("async function drain(rx: {local}<i32>): Promise<i32> {{ const value = await rx.recv(); return value ?? 0; }}")),
        ("tyrus:stream", "WritableStream") => Some(format!("type Output = {local}<u8[]>;")),
        ("tyrus:stream", "DuplexStream") => {
            Some(format!("type Connection = {local}<u8[], u8[]>;"))
        }
        ("tyrus:stream", "TransformStream") => {
            Some(format!("type Codec = {local}<string, u8[]>;"))
        }
        ("tyrus:stream", "StreamError") => Some(format!(
            "catch (error: {local}) {{ console.error(error.code); }}"
        )),
        ("tyrus:process", "exec") => Some(format!(
            "const result: Result<ChildProcess, ProcessError> = {local}(\"tool\", [\"--version\"]);"
        )),
        ("tyrus:process", "ChildProcess") => Some(format!(
            "const result: Result<{local}, ProcessError> = exec(\"tool\");"
        )),
        ("tyrus:process", "ProcessError") => Some(format!("catch (error: {local}) {{ console.error(error.code); }}")),
        ("tyrus:http", "HttpReply") => Some(format!("reply: {local}<UserResponse>")),
        ("tyrus:http", "HttpRouter") => Some(format!("const app: {local} = createRouter();")),
        ("tyrus:http", "HttpRequest") => Some(format!("const request: {local} = request;")),
        ("tyrus:http", "HttpResponse") => Some(format!("const response: {local} = {{ statusCode: HttpStatus.Ok, body: \"OK\", cookies: \"\" }};")),
        ("tyrus:http", "HttpCacheOptions") => Some(format!(
            "const cache: {local} = {{ etag: \"users-v1\", control: \"private, max-age=60\" }};"
        )),
        ("tyrus:http", "HttpReplyOptions") => {
            Some(format!("const options: {local} = {{ cache }};"))
        }
        ("tyrus:http", "HttpServer") => Some(format!(
            "const server: {local} = app.listen(3000) onfail {{ return; }}; await server.close();"
        )),
        ("tyrus:http", "HttpError") => Some("const server = app.listen(3000) onfail { console.error(server.code); return; };".to_string()),
        ("tyrus:http", "ServerOptions") => Some(format!(
            "const options: {local} = {{ host: \"127.0.0.1\", requestTimeout: \"30s\", maxConcurrentRequests: 1024 }};"
        )),
        ("tyrus:http", "RateLimit") => Some(format!(
            "const limit: {local} = {{ max: 100, timeWindow: \"1 minute\" }};"
        )),
        ("tyrus:http", "TlsOptions") => Some(format!(
            "const tls: {local} = {{ cert: \"certs/server.crt\", key: \"certs/server.key\" }};"
        )),
        ("tyrus:http", "TextBody") => Some(format!(
            "app.get(\"/robots.txt\", {{ response: {{ 200: {local} }}, handler: robots }});"
        )),
        ("tyrus:http", "BytesBody") => Some(format!(
            "app.get(\"/favicon.ico\", {{ response: {{ 200: {local} }}, handler: icon }});"
        )),
        ("tyrus:http", "StreamBody") => Some(format!(
            "app.get(\"/download\", {{ response: {{ 200: {local} }}, handler: download }});"
        )),
        ("tyrus:http", "MultipartBody") => Some(format!(
            "app.post(\"/uploads\", {{ body: {local}, response: {{ 200: Uploaded }}, handler: receive }});"
        )),
        ("tyrus:http", "MultipartPart") => Some(format!(
            "const parts: {local}[] = request.body.copy();"
        )),
        ("tyrus:http", "fetch") => Some(format!(
            "const answer: HttpClientResponse = await {local}(\"https://example.com\");"
        )),
        ("tyrus:http", "connectWebSocket") => Some(format!(
            "const socket: WebSocket = await {local}(\"wss://example.com/chat\");"
        )),
        ("tyrus:http", "WebSocket") => Some(format!(
            "const socket: {local} = await connectWebSocket(\"wss://example.com/chat\"); await socket.sendText(\"hello\");"
        )),
        ("tyrus:http", "WebSocketMessage") => Some(format!(
            "const message: {local}? = await socket.receive();"
        )),
        ("tyrus:http", "HttpClientResponse") => Some(format!(
            "const answer: {local} = await fetch(\"https://example.com\");"
        )),
        ("tyrus:http", "HttpClientStreamResponse") => Some(format!(
            "const answer: {local} = await fetch.stream(\"https://example.com/video\");"
        )),
        ("tyrus:http", "FetchOptions") => Some(format!(
            "const answer: HttpClientResponse = await fetch(url, {{ method: \"POST\", timeout: \"10s\" }}); // options: {local}"
        )),
        ("tyrus:http", "HttpHeader") => Some(format!(
            "const headers: {local}[] = [{{ name: \"accept\", value: \"application/json\" }}];"
        )),
        ("tyrus:http", "CorsOptions") => Some(format!("const cors: {local} = {{ origin: [], methods: [], allowedHeaders: [], exposedHeaders: [], credentials: false, maxAge: 0 }};")),
        ("tyrus:http", "CsrfOptions") => Some(format!("const csrf: {local} = {{ cookie: \"csrf_token\", header: \"x-csrf-token\" }};")),
        ("tyrus:http", "HttpAccessLog") => Some(format!("const logAccess = (entry: {local}): void => {{ console.log(entry.method, entry.path); }};")),
        ("tyrus:http", "FetchPolicyOptions") => Some(format!("const policy: {local} = {{ allow: [], denyPrivate: true }};")),
        ("tyrus:http", "CookieOptions") => Some(format!("const options: {local} = {{ httpOnly: true, path: \"/\", sameSite: \"lax\" }};")),
        ("tyrus:http", "HttpCookie") => Some(format!("const cookie: {local} = {{ name: \"session\", value: \"token\" }};")),
        ("tyrus:utils", "figlet") => Some(format!("const banner: string = {local}(\"HELLO\", \"slant\");")),
        ("tyrus:cli", "input") => Some(format!(
            "const name: string = {local}({{ message: \"Project name?\", pattern: /^[a-z][a-z0-9-]*$/, patternMessage: \"lowercase, start with a letter\" }});"
        )),
        ("tyrus:cli", "password") => Some(format!(
            "const secret: string = {local}({{ message: \"Type a password\", confirm: true, confirmMessage: \"Confirm password\" }});"
        )),
        ("tyrus:cli", "confirm") => Some(format!(
            "const ok: boolean = {local}({{ message: \"Continue?\", default: true, yes: \"Yes\", no: \"No\" }});"
        )),
        ("tyrus:cli", "isTTY") => {
            Some(format!("const interactive: boolean = {local}();"))
        }
        ("tyrus:task", "cancel") => Some(format!("const cancelled: boolean = {local}(operation, \"Cancelled by caller\");")),
        ("tyrus:task", "sleep") => Some(format!("{local}(500);")),
        ("tyrus:task", "sleepAsync") => Some(format!("await {local}(500);")),
        ("tyrus:task", "spawn") => Some(format!(
            "const handle = {local}(async (): Promise<i32> => {{ return 42; }});"
        )),
        ("tyrus:archive", "pack") => Some(format!(
            "const summary: ArchiveSummary = await {local}(\"./release\", \"./dist/release.tar.gz\")?;"
        )),
        ("tyrus:archive", "list") => Some(format!(
            "const entries: ArchiveEntry[] = await {local}(\"./incoming/upload.zip\")?;"
        )),
        ("tyrus:archive", "unpack") => Some(format!(
            "const summary: ArchiveSummary = await {local}(\"./incoming/upload.zip\", \"./workspace\")?;"
        )),
        ("tyrus:archive", "packStream") => Some(format!(
            "await {local}(\"./site\", ArchiveFormat.TarGz).pipeTo(writeFileStream(\"./site.tgz\"));"
        )),
        ("tyrus:archive", "unpackStream") => Some(format!(
            "const summary: ArchiveSummary = await {local}(readFileStream(\"./site.tgz\"), \"./site\")?;"
        )),
        ("tyrus:archive", "ArchiveFormat") => {
            Some(format!("const format: {local} = {local}.TarGz;"))
        }
        ("tyrus:archive", "ArchiveEntryKind") => {
            Some(format!("const kind: {local} = {local}.File;"))
        }
        ("tyrus:archive", "ArchiveEntry") => {
            Some(format!("const entries: {local}[] = await list(\"./a.zip\")?;"))
        }
        ("tyrus:archive", "ArchiveSummary") => Some(format!(
            "const summary: {local} = await pack(\"./src\", \"./dist/src.zip\")?;"
        )),
        ("tyrus:archive", "ArchiveError") => Some(format!(
            "match (await unpack(\"./a.zip\", \"./out\")) {{ Ok(summary) => {{ print(summary.entries); }} Err(error) => {{ const failure: {local} = error; printError(failure.code); }} }}"
        )),
        ("tyrus:archive", "PackOptions") => Some(format!(
            "const options: {local} = {{ level: 9, exclude: [\"**/*.map\"] }};"
        )),
        ("tyrus:archive", "UnpackOptions") => Some(format!(
            "const options: {local} = {{ stripComponents: 1, maxEntries: 10_000 }};"
        )),
        ("tyrus:compress", "compress") => Some(format!(
            "const packed: u8[] = await {local}(\"Hello, Tyrus!\", CompressFormat.Gzip)?;"
        )),
        ("tyrus:compress", "decompress") => Some(format!(
            "const original: u8[] = await {local}(packed, {{ maxOutputBytes: 64_000_000 }})?;"
        )),
        ("tyrus:compress", "compressionStream") => Some(format!(
            "await readFileStream(\"./app.log\").pipeTo({local}(CompressFormat.Gzip).writable);"
        )),
        ("tyrus:compress", "decompressionStream") => Some(format!(
            "const unpacker: TransformStream<u8[], u8[]> = {local}({{ maxOutputBytes: 64_000_000 }});"
        )),
        ("tyrus:compress", "CompressFormat") => {
            Some(format!("const format: {local} = {local}.Brotli;"))
        }
        ("tyrus:compress", "CompressError") => Some(format!(
            "match (await decompress(packed)) {{ Ok(bytes) => {{ print(bytes.length); }} Err(error) => {{ const failure: {local} = error; printError(failure.code); }} }}"
        )),
        ("tyrus:compress", "CompressOptions") => {
            Some(format!("const options: {local} = {{ level: 9 }};"))
        }
        ("tyrus:compress", "DecompressOptions") => Some(format!(
            "const options: {local} = {{ format: CompressFormat.Brotli, maxRatio: 1_000 }};"
        )),
        ("tyrus:os", "EOL") => Some(format!("console.log(`line one${{{local}}}line two`);")),
        ("tyrus:os", "platform") => Some(format!("const platform: OsPlatform = {local}();")),
        ("tyrus:os", "OsPlatform") => Some(format!("const platform: {local} = {local}.Linux;")),
        ("tyrus:os", "arch") => Some(format!("const arch: OsArch = {local}();")),
        ("tyrus:os", "OsArch") => Some(format!("const arch: {local} = {local}.X86_64;")),
        ("tyrus:os", "hostname") => Some(format!("const name: string = {local}();")),
        ("tyrus:os", "release") => Some(format!("const kernel: string = {local}();")),
        ("tyrus:os", "systemName") => Some(format!("const name: string = {local}();")),
        ("tyrus:os", "locale") => Some(format!("const locale: string = {local}();")),
        ("tyrus:os", "language") => Some(format!("const language: string = {local}();")),
        ("tyrus:os", "userInfo") => Some(format!("const info: UserInfo = {local}();")),
        ("tyrus:os", "userName") => Some(format!("const user: string = {local}();")),
        ("tyrus:os", "homeDir") => Some(format!("const home: string = {local}();")),
        ("tyrus:os", "cacheDir") => Some(format!("const cache: string = {local}();")),
        ("tyrus:os", "configDir") => Some(format!("const config: string = {local}();")),
        ("tyrus:os", "dataDir") => Some(format!("const data: string = {local}();")),
        ("tyrus:os", "tempDir") => Some(format!("const temp: string = {local}();")),
        ("tyrus:os", "whoami") => Some(format!("const name: string? = {local}();")),
        ("tyrus:os", "desktopDir") => Some(format!("const desktop: string? = {local}();")),
        ("tyrus:os", "documentsDir") => Some(format!("const documents: string? = {local}();")),
        ("tyrus:os", "appDataDir") => {
            Some(format!("const dir: string = {local}(\"my-app\");"))
        }
        ("tyrus:os", "cpus") => Some(format!("const cores: CpuInfo[] = {local}();")),
        ("tyrus:os", "networkInterfaces") => Some(format!(
            "const interfaces: NetworkInterface[] = {local}();"
        )),
        ("tyrus:os", "totalMem") => Some(format!("const total: u64 = {local}();")),
        ("tyrus:os", "freeMem") => Some(format!("const free: u64 = {local}();")),
        ("tyrus:os", "uptime") => Some(format!("const seconds: u64 = {local}();")),
        ("tyrus:os", "loadAvg") => Some(format!("const load: f64[] = {local}();")),
        ("tyrus:os", "battery") => Some(format!(
            "const battery: BatteryInfo? = {local}();\nif (battery) {{\n    console.log(battery.level);\n}}"
        )),
        ("tyrus:os", "cpuTemp") => Some(format!("const celsius: f32? = {local}();")),
        ("tyrus:os", "NotifyUrgency") => Some(format!(
            "const urgency: {local} = {local}.Critical;"
        )),
        ("tyrus:os", "notify") => Some(format!(
            "{local}(\"Build complete\", \"All 42 tests passed.\");"
        )),
        ("tyrus:os", "requestAttention") => Some(format!("{local}(false);")),
        ("tyrus:os", "revealInFolder") => Some(format!("{local}(\"./report.txt\");")),
        ("tyrus:os", "openUrl") => Some(format!("{local}(\"https://example.com\");")),
        ("tyrus:os", "trash") => Some(format!("{local}(\"./stale-report.txt\");")),
        ("tyrus:os", "clipboardWrite") => Some(format!("{local}(\"copied text\");")),
        ("tyrus:os", "clipboardRead") => Some(format!("const clipboard: string? = {local}();")),
        ("tyrus:os", "isDarkMode") => Some(format!("const dark: boolean = {local}();")),
        ("tyrus:os", "terminalSize") => Some(format!(
            "const size: [u16, u16]? = {local}();\nif (size) {{\n    console.log(size[0], size[1]);\n}}"
        )),
        ("tyrus:os", "isScreenLocked") => Some(format!("const locked: boolean = {local}();")),
        ("tyrus:os", "isSessionLocked") => Some(format!("const locked: boolean = {local}();")),
        ("tyrus:os", "preventSleep") => Some(format!("{local}();")),
        ("tyrus:os", "allowSleep") => Some(format!("{local}();")),
        ("tyrus:os", "systemFonts") => Some(format!("const fonts: FontInfo[] = {local}();")),
        ("tyrus:os", "accessibleColorContrast") => Some(format!(
            "const readable: boolean = {local}({{ r: 0, g: 0, b: 0 }}, {{ r: 255, g: 255, b: 255 }});"
        )),
        ("tyrus:os", "SystemCapability") => Some(format!(
            "const cap: {local} = {local}.Clipboard;"
        )),
        ("tyrus:os", "hasCapability") => Some(format!(
            "const canClip: boolean = {local}(SystemCapability.Clipboard);"
        )),
        ("tyrus:crypto", "timingSafeEqual") => Some(format!("const equal: boolean = {local}(a, b);")),
        ("tyrus:crypto", "digest") => Some(format!("const hash: u8[] = {local}.sha256(\"data\");")),
        ("tyrus:crypto", "hmac") => Some(format!("const mac: u8[] = {local}.sha256(\"data\", \"key\");")),
        ("tyrus:crypto", "cipher") => Some(format!("const enc: u8[] = {local}.aes.encrypt(\"text\", key);")),
        ("tyrus:crypto", "rand") => Some(format!("const id: string = {local}.uuidv7();")),
        ("tyrus:crypto", "argon2") => Some(format!("const hash: string = await {local}.hash(\"password\");\nconst migrate: boolean = {local}.needsRehash(hash);")),
        ("tyrus:crypto", "jwt") => Some(format!("const token: string = {local}.sign(payload, \"0123456789abcdef0123456789abcdef\");")),
        ("tyrus:encoding", "utf8") => Some(format!("const bytes: u8[] = {local}.encode(\"hello\");")),
        ("tyrus:encoding", "utf16") => Some(format!("const units: u16[] = {local}.encode(\"hello\");")),
        ("tyrus:encoding", "hex") => Some(format!("const text: string = {local}.encode(bytes);")),
        ("tyrus:encoding", "base64") => Some(format!("const text: string = {local}.encode(bytes);")),
        ("tyrus:encoding", "base64Url") => {
            Some(format!("const text: string = {local}.encode(bytes);"))
        }
        ("tyrus:encoding", "base32") => Some(format!("const text: string = {local}.encode(bytes);")),
        ("tyrus:encoding", "radix") => Some(format!("const text: string = {local}.format(255, 16);")),
        ("tyrus:cli", "select") => Some(format!(
            "const target: string = {local}({{ message: \"Target?\", choices: [\"script\", \"cli\"] }});"
        )),
        ("tyrus:cli", "multiselect") => Some(format!(
            "const features: string[] = {local}({{ message: \"Features?\", choices: [\"a\", \"b\"] }});"
        )),
        ("tyrus:cli", "number") => Some(format!(
            "const ratio: f64 = {local}({{ message: \"Ratio?\", default: 1.5 }});"
        )),
        ("tyrus:cli", "integer") => Some(format!(
            "const port: i64 = {local}({{ message: \"Port?\", default: 3000, min: 1, max: 65535 }});"
        )),
        ("tyrus:math", "PI" | "E" | "LN2" | "LN10" | "LOG2E" | "LOG10E" | "SQRT2" | "EPSILON" | "TAU" | "PHI") => Some(format!("const value: f64 = {local};")),
        ("tyrus:algorithm", "suffixArray") => Some("const indices: usize[] = suffixArray(\"banana\");".to_string()),
        ("tyrus:algorithm", "suffixArrayInfo") => Some("const info: SuffixArrayInfo = suffixArrayInfo(\"banana\");".to_string()),
        ("tyrus:algorithm", "suffixTreeUkkonen") => Some("const tree: SuffixTree = suffixTreeUkkonen(\"banana\");".to_string()),
        ("tyrus:algorithm", "lcaBinaryLifting") => Some("const lca: Lca = lcaBinaryLifting([[1], [0, 2], [1]], 0);".to_string()),
        ("tyrus:algorithm", "heavyLightDecomposition") => Some("const hld: Hld = heavyLightDecomposition([[1], [0, 2], [1]], 0);".to_string()),
        ("tyrus:algorithm", "centroidDecomposition") => Some("const ct: Centroid = centroidDecomposition([[1], [0, 2], [1]]);".to_string()),
        ("tyrus:algorithm", "bubbleSortInfo") => Some("const info: BubbleSortInfo = bubbleSortInfo([4, 1, 3, 2]);".to_string()),
        ("tyrus:algorithm", "dijkstraInfo") => Some("const info: DijkstraInfo = dijkstraInfo([[[1, 2]], []], 0, 1);".to_string()),
        ("tyrus:algorithm", "aStarInfo") => Some("const info: AStarInfo = aStarInfo([[[1, 2]], []], 0, 1, [2, 0]);".to_string()),
        ("tyrus:algorithm", "bellmanFordInfo") => Some("const info: BellmanFordInfo = bellmanFordInfo([[[1, 2]], []], 0);".to_string()),
        ("tyrus:algorithm", "spfaInfo") => Some("const info: SpfaInfo = spfaInfo([[[1, 2]], []], 0);".to_string()),
        ("tyrus:algorithm", "johnsonInfo") => Some("const info: JohnsonInfo = johnsonInfo([[[1, 2]], []]);".to_string()),
        ("tyrus:algorithm", "floydWarshallInfo") => Some("const info: FloydWarshallInfo = floydWarshallInfo([[0, 2], [2, 0]]);".to_string()),
        ("tyrus:algorithm", "kruskalInfo") => Some("const info: KruskalInfo = kruskalInfo([[0, 1, 2]], 2);".to_string()),
        ("tyrus:algorithm", "primInfo") => Some("const info: PrimInfo = primInfo([[[1, 2]], [[0, 2]]], 0);".to_string()),
        ("tyrus:algorithm", "boruvkaInfo") => Some("const info: BoruvkaInfo = boruvkaInfo([[0, 1, 2]], 2);".to_string()),
        ("tyrus:algorithm", "steinerTreeInfo") => Some("const info: SteinerTreeInfo = steinerTreeInfo([[0, 1, 2]], 2, [0, 1]);".to_string()),
        ("tyrus:algorithm", "fleuryEulerianInfo") => Some("const info: FleuryEulerianInfo = fleuryEulerianInfo([[1, 2], [0, 2], [0, 1]]);".to_string()),
        ("tyrus:algorithm", "hierholzerEulerianInfo") => Some("const info: HierholzerEulerianInfo = hierholzerEulerianInfo([[1, 2], [0, 2], [0, 1]]);".to_string()),
        ("tyrus:algorithm", "kmpSearchInfo") => Some("const info: KmpSearchInfo = kmpSearchInfo(\"ababa\", \"aba\");".to_string()),
        ("tyrus:algorithm", "zAlgorithmInfo") => Some("const info: ZAlgorithmInfo = zAlgorithmInfo(\"aabcaabxaaaz\");".to_string()),
        ("tyrus:algorithm", "rabinKarpInfo") => Some("const info: RabinKarpInfo = rabinKarpInfo(\"ababa\", \"aba\");".to_string()),
        ("tyrus:algorithm", "boyerMooreInfo") => Some("const info: BoyerMooreInfo = boyerMooreInfo(\"ababa\", \"aba\");".to_string()),
        ("tyrus:algorithm", "ahoCorasickInfo") => Some("const info: AhoCorasickInfo = ahoCorasickInfo(\"ababa\", [\"aba\", \"ba\"]);".to_string()),
        ("tyrus:algorithm", "levenshteinInfo") => Some("const info: EditDistanceInfo = levenshteinInfo(\"kitten\", \"sitting\");".to_string()),
        ("tyrus:web", "signal") => Some(format!("let [count, setCount] = {local}<i32>(0);")),
        ("tyrus:web", "computed") => Some(format!("const doubled = {local}(() => count * 2);")),
        ("tyrus:web", "effect") => Some(format!("{local}(() => {{ console.log(count); }});")),
        ("tyrus:web", "onMount") => Some(format!("{local}(() => {{ console.log(\"mounted\"); }});")),
        ("tyrus:web", "onCleanup") => Some(format!("{local}(() => {{ console.log(\"clean\"); }});")),
        ("tyrus:web", "mount") => Some(format!("{local}(\"#app\", <App />);")),
        ("tyrus:web", "rawHtml") => Some(format!("{local}(\"<strong>raw</strong>\");")),
        ("tyrus:web", "Router") => Some(format!("<{local}><Routes><Route path=\"/\" component={{Home}} /></Routes></{local}>")),
        ("tyrus:web", "Link") => Some(format!("<{local} to=\"/about\">About</{local}>")),
        ("tyrus:web", "NavLink") => Some(format!("<{local} to=\"/signal\">Signals</{local}>")),
        ("tyrus:web", "navigate") => Some(format!("{local}(\"/home\");")),
        ("tyrus:web", "loadWasm") => Some(format!("const wasm = await {local}<MathModule>(\"math\");")),
        ("tyrus:web", "FormEvent") => Some(format!("const onInput = (e: {local}) => {{ console.log(e.target.value); }};")),
        ("tyrus:web", "setInterval") => Some(format!("const id = {local}(() => {{ console.log(\"tick\"); }}, 1000);")),
        ("tyrus:web", "clearInterval") => Some(format!("{local}(timerId);")),
        ("tyrus:web", "setTitle") => Some(format!("{local}(\"My Page | Tyrus Web\");")),
        ("tyrus:web", "batch") => Some(format!("{local}(() => {{ setCount(1); setFlag(true); }});")),
        ("tyrus:web", "Show") => Some(format!("<{local} when={{count > 0}} fallback={{<span>Empty</span>}}><span>Count: {{count}}</span></{local}>")),
        ("tyrus:web", "getStorageItem") => Some(format!("const theme = {local}(\"theme\");")),
        ("tyrus:web", "setStorageItem") => Some(format!("{local}(\"theme\", \"dark\");")),
        ("tyrus:web", "For") => Some(format!("<{local} each={{items}} fallback={{<span>Empty</span>}}>{{\n    (item) => <div>{{item}}</div>\n}}</{local}>")),
        ("tyrus:web", "Switch") => Some(format!("<{local} fallback={{<span>Default</span>}}><Match when={{count === 1}}><span>One</span></Match></{local}>")),
        ("tyrus:web", "Match") => Some(format!("<{local} when={{count === 1}}><span>One</span></{local}>")),
        ("tyrus:web", "fetchJson") => Some(format!("const data: Post[] = await {local}<Post[]>(\"https://api.example.com/posts\") onfail {{ return; }};")),
        ("tyrus:web", "postJson") => Some(format!("const res: Response = await {local}<Response>(\"https://api.example.com/posts\", newPost) onfail {{ return; }};")),
        ("tyrus:web", "Dynamic") => Some(format!("<{local} component={{activeComponent}} />")),
        ("tyrus:web", "createRoot") => Some(format!("const dispose = {local}((dispose) => {{\n    return dispose;\n}});")),
        _ => None,
    }
}
