/// The names of the parameters of a native function. Types come from the
/// compiler, so a function that is missing here only loses its names.
#[allow(clippy::too_many_lines)]
pub(super) fn written_parameter_names(module: &str, name: &str) -> Option<&'static [&'static str]> {
    Some(match (module, name) {
        ("tyrus:algorithm", "BitSet" | "FenwickTree" | "UnionFind") => &["size"],
        ("tyrus:algorithm", "BloomFilter") => &["bitCount", "hashCount"],
        (
            "tyrus:algorithm",
            "SegmentTree" | "SegmentTreeLazy" | "SparseTable" | "bubbleSort" | "bubbleSortInfo"
            | "bucketSort" | "bucketSortInfo" | "heapSort" | "heapSortInfo" | "insertionSort"
            | "insertionSortInfo" | "mergeSort" | "mergeSortInfo" | "quickSort" | "quickSortInfo"
            | "radixSort" | "radixSortInfo" | "selectionSort" | "selectionSortInfo" | "shakerSort"
            | "shakerSortInfo" | "shellSort" | "shellSortInfo" | "timSort" | "timSortInfo",
        ) => &["values"],
        ("tyrus:algorithm", "aStar") => &["graph", "start", "end", "heuristic"],
        ("tyrus:algorithm", "aStarInfo") => &["adj", "start", "end", "heuristic"],
        ("tyrus:algorithm", "ahoCorasick" | "ahoCorasickInfo") => &["text", "patterns"],
        ("tyrus:algorithm", "bellmanFord" | "bfs" | "dfs" | "prim" | "spfa") => &["graph", "start"],
        ("tyrus:algorithm", "bellmanFordInfo" | "bfsInfo" | "dfsInfo" | "spfaInfo") => {
            &["adj", "start"]
        }
        (
            "tyrus:algorithm",
            "biconnectedComponents"
            | "edmondsBlossom"
            | "findBridges"
            | "findCutVertices"
            | "fleuryEulerian"
            | "floydWarshall"
            | "hierholzerEulerian"
            | "johnson"
            | "kosarajuScc"
            | "kosarajuSccInfo"
            | "tarjanScc"
            | "tarjanSccInfo"
            | "topologicalSortDfs"
            | "topologicalSortDfsInfo"
            | "topologicalSortKahn"
            | "topologicalSortKahnInfo",
        ) => &["graph"],
        (
            "tyrus:algorithm",
            "biconnectedComponentsInfo"
            | "centroidDecomposition"
            | "edmondsBlossomInfo"
            | "findBridgesInfo"
            | "findCutVerticesInfo"
            | "fleuryEulerianInfo"
            | "hierholzerEulerianInfo"
            | "johnsonInfo",
        ) => &["adj"],
        (
            "tyrus:algorithm",
            "binarySearch"
            | "binarySearchInfo"
            | "exponentialSearch"
            | "exponentialSearchInfo"
            | "interpolationSearch"
            | "interpolationSearchInfo",
        ) => &["values", "target"],
        ("tyrus:algorithm", "boruvka" | "boruvkaInfo" | "kruskal" | "kruskalInfo") => {
            &["edges", "vertexCount"]
        }
        (
            "tyrus:algorithm",
            "boyerMoore" | "boyerMooreInfo" | "kmpSearch" | "kmpSearchInfo" | "rabinKarp"
            | "rabinKarpInfo",
        ) => &["text", "pattern"],
        ("tyrus:algorithm", "countingSort" | "countingSortInfo") => &["values", "maxValue"],
        ("tyrus:algorithm", "dijkstra") => &["graph", "start", "end"],
        ("tyrus:algorithm", "dijkstraInfo") => &["adj", "start", "end"],
        (
            "tyrus:algorithm",
            "dinic" | "dinicInfo" | "edmondsKarp" | "edmondsKarpInfo" | "minCut" | "minCutInfo"
            | "pushRelabel" | "pushRelabelInfo",
        ) => &["capacity", "source", "sink"],
        ("tyrus:algorithm", "floydWarshallInfo") => &["matrix"],
        ("tyrus:algorithm", "heavyLightDecomposition" | "lcaBinaryLifting") => &["adj", "root"],
        ("tyrus:algorithm", "hungarian") => &["cost"],
        ("tyrus:algorithm", "hungarianInfo") => &["costMatrix"],
        ("tyrus:algorithm", "iddfs") => &["graph", "start", "maxDepth"],
        ("tyrus:algorithm", "iddfsInfo") => &["adj", "start", "maxDepth"],
        ("tyrus:algorithm", "levenshtein" | "levenshteinInfo") => &["left", "right"],
        ("tyrus:algorithm", "minCostMaxFlow") => &["edges", "vertexCount", "source", "sink"],
        ("tyrus:algorithm", "minCostMaxFlowInfo") => &["edges", "vertices", "source", "sink"],
        ("tyrus:algorithm", "primInfo") => &["adjacency", "origin"],
        ("tyrus:algorithm", "quickselect") => &["values", "k"],
        ("tyrus:algorithm", "quickselectInfo") => &["values", "rank"],
        ("tyrus:algorithm", "steinerTree" | "steinerTreeInfo") => {
            &["edges", "vertexCount", "terminals"]
        }
        (
            "tyrus:algorithm",
            "suffixArray" | "suffixArrayInfo" | "suffixTreeUkkonen" | "zAlgorithm",
        ) => &["text"],
        ("tyrus:algorithm", "zAlgorithmInfo") => &["input"],
        ("tyrus:archive", "list") => &["archive", "options"],
        ("tyrus:archive", "pack") => &["source", "destination", "options"],
        ("tyrus:archive", "packStream") => &["source", "format", "options"],
        ("tyrus:archive", "unpack" | "unpackStream") => &["archive", "destination", "options"],
        (
            "tyrus:cli",
            "confirm" | "input" | "integer" | "multiselect" | "number" | "password" | "select",
        ) => &["options"],
        ("tyrus:compress", "compress") => &["data", "format", "options"],
        ("tyrus:compress", "compressionStream") => &["format", "options"],
        ("tyrus:compress", "decompress") => &["data", "options"],
        ("tyrus:compress", "decompressionStream") => &["options"],
        ("tyrus:crypto", "timingSafeEqual") => &["a", "b"],
        ("tyrus:fs", "appendFile" | "atomicWrite" | "writeFile" | "writeFileSync") => {
            &["path", "data"]
        }
        (
            "tyrus:fs",
            "canonicalize" | "diskUsage" | "exists" | "metadata" | "mime" | "mkdir" | "readFile"
            | "readFileStream" | "readFileSync" | "readlink" | "removeAll" | "stat" | "watch"
            | "writeFileStream",
        ) => &["path"],
        ("tyrus:fs", "chmod") => &["path", "mode"],
        ("tyrus:fs", "chown") => &["path", "uid", "gid"],
        ("tyrus:fs", "cp") => &["src", "dest", "options"],
        ("tyrus:fs", "diff") => &["path1", "path2"],
        ("tyrus:fs", "glob") => &["pattern"],
        ("tyrus:fs", "hardLink" | "symlink" | "symlinkDir") => &["original", "link"],
        ("tyrus:fs", "mv") => &["src", "dest"],
        ("tyrus:fs", "readdir" | "rm") => &["path", "options"],
        ("tyrus:fs", "search") => &["pattern", "options"],
        ("tyrus:http", "connectWebSocket") => &["url", "protocols"],
        ("tyrus:http", "fetch") => &["url", "options"],
        ("tyrus:icons/lucide", "Minus" | "Plus" | "ScreenShare") => &["props"],
        (
            "tyrus:math",
            "abs" | "acos" | "asin" | "atan" | "cbrt" | "ceil" | "clz32" | "cos" | "cosh" | "exp"
            | "floor" | "log" | "log10" | "log2" | "round" | "sign" | "sin" | "sinh" | "sqrt"
            | "tan" | "tanh" | "trunc",
        ) => &["x"],
        ("tyrus:math", "approxEqual") => &["a", "b", "tolerance"],
        ("tyrus:math", "atan2") => &["y", "x"],
        ("tyrus:math", "clamp") => &["value", "min", "max"],
        ("tyrus:math", "clampMax") => &["value", "max"],
        ("tyrus:math", "clampMin") => &["value", "min"],
        ("tyrus:math", "combination" | "permutation") => &["n", "k"],
        ("tyrus:math", "copysign" | "fmod" | "hypot" | "toPolar") => &["x", "y"],
        ("tyrus:math", "degToRad") => &["degrees"],
        ("tyrus:math", "factorial" | "fibonacci" | "isPrime" | "nextPrime" | "primeFactors") => {
            &["n"]
        }
        ("tyrus:math", "gcd" | "imul" | "lcm" | "max" | "min") => &["a", "b"],
        ("tyrus:math", "inverseLerp") => &["start", "end", "value"],
        ("tyrus:math", "lerp") => &["start", "end", "amount"],
        ("tyrus:math", "logBase") => &["x", "base"],
        ("tyrus:math", "mean" | "median" | "mode" | "stdDev" | "variance") => &["values"],
        ("tyrus:math", "percentile") => &["p", "values"],
        ("tyrus:math", "pow") => &["base", "exp"],
        ("tyrus:math", "powi") => &["x", "exp"],
        ("tyrus:math", "radToDeg") => &["radians"],
        ("tyrus:math", "randomRange") => &["min", "max"],
        ("tyrus:math", "remap") => &["value", "inMin", "inMax", "outMin", "outMax"],
        ("tyrus:math", "roundTo") => &["x", "decimals"],
        ("tyrus:math", "smoothstep") => &["edge0", "edge1", "x"],
        ("tyrus:math", "toCartesian") => &["r", "theta"],
        ("tyrus:memory", "drop" | "zeroize") => &["value"],
        ("tyrus:memory", "replace") => &["destination", "source"],
        ("tyrus:memory", "swap") => &["left", "right"],
        ("tyrus:net", "parseIpAddress" | "parseSocketAddress") => &["value"],
        ("tyrus:net", "ping" | "reverseLookup" | "tcpConnect" | "tcpListen" | "traceroute") => {
            &["address", "timeoutMs"]
        }
        ("tyrus:net", "resolve") => &["host", "timeoutMs"],
        ("tyrus:net", "udpBind") => &["address"],
        ("tyrus:os", "accessibleColorContrast") => &["fg", "bg"],
        ("tyrus:os", "appDataDir") => &["app"],
        ("tyrus:os", "clipboardWrite") => &["text"],
        ("tyrus:os", "cpuTemp") => &["unit"],
        ("tyrus:os", "hasCapability") => &["cap"],
        ("tyrus:os", "notify") => &["title", "body", "options"],
        ("tyrus:os", "openUrl") => &["url"],
        ("tyrus:os", "requestAttention") => &["critical"],
        ("tyrus:os", "revealInFolder" | "trash") => &["path"],
        ("tyrus:process", "exec") => &["command", "args"],
        ("tyrus:simd", "simdAdd" | "simdDiv" | "simdMul" | "simdSub") => &["left", "right"],
        ("tyrus:task", "Mutex" | "RwLock") => &["value"],
        ("tyrus:task", "Semaphore") => &["permits"],
        ("tyrus:task", "cancel") => &["promise", "reason", "graceMillis"],
        ("tyrus:task", "channel") => &["capacity"],
        ("tyrus:task", "joinAll" | "race") => &["handles"],
        ("tyrus:task", "sleep" | "sleepAsync") => &["ms"],
        ("tyrus:task", "spawn") => &["task"],
        ("tyrus:task", "timeout") => &["ms", "task"],
        (
            "tyrus:temporal",
            "durationFromFields"
            | "plainDateFromFields"
            | "plainDateTimeFromFields"
            | "plainMonthDayFromFields"
            | "plainTimeFromFields"
            | "plainYearMonthFromFields",
        ) => &["fields"],
        ("tyrus:temporal", "durationRound") => {
            &["duration", "unit", "increment", "mode", "relativeTo"]
        }
        ("tyrus:temporal", "durationTotal") => &["duration", "unit"],
        ("tyrus:temporal", "instantAddDuration" | "instantSubtractDuration") => {
            &["instant", "duration"]
        }
        (
            "tyrus:temporal",
            "instantFrom"
            | "plainDateFrom"
            | "plainDateTimeFrom"
            | "plainDateTimeToString"
            | "plainMonthDayFrom"
            | "plainMonthDayToString"
            | "plainTimeFrom"
            | "plainYearMonthFrom"
            | "plainYearMonthToString"
            | "zonedDateTimeFrom"
            | "zonedDateTimeToInstant"
            | "zonedDateTimeToString",
        ) => &["value"],
        ("tyrus:temporal", "instantFromEpochMilliseconds") => &["milliseconds"],
        ("tyrus:temporal", "instantToEpochMilliseconds" | "instantToString") => &["instant"],
        ("tyrus:temporal", "instantToZonedDateTime") => &["instant", "timeZone"],
        ("tyrus:temporal", "plainDateAddDays") => &["date", "days"],
        ("tyrus:temporal", "plainDateAddDuration" | "plainDateSubtractDuration") => {
            &["date", "duration"]
        }
        ("tyrus:temporal", "plainDateAddMonths") => &["date", "months"],
        ("tyrus:temporal", "plainDateAddYears") => &["date", "years"],
        ("tyrus:temporal", "plainDateDayOfWeek" | "plainDateDayOfYear" | "plainDateToString") => {
            &["date"]
        }
        (
            "tyrus:temporal",
            "plainDateDaysUntil"
            | "plainDateSince"
            | "plainDateTimeSince"
            | "plainDateTimeUntil"
            | "plainDateUntil"
            | "plainTimeNanosecondsUntil"
            | "plainTimeSecondsUntil"
            | "plainTimeSince"
            | "plainTimeUntil"
            | "zonedDateTimeUntil",
        ) => &["start", "end"],
        (
            "tyrus:temporal",
            "plainDateEquals" | "plainDateTimeEquals" | "plainTimeEquals" | "zonedDateTimeEquals",
        ) => &["left", "right"],
        (
            "tyrus:temporal",
            "plainDateSinceWithOptions"
            | "plainDateTimeSinceWithOptions"
            | "plainDateTimeUntilWithOptions"
            | "plainDateUntilWithOptions"
            | "plainTimeSinceWithOptions"
            | "plainTimeUntilWithOptions",
        ) => &[
            "start",
            "end",
            "largestUnit",
            "smallestUnit",
            "roundingIncrement",
            "roundingMode",
        ],
        (
            "tyrus:temporal",
            "plainDateTimeAddDuration"
            | "plainDateTimeSubtractDuration"
            | "zonedDateTimeAddDuration",
        ) => &["value", "duration"],
        ("tyrus:temporal", "plainDateTimeWith") => &["value", "replacement"],
        ("tyrus:temporal", "plainDateWith") => &["date", "fields"],
        ("tyrus:temporal", "plainMonthDayToPlainDate") => &["value", "year"],
        ("tyrus:temporal", "plainTimeAddDuration" | "plainTimeSubtractDuration") => {
            &["time", "duration"]
        }
        ("tyrus:temporal", "plainTimeAddNanoseconds") => &["time", "nanoseconds"],
        ("tyrus:temporal", "plainTimeAddSeconds") => &["time", "seconds"],
        ("tyrus:temporal", "plainTimeToString") => &["time"],
        ("tyrus:temporal", "plainYearMonthAdd") => &["value", "months"],
        ("tyrus:temporal", "timeZone") => &["name"],
        ("tyrus:temporal", "zonedDateTimeFormat") => &["value", "pattern"],
        ("tyrus:web", "Router" | "Routes" | "Task" | "VirtualFor") => &["props"],
        ("tyrus:web", "addClass" | "removeClass" | "setElementText" | "setElementValue") => {
            &["selector", "value"]
        }
        ("tyrus:web", "adjustBrightness") => &["hex", "percent"],
        ("tyrus:web", "animateElement" | "createKeyframeAnimation") => {
            &["selector", "keyframesJson", "optionsJson"]
        }
        ("tyrus:web", "announce") => &["message"],
        ("tyrus:web", "base64Decode") => &["encoded"],
        ("tyrus:web", "base64Encode") => &["raw"],
        (
            "tyrus:web",
            "batch"
            | "createRoot"
            | "effect"
            | "onCleanup"
            | "onMount"
            | "requestAnimationFrame"
            | "requestIdleCallback"
            | "startTransition"
            | "untrack",
        ) => &["fn"],
        ("tyrus:web", "beep") => &["freq", "durationMs"],
        (
            "tyrus:web",
            "blur"
            | "captureElementScreenshot"
            | "closeModalDialog"
            | "copyElementText"
            | "createClickRipple"
            | "createFocusTrap"
            | "focus"
            | "getElementRect"
            | "getElementText"
            | "getElementValue"
            | "getFormData"
            | "inViewport"
            | "isModalDialogOpen"
            | "measureElement"
            | "queryElement"
            | "removeElement"
            | "requestPointerLock"
            | "resetForm"
            | "secureErase"
            | "serializeForm"
            | "showModalDialog"
            | "trapFocusWithin",
        ) => &["selector"],
        ("tyrus:web", "broadcastPost") => &["channel", "message"],
        ("tyrus:web", "broadcastSubscribe") => &["channel", "handler"],
        ("tyrus:web", "buildUrl") => &["base", "paramsJson"],
        ("tyrus:web", "cacheDelete" | "cacheMatch") => &["cacheName", "url"],
        ("tyrus:web", "cachePut") => &["cacheName", "url", "content"],
        ("tyrus:web", "calculateGeoDistance") => &["lat1", "lon1", "lat2", "lon2"],
        ("tyrus:web", "calculateVirtualWindow") => &[
            "totalItems",
            "itemHeight",
            "viewportHeight",
            "scrollTop",
            "overscan",
        ],
        (
            "tyrus:web",
            "cancelAnimationFrame"
            | "cancelIdleCallback"
            | "clearInterval"
            | "clearTimeout"
            | "clearWatch",
        ) => &["id"],
        ("tyrus:web", "canvasToDataUrl") => &["selector", "mimeType"],
        (
            "tyrus:web",
            "clearPerformanceMarks"
            | "clearPerformanceMeasures"
            | "getCookie"
            | "getCssVariable"
            | "getSearchParam"
            | "queryPermission"
            | "removeCookie",
        ) => &["name"],
        ("tyrus:web", "clipboardWriteBlob") => &["blobData", "mimeType"],
        (
            "tyrus:web",
            "clipboardWriteText" | "copyToClipboard" | "escapeHtmlToSafeHtml" | "speak",
        ) => &["text"],
        ("tyrus:web", "compressString" | "decompressString") => &["data", "format"],
        ("tyrus:web", "computeMetrics") => &["numbersJson"],
        ("tyrus:web", "createAdaptiveRate") => &["baseIntervalMs", "onTick"],
        ("tyrus:web", "createAudioInputMeter") => &["stream", "onLevel", "onError"],
        ("tyrus:web", "createAudioOscillator") => &["freq", "waveType"],
        ("tyrus:web", "createAudioVisualizer") => &["audioSelector", "canvasSelector", "mode"],
        ("tyrus:web", "createBarcodeScanner") => &["videoSelector", "onDetected"],
        ("tyrus:web", "createBeforeUnloadPrompt") => &["message", "isDirty"],
        ("tyrus:web", "createBlobUrl") => &["content", "mimeType"],
        ("tyrus:web", "createBroadcastChannel" | "createSharedWorker") => {
            &["channelOrScript", "onMessage"]
        }
        ("tyrus:web", "createCanvasRecorder") => &["canvasSelector", "mimeType"],
        ("tyrus:web", "createClickAwayListener") => &["targetSelector", "onClickAway"],
        ("tyrus:web", "createClipboardListener") => &["onPaste"],
        ("tyrus:web", "createContext") => &["defaultValue"],
        ("tyrus:web", "createCookieStore") => &["cookieName"],
        ("tyrus:web", "createCssClassToggle") => &["selector", "className", "when"],
        ("tyrus:web", "createDebounceDispatcher" | "createThrottleDispatcher") => {
            &["ms", "onTrigger"]
        }
        ("tyrus:web", "createDomMutationWatcher") => &["selector", "onMutation"],
        ("tyrus:web", "createDraggable") => &["selector", "onDrag"],
        ("tyrus:web", "createDynamicFavicon") => &["emojiOrUrl"],
        ("tyrus:web", "createEventSource" | "createWebSocket") => &["url", "onMessage"],
        ("tyrus:web", "createFieldValidator") => &["ruleName", "param"],
        ("tyrus:web", "createFileDropReader") => &["selector", "onRead"],
        ("tyrus:web", "createFileDropZone") => &["selector", "onFiles"],
        ("tyrus:web", "createFloating") => &["refSelector", "floatSelector", "placement"],
        ("tyrus:web", "createFocusTrapContainer") => &["containerSelector"],
        ("tyrus:web", "createFontLoader") => &["fontFamily", "fontUrl"],
        ("tyrus:web", "createForm") => &["initialValuesJson"],
        ("tyrus:web", "createFps") => &["onFps"],
        ("tyrus:web", "createFpsMeter") => &["onFpsUpdate"],
        ("tyrus:web", "createGamepad") => &["gamepadIndex"],
        ("tyrus:web", "createHighlightSearch") => &["selector", "term", "highlightClass"],
        ("tyrus:web", "createHistoryState" | "idbSet" | "setSessionItem" | "setStorageItem") => {
            &["key", "value"]
        }
        ("tyrus:web", "createHotkeys") => &["combo", "handler"],
        ("tyrus:web", "createHoverCard") => &["targetSelector", "cardSelector", "delayMs"],
        ("tyrus:web", "createIdleCallback") => &["onIdle", "timeoutMs"],
        ("tyrus:web", "createIdleTimer") => &["timeoutMs", "onIdle", "onActive"],
        ("tyrus:web", "createIndexedDbClient") => &["dbName", "storeName"],
        ("tyrus:web", "createInfiniteScroll") => &["selector", "onLoadMore", "distance"],
        ("tyrus:web", "createInteractionTelemetry") => &["componentName", "onSample"],
        ("tyrus:web", "createIntersectionObserver" | "createResizeObserver") => {
            &["targetSelector", "callback"]
        }
        ("tyrus:web", "createIntersectionObserverRatio") => &["selector", "onRatio"],
        ("tyrus:web", "createLazyImage" | "createSkeleton") => &["selector", "option"],
        ("tyrus:web", "createLocalStorageStore" | "createSessionStorageStore") => {
            &["key", "initialValue"]
        }
        ("tyrus:web", "createLongPress" | "createLongPressListener") => {
            &["selector", "delayMs", "onLongPress"]
        }
        ("tyrus:web", "createMachine") => &["configJson"],
        ("tyrus:web", "createMediaQueryList") => &["query", "onChange"],
        ("tyrus:web", "createMutationObserver") => &["selector", "callback"],
        ("tyrus:web", "createNetworkBandwidthSampler") => &["onSample"],
        ("tyrus:web", "createPageLeave") => &["onLeave"],
        ("tyrus:web", "createPageVisibilityTracker") => &["onVisible", "onHidden"],
        ("tyrus:web", "createPanZoom") => &["containerSelector", "optionsJson"],
        ("tyrus:web", "createPeerConnection") => &["configJson", "onIceCandidate", "onTrack"],
        ("tyrus:web", "createPinchZoom") => &["selector", "onScale"],
        ("tyrus:web", "createPointerLock") => &["selector", "onMove"],
        ("tyrus:web", "createPrevious") => &["accessor"],
        ("tyrus:web", "createRipple") => &["selector", "color"],
        ("tyrus:web", "createScreenOrientationLock" | "lockScreenOrientation") => &["orientation"],
        ("tyrus:web", "createScrollProgress") => &["onProgress", "selector"],
        ("tyrus:web", "createScrollSpy") => &["headingsSelector", "onActive"],
        ("tyrus:web", "createScrollToOffset") => &["selector", "top", "left", "smooth"],
        ("tyrus:web", "createSignalHistory") => &["initial", "capacity"],
        ("tyrus:web", "createSmoothScrollBottom" | "createSmoothScrollTop") => &["smooth"],
        ("tyrus:web", "createSortableList") => &["containerSelector", "onReorder"],
        ("tyrus:web", "createSound") => &["freq", "durationMs", "waveType"],
        ("tyrus:web", "createSpatialAudio") => &["audioSelector", "x", "y", "z"],
        ("tyrus:web", "createSpeechRecognizer") => &["lang", "onResult"],
        ("tyrus:web", "createSpring") => &["initial", "stiffness", "damping"],
        ("tyrus:web", "createStore") => &["initial"],
        ("tyrus:web", "createSwipe") => &["selector", "threshold", "onSwipe"],
        ("tyrus:web", "createSyncedStore") => &["key", "initialJson", "onSync"],
        ("tyrus:web", "createSystemNotification" | "createWebShareTarget") => {
            &["title", "textOrBody", "iconOrUrl"]
        }
        ("tyrus:web", "createTask") => &["operation", "key"],
        ("tyrus:web", "createTilt") => &["selector", "maxAngle"],
        ("tyrus:web", "createTween") => &["initial", "durationMs", "easing"],
        ("tyrus:web", "createUrlSearchParams") => &["queryString"],
        ("tyrus:web", "createVirtualList") => &[
            "containerSelector",
            "totalCount",
            "itemHeight",
            "onRangeChange",
        ],
        ("tyrus:web", "createVirtualScrollWindow") => {
            &["totalCount", "itemHeight", "viewportHeight", "scrollTop"]
        }
        ("tyrus:web", "createWebSocketClient") => &["url", "onOpen", "onMessage", "onClose"],
        ("tyrus:web", "createWheelZoom") => &["selector", "onZoom"],
        ("tyrus:web", "createWorker") => &["scriptUrl", "onMessage"],
        ("tyrus:web", "createWorkerPool") => &["workerScriptUrl", "poolSize"],
        ("tyrus:web", "createWorkerTaskQueue") => &["workerUrl", "concurrency"],
        ("tyrus:web", "cropImage") => &["dataUrl", "x", "y", "w", "h"],
        ("tyrus:web", "cryptoDigest") => &["algorithm", "data"],
        ("tyrus:web", "cryptoHmacSha256") => &["key", "message"],
        ("tyrus:web", "cryptoRandomBytes") => &["length"],
        ("tyrus:web", "decodeUri" | "encodeUri") => &["str"],
        (
            "tyrus:web",
            "decodeUriComponent"
            | "encodeUriComponent"
            | "escapeHtml"
            | "getElementScroll"
            | "hexToRgb"
            | "isDarkColor"
            | "slugify"
            | "stripHtml"
            | "supportsCssSelector"
            | "unescapeHtml"
            | "vibrateDevicePattern",
        ) => &["val"],
        ("tyrus:web", "deleteJson" | "fetchJson" | "fetchText") => &["url", "signal"],
        (
            "tyrus:web",
            "deviceMotion" | "deviceOrientation" | "onOnlineChange" | "onVisibilityChange"
            | "watchPosition",
        ) => &["callback"],
        ("tyrus:web", "downloadBlob") => &["content", "filename", "mimeType"],
        ("tyrus:web", "downloadFile") => &["filename", "content", "mimeType"],
        ("tyrus:web", "extractDominantColor") => &["imageUrl"],
        ("tyrus:web", "formatDate" | "formatDateTime") => &["epochMs", "locale", "dateStyle"],
        ("tyrus:web", "formatNumber") => &["value", "locale", "currency"],
        ("tyrus:web", "formatRelativeTime") => &["value", "unit", "locale"],
        ("tyrus:web", "getAudioFrequencyData") => &["fftSize"],
        ("tyrus:web", "getAudioInputVolume") => &["streamSelector"],
        ("tyrus:web", "getElementAttribute" | "hasElementAttribute" | "removeElementAttribute") => {
            &["selector", "name"]
        }
        ("tyrus:web", "getElementStyle") => &["selector", "property"],
        (
            "tyrus:web",
            "getSessionItem" | "getStorageItem" | "idbDelete" | "idbGet" | "removeSessionItem"
            | "removeStorageItem",
        ) => &["key"],
        ("tyrus:web", "getUserMedia") => &["video", "audio"],
        ("tyrus:web", "hasClass" | "toggleClass") => &["selector", "className"],
        ("tyrus:web", "historyGo") => &["delta"],
        ("tyrus:web", "insertHtml" | "setElementStyle") => {
            &["selector", "keyOrPosition", "valueOrHtml"]
        }
        ("tyrus:web", "isFontAvailable") => &["fontFamily"],
        ("tyrus:web", "keepScreenAwake") => &["enable"],
        ("tyrus:web", "loadWasm") => &["url", "imports"],
        ("tyrus:web", "matchRoute") => &["pattern", "path"],
        ("tyrus:web", "measureText") => &["text", "font"],
        ("tyrus:web", "mount") => &["selector", "root"],
        ("tyrus:web", "navigate") => &["path"],
        ("tyrus:web", "observeElementSize") => &["selector", "onResize"],
        ("tyrus:web", "observeElementVisibility") => &["selector", "onVisibility"],
        ("tyrus:web", "onClickOutside") => &["selector", "handler"],
        ("tyrus:web", "onHover") => &["selector", "onEnter", "onLeave"],
        ("tyrus:web", "onShortcut") => &["keyCombo", "handler"],
        ("tyrus:web", "patchJson" | "postJson" | "putJson") => &["url", "body", "signal"],
        ("tyrus:web", "performanceMark") => &["markName"],
        ("tyrus:web", "performanceMeasure") => &["measureName", "startMark", "endMark"],
        ("tyrus:web", "playAudio" | "revokeBlobUrl" | "setDocumentFavicon") => &["url"],
        ("tyrus:web", "playTone") => &["freq", "durationMs", "typeName"],
        ("tyrus:web", "prefetchOnHover") => &["selector", "url", "delayMs"],
        ("tyrus:web", "readFileAsDataUrl" | "readFileAsText") => &["file"],
        ("tyrus:web", "registerServiceWorker") => &["scriptUrl"],
        ("tyrus:web", "renderToString") => &["vnode"],
        ("tyrus:web", "resizeImage") => &["dataUrl", "maxW", "maxH", "quality"],
        ("tyrus:web", "resource") => &["fetcher", "initial"],
        ("tyrus:web", "restoreSignalSnapshot") => &["snapshotJson"],
        ("tyrus:web", "rgbToHex") => &["r", "g", "b"],
        ("tyrus:web", "runWorkerTask") => &["workerScriptUrl", "payloadJson"],
        ("tyrus:web", "sanitizeHtml" | "unsafeRawHtml") => &["html"],
        ("tyrus:web", "scrollBy" | "scrollTo") => &["x", "y"],
        ("tyrus:web", "scrollIntoView") => &["selector", "smooth"],
        ("tyrus:web", "scrollIntoViewSmooth") => &["selector", "block"],
        ("tyrus:web", "scrollToElement") => &["selector", "behavior"],
        ("tyrus:web", "sendBeaconData") => &["url", "payload"],
        ("tyrus:web", "setAppBadge") => &["count"],
        ("tyrus:web", "setCookie" | "setCssVariable" | "setSearchParam") => &["name", "value"],
        ("tyrus:web", "setDocumentCssVariable") => &["name", "value", "selector"],
        ("tyrus:web", "setElementAttribute") => &["selector", "name", "value"],
        ("tyrus:web", "setElementScroll") => &["selector", "x", "y", "behavior"],
        ("tyrus:web", "setElementStyles") => &["selector", "stylesJson"],
        ("tyrus:web", "setHash") => &["hash"],
        ("tyrus:web", "setInterval" | "setTimeout") => &["fn", "ms"],
        ("tyrus:web", "setMeta") => &["name", "content"],
        ("tyrus:web", "setSignalValue") => &["setter", "value"],
        ("tyrus:web", "setTitle") => &["title"],
        ("tyrus:web", "share") => &["title", "text", "url"],
        ("tyrus:web", "showNotification") => &["title", "body"],
        ("tyrus:web", "sleep") => &["ms"],
        ("tyrus:web", "speakText") => &["text", "lang", "pitch", "rate"],
        ("tyrus:web", "stopAudioInputMeter") => &["stream"],
        ("tyrus:web", "supportsCss") => &["property", "value"],
        ("tyrus:web", "takePhoto") => &["videoSelector"],
        ("tyrus:web", "truncate") => &["text", "maxLength", "suffix"],
        ("tyrus:web", "vibrate") => &["durationMs"],
        ("tyrus:web", "watch") => &["accessor", "callback"],
        _ => return None,
    })
}
