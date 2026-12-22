/// Signatures written with the names a callback gives to its own parameters,
/// which a type does not keep. A test compares each with the compiler.
#[allow(clippy::too_many_lines)]
pub(super) fn named_callback_signature(module: &str, name: &str) -> Option<&'static str> {
    Some(match (module, name) {
        ("tyrus:web", "broadcastSubscribe") => {
            "(channel: string, handler: (message: string) => void) => () => void"
        }
        ("tyrus:web", "createA11yAnnouncer") => {
            "() => (message: string, politeness?: string) => void"
        }
        ("tyrus:web", "createAudioOscillator") => {
            "(freq: f64, waveType?: string) => (newFreq: f64) => void"
        }
        ("tyrus:web", "createBarcodeScanner") => {
            "(videoSelector: string, onDetected: (code: string) => void) => () => void"
        }
        ("tyrus:web", "createBroadcastChannel" | "createSharedWorker") => {
            "(channelOrScript: string, onMessage: (msg: string) => void) => (msg: string) => void"
        }
        ("tyrus:web", "createCanvasRecorder") => {
            "(canvasSelector: string, mimeType?: string) => (action: string) => Promise<Result<string, WebError>>"
        }
        ("tyrus:web", "createClipboardListener") => {
            "(onPaste: (text: string) => void) => () => void"
        }
        ("tyrus:web", "createContext") => "<T>(defaultValue: T) => [() => T, (value: T) => void]",
        ("tyrus:web", "createCookieStore") => {
            "(cookieName: string) => (action: string, value?: string, maxAgeSecs?: i32) => string"
        }
        ("tyrus:web", "createDebounceDispatcher" | "createThrottleDispatcher") => {
            "(ms: i32, onTrigger: (arg: string) => void) => (arg: string) => void"
        }
        ("tyrus:web", "createDomMutationWatcher") => {
            "(selector: string, onMutation: (mutatedCount: i32) => void) => () => void"
        }
        ("tyrus:web", "createDraggable") => {
            "(selector: string, onDrag: (x: f64, y: f64) => void) => () => void"
        }
        ("tyrus:web", "createEventSource") => {
            "(url: string, onMessage: (msg: string) => void) => () => void"
        }
        ("tyrus:web", "createFieldValidator") => {
            "(ruleName: string, param?: string) => (val: string) => string"
        }
        ("tyrus:web", "createFileDropReader") => {
            "(selector: string, onRead: (fileName: string, content: string) => void) => () => void"
        }
        ("tyrus:web", "createFileDropZone") => {
            "(selector: string, onFiles: (manifestJson: string) => void) => () => void"
        }
        ("tyrus:web", "createForm") => {
            "(initialValuesJson: string) => (action: string, payload?: string) => string"
        }
        ("tyrus:web", "createFps") => "(onFps: (fps: i32) => void) => () => void",
        ("tyrus:web", "createFpsMeter") => "(onFpsUpdate: (fps: i32) => void) => () => void",
        ("tyrus:web", "createIdleCallback") => {
            "(onIdle: (timeRemaining: f64) => void, timeoutMs?: i32) => () => void"
        }
        ("tyrus:web", "createIndexedDbClient") => {
            "(dbName: string, storeName: string) => (action: string, key?: string, value?: string) => Promise<Result<string, WebError>>"
        }
        ("tyrus:web", "createInteractionTelemetry") => {
            "(componentName: string, onSample: (metricJson: string) => void) => () => void"
        }
        ("tyrus:web", "createIntersectionObserver") => {
            "(targetSelector: string, callback: (isIntersecting: boolean) => void) => () => void"
        }
        ("tyrus:web", "createIntersectionObserverRatio") => {
            "(selector: string, onRatio: (ratio: f64) => void) => () => void"
        }
        ("tyrus:web", "createKeyframeAnimation") => {
            "(selector: string, keyframesJson: string, optionsJson?: string) => (cmd: string) => void"
        }
        ("tyrus:web", "createLocalStorageStore" | "createSessionStorageStore") => {
            "(key: string, initialValue: string) => (action: string, val?: string) => string"
        }
        ("tyrus:web", "createMachine") => "(configJson: string) => (event: string) => string",
        ("tyrus:web", "createMediaQueryList") => {
            "(query: string, onChange: (matches: boolean) => void) => () => void"
        }
        ("tyrus:web", "createNetworkBandwidthSampler") => {
            "(onSample: (mbps: f64) => void) => () => void"
        }
        ("tyrus:web", "createPeerConnection") => {
            "(configJson: string, onIceCandidate: (candidate: string) => void, onTrack: (track: string) => void) => (action: string, payload?: string) => Promise<Result<string, WebError>>"
        }
        ("tyrus:web", "createPinchZoom") => {
            "(selector: string, onScale: (scale: f64) => void) => () => void"
        }
        ("tyrus:web", "createPointerLock") => {
            "(selector: string, onMove: (dx: f64, dy: f64) => void) => () => void"
        }
        ("tyrus:web", "createResizeObserver") => {
            "(targetSelector: string, callback: (width: i32, height: i32) => void) => () => void"
        }
        ("tyrus:web", "createScrollProgress") => {
            "(onProgress: (percent: f64) => void, selector?: string) => () => void"
        }
        ("tyrus:web", "createScrollSpy") => {
            "(headingsSelector: string, onActive: (activeId: string) => void) => () => void"
        }
        ("tyrus:web", "createSignalHistory") => {
            "<T>(initial: T, capacity?: i32) => [T, (value: T) => void, () => void, () => void, () => boolean, () => boolean]"
        }
        ("tyrus:web", "createSortableList") => {
            "(containerSelector: string, onReorder: (fromIndex: i32, toIndex: i32) => void) => () => void"
        }
        ("tyrus:web", "createSpatialAudio") => {
            "(audioSelector: string, x: f64, y: f64, z: f64) => (newX: f64, newY: f64, newZ: f64) => void"
        }
        ("tyrus:web", "createSpeechRecognizer") => {
            "(lang: string, onResult: (text: string, isFinal: boolean) => void) => (cmd: string) => void"
        }
        ("tyrus:web", "createSpring") => {
            "(initial: f64, stiffness?: f64, damping?: f64) => [f64, (target: f64) => void]"
        }
        ("tyrus:web", "createStore") => "<T>(initial: T) => [T, (value: T) => void]",
        ("tyrus:web", "createSwipe") => {
            "(selector: string, threshold: f64, onSwipe: (direction: string) => void) => () => void"
        }
        ("tyrus:web", "createSyncedStore") => {
            "(key: string, initialJson: string, onSync: (data: string) => void) => (data: string) => void"
        }
        ("tyrus:web", "createTween") => {
            "(initial: f64, durationMs?: f64, easing?: string) => [f64, (target: f64) => void]"
        }
        ("tyrus:web", "createUrlSearchParams") => {
            "(queryString: string) => (action: string, key?: string, value?: string) => string"
        }
        ("tyrus:web", "createVirtualList") => {
            "(containerSelector: string, totalCount: i32, itemHeight: i32, onRangeChange: (start: i32, end: i32) => void) => () => void"
        }
        ("tyrus:web", "createWebSocket") => {
            "(url: string, onMessage: (msg: string) => void) => (data: string) => void"
        }
        ("tyrus:web", "createWebSocketClient") => {
            "(url: string, onOpen: () => void, onMessage: (msg: string) => void, onClose: () => void) => (msg: string) => void"
        }
        ("tyrus:web", "createWheelZoom") => {
            "(selector: string, onZoom: (factor: f64) => void) => () => void"
        }
        ("tyrus:web", "createWorker") => {
            "(scriptUrl: string, onMessage: (msg: string) => void) => (msg: string) => void"
        }
        ("tyrus:web", "createWorkerPool") => {
            "(workerScriptUrl: string, poolSize?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>"
        }
        ("tyrus:web", "createWorkerTaskQueue") => {
            "(workerUrl: string, concurrency?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>"
        }
        ("tyrus:web", "deviceMotion") => {
            "(callback: (accelX: f64, accelY: f64, accelZ: f64) => void) => () => void"
        }
        ("tyrus:web", "deviceOrientation") => {
            "(callback: (alpha: f64, beta: f64, gamma: f64) => void) => () => void"
        }
        ("tyrus:web", "observeElementSize") => {
            "(selector: string, onResize: (w: f64, h: f64) => void) => () => void"
        }
        ("tyrus:web", "observeElementVisibility") => {
            "(selector: string, onVisibility: (visible: boolean) => void) => () => void"
        }
        ("tyrus:web", "onOnlineChange") => "(callback: (online: boolean) => void) => () => void",
        ("tyrus:web", "onVisibilityChange") => {
            "(callback: (visible: boolean) => void) => () => void"
        }
        ("tyrus:web", "watch") => {
            "<T>(accessor: () => T, callback: (current: T, prev: T) => void) => () => void"
        }
        ("tyrus:web", "watchPosition") => "(callback: (pos: GeoPosition) => void) => i32",
        _ => return None,
    })
}

/// Signatures of the exports the compiler describes with a type of its own or
/// checks with rules a type cannot express.
#[allow(clippy::too_many_lines)]
pub(super) fn special_signature(module: &str, name: &str) -> Option<&'static str> {
    Some(match (module, name) {
        ("tyrus:http", "HttpRequest") => "interface HttpRequest",
        ("tyrus:http", "HttpResponse") => "interface HttpResponse",
        ("tyrus:utils", "figlet") => {
            "(text: string, font?: \"standard\" | \"small\" | \"big\" | \"slant\") => string"
        }
        ("tyrus:utils", "styleText") => "(format: string, text: string) => string",
        ("tyrus:web", "Dynamic") => "(props: DynamicProps, children?: unknown[]) => VNode",
        ("tyrus:web", "ErrorBoundary") => {
            "(props: ErrorBoundaryProps, children?: unknown[]) => VNode"
        }
        ("tyrus:web", "For") => "(props: ForProps, children?: unknown[]) => VNode",
        ("tyrus:web", "Link") => "(props: LinkProps, children?: unknown[]) => VNode",
        ("tyrus:web", "Match") => "(props: MatchProps, children?: unknown[]) => VNode",
        ("tyrus:web", "NavLink") => "(props: NavLinkProps, children?: unknown[]) => VNode",
        ("tyrus:web", "Portal") => "(props?: PortalProps, children?: unknown[]) => VNode",
        ("tyrus:web", "Route") => "(props: RouteProps) => VNode",
        ("tyrus:web", "Show") => "(props: ShowProps, children?: unknown[]) => VNode",
        ("tyrus:web", "Suspense") => "(props: SuspenseProps, children?: unknown[]) => VNode",
        ("tyrus:web", "Switch") => "(props?: SwitchProps, children?: unknown[]) => VNode",
        ("tyrus:web", "computed" | "createMemo") => "<T>(fn: () => T) => Signal<T>",
        ("tyrus:web", "createEffect") => "(fn: () => void | (() => void)) => void",
        ("tyrus:web", "createSignal" | "signal") => {
            "<T>(initial: T) => [Signal<T>, (value: T | ((current: T) => T)) => void]"
        }
        _ => return None,
    })
}
