pub(crate) fn native_parameter_names(module: &str, name: &str) -> Option<Vec<String>> {
    let parameters = match (module, name) {
        ("tyrus:simd", "simdAdd" | "simdSub" | "simdMul" | "simdDiv") => &["left", "right"][..],
        ("tyrus:fs", "readFileSync") => &["path", "encoding"][..],
        ("tyrus:fs", "writeFileSync") => &["path", "data", "encoding"][..],
        ("tyrus:http", "createRouter") => &[][..],
        ("tyrus:http", "HttpStatus") => &[][..],
        ("tyrus:http", "HttpReply") => &[][..],
        ("tyrus:http", "HttpRouter") => &[][..],
        (
            "tyrus:http",
            "HttpRequest"
            | "HttpResponse"
            | "CorsOptions"
            | "CsrfOptions"
            | "HttpAccessLog"
            | "CookieOptions"
            | "HttpCookie"
            | "HttpCacheOptions"
            | "HttpReplyOptions"
            | "ServerOptions"
            | "RateLimit"
            | "TlsOptions"
            | "TextBody"
            | "BytesBody"
            | "StreamBody"
            | "MultipartBody"
            | "MultipartPart"
            | "HttpError"
            | "HttpServer"
            | "WebSocket"
            | "WebSocketMessage"
            | "HttpClientResponse"
            | "HttpClientStreamResponse"
            | "FetchOptions"
            | "FetchPolicyOptions"
            | "HttpHeader",
        ) => &[][..],
        ("tyrus:http", "fetch") => &["url", "options"][..],
        ("tyrus:http", "connectWebSocket") => &["url", "protocols"][..],
        (
            "tyrus:stream",
            "ReadableStream" | "WritableStream" | "DuplexStream" | "TransformStream",
        ) => &[][..],
        ("tyrus:stream", "StreamError") => &[][..],
        ("tyrus:process", "exec") => &["command", "args"][..],
        ("tyrus:process", "ChildProcess" | "ProcessError") => &[][..],
        ("tyrus:net", "udpBind") => &["address"][..],
        ("tyrus:net", "ping" | "traceroute") => &["address", "timeoutMs"][..],
        ("tyrus:net", "supportsIcmp") => &[][..],
        ("tyrus:net", "tcpListen" | "tcpConnect") => &["address", "timeoutMs"][..],
        ("tyrus:net", "resolve") => &["host", "timeoutMs"][..],
        ("tyrus:archive", "pack") => &["source", "destination", "options"][..],
        ("tyrus:archive", "list") => &["archive", "options"][..],
        ("tyrus:archive", "unpack") => &["archive", "destination", "options"][..],
        ("tyrus:archive", "packStream") => &["source", "format", "options"][..],
        ("tyrus:archive", "unpackStream") => &["archive", "destination", "options"][..],
        (
            "tyrus:archive",
            "ArchiveEntryKind" | "ArchiveFormat" | "ArchiveEntry" | "ArchiveSummary"
            | "ArchiveError" | "PackOptions" | "UnpackOptions",
        ) => &[][..],
        ("tyrus:compress", "compress") => &["data", "format", "options"][..],
        ("tyrus:compress", "decompress") => &["data", "options"][..],
        ("tyrus:compress", "compressionStream") => &["format", "options"][..],
        ("tyrus:compress", "decompressionStream") => &["options"][..],
        (
            "tyrus:compress",
            "CompressFormat" | "CompressError" | "CompressOptions" | "DecompressOptions",
        ) => &[][..],
        ("tyrus:net", "reverseLookup") => &["address", "timeoutMs"][..],
        ("tyrus:net", "parseIpAddress" | "parseSocketAddress") => &["value"][..],
        (
            "tyrus:net",
            "UdpSocket" | "UdpPacket" | "TcpListener" | "TcpStream" | "NetError" | "IpAddress"
            | "SocketAddress",
        ) => &[][..],
        ("tyrus:utils", "styleText") => &[][..],
        ("tyrus:utils", "figlet") => &["text", "font"][..],
        (
            "tyrus:cli",
            "input" | "password" | "confirm" | "select" | "multiselect" | "number" | "integer",
        ) => &["options"][..],
        ("tyrus:cli", "isTTY") => &[][..],
        ("tyrus:task", "cancel") => &["promise", "reason"][..],
        ("tyrus:task", "sleep") => &["ms"][..],
        ("tyrus:task", "sleepAsync") => &["ms"][..],
        ("tyrus:task", "spawn") => &["task"][..],
        ("tyrus:task", "JoinHandle" | "Sender" | "Receiver") => &[][..],
        ("tyrus:os", "EOL") => &[][..],
        ("tyrus:os", "platform") => &[][..],
        ("tyrus:os", "OsPlatform") => &[][..],
        ("tyrus:os", "arch") => &[][..],
        ("tyrus:os", "OsArch") => &[][..],
        ("tyrus:os", "hostname") => &[][..],
        ("tyrus:os", "release") => &[][..],
        ("tyrus:os", "systemName") => &[][..],
        ("tyrus:os", "locale") => &[][..],
        ("tyrus:os", "language") => &[][..],
        ("tyrus:os", "userInfo") => &[][..],
        ("tyrus:os", "userName") => &[][..],
        ("tyrus:os", "homeDir") => &[][..],
        ("tyrus:os", "cacheDir") => &[][..],
        ("tyrus:os", "configDir") => &[][..],
        ("tyrus:os", "dataDir") => &[][..],
        ("tyrus:os", "tempDir") => &[][..],
        ("tyrus:os", "whoami") => &[][..],
        ("tyrus:os", "desktopDir") => &[][..],
        ("tyrus:os", "documentsDir") => &[][..],
        ("tyrus:os", "appDataDir") => &["app"][..],
        ("tyrus:os", "cpus") => &[][..],
        ("tyrus:os", "networkInterfaces") => &[][..],
        ("tyrus:os", "totalMem") => &[][..],
        ("tyrus:os", "freeMem") => &[][..],
        ("tyrus:os", "uptime") => &[][..],
        ("tyrus:os", "loadAvg") => &[][..],
        ("tyrus:os", "battery") => &[][..],
        ("tyrus:os", "cpuTemp") => &["unit"][..],
        ("tyrus:os", "NotifyUrgency") => &[][..],
        ("tyrus:os", "notify") => &["title", "body", "options"][..],
        ("tyrus:os", "requestAttention") => &["critical"][..],
        ("tyrus:os", "revealInFolder") => &["path"][..],
        ("tyrus:os", "openUrl") => &["url"][..],
        ("tyrus:os", "trash") => &["path"][..],
        ("tyrus:os", "clipboardWrite") => &["text"][..],
        ("tyrus:os", "clipboardRead") => &[][..],
        ("tyrus:os", "isDarkMode") => &[][..],
        ("tyrus:os", "terminalSize") => &[][..],
        ("tyrus:os", "isScreenLocked") => &[][..],
        ("tyrus:os", "isSessionLocked") => &[][..],
        ("tyrus:os", "preventSleep") => &[][..],
        ("tyrus:os", "allowSleep") => &[][..],
        ("tyrus:os", "FontInfo") => &[][..],
        ("tyrus:os", "systemFonts") => &[][..],
        ("tyrus:os", "Color") => &[][..],
        ("tyrus:os", "accessibleColorContrast") => &["fg", "bg"][..],
        ("tyrus:os", "SystemCapability") => &[][..],
        ("tyrus:os", "hasCapability") => &["cap"][..],
        ("tyrus:crypto", "timingSafeEqual") => &["a", "b"][..],
        ("tyrus:crypto", "digest" | "hmac" | "cipher" | "rand" | "argon2" | "jwt") => &[][..],
        (
            "tyrus:encoding",
            "utf8" | "utf16" | "hex" | "base64" | "base64Url" | "base32" | "radix"
            | "EncodingError",
        ) => &[][..],
        (
            "tyrus:math",
            "PI" | "E" | "LN2" | "LN10" | "LOG2E" | "LOG10E" | "SQRT2" | "EPSILON" | "TAU" | "PHI",
        ) => &[][..],
        (
            "tyrus:math",
            "abs" | "sign" | "sqrt" | "cbrt" | "floor" | "ceil" | "trunc" | "round" | "sin" | "cos"
            | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "exp" | "log" | "log10"
            | "log2" | "clz32" | "degToRad" | "radToDeg",
        ) => &["x"][..],
        (
            "tyrus:math",
            "atan2" | "pow" | "max" | "min" | "imul" | "gcd" | "lcm" | "randomRange",
        ) => &["a", "b"][..],
        ("tyrus:math", "approxEqual" | "clamp" | "lerp" | "inverseLerp" | "smoothstep") => {
            &["a", "b", "c"][..]
        }
        ("tyrus:math", "clampMin" | "clampMax") => &["value", "limit"][..],
        ("tyrus:math", "remap") => &["value", "inMin", "inMax", "outMin", "outMax"][..],
        ("tyrus:math", "roundTo") => &["x", "decimals"][..],
        ("tyrus:math", "mean" | "median" | "mode" | "variance" | "stdDev") => &["values"][..],
        ("tyrus:math", "percentile") => &["p", "values"][..],
        ("tyrus:math", "factorial") => &["n"][..],
        ("tyrus:math", "permutation" | "combination") => &["n", "k"][..],
        ("tyrus:math", "isPrime" | "nextPrime" | "primeFactors" | "fibonacci") => &["n"][..],
        ("tyrus:math", "hypot" | "copysign" | "fmod") => &["x", "y"][..],
        ("tyrus:math", "logBase") => &["x", "base"][..],
        ("tyrus:math", "powi") => &["x", "exp"][..],
        ("tyrus:math", "toPolar") => &["x", "y"][..],
        ("tyrus:math", "toCartesian") => &["r", "theta"][..],
        ("tyrus:algorithm", "suffixArray") => &["text"][..],
        ("tyrus:algorithm", "suffixArrayInfo") => &["text"][..],
        ("tyrus:algorithm", "SuffixArrayInfo") => &[][..],
        ("tyrus:algorithm", "suffixTreeUkkonen") => &["text"][..],
        ("tyrus:algorithm", "SuffixTree") => &[][..],
        ("tyrus:algorithm", "lcaBinaryLifting") => &["adj", "root"][..],
        ("tyrus:algorithm", "Lca") => &[][..],
        ("tyrus:algorithm", "heavyLightDecomposition") => &["adj", "root"][..],
        ("tyrus:algorithm", "Hld") => &[][..],
        ("tyrus:algorithm", "centroidDecomposition") => &["adj"][..],
        ("tyrus:algorithm", "Centroid") => &[][..],
        ("tyrus:algorithm", "bubbleSortInfo") => &["values"][..],
        (
            "tyrus:algorithm",
            "binarySearchInfo" | "interpolationSearchInfo" | "exponentialSearchInfo",
        ) => &["values", "target"][..],
        ("tyrus:algorithm", "quickselectInfo") => &["values", "rank"][..],
        ("tyrus:algorithm", "bfsInfo" | "dfsInfo") => &["adj", "start"][..],
        ("tyrus:algorithm", "iddfsInfo") => &["adj", "start", "maxDepth"][..],
        ("tyrus:algorithm", "dijkstraInfo") => &["adj", "start", "end"][..],
        ("tyrus:algorithm", "aStarInfo") => &["adj", "start", "end", "heuristic"][..],
        ("tyrus:algorithm", "bellmanFordInfo" | "spfaInfo") => &["adj", "start"][..],
        ("tyrus:algorithm", "johnsonInfo") => &["adj"][..],
        ("tyrus:algorithm", "floydWarshallInfo") => &["matrix"][..],
        ("tyrus:algorithm", "kruskalInfo" | "boruvkaInfo") => &["edges", "vertexCount"][..],
        ("tyrus:algorithm", "primInfo") => &["adjacency", "origin"][..],
        ("tyrus:algorithm", "steinerTreeInfo") => &["edges", "vertexCount", "terminals"][..],
        ("tyrus:algorithm", "edmondsKarpInfo" | "dinicInfo" | "pushRelabelInfo" | "minCutInfo") => {
            &["capacity", "source", "sink"][..]
        }
        ("tyrus:algorithm", "minCostMaxFlowInfo") => &["edges", "vertices", "source", "sink"][..],
        ("tyrus:algorithm", "fleuryEulerianInfo" | "hierholzerEulerianInfo") => &["adj"][..],
        (
            "tyrus:algorithm",
            "findBridgesInfo" | "findCutVerticesInfo" | "biconnectedComponentsInfo",
        ) => &["adj"][..],
        ("tyrus:algorithm", "edmondsBlossomInfo") => &["adj"][..],
        ("tyrus:algorithm", "hungarianInfo") => &["costMatrix"][..],
        ("tyrus:algorithm", "kmpSearchInfo" | "rabinKarpInfo" | "boyerMooreInfo") => {
            &["text", "pattern"][..]
        }
        ("tyrus:algorithm", "zAlgorithmInfo") => &["input"][..],
        ("tyrus:algorithm", "ahoCorasickInfo") => &["text", "patterns"][..],
        ("tyrus:algorithm", "levenshteinInfo") => &["left", "right"][..],
        (
            "tyrus:algorithm",
            "ShortestPathInfo" | "DijkstraInfo" | "AStarInfo" | "BellmanFordInfo" | "SpfaInfo"
            | "JohnsonInfo" | "FloydWarshallInfo" | "SpanningTreeInfo" | "KruskalInfo" | "PrimInfo"
            | "BoruvkaInfo" | "SteinerTreeInfo",
        ) => &[][..],
        (
            "tyrus:algorithm",
            "SortInfo"
            | "BubbleSortInfo"
            | "SearchInfo"
            | "InterpolationSearchInfo"
            | "ExponentialSearchInfo"
            | "SelectionInfo"
            | "TraversalInfo"
            | "IddfsInfo"
            | "EulerianInfo"
            | "FleuryEulerianInfo"
            | "HierholzerEulerianInfo"
            | "StringSearchInfo"
            | "KmpSearchInfo"
            | "ZAlgorithmInfo"
            | "RabinKarpInfo"
            | "BoyerMooreInfo"
            | "AhoCorasickInfo"
            | "EditDistanceInfo",
        ) => &[][..],
        ("tyrus:web", "signal") => &["initial"][..],
        (
            "tyrus:web",
            "computed" | "effect" | "onMount" | "onCleanup" | "batch" | "untrack"
            | "startTransition",
        ) => &["fn"][..],
        ("tyrus:web", "mount") => &["selector", "root"][..],
        ("tyrus:web", "rawHtml") => &["html"][..],
        ("tyrus:web", "navigate") => &["path"][..],
        ("tyrus:web", "loadWasm") => &["name", "imports"][..],
        (
            "tyrus:web",
            "Route" | "Link" | "NavLink" | "Show" | "For" | "Switch" | "Match" | "ErrorBoundary"
            | "Suspense" | "Portal" | "Dynamic",
        ) => &["props"][..],
        ("tyrus:web", "createRoot") => &["fn"][..],
        ("tyrus:web", "setCssVariable" | "supportsCss") => &["name", "value"][..],
        ("tyrus:web", "getCssVariable") => &["name"][..],
        ("tyrus:web", "speak" | "copyToClipboard") => &["text"][..],
        ("tyrus:web", "announce") => &["message"][..],
        ("tyrus:web", "broadcastPost") => &["channel", "message"][..],
        ("tyrus:web", "broadcastSubscribe") => &["channel", "handler"][..],
        ("tyrus:web", "registerServiceWorker") => &["scriptUrl"][..],
        ("tyrus:web", "getElementRect") => &["selector"][..],
        ("tyrus:web", "animateElement") => &["selector", "keyframesJson", "optionsJson"][..],
        ("tyrus:web", "lockScreenOrientation") => &["orientation"][..],
        ("tyrus:web", "setInterval" | "setTimeout") => &["fn", "ms"][..],
        ("tyrus:web", "clearInterval" | "clearTimeout") => &["id"][..],
        ("tyrus:web", "setTitle") => &["title"][..],
        ("tyrus:web", "getStorageItem" | "removeStorageItem") => &["key"][..],
        ("tyrus:web", "setStorageItem") => &["key", "value"][..],
        ("tyrus:web", "fetchJson") => &["url", "signal"][..],
        ("tyrus:web", "postJson") => &["url", "body", "signal"][..],
        ("tyrus:web", _) => &[][..],
        _ => return None,
    };
    Some(
        parameters
            .iter()
            .map(|parameter| (*parameter).to_string())
            .collect(),
    )
}
