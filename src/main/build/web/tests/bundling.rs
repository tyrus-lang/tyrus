use super::*;

#[test]
fn non_instrumented_emitters_skip_source_mapping_work() {
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        HashMap::new(),
        std::path::Path::new("/source-map-test-does-not-exist"),
    );
    emitter.current_source_path = Some("src/main.tyr".to_string());
    emitter.record_source_mapping(Span { start: 0, end: 1 });
    assert!(emitter.source_mappings.is_empty());
}

#[test]
fn every_public_web_function_has_a_runtime_dispatch_and_signature() {
    let runtime_exports = super::web_runtime_export_names()
        .into_iter()
        .collect::<std::collections::HashSet<_>>();
    for name in tyrus_core::module_loader::native_export_names("tyrus:web") {
        if matches!(
            name.as_str(),
            "createElement" | "createText" | "createFragment"
        ) {
            continue;
        }
        let info = tyrus_core::module_loader::native_export_analysis_info("tyrus:web", &name)
            .expect("listed web export has analysis metadata");
        if !matches!(
            info.ty,
            tyrus_core::ast::Type::Function { .. } | tyrus_core::ast::Type::GenericFunction { .. }
        ) {
            continue;
        }
        let target = tyrus_core::module_loader::native_export_target("tyrus:web", &name)
            .expect("callable web export has a runtime target");
        assert!(
            runtime_exports.contains(&target),
            "`{name}` targets `{target}`, which is not exported by the web runtime"
        );
        assert_ne!(
            info.ty,
            tyrus_core::ast::Type::Unknown,
            "`{name}` must publish a typed callable signature"
        );
    }
}

#[test]
fn web_utility_exports_follow_url_dom_formatting_and_crypto_contracts() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const styleValues = new Map();
const target = {{
  style: {{ setProperty(name, value) {{ styleValues.set(name, value); }} }},
  insertAdjacentHTML(position, html) {{ this.inserted = [position, html]; }},
  remove() {{ this.removed = true; }},
  requestPointerLock() {{ document.pointerLockElement = this; return Promise.resolve(); }},
  scrollIntoView(options) {{ this.scrollOptions = options; }}
}};
globalThis.document = {{
  pointerLockElement: null,
  querySelector(selector) {{ if (selector === "[") throw new SyntaxError("Invalid selector"); return selector === "#target" ? target : null; }},
  exitPointerLock() {{ this.pointerLockElement = null; }}
}};
globalThis.window = {{
  location: {{ href: "https://example.test/" }},
  devicePixelRatio: 2,
  crypto: globalThis.crypto,
  getComputedStyle() {{ return {{ getPropertyValue(name) {{ return styleValues.get(name) || ""; }} }}; }}
}};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: {{ maxTouchPoints: 2, getGamepads() {{ return [{{}}, null, {{}}]; }} }} }});
Object.defineProperty(globalThis, "CSS", {{ configurable: true, value: {{ supports(query) {{ return query === "selector(.card > .title)"; }} }} }});
{WEB_RUNTIME_PREAMBLE}
const digestResult = await cryptoDigest("SHA-256", "abc");
const invalidDigestResult = await cryptoDigest("NOT-AN-ALGORITHM", "abc");
const hmacResult = await cryptoHmacSha256("key", "The quick brown fox jumps over the lazy dog");
window.crypto = undefined;
const unavailableHmac = await cryptoHmacSha256("key", "message");
window.crypto = globalThis.crypto;
const compressedResult = await compressString("compression round trip ✓", "gzip");
const decompressedResult = await decompressString(compressedResult.value, "gzip");
const compressionStream = globalThis.CompressionStream;
globalThis.CompressionStream = undefined;
const unavailableCompression = await compressString("data", "gzip");
globalThis.CompressionStream = compressionStream;
const routeMatch = JSON.parse(matchRoute("/users/:id", "/users/a%2Fb"));
const result = {{
  url: buildUrl("/items?old=1", '{{"q":"a b","old":"2"}}'),
  invalidUrlInput: buildUrl("/items", "not-json"),
  routeMatch,
  routeMismatch: matchRoute("/users/:id", "/posts/1"),
  malformedRouteEscape: matchRoute("/users/:id", "/users/%E0%A4%A"),
  formattedNumber: formatNumber(1234.5, "en-US", ""),
  formattedCurrency: formatNumber(1234.5, "en-US", "USD"),
  relativeTime: formatRelativeTime(-1, "day", "en-US"),
  formattedDateExists: formatDateTime(0, "en-US", "short").length > 0,
  digest: digestResult.value,
  digestSuccessTag: digestResult.tag,
  invalidDigestCode: invalidDigestResult.error.code,
  hmac: hmacResult.value,
  hmacSuccessTag: hmacResult.tag,
  unavailableHmacCode: unavailableHmac.error.code,
  compressionRoundTrip: decompressedResult.value,
  compressionSuccessTag: compressedResult.tag,
  invalidCompressedData: (await decompressString("not-base64", "gzip")).error.code,
  unsupportedCompressionFormat: (await compressString("data", "unsupported")).error.code,
  unavailableCompression: unavailableCompression.error.code,
  unsupportedDecompressionFormat: (await decompressString("data", "unsupported")).error.code,
  randomBytesLength: cryptoRandomBytes(4).length,
  unicodeBase64: base64Encode("Tyrus ✓"),
  unicodeBase64RoundTrip: base64Decode(base64Encode("Tyrus ✓")),
  invalidBase64: base64Decode("%%%"),
  singlePassEntityDecode: unescapeHtml("&amp;lt;"),
  truncateWithShortLimit: truncate("hello", 2),
  truncateWithLongSuffix: truncate("hello", 2, "***"),
  truncateWithZeroLimit: truncate("hello", 0),
  accentedSlug: slugify("Crème brûlée - São_Paulo!"),
  malformedHex: [hexToRgb("12gg34"), isDarkColor("12gg34"), adjustBrightness("12gg34", 20)]
}};
setElementStyle("#target", "color", "rebeccapurple");
result.styleValue = getElementStyle("#target", "color");
setElementStyles("#target", '{{"display":"grid","gap":"8px"}}');
result.styleMapValues = [getElementStyle("#target", "display"), getElementStyle("#target", "gap")];
insertHtml("#target", "beforeend", "<span>safe fixture</span>");
result.insertedHtml = target.inserted;
result.devicePixelRatio = getDevicePixelRatio();
result.touchDevice = isTouchDevice();
result.gamepadCount = getGamepadCount();
result.selectorSupported = supportsCssSelector(".card > .title");
result.encodedUri = encodeUriComponent("a b/");
result.decodedUri = decodeUriComponent("a%20b");
result.invalidDecodedUri = decodeUriComponent("%E0%A4%A");
const pointerLockGranted = await requestPointerLock("#target");
result.pointerLockRequestTag = pointerLockGranted.tag;
result.pointerLockGranted = pointerLockGranted.tag === 0 && pointerLockGranted.value && isPointerLocked();
exitPointerLock();
result.pointerLockReleased = !isPointerLocked();
result.pointerLockMissingTarget = (await requestPointerLock("#missing")).error.code;
result.pointerLockInvalidSelector = (await requestPointerLock("[")).error.code;
target.requestPointerLock = () => Promise.reject(Object.assign(new Error("User activation is required."), {{ name: "NotAllowedError" }}));
result.pointerLockDenied = (await requestPointerLock("#target")).error.code;
scrollToElement("#target", "instant");
result.scrollBehavior = target.scrollOptions.behavior;
performanceMark("tyrus-web-conformance-start");
performanceMark("tyrus-web-conformance-end");
result.performanceMeasureWorks = performanceMeasure("tyrus-web-conformance-measure", "tyrus-web-conformance-start", "tyrus-web-conformance-end") >= 0;
clearPerformanceMarks("tyrus-web-conformance-start");
clearPerformanceMarks("tyrus-web-conformance-end");
clearPerformanceMeasures("tyrus-web-conformance-measure");
removeElement("#target");
result.removed = target.removed;
console.log(JSON.stringify(result));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"url":"/items?old=2&q=a+b","invalidUrlInput":"/items","routeMatch":{"id":"a/b"},"routeMismatch":null,"malformedRouteEscape":null,"formattedNumber":"1,234.5","formattedCurrency":"$1,234.50","relativeTime":"yesterday","formattedDateExists":true,"digest":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","digestSuccessTag":0,"invalidDigestCode":"ERR_WEB_CRYPTO_DIGEST_FAILED","hmac":"f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8","hmacSuccessTag":0,"unavailableHmacCode":"ERR_WEB_CRYPTO_UNSUPPORTED","compressionRoundTrip":"compression round trip ✓","compressionSuccessTag":0,"invalidCompressedData":"ERR_WEB_DECOMPRESSION_INVALID_DATA","unsupportedCompressionFormat":"ERR_WEB_COMPRESSION_FORMAT_UNSUPPORTED","unavailableCompression":"ERR_WEB_COMPRESSION_UNSUPPORTED","unsupportedDecompressionFormat":"ERR_WEB_DECOMPRESSION_FORMAT_UNSUPPORTED","randomBytesLength":8,"unicodeBase64":"VHlydXMg4pyT","unicodeBase64RoundTrip":"Tyrus ✓","invalidBase64":"","singlePassEntityDecode":"&lt;","truncateWithShortLimit":"..","truncateWithLongSuffix":"**","truncateWithZeroLimit":"","accentedSlug":"creme-brulee-sao-paulo","malformedHex":["rgb(0, 0, 0)",false,"#000000"],"styleValue":"rebeccapurple","styleMapValues":["grid","8px"],"insertedHtml":["beforeend","<span>safe fixture</span>"],"devicePixelRatio":2,"touchDevice":true,"gamepadCount":2,"selectorSupported":true,"encodedUri":"a%20b%2F","decodedUri":"a b","invalidDecodedUri":"%E0%A4%A","pointerLockRequestTag":0,"pointerLockGranted":true,"pointerLockReleased":true,"pointerLockMissingTarget":"ERR_WEB_POINTER_LOCK_TARGET_NOT_FOUND","pointerLockInvalidSelector":"ERR_WEB_POINTER_LOCK_INVALID_SELECTOR","pointerLockDenied":"ERR_WEB_POINTER_LOCK_DENIED","scrollBehavior":"instant","performanceMeasureWorks":true,"removed":true}"##
    );
}

#[test]
fn dom_element_helpers_update_classes_attributes_text_styles_and_geometry() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const classes = new Set();
const attributes = new Map();
const styles = new Map();
const target = {{
  classList: {{ add(name) {{ classes.add(name); }}, remove(name) {{ classes.delete(name); }}, contains(name) {{ return classes.has(name); }}, toggle(name) {{ if (classes.has(name)) {{ classes.delete(name); return false; }} classes.add(name); return true; }} }},
  style: {{ setProperty(name, value) {{ styles.set(name, value); }}, getPropertyValue(name) {{ return styles.get(name) || ""; }} }},
  textContent: "before",
  value: "old",
  scrollLeft: 2,
  scrollTop: 3,
  getAttribute(name) {{ return attributes.has(name) ? attributes.get(name) : null; }},
  setAttribute(name, value) {{ attributes.set(name, value); }},
  removeAttribute(name) {{ attributes.delete(name); }},
  hasAttribute(name) {{ return attributes.has(name); }},
  getBoundingClientRect() {{ return {{ x: 10, y: 20, width: 30, height: 40, top: 20, right: 40, bottom: 60, left: 10 }}; }},
  scrollTo(options) {{ this.scrollLeft = options.left; this.scrollTop = options.top; this.scrollOptions = options; }}
}};
const rootStyles = new Map();
globalThis.document = {{
  documentElement: {{ style: {{ setProperty(name, value) {{ rootStyles.set(name, value); }} }} }},
  body: target,
  querySelector(selector) {{ return selector === "#target" ? target : null; }}
}};
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }}, getComputedStyle(element) {{ const map = element === document.documentElement ? rootStyles : styles; return {{ getPropertyValue(name) {{ return map.get(name) || ""; }} }}; }}, scrollTo(x, y) {{ this.scrollPosition = [x, y]; }}, scrollBy(x, y) {{ this.scrollDelta = [x, y]; }} }};
{WEB_RUNTIME_PREAMBLE}
setElementAttribute("#target", "data-state", "ready");
const attributeBeforeRemoval = getElementAttribute("#target", "data-state");
const hasAttributeBeforeRemoval = hasElementAttribute("#target", "data-state");
removeElementAttribute("#target", "data-state");
addClass("#target", "active");
const hasClassAfterAdd = hasClass("#target", "active");
const toggledOff = toggleClass("#target", "active");
const toggledOn = toggleClass("#target", "active");
removeClass("#target", "active");
setElementText("#target", "updated");
setElementValue("#target", "typed");
setCssVariable("accent", "rebeccapurple");
setDocumentCssVariable("accent", "tomato");
setDocumentCssVariable("accent", "teal", "#target");
setElementScroll("#target", 12, 34, "instant");
scrollTo(5, 6);
scrollBy(7, 8);
const result = {{
  attributeBeforeRemoval,
  hasAttributeBeforeRemoval,
  attributeRemoved: !hasElementAttribute("#target", "data-state"),
  hasClassAfterAdd,
  toggledOff,
  toggledOn,
  classRemoved: !hasClass("#target", "active"),
  text: getElementText("#target"),
  value: getElementValue("#target"),
  rootCss: getCssVariable("accent"),
  targetCss: styles.get("--accent"),
  rect: getElementRect("#target"),
  measuredRect: JSON.parse(measureElement("#target")),
  scroll: JSON.parse(getElementScroll("#target")),
  scrollBehavior: target.scrollOptions.behavior,
  windowScroll: window.scrollPosition,
  windowScrollDelta: window.scrollDelta
}};
globalThis.document = undefined;
result.noDomText = getElementText("#target");
result.noDomClass = hasClass("#target", "active");
result.noDomMeasurement = measureElement("#target");
console.log(JSON.stringify(result));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"attributeBeforeRemoval":"ready","hasAttributeBeforeRemoval":true,"attributeRemoved":true,"hasClassAfterAdd":true,"toggledOff":false,"toggledOn":true,"classRemoved":true,"text":"updated","value":"typed","rootCss":"tomato","targetCss":"teal","rect":{"x":10,"y":20,"width":30,"height":40,"top":20,"right":40,"bottom":60,"left":10},"measuredRect":{"x":10,"y":20,"width":30,"height":40,"top":20,"right":40,"bottom":60,"left":10},"scroll":{"x":12,"y":34},"scrollBehavior":"instant","windowScroll":[5,6],"windowScrollDelta":[7,8],"noDomText":"","noDomClass":false,"noDomMeasurement":"{}"}"##
    );
}

#[test]
fn image_transforms_return_structured_results_and_enforce_canvas_limits() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const draws = [];
const canvases = [];
let failPixelRead = false;
let failImageEncode = false;
const canvasElement = {{ toDataURL(type) {{ if (type === "image/tainted") throw new Error("tainted"); return "existing-canvas:" + type; }} }};
const video = {{ videoWidth: 640, videoHeight: 480 }};
const capture = {{ getBoundingClientRect() {{ return {{ width: 120.6, height: 80.4 }}; }}, cloneNode() {{ return {{ tagName: "DIV" }}; }} }};
const hugeCapture = {{ getBoundingClientRect() {{ return {{ width: 9000, height: 9000 }}; }}, cloneNode() {{ return {{ tagName: "DIV" }}; }} }};
class CanvasFixture {{
  constructor() {{ this.width = 0; this.height = 0; this.ctx = {{ font: "", measureText(text) {{ return {{ width: text.length * 12 }}; }}, drawImage(...args) {{ draws.push(args.map((value) => value && value.src ? value.src : value && value.tagName ? value.tagName : value)); }}, getImageData() {{ if (failPixelRead) throw new Error("tainted pixels"); const data = new Uint8ClampedArray(400); for (let i = 0; i < data.length; i += 4) {{ data[i] = 100; data[i + 1] = 150; data[i + 2] = 200; data[i + 3] = 255; }} return {{ data }}; }} }}; }}
  getContext(type) {{ return type === "2d" ? this.ctx : null; }}
  toDataURL(type, quality) {{ if (failImageEncode) throw new Error("tainted image canvas"); return `${{type}}:${{this.width}}x${{this.height}}:${{quality == null ? "default" : quality}}`; }}
}}
class ImageFixture {{ constructor() {{ this.width = 400; this.height = 200; }} set src(value) {{ this._src = value; if (String(value).startsWith("error:")) this.onerror(); else this.onload(); }} get src() {{ return this._src; }} }}
globalThis.Image = ImageFixture;
globalThis.XMLSerializer = class {{ serializeToString(node) {{ return `<${{node.tagName.toLowerCase()}}>captured</${{node.tagName.toLowerCase()}}>`; }} }};
globalThis.document = {{ querySelector(selector) {{ if (selector === "[") throw new Error("invalid selector"); return {{ "#canvas": canvasElement, "#video": video, "#capture": capture, "#huge": hugeCapture }}[selector] || null; }}, createElement(tag) {{ if (tag === "canvas") {{ const canvas = new CanvasFixture(); canvases.push(canvas); return canvas; }} return {{}}; }} }};
globalThis.window = {{ isSecureContext: true, location: {{ href: "https://example.test/", pathname: "/", hash: "" }} }};
{WEB_RUNTIME_PREAMBLE}
const measuredText = measureText("abcd", "12px serif");
const canvasData = canvasToDataUrl("#canvas", "image/webp");
const taintedCanvas = canvasToDataUrl("#canvas", "image/tainted");
const photo = takePhoto("#video");
const resized = await resizeImage("image:source", 200, 100, 1.5);
const invalidResize = await resizeImage("image:source", 0, 100, 0.8);
const oversizedResize = await resizeImage("image:source", 16385, 1, 0.8);
const excessiveAreaResize = await resizeImage("image:source", 10000, 7000, 0.8);
const failedResize = await resizeImage("error:resize", 200, 100, 0.8);
failImageEncode = true;
const encodeFailure = await resizeImage("image:source", 200, 100, 0.8);
failImageEncode = false;
const cropped = await cropImage("image:source", 10, 20, 50, 40);
const invalidCrop = await cropImage("image:source", 0, 0, -1, 10);
const outOfBoundsCrop = await cropImage("image:source", 390, 0, 20, 10);
const failedCrop = await cropImage("error:crop", 0, 0, 10, 10);
const dominant = await extractDominantColor("image:source");
const invalidDominant = await extractDominantColor("");
failPixelRead = true;
const taintedDominant = await extractDominantColor("image:tainted");
failPixelRead = false;
const screenshot = await captureElementScreenshot("#capture");
const missingScreenshot = await captureElementScreenshot("#missing");
const invalidScreenshotSelector = await captureElementScreenshot("[");
const oversizedScreenshot = await captureElementScreenshot("#huge");
const resizeDraw = draws.find((args) => args.length === 5 && args[0] === "image:source");
const cropDraw = draws.find((args) => args.length === 9 && args[0] === "image:source");
globalThis.document = undefined;
const missingCanvas = canvasToDataUrl("#canvas", "image/png");
const fallbackMeasure = measureText("abcd", "12px serif");
const missingImage = await resizeImage("unchanged", 20, 20, 0.5);
const missingDominant = await extractDominantColor("image:source");
const missingDomScreenshot = await captureElementScreenshot("#capture");
console.log(JSON.stringify({{ measuredText, canvasData, taintedCanvas, photo, resized, invalidResize, oversizedResize, excessiveAreaResize, failedResize, encodeFailure, cropped, invalidCrop, outOfBoundsCrop, failedCrop, dominant, invalidDominant, taintedDominant, screenshot, missingScreenshot, invalidScreenshotSelector, oversizedScreenshot, resizeDraw, cropDraw, canvasCount: canvases.length, missingCanvas, fallbackMeasure, missingImage, missingDominant, missingDomScreenshot }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"measuredText":48,"canvasData":"existing-canvas:image/webp","taintedCanvas":"","photo":"image/png:640x480:default","resized":{"tag":0,"value":"image/jpeg:200x100:1"},"invalidResize":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_DIMENSIONS_INVALID","message":"Resize bounds must be positive integers within the supported pixel limits."}},"oversizedResize":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_DIMENSIONS_INVALID","message":"Resize bounds must be positive integers within the supported pixel limits."}},"excessiveAreaResize":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_DIMENSIONS_INVALID","message":"Resize bounds must be positive integers within the supported pixel limits."}},"failedResize":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_DECODE_FAILED","message":"The image source could not be decoded."}},"encodeFailure":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_ENCODE_FAILED","message":"tainted image canvas"}},"cropped":{"tag":0,"value":"image/png:50x40:default"},"invalidCrop":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_DIMENSIONS_INVALID","message":"Crop coordinates must be non-negative integers and dimensions must be positive integers."}},"outOfBoundsCrop":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_CROP_OUT_OF_BOUNDS","message":"The crop rectangle extends beyond the decoded image."}},"failedCrop":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_DECODE_FAILED","message":"The image source could not be decoded."}},"dominant":{"tag":0,"value":"#6496c8"},"invalidDominant":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_INVALID_SOURCE","message":"A non-empty image data URL is required."}},"taintedDominant":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_READ_FAILED","message":"tainted pixels"}},"screenshot":{"tag":0,"value":"image/png:121x80:default"},"missingScreenshot":{"tag":1,"error":{"code":"ERR_WEB_SCREENSHOT_TARGET_NOT_FOUND","message":"No element matched the screenshot selector."}},"invalidScreenshotSelector":{"tag":1,"error":{"code":"ERR_WEB_SCREENSHOT_INVALID_SELECTOR","message":"invalid selector"}},"oversizedScreenshot":{"tag":1,"error":{"code":"ERR_WEB_SCREENSHOT_DIMENSIONS_INVALID","message":"Screenshot dimensions exceed the supported pixel limits."}},"resizeDraw":["image:source",0,0,200,100],"cropDraw":["image:source",10,20,50,40,0,0,50,40],"canvasCount":8,"missingCanvas":"","fallbackMeasure":32,"missingImage":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_CANVAS_UNSUPPORTED","message":"Image processing requires browser image and canvas support."}},"missingDominant":{"tag":1,"error":{"code":"ERR_WEB_IMAGE_CANVAS_UNSUPPORTED","message":"Image processing requires browser image and canvas support."}},"missingDomScreenshot":{"tag":1,"error":{"code":"ERR_WEB_SCREENSHOT_UNSUPPORTED","message":"Element screenshots require browser DOM support."}}}"##
    );
}

#[test]
fn uri_metrics_geo_color_and_document_helpers_follow_edge_case_contracts() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const metas = new Map();
const headNodes = [];
let favicon;
const head = {{ appendChild(node) {{ headNodes.push(node); if (node.tagName === "meta") metas.set(node.name, node); if (node.tagName === "link") favicon = node; }} }};
globalThis.document = {{ title: "", referrer: "https://origin.example/page", head, querySelector(selector) {{ if (selector.startsWith("meta[name=\"")) return metas.get(selector.slice(11, -2)) || null; if (selector.startsWith("link[rel")) return favicon || null; return null; }}, createElement(tag) {{ const attrs = new Map(); return {{ tagName: tag, setAttribute(name, value) {{ attrs.set(name, value); if (name === "name") this.name = value; if (name === "content") this.content = value; }}, getAttribute(name) {{ return attrs.get(name); }} }}; }}, getElementsByTagName(name) {{ return name === "head" ? [head] : []; }} }};
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }}, setTimeout(callback, delay) {{ return globalThis.setTimeout(callback, delay); }}, clearTimeout(id) {{ globalThis.clearTimeout(id); }}, CSS: {{ supports(property, value) {{ return property === "display" && value === "grid"; }} }} }};
{WEB_RUNTIME_PREAMBLE}
setTitle("Tyrus Page");
setMeta("description", "first");
setMeta("description", "updated description");
setDocumentFavicon("/favicon.svg");
const uriEncoded = encodeUri("a b/✓");
const uriDecoded = decodeUri(uriEncoded);
const invalidUriDecoded = decodeUri("%E0%A4%A");
const escapedHtml = escapeHtml("<a x='1'>&\"</a>");
const strippedHtml = stripHtml("<b>safe</b><script>bad</script>");
const metrics = JSON.parse(computeMetrics("[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,1e400]"));
const invalidMetrics = computeMetrics("not-json");
const emptyMetrics = computeMetrics("[]");
const distance = calculateGeoDistance(0, 0, 0, 1);
const samePointDistance = calculateGeoDistance(37.5, -122.25, 37.5, -122.25);
const rgb = rgbToHex(300, -10, 15.6);
const cssSupported = supportsCss("display", "grid");
const cssUnsupported = supportsCss("display", "invalid");
const performanceValue = performanceNow();
await sleep(0);
const result = {{ title: document.title, metaContent: metas.get("description").content, metaCount: metas.size, faviconHref: favicon.href, uriEncoded, uriDecoded, invalidUriDecoded, escapedHtml, strippedHtml, metrics, invalidMetrics, emptyMetrics, distance, samePointDistance, rgb, cssSupported, cssUnsupported, referrer: getReferrer(), performanceNonNegative: performanceValue >= 0 }};
globalThis.document = undefined;
result.noDomReferrer = getReferrer();
setTitle("ignored");
setMeta("description", "ignored");
setDocumentFavicon("/ignored.ico");
console.log(JSON.stringify(result));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"title":"Tyrus Page","metaContent":"updated description","metaCount":1,"faviconHref":"/favicon.svg","uriEncoded":"a%20b%2F%E2%9C%93","uriDecoded":"a b/✓","invalidUriDecoded":"%E0%A4%A","escapedHtml":"&lt;a x=&#039;1&#039;&gt;&amp;&quot;&lt;/a&gt;","strippedHtml":"safebad","metrics":{"count":20,"min":1,"max":20,"mean":10.5,"stdDev":5.77,"median":10.5,"p95":19,"p99":20},"invalidMetrics":"{}","emptyMetrics":"{}","distance":111194.93,"samePointDistance":0,"rgb":"#ff0010","cssSupported":true,"cssUnsupported":false,"referrer":"https://origin.example/page","performanceNonNegative":true,"noDomReferrer":""}"##
    );
}

#[test]
fn browser_clipboard_sharing_notification_badge_vibration_and_wake_lock_follow_permissions() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const clipboardWrites = [];
const notificationInstances = [];
const badgeCalls = [];
const vibrations = [];
const wake = {{ requests: 0, releases: 0 }};
let failShare = false;
let failBadge = false;
let clipboardText = "clipboard value";
const clipboard = {{ async writeText(value) {{ clipboardWrites.push(value); }}, async readText() {{ return clipboardText; }}, async write(items) {{ this.items = items; }} }};
const browserNavigator = {{ clipboard, shareCalls: [], share(payload) {{ this.shareCalls.push(payload); return failShare ? Promise.reject(Object.assign(new Error("cancelled"), {{ name: "AbortError" }})) : Promise.resolve(); }}, canShare(payload) {{ this.canSharePayload = payload; return true; }}, setAppBadge(value) {{ badgeCalls.push(["set", value]); return failBadge ? Promise.reject(new Error("badge denied")) : Promise.resolve(); }}, clearAppBadge() {{ badgeCalls.push(["clear"]); return Promise.resolve(); }}, vibrate(value) {{ vibrations.push(value); return true; }}, wakeLock: {{ async request() {{ wake.requests++; return {{ async release() {{ wake.releases++; }} }}; }} }} }};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: browserNavigator }});
class ClipboardItemFixture {{ constructor(values) {{ this.values = values; }} }}
globalThis.ClipboardItem = ClipboardItemFixture;
class NotificationFixture {{ static permission = "granted"; static failRequest = false; static async requestPermission() {{ if (this.failRequest) throw Object.assign(new Error("denied"), {{ name: "NotAllowedError" }}); return this.permission; }} constructor(title, options) {{ notificationInstances.push([title, options]); }} }}
globalThis.Notification = NotificationFixture;
globalThis.window = {{ isSecureContext: true, location: {{ href: "https://example.test/", pathname: "/", hash: "" }} }};
{WEB_RUNTIME_PREAMBLE}
const directClipboardWrite = await clipboardWriteText("write me");
const clipboardRead = await clipboardReadText();
const copied = await copyToClipboard("copy me");
const copiedBlob = await clipboardWriteBlob("payload", "text/plain");
const readCopy = await readFromClipboard();
const shareAvailable = canShare();
await share("title", "message", "https://example.test/share");
const permission = await requestNotificationPermission();
NotificationFixture.failRequest = true;
const deniedPermissionRequest = await requestNotificationPermission();
NotificationFixture.failRequest = false;
window.isSecureContext = false;
const insecureNotificationRequest = await requestNotificationPermission();
window.isSecureContext = true;
showNotification("Notice", "Body");
const notificationCount = notificationInstances.length;
const shareSuccess = await share("title", "message", "https://example.test/share");
const badgeSetSuccess = await setAppBadge(4);
const badgeClearSuccess = await clearAppBadge();
if (shareSuccess.tag !== 0 || badgeSetSuccess.tag !== 0 || badgeClearSuccess.tag !== 0) throw new Error("successful share and badge operations must resolve with Ok");
window.isSecureContext = false;
const insecureShare = await share("title", "text", "https://example.test/share");
const insecureBadge = await setAppBadge(6);
window.isSecureContext = true;
if (insecureShare.error?.code !== "ERR_WEB_SHARE_SECURE_CONTEXT" || insecureBadge.error?.code !== "ERR_WEB_BADGE_SECURE_CONTEXT") throw new Error("share and badge secure-context failures were not structured");
failShare = true;
const cancelledShare = await share("title", "message", "https://example.test/share");
failShare = false;
if (cancelledShare.error?.code !== "ERR_WEB_SHARE_ABORTED") throw new Error("share cancellation was not structured");
failBadge = true;
const failedBadgeSet = await setAppBadge(5);
failBadge = false;
if (failedBadgeSet.error?.code !== "ERR_WEB_BADGE_SET_FAILED") throw new Error("badge failure was not structured");
const vibrateResult = vibrate(25);
const patternResult = vibrateDevicePattern("10,invalid,20");
const wakeRequested = await requestWakeLock();
const wakeReleased = await releaseWakeLock();
const screenAwake = await keepScreenAwake(true);
const screenReleased = await keepScreenAwake(false);
clipboard.writeText = () => Promise.reject(Object.assign(new Error("denied"), {{ name: "NotAllowedError" }}));
clipboard.readText = () => Promise.reject(new Error("transient"));
const deniedCopy = await copyToClipboard("denied");
const deniedRead = await readFromClipboard();
const deniedDirectWrite = await clipboardWriteText("denied");
const deniedDirectRead = await clipboardReadText();
clipboard.readText = () => Promise.reject(Object.assign(new Error("cancelled"), {{ name: "AbortError" }}));
const abortedRead = await readFromClipboard();
window.isSecureContext = false;
const insecureCopy = await copyToClipboard("insecure");
const insecureWakeLock = await requestWakeLock();
if (insecureWakeLock.error?.code !== "ERR_WEB_WAKE_LOCK_SECURE_CONTEXT") throw new Error("wake lock secure-context failure was not structured");
window.isSecureContext = true;
const directWriteResolvedWithError = deniedDirectWrite.tag === 1;
NotificationFixture.permission = "denied";
const deniedNotificationState = await requestNotificationPermission();
showNotification("Hidden", "Denied permission");
const deniedNotificationCount = notificationInstances.length;
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: {{}} }});
Object.defineProperty(globalThis, "Notification", {{ configurable: true, value: undefined }});
const unsupported = {{ share: canShare(), shareResult: await share("title", "body", ""), badgeSet: await setAppBadge(1), badgeClear: await clearAppBadge(), copy: await copyToClipboard("x"), read: await readFromClipboard(), writeText: await clipboardWriteText("x"), readText: await clipboardReadText(), blob: await clipboardWriteBlob("x", "text/plain"), vibrate: vibrate(1), pattern: vibrateDevicePattern("1"), wake: await requestWakeLock(), awake: await keepScreenAwake(true), notificationPermission: await requestNotificationPermission() }};
if (unsupported.shareResult.error?.code !== "ERR_WEB_SHARE_UNSUPPORTED" || unsupported.badgeSet.error?.code !== "ERR_WEB_BADGE_UNSUPPORTED" || unsupported.badgeClear.error?.code !== "ERR_WEB_BADGE_UNSUPPORTED") throw new Error("unsupported share and badge APIs must return structured errors");
console.log(JSON.stringify({{ clipboardWrites, clipboardRead, directClipboardWrite, copied, copiedBlob, readCopy, blobWriteCount: clipboard.items.length, shareAvailable, sharePayload: browserNavigator.shareCalls[0], canSharePayload: browserNavigator.canSharePayload, permission, deniedPermissionRequest, insecureNotificationRequest, deniedNotificationState, notificationCount, deniedNotificationCount, badgeCalls, vibrateResult, patternResult, vibrations, wakeRequested, wakeReleased, wakeRequests: wake.requests, wakeReleases: wake.releases, screenAwake, screenReleased, deniedCopy, deniedRead, deniedDirectWrite, deniedDirectRead, abortedRead, insecureCopy, directWriteResolvedWithError, unsupported }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(
        actual["clipboardWrites"],
        serde_json::json!(["write me", "copy me"])
    );
    assert_eq!(actual["clipboardRead"]["value"], "clipboard value");
    assert_eq!(actual["directClipboardWrite"]["tag"], 0);
    assert_eq!(actual["copied"]["value"], true);
    assert_eq!(
        actual["copiedBlob"],
        serde_json::json!({"tag": 0, "value": true})
    );
    assert_eq!(actual["readCopy"]["value"], "clipboard value");
    assert_eq!(actual["blobWriteCount"], 1);
    assert_eq!(actual["permission"]["value"], "granted");
    assert_eq!(
        actual["deniedPermissionRequest"]["error"]["code"],
        "ERR_WEB_NOTIFICATION_PERMISSION_DENIED"
    );
    assert_eq!(
        actual["insecureNotificationRequest"]["error"]["code"],
        "ERR_WEB_NOTIFICATION_SECURE_CONTEXT"
    );
    assert_eq!(actual["deniedNotificationState"]["value"], "denied");
    assert_eq!(actual["notificationCount"], 1);
    assert_eq!(actual["deniedNotificationCount"], 1);
    assert_eq!(actual["wakeRequested"]["tag"], 0);
    assert_eq!(actual["wakeRequested"]["value"], true);
    assert_eq!(actual["wakeReleased"]["tag"], 0);
    assert_eq!(actual["wakeReleases"], 2);
    assert_eq!(actual["screenAwake"]["tag"], 0);
    assert_eq!(actual["screenAwake"]["value"], true);
    assert_eq!(actual["screenReleased"]["tag"], 0);
    assert_eq!(actual["screenReleased"]["value"], false);
    assert_eq!(
        actual["deniedCopy"]["error"]["code"],
        "ERR_WEB_CLIPBOARD_PERMISSION_DENIED"
    );
    assert_eq!(
        actual["deniedRead"]["error"]["code"],
        "ERR_WEB_CLIPBOARD_READ_FAILED"
    );
    assert_eq!(
        actual["abortedRead"]["error"]["code"],
        "ERR_WEB_CLIPBOARD_ABORTED"
    );
    assert_eq!(
        actual["insecureCopy"]["error"]["code"],
        "ERR_WEB_CLIPBOARD_SECURE_CONTEXT"
    );
    assert_eq!(actual["unsupported"]["blob"]["tag"], 1);
    assert_eq!(
        actual["unsupported"]["wake"]["error"]["code"],
        "ERR_WEB_WAKE_LOCK_UNSUPPORTED"
    );
    assert_eq!(
        actual["unsupported"]["awake"]["error"]["code"],
        "ERR_WEB_WAKE_LOCK_UNSUPPORTED"
    );
    assert_eq!(
        actual["unsupported"]["blob"]["error"]["code"],
        "ERR_WEB_CLIPBOARD_RICH_WRITE_UNSUPPORTED"
    );
}

#[test]
fn browser_navigation_page_controls_and_fullscreen_follow_mocked_state() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const calls = [];
const target = {{ focus() {{ calls.push("focus"); }}, blur() {{ calls.push("blur"); }} }};
globalThis.document = {{ fullscreenElement: null, querySelector(selector) {{ return selector === "#field" ? target : null; }}, documentElement: {{ async requestFullscreen() {{ document.fullscreenElement = this; calls.push("enterFullscreen"); }} }}, async exitFullscreen() {{ document.fullscreenElement = null; calls.push("exitFullscreen"); }} }};
globalThis.window = {{
  location: {{ href: "https://example.test/start?old=1#before", search: "?old=1", hash: "#before", reload() {{ calls.push("reload"); }} }},
  history: {{ back() {{ calls.push("back"); }}, forward() {{ calls.push("forward"); }}, go(delta) {{ calls.push(["go", delta]); }}, replaceState(state, title, url) {{ calls.push(["replace", title]); const parsed = new URL(url); window.location.href = parsed.toString(); window.location.search = parsed.search; }} }},
  print() {{ calls.push("print"); }}
}};
{WEB_RUNTIME_PREAMBLE}
historyBack();
historyForward();
historyGo(2.9);
reloadPage();
focus("#field");
blur("#field");
printPage();
const currentSearch = getSearchParam("old");
setSearchParam("q", "a b");
const updatedSearch = getSearchParam("q");
const updatedHref = window.location.href;
setHash("#after");
const updatedHash = getHash();
const initiallyFullscreen = isFullscreen();
const fullscreenRequest = await requestFullscreen();
if (fullscreenRequest.tag !== 0) throw new Error("fullscreen success did not use Result");
const fullscreenAfterRequest = isFullscreen();
const fullscreenExit = await exitFullscreen();
if (fullscreenExit.tag !== 0) throw new Error("fullscreen exit success did not use Result");
const fullscreenAfterExit = isFullscreen();
window.isSecureContext = false;
const insecureFullscreen = await requestFullscreen();
if (insecureFullscreen.error?.code !== "ERR_WEB_FULLSCREEN_SECURE_CONTEXT") throw new Error("fullscreen secure-context error was not structured");
window.isSecureContext = true;
globalThis.document = undefined;
globalThis.window = undefined;
const unsupportedFullscreenRequest = await requestFullscreen();
const unsupportedFullscreenExit = await exitFullscreen();
if (unsupportedFullscreenRequest.error?.code !== "ERR_WEB_FULLSCREEN_UNSUPPORTED" || unsupportedFullscreenExit.error?.code !== "ERR_WEB_FULLSCREEN_UNSUPPORTED") throw new Error("unsupported fullscreen operations were not structured");
const unsupportedFullscreen = isFullscreen();
historyBack();
focus("#field");
printPage();
console.log(JSON.stringify({{ calls, currentSearch, updatedSearch, updatedHref, updatedHash, initiallyFullscreen, fullscreenAfterRequest, fullscreenAfterExit, unsupportedFullscreen }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"calls":["back","forward",["go",2],"reload","focus","blur","print",["replace",""],"enterFullscreen","exitFullscreen"],"currentSearch":"1","updatedSearch":"a b","updatedHref":"https://example.test/start?old=1&q=a+b#before","updatedHash":"#after","initiallyFullscreen":false,"fullscreenAfterRequest":true,"fullscreenAfterExit":false,"unsupportedFullscreen":false}"##
    );
}

#[test]
fn permissions_service_workers_battery_and_beacon_resolve_errors_to_structured_results() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const calls = [];
let failPermission = false;
let unsupportedPermissionName = false;
let failRegistration = false;
let failUnregistration = false;
let beaconMode = "sent";
const registration = {{ async unregister() {{ calls.push("unregister"); return true; }} }};
const browserNavigator = {{
  serviceWorker: {{ async register(url) {{ calls.push(["register", url]); if (failRegistration) throw new Error("registration failed"); return registration; }}, async getRegistration() {{ if (failUnregistration) throw new Error("lookup failed"); return registration; }} }},
  permissions: {{ async query(options) {{ calls.push(["permission", options.name]); if (failPermission) throw new Error("permission query failed"); if (unsupportedPermissionName) throw Object.assign(new Error("unsupported"), {{ name: "NotSupportedError" }}); return {{ state: "prompt" }}; }} }},
  async getBattery() {{ return {{ level: 0.4, charging: false, chargingTime: 120, dischargingTime: 0 }}; }},
  sendBeacon(url, payload) {{ calls.push(["beacon", url, payload]); if (beaconMode === "throw") throw new Error("beacon rejected"); return beaconMode === "sent"; }}
}};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: browserNavigator }});
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }} }};
{WEB_RUNTIME_PREAMBLE}
const registered = await registerServiceWorker("/sw.js");
const unregistered = await unregisterServiceWorker();
window.isSecureContext = false;
const insecureRegistration = await registerServiceWorker("/insecure-sw.js");
const insecureUnregistration = await unregisterServiceWorker();
if (insecureRegistration.error?.code !== "ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT" || insecureUnregistration.error?.code !== "ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT") throw new Error("Service Worker secure-context failures were not structured");
window.isSecureContext = true;
const permission = await queryPermission("geolocation");
const invalidPermissionName = await queryPermission("");
window.isSecureContext = false;
const insecurePermission = await queryPermission("camera");
window.isSecureContext = true;
unsupportedPermissionName = true;
const unsupportedPermissionState = await queryPermission("camera");
unsupportedPermissionName = false;
const battery = await getBattery();
const batteryStatus = await getBatteryStatus();
const beaconSent = sendBeaconData("/metrics", "ready");
beaconMode = "full";
const beaconFull = sendBeaconData("/metrics", "busy");
beaconMode = "throw";
const beaconThrow = sendBeaconData("/metrics", "invalid");
failPermission = true;
const deniedPermission = await queryPermission("camera");
failRegistration = true;
const failedRegistration = await registerServiceWorker("/bad-sw.js");
failUnregistration = true;
const failedUnregistration = await unregisterServiceWorker();
browserNavigator.getBattery = () => Promise.reject(new Error("battery unavailable"));
const failedBattery = await getBattery();
const failedBatteryStatus = await getBatteryStatus();
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: undefined }});
const unsupported = {{ register: await registerServiceWorker("/sw.js"), unregister: await unregisterServiceWorker(), permission: await queryPermission("camera"), battery: await getBattery(), batteryStatus: await getBatteryStatus(), beacon: sendBeaconData("/metrics", "x") }};
console.log(JSON.stringify({{ registered, unregistered, permission, invalidPermissionName, insecurePermission, unsupportedPermissionState, battery, batteryStatus, beaconSent, beaconFull, beaconThrow, deniedPermission, failedRegistration, failedUnregistration, failedBattery, failedBatteryStatus, unsupported, calls }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"registered":{"tag":0},"unregistered":{"tag":0,"value":true},"permission":{"tag":0,"value":"prompt"},"invalidPermissionName":{"tag":1,"error":{"code":"ERR_WEB_PERMISSION_INVALID_NAME","message":"A non-empty browser permission name is required."}},"insecurePermission":{"tag":1,"error":{"code":"ERR_WEB_PERMISSION_SECURE_CONTEXT","message":"Permission queries require a secure browser context."}},"unsupportedPermissionState":{"tag":1,"error":{"code":"ERR_WEB_PERMISSION_NAME_UNSUPPORTED","message":"This browser does not support the requested permission name."}},"battery":{"tag":0,"value":{"level":0.4,"charging":false,"chargingTime":120}},"batteryStatus":{"tag":0,"value":"{\"charging\":false,\"level\":0.4,\"chargingTime\":120,\"dischargingTime\":0}"},"beaconSent":true,"beaconFull":false,"beaconThrow":false,"deniedPermission":{"tag":1,"error":{"code":"ERR_WEB_PERMISSION_QUERY_FAILED","message":"The browser could not query this permission."}},"failedRegistration":{"tag":1,"error":{"code":"ERR_WEB_SERVICE_WORKER_REGISTER_FAILED","message":"registration failed"}},"failedUnregistration":{"tag":1,"error":{"code":"ERR_WEB_SERVICE_WORKER_UNREGISTER_FAILED","message":"lookup failed"}},"failedBattery":{"tag":1,"error":{"code":"ERR_WEB_BATTERY_READ_FAILED","message":"battery unavailable"}},"failedBatteryStatus":{"tag":1,"error":{"code":"ERR_WEB_BATTERY_READ_FAILED","message":"battery unavailable"}},"unsupported":{"register":{"tag":1,"error":{"code":"ERR_WEB_SERVICE_WORKER_UNSUPPORTED","message":"Service Workers are not supported by this browser."}},"unregister":{"tag":1,"error":{"code":"ERR_WEB_SERVICE_WORKER_UNSUPPORTED","message":"Service Workers are not supported by this browser."}},"permission":{"tag":1,"error":{"code":"ERR_WEB_PERMISSION_QUERY_UNSUPPORTED","message":"The Permissions API is not supported by this browser."}},"battery":{"tag":1,"error":{"code":"ERR_WEB_BATTERY_UNSUPPORTED","message":"The Battery Status API is not supported by this browser."}},"batteryStatus":{"tag":1,"error":{"code":"ERR_WEB_BATTERY_UNSUPPORTED","message":"The Battery Status API is not supported by this browser."}},"beacon":false},"calls":[["register","/sw.js"],"unregister",["permission","geolocation"],["permission","camera"],["beacon","/metrics","ready"],["beacon","/metrics","busy"],["beacon","/metrics","invalid"],["permission","camera"],["register","/bad-sw.js"]]}"##
    );
}

#[test]
fn audio_input_meter_reports_rms_and_releases_browser_resources() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const frames = new Map();
let nextFrame = 1;
const cancelled = [];
const tracks = [{{ stopped: 0, stop() {{ this.stopped++; }} }}];
const calls = {{ disconnected: 0, closed: 0, errors: [], volumes: [] }};
let sampleValue = 0.5;
const analyser = {{ fftSize: 32, get frequencyBinCount() {{ return this.fftSize / 2; }}, getFloatTimeDomainData(buffer) {{ buffer.fill(sampleValue); }}, getByteFrequencyData(buffer) {{ buffer.fill(17); }}, disconnect() {{ calls.disconnected++; }} }};
class AudioContextFixture {{
  constructor() {{ this.state = "running"; this.destination = {{}}; }}
  createMediaStreamSource() {{ return {{ connect() {{}}, disconnect() {{ calls.disconnected++; }} }}; }}
  createAnalyser() {{ return analyser; }}
  close() {{ calls.closed++; this.state = "closed"; return Promise.resolve(); }}
}}
globalThis.window = {{ location: {{ hash: "" }}, AudioContext: AudioContextFixture, requestAnimationFrame(callback) {{ const id = nextFrame++; frames.set(id, callback); return id; }}, cancelAnimationFrame(id) {{ cancelled.push(id); frames.delete(id); }} }};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: {{ mediaDevices: {{ getUserMedia() {{ return Promise.resolve({{ getAudioTracks() {{ return tracks; }}, getTracks() {{ return tracks; }} }}); }} }} }} }});
{WEB_RUNTIME_PREAMBLE}
const dispose = createAudioInputMeter("input", (value) => calls.volumes.push(value), (name) => calls.errors.push(name));
await Promise.resolve();
await Promise.resolve();
const frame = [...frames.values()][0];
frame();
const sampledVolume = getAudioInputVolume("input");
sampleValue = 2;
const secondFrame = [...frames.values()].at(-1);
secondFrame();
const clampedVolume = getAudioInputVolume("input");
const frequencyData = JSON.parse(getAudioFrequencyData(33));
const invalidFrequencyDataLength = JSON.parse(getAudioFrequencyData(NaN)).length;
stopAudioInputMeter("input");
dispose();
for (const callback of frames.values()) callback();
await Promise.resolve();
const afterDisposeVolume = getAudioInputVolume("input");
window.AudioContext = undefined;
const noAudioData = getAudioFrequencyData(64);
window.AudioContext = AudioContextFixture;
let rejectPermission;
globalThis.navigator.mediaDevices.getUserMedia = () => Promise.reject(Object.assign(new Error("denied"), {{ name: "NotAllowedError" }}));
createAudioInputMeter("denied", () => {{}}, (name) => calls.errors.push(name));
await Promise.resolve();
await Promise.resolve();
let resolveLate;
globalThis.navigator.mediaDevices.getUserMedia = () => new Promise((resolve) => {{ resolveLate = resolve; }});
const disposePending = createAudioInputMeter("pending", () => calls.volumes.push(99));
disposePending();
const lateTrack = {{ stopped: 0, stop() {{ this.stopped++; }} }};
resolveLate({{ getAudioTracks() {{ return [lateTrack]; }}, getTracks() {{ return [lateTrack]; }} }});
await Promise.resolve();
await Promise.resolve();
window.AudioContext = undefined;
createAudioInputMeter("unsupported", () => {{}}, (name) => calls.errors.push(name));
window.AudioContext = AudioContextFixture;
console.log(JSON.stringify({{ sampledVolume, clampedVolume, callbackVolume: calls.volumes[0], callbackCount: calls.volumes.length, frequencyData: frequencyData.slice(0, 2), invalidFrequencyDataLength, normalizedFftSize: analyser.fftSize, afterDisposeVolume, noAudioData, stoppedTracks: tracks[0].stopped, disconnectedNodes: calls.disconnected, closedContexts: calls.closed, cancelledFrames: cancelled.length, errors: calls.errors, lateTrackStops: lateTrack.stopped }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"sampledVolume":0.5,"clampedVolume":1,"callbackVolume":0.5,"callbackCount":2,"frequencyData":[17,17],"invalidFrequencyDataLength":16,"normalizedFftSize":32,"afterDisposeVolume":0,"noAudioData":"[]","stoppedTracks":1,"disconnectedNodes":2,"closedContexts":3,"cancelledFrames":1,"errors":["NotAllowedError","NotSupportedError"],"lateTrackStops":1}"##
    );
}

#[test]
fn synthesized_audio_reuses_context_and_stop_all_audio_stops_owned_sources() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const stats = {{ contexts: 0, resumes: 0, starts: 0, stops: 0, analyzers: 0, paused: 0, frequencies: [], gains: [] }};
const oscillators = [];
const audioInstances = [];
class AudioContextFixture {{
  constructor() {{ stats.contexts++; this.state = "suspended"; this.currentTime = 1; this.destination = {{}}; }}
  resume() {{ stats.resumes++; this.state = "running"; return Promise.resolve(); }}
  createOscillator() {{ const oscillator = {{ type: "sine", frequency: {{ setValueAtTime(value) {{ stats.frequencies.push(value); }} }}, connect() {{}}, start() {{ stats.starts++; }}, stop() {{ stats.stops++; if (this.onended) this.onended(); }} }}; oscillators.push(oscillator); return oscillator; }}
  createGain() {{ const gain = {{ gain: {{ setValueAtTime(value) {{ stats.gains.push(value); }}, exponentialRampToValueAtTime() {{}} }}, connect() {{}} }}; return gain; }}
  createAnalyser() {{ stats.analyzers++; return {{ fftSize: 2048, frequencyBinCount: 1024, connect() {{}}, getByteFrequencyData(buffer) {{ buffer.fill(5); }} }}; }}
}}
class AudioFixture {{ constructor(src) {{ this.src = src; this.currentTime = 9; audioInstances.push(this); }} async play() {{ if (this.src.includes("blocked")) throw Object.assign(new Error("autoplay denied"), {{ name: "NotAllowedError" }}); this.played = true; }} pause() {{ stats.paused++; this.currentTime = 0; }} }}
globalThis.Audio = AudioFixture;
globalThis.window = {{ location: {{ href: "https://example.test/", pathname: "/", hash: "" }}, AudioContext: AudioContextFixture }};
globalThis.document = {{ querySelectorAll() {{ return []; }} }};
{WEB_RUNTIME_PREAMBLE}
beep(0, 0);
createSound(330, 100, "triangle");
playTone(523, 50, "square");
const setFrequency = createAudioOscillator(220, "sawtooth");
setFrequency(330);
const successfulPlayback = await playAudio("/tone.ogg");
const deniedPlayback = await playAudio("/blocked.ogg");
const disposeAudioOwner = createRoot((dispose) => {{ playAudio("/owner.ogg"); return dispose; }});
disposeAudioOwner();
await Promise.resolve();
const AudioConstructor = globalThis.Audio;
globalThis.Audio = undefined;
const unavailableAudio = await playAudio("/unsupported.ogg");
globalThis.Audio = AudioConstructor;
const beforeStop = {{ contexts: stats.contexts, starts: stats.starts, stops: stats.stops, analyzers: stats.analyzers, resumes: stats.resumes, frequencies: stats.frequencies.slice(), gains: stats.gains.slice(), activeOscillators: __tyrus_active_audio_oscillators.size, activeAudioElements: __tyrus_active_audio_elements.size }};
stopAllAudio();
const afterStop = {{ stops: stats.stops, paused: stats.paused, activeOscillators: __tyrus_active_audio_oscillators.size, activeAudioElements: __tyrus_active_audio_elements.size, audioCurrentTimes: audioInstances.map((audio) => audio.currentTime) }};
__tyrus_audio_ctx.state = "closed";
playTone(660, 100, "sine");
const contextRecreated = stats.contexts;
stopAllAudio();
console.log(JSON.stringify({{ successfulPlaybackTag: successfulPlayback.tag, deniedPlaybackCode: deniedPlayback.error.code, unavailableAudioCode: unavailableAudio.error.code, beforeStop, afterStop, contextRecreated, analyzersAfterRecreate: stats.analyzers, stopsAfterRecreate: stats.stops }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"successfulPlaybackTag":0,"deniedPlaybackCode":"ERR_WEB_AUDIO_PLAYBACK_DENIED","unavailableAudioCode":"ERR_WEB_AUDIO_UNSUPPORTED","beforeStop":{"contexts":1,"starts":4,"stops":3,"analyzers":1,"resumes":1,"frequencies":[330,523,220,330],"gains":[0.1,0.2,0.1,0.1],"activeOscillators":1,"activeAudioElements":1},"afterStop":{"stops":4,"paused":3,"activeOscillators":0,"activeAudioElements":0,"audioCurrentTimes":[0,0,0]},"contextRecreated":2,"analyzersAfterRecreate":2,"stopsAfterRecreate":5}"##
    );
}

#[test]
fn browser_metadata_and_capability_exports_report_values_and_absence_fallbacks() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const queries = [];
const browserWindow = {{
  location: {{ pathname: "/", hash: "" }},
  screen: {{ width: 1366, height: 768, availWidth: 1300, availHeight: 720, colorDepth: 30 }},
  innerHeight: 1000,
  visualViewport: {{ height: 500 }},
  matchMedia(query) {{
    queries.push(query);
    return {{ matches: query.includes("reduced-motion") || query.includes("single-fold-horizontal") || query.includes("dynamic-range") }};
  }},
  WebGLRenderingContext: function WebGLRenderingContext() {{}},
  indexedDB: {{}},
  AudioContext: function AudioContext() {{}},
  Notification: function Notification() {{}}
}};
const browserNavigator = {{
  onLine: true,
  connection: {{ effectiveType: "3g", type: "wifi", downlink: 6.5, rtt: 42, saveData: true }},
  userAgent: "Tyrus Browser Fixture",
  language: "pt-BR",
  languages: ["pt-BR", "en"],
  hardwareConcurrency: 8,
  deviceMemory: 16,
  maxTouchPoints: 5,
  gpu: {{}},
  serviceWorker: {{}},
  geolocation: {{}}
}};
globalThis.window = browserWindow;
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: browserNavigator }});
globalThis.document = {{
  visibilityState: "visible",
  prerendering: false,
  hasFocus() {{ return true; }},
  createElement(tag) {{ return tag === "canvas" ? {{ getContext(type) {{ return type === "webgl" ? {{}} : null; }} }} : {{}}; }}
}};
{WEB_RUNTIME_PREAMBLE}
const present = {{
  online: isOnline(), onlineConnection: isOnlineConnection(), colorScheme: prefersColorScheme(), reducedMotion: prefersReducedMotion(), screen: getScreenInfo(), network: getNetworkInfo(), userAgent: getUserAgent(), language: getLanguage(), visible: isDocumentVisible(), focused: isDocumentFocused(), cores: getHardwareConcurrency(), memory: getDeviceMemory(), effectiveType: getConnectionEffectiveType(), saveData: getConnectionSaveData(), webgl: isWebGlSupported(), webgpu: isWebGpuSupported(), wasm: isWasmSupported(), serviceWorker: isServiceWorkerSupported(), audio: isWebAudioSupported(), indexedDb: isIndexedDbSupported(), notifications: isNotificationsSupported(), geolocation: isGeolocationSupported(), networkType: getNetworkType(), prerender: isPrerender(), languages: getPreferredLanguages(), lowPower: isLowPowerMode(), foldable: isFoldableDevice(), hdr: isHdrSupported(), viewportHeight: getVisualViewportHeight(), virtualKeyboard: isVirtualKeyboardOpen(), bandwidth: getEffectiveBandwidth(), rtt: getRoundTripTime(), touch: isTouchScreenDevice()
}};
globalThis.window = {{ location: {{ hash: "" }} }};
globalThis.document = undefined;
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: undefined }});
const absent = {{
  online: isOnline(), onlineConnection: isOnlineConnection(), colorScheme: prefersColorScheme(), reducedMotion: prefersReducedMotion(), screen: getScreenInfo(), network: getNetworkInfo(), userAgent: getUserAgent(), language: getLanguage(), visible: isDocumentVisible(), focused: isDocumentFocused(), cores: getHardwareConcurrency(), memory: getDeviceMemory(), effectiveType: getConnectionEffectiveType(), saveData: getConnectionSaveData(), webgl: isWebGlSupported(), webgpu: isWebGpuSupported(), wasm: isWasmSupported(), serviceWorker: isServiceWorkerSupported(), audio: isWebAudioSupported(), indexedDb: isIndexedDbSupported(), notifications: isNotificationsSupported(), geolocation: isGeolocationSupported(), networkType: getNetworkType(), prerender: isPrerender(), languages: getPreferredLanguages(), lowPower: isLowPowerMode(), foldable: isFoldableDevice(), hdr: isHdrSupported(), viewportHeight: getVisualViewportHeight(), virtualKeyboard: isVirtualKeyboardOpen(), bandwidth: getEffectiveBandwidth(), rtt: getRoundTripTime(), touch: isTouchScreenDevice()
}};
console.log(JSON.stringify({{ present, absent, queries }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"present":{"online":true,"onlineConnection":true,"colorScheme":"light","reducedMotion":true,"screen":{"width":1366,"height":768,"availWidth":1300,"availHeight":720,"colorDepth":30},"network":{"effectiveType":"3g","downlink":6.5,"rtt":42,"saveData":true},"userAgent":"Tyrus Browser Fixture","language":"pt-BR","visible":true,"focused":true,"cores":8,"memory":16,"effectiveType":"3g","saveData":true,"webgl":true,"webgpu":true,"wasm":true,"serviceWorker":true,"audio":true,"indexedDb":true,"notifications":true,"geolocation":true,"networkType":"wifi","prerender":false,"languages":["pt-BR","en"],"lowPower":true,"foldable":true,"hdr":true,"viewportHeight":500,"virtualKeyboard":true,"bandwidth":6.5,"rtt":42,"touch":true},"absent":{"online":false,"onlineConnection":false,"colorScheme":"light","reducedMotion":false,"screen":{"width":0,"height":0,"availWidth":0,"availHeight":0,"colorDepth":0},"network":{"effectiveType":"unknown","downlink":0,"rtt":0,"saveData":false},"userAgent":"","language":"","visible":false,"focused":false,"cores":0,"memory":0,"effectiveType":"unknown","saveData":false,"webgl":false,"webgpu":false,"wasm":true,"serviceWorker":false,"audio":false,"indexedDb":false,"notifications":false,"geolocation":false,"networkType":"unknown","prerender":false,"languages":[],"lowPower":false,"foldable":false,"hdr":false,"viewportHeight":0,"virtualKeyboard":false,"bandwidth":0,"rtt":0,"touch":false},"queries":["(prefers-color-scheme: dark)","(prefers-reduced-motion: reduce)","(prefers-reduced-motion: reduce)","(screen-spanning: single-fold-vertical)","(screen-spanning: single-fold-horizontal)","(dynamic-range: high)"]}"##
    );
}

#[test]
fn indexeddb_helpers_share_one_store_close_connections_and_fallback_when_unsupported() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const databases = new Map();
const openedNames = [];
let transactionCount = 0;
let closedConnections = 0;
let nextTransactionFailure = "";
function makeRequest() {{ return {{ result: undefined, error: new Error("request failed") }}; }}
function schedule(tx, request, action) {{
  queueMicrotask(() => {{
    const failure = nextTransactionFailure;
    nextTransactionFailure = "";
    if (failure === "abort") {{ tx.onabort?.(); return; }}
    try {{
      if (failure === "error") throw new Error("forced transaction error");
      const result = action();
      if (request) {{ request.result = result; request.onsuccess?.(); }}
      tx.oncomplete?.();
    }} catch (error) {{
      if (request) {{ request.error = error; request.onerror?.(); }}
      tx.onerror?.();
      tx.onabort?.();
    }}
  }});
}}
const indexedDB = {{
  open(name) {{
    openedNames.push(name);
    const request = makeRequest();
    queueMicrotask(() => {{
      let database = databases.get(name);
      const isNew = !database;
      if (!database) {{
        const stores = new Map();
        database = {{
          objectStoreNames: {{ contains(storeName) {{ return stores.has(storeName); }} }},
          createObjectStore(storeName) {{ stores.set(storeName, new Map()); }},
          transaction(storeName, mode) {{
            if (!stores.has(storeName)) throw new Error("unknown store");
            transactionCount++;
            const tx = {{
              oncomplete: null, onerror: null, onabort: null,
              objectStore() {{
                const values = stores.get(storeName);
                return {{
                  put(value, key) {{ schedule(tx, null, () => {{ values.set(key, value); }}); }},
                  get(key) {{ const req = makeRequest(); schedule(tx, req, () => values.get(key)); return req; }},
                  delete(key) {{ schedule(tx, null, () => {{ values.delete(key); }}); }},
                  clear() {{ schedule(tx, null, () => {{ values.clear(); }}); }},
                  getAllKeys() {{ const req = makeRequest(); schedule(tx, req, () => [...values.keys()]); return req; }},
                  count() {{ const req = makeRequest(); schedule(tx, req, () => values.size); return req; }}
                }};
              }}
            }};
            if (mode !== "readonly" && mode !== "readwrite") throw new Error("invalid transaction mode");
            return tx;
          }},
          close() {{ closedConnections++; }}
        }};
        databases.set(name, database);
      }}
      request.result = database;
      if (isNew) request.onupgradeneeded?.();
      request.onsuccess?.();
    }});
    return request;
  }}
}};
globalThis.window = {{ indexedDB, location: {{ href: "https://example.test/" }} }};
{WEB_RUNTIME_PREAMBLE}
const setFirst = (await idbSet("first", "Ada")).value;
const firstValue = (await idbGet("first")).value;
const missingValue = (await idbGet("missing")).value;
const keysAfterSet = (await idbGetAllKeys()).value;
const countAfterSet = (await idbCount()).value;
const deleteFirst = (await idbDelete("first")).value;
const countAfterDelete = (await idbCount()).value;
await idbSet("second", "Grace");
const clearStore = (await idbClear()).value;
const keysAfterClear = (await idbGetAllKeys()).value;
const countAfterClear = (await idbCount()).value;
nextTransactionFailure = "error";
const transactionErrorFallback = (await idbSet("failed", "value")).error.code;
nextTransactionFailure = "abort";
const transactionAbortFallback = (await idbCount()).error.code;
const sameDatabase = openedNames.every(name => name === "tyrus_storage_db");
const allConnectionsClosed = closedConnections === transactionCount;
window.indexedDB = undefined;
const unsupported = [await idbSet("x", "y"), await idbGet("x"), await idbDelete("x"), await idbClear(), await idbGetAllKeys(), await idbCount()].map(result => result.error.code);
console.log(JSON.stringify({{ setFirst, firstValue, missingValue, keysAfterSet, countAfterSet, deleteFirst, countAfterDelete, clearStore, keysAfterClear, countAfterClear, transactionErrorFallback, transactionAbortFallback, sameDatabase, allConnectionsClosed, unsupported }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"setFirst":true,"firstValue":"Ada","missingValue":"","keysAfterSet":["first"],"countAfterSet":1,"deleteFirst":true,"countAfterDelete":0,"clearStore":true,"keysAfterClear":[],"countAfterClear":0,"transactionErrorFallback":"ERR_WEB_INDEXEDDB_TRANSACTION_FAILED","transactionAbortFallback":"ERR_WEB_INDEXEDDB_TRANSACTION_FAILED","sameDatabase":true,"allConnectionsClosed":true,"unsupported":["ERR_WEB_INDEXEDDB_UNSUPPORTED","ERR_WEB_INDEXEDDB_UNSUPPORTED","ERR_WEB_INDEXEDDB_UNSUPPORTED","ERR_WEB_INDEXEDDB_UNSUPPORTED","ERR_WEB_INDEXEDDB_UNSUPPORTED","ERR_WEB_INDEXEDDB_UNSUPPORTED"]}"##
    );
}

#[test]
fn configurable_indexeddb_client_closes_connections_and_handles_invalid_actions() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const databases = new Map();
let openCount = 0;
let transactionCount = 0;
let closeCount = 0;
let nextFailure = "";
let failOpen = false;
let conflictUpgrade = false;
const request = () => ({{ result: undefined, error: new Error("forced failure") }});
function dispatch(tx, req, action) {{
  queueMicrotask(() => {{
    const failure = nextFailure;
    nextFailure = "";
    if (failure === "abort") {{ tx.onabort?.(); return; }}
    if (failure === "error") {{ tx.onerror?.(); tx.onabort?.(); return; }}
    try {{
      const result = action();
      if (req) {{ req.result = result; req.onsuccess?.(); }}
      tx.oncomplete?.();
    }} catch (_) {{ tx.onerror?.(); tx.onabort?.(); }}
  }});
}}
const mockIndexedDB = {{
  open(name, requestedVersion) {{
    openCount++;
    const req = request();
    queueMicrotask(() => {{
      if (failOpen) {{ failOpen = false; req.onerror?.(); return; }}
      let database = databases.get(name);
      const isNew = !database;
      if (!database) {{
        const stores = new Map();
        database = {{
          version: 0,
          objectStoreNames: {{ contains(storeName) {{ return stores.has(storeName); }} }},
          createObjectStore(storeName) {{ stores.set(storeName, new Map()); }},
          transaction(storeName, mode) {{
            if (!stores.has(storeName)) throw new Error("store missing");
            if (mode !== "readonly" && mode !== "readwrite") throw new Error("bad mode");
            transactionCount++;
            const tx = {{ oncomplete: null, onerror: null, onabort: null, objectStore() {{
              const values = stores.get(storeName);
              return {{
                get(key) {{ const result = request(); dispatch(tx, result, () => values.get(key)); return result; }},
                put(value, key) {{ const result = request(); dispatch(tx, result, () => {{ values.set(key, value); return undefined; }}); return result; }},
                delete(key) {{ const result = request(); dispatch(tx, result, () => {{ values.delete(key); return undefined; }}); return result; }},
                clear() {{ const result = request(); dispatch(tx, result, () => {{ values.clear(); return undefined; }}); return result; }}
              }};
            }} }};
            return tx;
          }},
          close() {{ closeCount++; }}
        }};
        databases.set(name, database);
      }}
      const version = requestedVersion ?? (isNew ? 1 : database.version);
      if (conflictUpgrade && requestedVersion !== undefined) {{
        conflictUpgrade = false;
        database.version = requestedVersion;
        database.createObjectStore("profiles");
        req.error.name = "VersionError";
        req.onerror?.();
        return;
      }}
      if (version < database.version) {{ req.error.name = "VersionError"; req.onerror?.(); return; }}
      const needsUpgrade = version > database.version;
      database.version = version;
      req.result = database;
      if (needsUpgrade) req.onupgradeneeded?.();
      req.onsuccess?.();
    }});
    return req;
  }}
}};
globalThis.window = {{ location: {{ pathname: "/", hash: "" }} }};
globalThis.document = {{}};
Object.defineProperty(globalThis, "indexedDB", {{ configurable: true, value: mockIndexedDB }});
{WEB_RUNTIME_PREAMBLE}
const client = createIndexedDbClient("profile_db", "profiles");
const legacyStoreInit = await createIndexedDbClient("legacy_db", "legacy")("set", "key", "value");
const upgradedStoreWrite = await createIndexedDbClient("legacy_db", "profiles")("set", "ada", "Ada Lovelace");
const upgradedStoreRead = await createIndexedDbClient("legacy_db", "profiles")("get", "ada");
await createIndexedDbClient("concurrent_db", "legacy")("set", "key", "value");
conflictUpgrade = true;
const concurrentUpgradeRead = await createIndexedDbClient("concurrent_db", "profiles")("get", "missing");
const setResult = await client("set", "ada", "Ada Lovelace");
const readResult = await client("get", "ada");
const missingResult = await client("get", "missing");
const deleteResult = await client("delete", "ada");
const readAfterDelete = await client("get", "ada");
await client("set", "grace", "Grace Hopper");
const clearResult = await client("clear");
const readAfterClear = await client("get", "grace");
const opensBeforeInvalidAction = openCount;
const invalidAction = await client("unknown", "ignored");
const invalidActionDidNotOpen = openCount === opensBeforeInvalidAction;
nextFailure = "error";
const transactionError = await client("get", "ada");
nextFailure = "abort";
const transactionAbort = await client("set", "failed", "value");
failOpen = true;
const openError = await client("get", "ada");
const everySuccessfulOpenClosed = closeCount === transactionCount + 2;
Object.defineProperty(globalThis, "indexedDB", {{ configurable: true, value: undefined }});
const unsupported = await createIndexedDbClient("db", "store")("get", "key");
console.log(JSON.stringify({{ legacyStoreInit, upgradedStoreWrite, upgradedStoreRead, concurrentUpgradeRead, setResult, readResult, missingResult, deleteResult, readAfterDelete, clearResult, readAfterClear, invalidAction, invalidActionDidNotOpen, transactionError, transactionAbort, openError, everySuccessfulOpenClosed, openCount, transactionCount, closeCount, unsupported }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r##"{"legacyStoreInit":{"tag":0,"value":"ok"},"upgradedStoreWrite":{"tag":0,"value":"ok"},"upgradedStoreRead":{"tag":0,"value":"Ada Lovelace"},"concurrentUpgradeRead":{"tag":0,"value":""},"setResult":{"tag":0,"value":"ok"},"readResult":{"tag":0,"value":"Ada Lovelace"},"missingResult":{"tag":0,"value":""},"deleteResult":{"tag":0,"value":"ok"},"readAfterDelete":{"tag":0,"value":""},"clearResult":{"tag":0,"value":"ok"},"readAfterClear":{"tag":0,"value":""},"invalidAction":{"tag":1,"error":{"code":"ERR_WEB_INDEXEDDB_INVALID_ACTION","message":"The IndexedDB action must be get, set, delete, or clear."}},"invalidActionDidNotOpen":true,"transactionError":{"tag":1,"error":{"code":"ERR_WEB_INDEXEDDB_TRANSACTION_FAILED","message":"The IndexedDB transaction failed."}},"transactionAbort":{"tag":1,"error":{"code":"ERR_WEB_INDEXEDDB_TRANSACTION_FAILED","message":"The IndexedDB transaction failed."}},"openError":{"tag":1,"error":{"code":"ERR_WEB_INDEXEDDB_OPEN_FAILED","message":"forced failure"}},"everySuccessfulOpenClosed":true,"openCount":19,"transactionCount":15,"closeCount":17,"unsupported":{"tag":1,"error":{"code":"ERR_WEB_INDEXEDDB_UNSUPPORTED","message":"IndexedDB is not supported by this browser."}}}"##
    );
}

#[test]
fn browser_storage_cookies_cache_and_quota_helpers_follow_safe_fallbacks() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const makeStorage = () => {{
  const values = new Map();
  return {{
    values,
    getItem(key) {{ return values.has(String(key)) ? values.get(String(key)) : null; }},
    setItem(key, value) {{ values.set(String(key), String(value)); }},
    removeItem(key) {{ values.delete(String(key)); }},
    clear() {{ values.clear(); }}
  }};
}};
const local = makeStorage();
const session = makeStorage();
globalThis.window = {{ localStorage: local, sessionStorage: session, location: {{ href: "https://example.test/" }} }};
Object.defineProperty(globalThis, "localStorage", {{ configurable: true, value: local }});
Object.defineProperty(globalThis, "sessionStorage", {{ configurable: true, value: session }});
const cookieValues = new Map();
globalThis.document = {{}};
Object.defineProperty(document, "cookie", {{
  configurable: true,
  get() {{ return [...cookieValues].map(([key, value]) => `${{key}}=${{value}}`).join("; "); }},
  set(raw) {{
    const [pair, ...attributes] = raw.split(";");
    const splitAt = pair.indexOf("=");
    const key = pair.slice(0, splitAt);
    const value = pair.slice(splitAt + 1);
    if (attributes.some(attribute => attribute.trim().toLowerCase() === "max-age=0") || attributes.some(attribute => attribute.trim().toLowerCase().startsWith("expires="))) cookieValues.delete(key);
    else cookieValues.set(key, value);
  }}
}});
let cacheValues = new Map();
globalThis.caches = {{
  async open(name) {{
    if (!cacheValues.has(name)) cacheValues.set(name, new Map());
    const entries = cacheValues.get(name);
    return {{
      async put(url, response) {{ entries.set(url, await response.text()); }},
      async match(url) {{ return entries.has(url) ? new Response(entries.get(url)) : undefined; }},
      async delete(url) {{ return entries.delete(url); }}
    }};
  }}
}};
Object.defineProperty(globalThis, "navigator", {{ configurable: true, value: {{ storage: {{
  async estimate() {{ return {{ quota: 100, usage: 23 }}; }},
  async persisted() {{ return true; }},
  async persist() {{ return false; }}
}} }} }});
{WEB_RUNTIME_PREAMBLE}
setStorageItem("key", "local value");
const localRead = getStorageItem("key");
removeStorageItem("key");
const localMissing = getStorageItem("key");
setStorageItem("first", "1"); setStorageItem("second", "2"); clearStorage();
setSessionItem("key", "session value");
const sessionRead = getSessionItem("key");
removeSessionItem("key");
const sessionMissing = getSessionItem("key");
setSessionItem("first", "1"); clearSession();
const localStore = createLocalStorageStore("store-key", "default");
const sessionStore = createSessionStorageStore("store-key", "session-default");
const storeValues = [localStore("get"), localStore("set", "saved"), localStore("get"), localStore("remove"), localStore("get"), sessionStore("get"), sessionStore("set", "session-saved"), sessionStore("get")];
setCookie("app+name", "hello world");
const cookieRead = getCookie("app+name");
const cookieStore = createCookieStore("a+b.cookie");
const cookieStoreSet = cookieStore("set", "stored ✓");
const cookieStoreRead = cookieStore("get");
const cookieStoreHas = cookieStore("has");
cookieStore("delete");
const cookieStoreDeleted = cookieStore("get");
const cookieStoreHasDeleted = cookieStore("has");
document.cookie = "bad=%E0%A4%A";
const malformedCookie = getCookie("bad");
const malformedCookieStore = createCookieStore("bad")("get");
removeCookie("app+name");
const cookieRemoved = getCookie("app+name");
const cookieNames = [...cookieValues.keys()];
const storageSupported = [isLocalStorageSupported(), isSessionStorageSupported()];
const cachePutResult = await cachePut("pages", "/hello", "cached text");
const cacheMatchResult = await cacheMatch("pages", "/hello");
const cacheMissingResult = await cacheMatch("pages", "/missing");
const cacheDeleteResult = await cacheDelete("pages", "/hello");
const cacheDeleteMissingResult = await cacheDelete("pages", "/hello");
window.isSecureContext = false;
const insecureCacheResults = [await cachePut("x", "/", "x"), await cacheMatch("x", "/"), await cacheDelete("x", "/")];
window.isSecureContext = true;
if (insecureCacheResults.some((result) => result.error?.code !== "ERR_WEB_CACHE_SECURE_CONTEXT")) throw new Error("Cache Storage secure-context failures were not structured");
const storageEstimate = await getStorageEstimate();
const persisted = await isStoragePersisted();
const persistenceRequested = await requestStoragePersistence();
window.isSecureContext = false;
const insecureStorageResults = [await getStorageEstimate(), await isStoragePersisted(), await requestStoragePersistence()];
window.isSecureContext = true;
globalThis.caches = {{ async open() {{ throw new Error("denied"); }} }};
globalThis.navigator.storage = {{
  async estimate() {{ throw new Error("denied"); }},
  async persisted() {{ throw new Error("denied"); }},
  async persist() {{ throw new Error("denied"); }}
}};
const denied = [await cachePut("x", "/", "x"), await cacheMatch("x", "/"), await cacheDelete("x", "/"), await getStorageEstimate(), await isStoragePersisted(), await requestStoragePersistence()];
globalThis.caches = undefined;
globalThis.navigator.storage = undefined;
const unsupported = [await cachePut("x", "/", "x"), await cacheMatch("x", "/"), await cacheDelete("x", "/"), await getStorageEstimate(), await isStoragePersisted(), await requestStoragePersistence()];
const quotaFailureStorage = makeStorage();
quotaFailureStorage.getItem = () => {{ throw new Error("denied"); }};
quotaFailureStorage.setItem = () => {{ throw new Error("quota"); }};
Object.defineProperty(globalThis, "localStorage", {{ configurable: true, value: quotaFailureStorage }});
const failingStore = createLocalStorageStore("key", "safe-default");
const quotaFailureFallback = [failingStore("get"), failingStore("set", "x"), getStorageItem("key")];
console.log(JSON.stringify({{ localRead, localMissing, sessionRead, sessionMissing, storeValues, cookieRead, cookieStoreSet, cookieStoreRead, cookieStoreHas, cookieStoreDeleted, cookieStoreHasDeleted, malformedCookie, malformedCookieStore, cookieRemoved, cookieNames, storageSupported, cachePutResult, cacheMatchResult, cacheMissingResult, cacheDeleteResult, cacheDeleteMissingResult, storageEstimate, persisted, persistenceRequested, insecureStorageResults, denied, unsupported, quotaFailureFallback }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(
        actual["cachePutResult"],
        serde_json::json!({"tag": 0, "value": true})
    );
    assert_eq!(
        actual["cacheMatchResult"],
        serde_json::json!({"tag": 0, "value": "cached text"})
    );
    assert_eq!(
        actual["cacheMissingResult"],
        serde_json::json!({"tag": 0, "value": ""})
    );
    assert_eq!(
        actual["cacheDeleteResult"],
        serde_json::json!({"tag": 0, "value": true})
    );
    assert_eq!(
        actual["cacheDeleteMissingResult"],
        serde_json::json!({"tag": 0, "value": false})
    );
    assert_eq!(
        actual["denied"][0]["error"]["code"],
        "ERR_WEB_CACHE_PUT_FAILED"
    );
    assert_eq!(
        actual["denied"][1]["error"]["code"],
        "ERR_WEB_CACHE_MATCH_FAILED"
    );
    assert_eq!(
        actual["denied"][2]["error"]["code"],
        "ERR_WEB_CACHE_DELETE_FAILED"
    );
    assert_eq!(
        actual["unsupported"][0]["error"]["code"],
        "ERR_WEB_CACHE_UNSUPPORTED"
    );
    assert_eq!(
        actual["unsupported"][1]["error"]["code"],
        "ERR_WEB_CACHE_UNSUPPORTED"
    );
    assert_eq!(
        actual["unsupported"][2]["error"]["code"],
        "ERR_WEB_CACHE_UNSUPPORTED"
    );
    assert_eq!(
        actual["storageEstimate"],
        serde_json::json!({"tag": 0, "value": {"quota": 100, "usage": 23}})
    );
    assert_eq!(
        actual["persisted"],
        serde_json::json!({"tag": 0, "value": true})
    );
    assert_eq!(
        actual["persistenceRequested"],
        serde_json::json!({"tag": 0, "value": false})
    );
    for result in actual["insecureStorageResults"].as_array().unwrap() {
        assert_eq!(result["error"]["code"], "ERR_WEB_STORAGE_SECURE_CONTEXT");
    }
    assert_eq!(
        actual["denied"][3]["error"]["code"],
        "ERR_WEB_STORAGE_ESTIMATE_FAILED"
    );
    assert_eq!(
        actual["denied"][4]["error"]["code"],
        "ERR_WEB_STORAGE_PERSISTENCE_STATUS_FAILED"
    );
    assert_eq!(
        actual["denied"][5]["error"]["code"],
        "ERR_WEB_STORAGE_PERSISTENCE_REQUEST_FAILED"
    );
    assert_eq!(
        actual["unsupported"][3]["error"]["code"],
        "ERR_WEB_STORAGE_ESTIMATE_UNSUPPORTED"
    );
    assert_eq!(
        actual["unsupported"][4]["error"]["code"],
        "ERR_WEB_STORAGE_PERSISTENCE_UNSUPPORTED"
    );
    assert_eq!(
        actual["unsupported"][5]["error"]["code"],
        "ERR_WEB_STORAGE_PERSISTENCE_UNSUPPORTED"
    );
    assert_eq!(
        actual["quotaFailureFallback"],
        serde_json::json!(["safe-default", "safe-default", null])
    );
}

#[test]
fn module_graph_manifest_is_stable_and_preserves_module_boundaries() {
    let program = tyrus_core::ast::Program {
        imports: Vec::new(),
        exports: Vec::new(),
        items: Vec::new(),
        auto_route_exports: Vec::new(),
        module_graph: vec![
            tyrus_core::ast::ModuleGraphModule {
                path: "src/z.tyr".to_string(),
                item_range: 1..2,
                imports: vec![tyrus_core::ast::ModuleGraphImport {
                    source: "tyrus:web".to_string(),
                    resolved_path: None,
                    is_type_only: false,
                    imported_targets: Vec::new(),
                }],
                exports: Vec::new(),
            },
            tyrus_core::ast::ModuleGraphModule {
                path: "src/a.tyr".to_string(),
                item_range: 0..1,
                imports: vec![tyrus_core::ast::ModuleGraphImport {
                    source: "./types".to_string(),
                    resolved_path: Some("src/types.tyr".to_string()),
                    is_type_only: true,
                    imported_targets: Vec::new(),
                }],
                exports: vec![tyrus_core::ast::ModuleGraphExport {
                    name: "Page".to_string(),
                    target: "__tyrus_module_0_Page".to_string(),
                }],
            },
        ],
    };

    let first = emit_module_graph_manifest(&program).unwrap();
    let second = emit_module_graph_manifest(&program).unwrap();
    assert_eq!(first, second);
    assert!(!first.contains(&std::env::current_dir().unwrap().display().to_string()));
    let value: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert_eq!(value["entry"], "app.js");
    assert_eq!(value["modules"][0]["path"], "src/a.tyr");
    assert_eq!(value["modules"][0]["items"]["start"], 0);
    assert_eq!(value["modules"][0]["imports"][0]["typeOnly"], true);
    assert_eq!(
        value["modules"][0]["exports"][0]["symbol"],
        "__tyrus_module_0_Page"
    );
    assert_eq!(
        value["modules"][1]["imports"][0]["resolved"],
        serde_json::Value::Null
    );
}

#[test]
fn web_chunk_names_and_identifier_checks_are_deterministic() {
    assert_eq!(
        web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v1"),
        web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v1")
    );
    assert_ne!(
        web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v1"),
        web_chunk_file_name("src/pages/OtherPage.tyr", "OtherPage", b"page-v1")
    );
    assert_ne!(
        web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v1"),
        web_chunk_file_name("src/pages/HomePage.tyr", "HomePage", b"page-v2")
    );
    assert!(web_contains_identifier("h(Page, {})", "h"));
    assert!(!web_contains_identifier("__higher", "h"));
    assert!(!web_contains_identifier("signalValue", "signal"));
}

#[test]
fn module_graph_manifest_lists_lazy_route_chunks() {
    let program = tyrus_core::ast::Program {
        imports: Vec::new(),
        exports: Vec::new(),
        items: Vec::new(),
        auto_route_exports: Vec::new(),
        module_graph: Vec::new(),
    };
    let chunks = vec![super::WebChunk {
        file_name: "HomePage-12345678.js".to_string(),
        css_file_name: Some("HomePage-style-12345678.css".to_string()),
        css_source: Some(".home { color: red; }".to_string()),
        module_path: "src/pages/HomePage.tyr".to_string(),
        export_name: "HomePage".to_string(),
        symbol: "__tyrus_module_1_HomePage".to_string(),
        source: String::new(),
        source_map: None,
    }];
    let manifest = emit_module_graph_manifest_with_chunks(&program, &chunks).unwrap();
    let value: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    assert_eq!(value["version"], 3);
    assert_eq!(
        value["lazyChunks"][0]["file"],
        "chunks/HomePage-12345678.js"
    );
    assert_eq!(value["dynamicImports"][0]["from"], "app.js");
    assert_eq!(value["dynamicImports"][0]["to"], "src/pages/HomePage.tyr");
    assert_eq!(
        value["dynamicImports"][0]["file"],
        "chunks/HomePage-12345678.js"
    );
    assert_eq!(value["lazyChunks"][0]["module"], "src/pages/HomePage.tyr");
    assert_eq!(value["lazyChunks"][0]["export"], "HomePage");
    assert_eq!(
        value["lazyChunks"][0]["css"],
        "chunks/HomePage-style-12345678.css"
    );
}

#[test]
fn route_component_module_is_emitted_as_a_dynamic_chunk() {
    let source = r#"function __tyrus_module_1_CounterCard() { return <div>Home</div>; }
function main() { const route = <Route path="/" component={__tyrus_module_1_CounterCard} />; }"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let mut program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    program
        .module_graph
        .push(tyrus_core::ast::ModuleGraphModule {
            path: "src/pages/HomePage.tyr".to_string(),
            item_range: 0..1,
            imports: Vec::new(),
            exports: vec![tyrus_core::ast::ModuleGraphExport {
                name: "HomePage".to_string(),
                target: "__tyrus_module_1_CounterCard".to_string(),
            }],
        });
    let project_dir = std::env::temp_dir().join(format!("tyrus-web-chunks-{}", std::process::id()));
    let pages_dir = project_dir.join("src/pages");
    std::fs::create_dir_all(&pages_dir).expect("temporary page directory should be created");
    std::fs::write(pages_dir.join("HomePage.tyr"), source).expect("page source should be written");
    std::fs::write(pages_dir.join("HomePage.css"), ".title { color: red; }")
        .expect("page stylesheet should be written");
    let bundle = super::emit_web_bundle_with_chunks(&program, &project_dir, &[])
        .expect("route bundle should emit");
    assert_eq!(bundle.chunks.len(), 1);
    assert_eq!(
        bundle.chunks[0].file_name,
        web_chunk_file_name(
            "src/pages/HomePage.tyr",
            "HomePage",
            bundle.chunks[0].source.as_bytes()
        )
    );
    assert!(!bundle.app_js.contains("const __tyrus_module_1_HomePage ="));
    assert!(bundle.app_js.contains("import(\"./chunks/HomePage-"));
    assert!(
        bundle
            .app_js
            .contains("get component() { return __tyrus_lazy_0; }")
    );
    assert!(bundle.app_js.contains("Loading page"));
    assert!(bundle.app_js.contains("Retry"));
    assert!(bundle.app_js.contains("let started = false;"));
    assert!(
        bundle
            .app_js
            .contains("return () => {\n    const state = __tyrus_lazy_read_0();")
    );
    assert!(
        bundle
            .app_js
            .contains("started = false; __tyrus_lazy_write_0")
    );
    assert!(bundle.app_js.contains("__tyrus_load_chunk_css"));
    assert!(!bundle.css.contains("data-tyr=\"HomePage\""));
    assert!(bundle.chunks[0].css_file_name.is_some());
    assert!(
        bundle.chunks[0]
            .css_source
            .as_ref()
            .unwrap()
            .contains("HomePage")
    );
    assert!(
        bundle.chunks[0]
            .css_source
            .as_ref()
            .unwrap()
            .contains("[data-tyr=\"tyr-src%2Fpages%2FHomePage.tyr\"] .title")
    );
    assert!(
        bundle.chunks[0]
            .source
            .contains("\"data-tyr\": \"tyr-src%2Fpages%2FHomePage.tyr")
    );
    assert!(
        bundle.chunks[0]
            .source
            .contains("const __tyrus_module_1_CounterCard =")
    );
    assert!(
        bundle.chunks[0]
            .source
            .contains("export { __tyrus_module_1_CounterCard as HomePage }")
    );
    assert!(bundle.chunks[0].source.contains("from \"../app.js\""));
    std::fs::remove_dir_all(&project_dir).expect("temporary project should be removed");
}

#[test]
fn lucide_imports_stay_in_the_app_or_lazy_chunk_that_uses_them() {
    let source = r#"import { Minus, SquareArrowLeftEnter as BackIcon } from "tyrus:icons/lucide";
function main() { const icon = <Minus />; const route = <Route path="/" component={__tyrus_module_1_HomePage} />; }
function __tyrus_module_1_HomePage() { return <div><BackIcon /></div>; }"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let mut program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let main_target =
        tyrus_core::module_loader::native_export_target("tyrus:icons/lucide", "Minus")
            .expect("Minus should have a native target");
    let chunk_target = tyrus_core::module_loader::native_export_target(
        "tyrus:icons/lucide",
        "SquareArrowLeftEnter",
    )
    .expect("SquareArrowLeftEnter should have a native target");
    let main_import = tyrus_core::ast::ModuleGraphImport {
        source: "tyrus:icons/lucide".to_string(),
        resolved_path: None,
        is_type_only: false,
        imported_targets: vec![main_target.clone(), main_target.clone()],
    };
    let chunk_import = tyrus_core::ast::ModuleGraphImport {
        source: "tyrus:icons/lucide".to_string(),
        resolved_path: None,
        is_type_only: false,
        imported_targets: vec![chunk_target.clone()],
    };
    let route_item = program
        .items
        .iter()
        .position(|item| matches!(item, tyrus_core::ast::Item::FnDecl { name, .. } if name == "__tyrus_module_1_HomePage"))
        .expect("route component should be present");
    program.module_graph = vec![
        tyrus_core::ast::ModuleGraphModule {
            path: "src/main.tyr".to_string(),
            item_range: 0..route_item,
            imports: vec![main_import],
            exports: Vec::new(),
        },
        tyrus_core::ast::ModuleGraphModule {
            path: "src/pages/HomePage.tyr".to_string(),
            item_range: route_item..program.items.len(),
            imports: vec![chunk_import],
            exports: vec![tyrus_core::ast::ModuleGraphExport {
                name: "HomePage".to_string(),
                target: "__tyrus_module_1_HomePage".to_string(),
            }],
        },
    ];
    let project_dir =
        std::env::temp_dir().join(format!("tyrus-web-lucide-chunks-{}", std::process::id()));
    let pages_dir = project_dir.join("src/pages");
    std::fs::create_dir_all(&pages_dir).expect("temporary page directory should be created");
    std::fs::write(pages_dir.join("HomePage.tyr"), source).expect("page source should be written");
    let fixture_svg =
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 12h14"/></svg>"#;
    let bundle = super::emit_web_bundle_with_assets(
        &program,
        &project_dir,
        &[],
        false,
        HashMap::from([
            ("minus".to_string(), fixture_svg.to_string()),
            (
                "square-arrow-left-enter".to_string(),
                fixture_svg.to_string(),
            ),
        ]),
    )
    .expect("icon chunk bundle should emit");
    assert_eq!(bundle.chunks.len(), 1);
    assert_eq!(
        bundle
            .app_js
            .matches(&format!("const {main_target} ="))
            .count(),
        1,
        "duplicate imports should emit one icon definition"
    );
    assert!(!bundle.app_js.contains(&format!("const {chunk_target} =")));
    assert!(
        bundle
            .app_js
            .contains("class: className ?? \"counter-icon\"")
    );
    assert!(bundle.app_js.contains("width: width ?? size ?? 18"));
    assert!(!bundle.app_js.contains("...svgProps"));
    assert!(
        bundle.chunks[0]
            .source
            .contains(&format!("const {chunk_target} ="))
    );
    assert!(
        !bundle.chunks[0]
            .source
            .contains(&format!("const {main_target} ="))
    );
    std::fs::remove_dir_all(&project_dir).expect("temporary project should be removed");
}

#[test]
fn algebraic_enum_values_and_payload_patterns_execute_in_web_bundles() {
    let source = r#"enum Command {
    Quit,
    Move(i32, i32),
    Write(string),
}
enum WebEvent {
    PageLoad,
    Paste { text: string, source: string },
}
function main(): void {
    const moved = Command.Move(10, 20);
    match (moved) {
        Command.Move(x, y) => { console.log(x + y); }
        _ => { console.log("move-miss"); }
    }
    const write = Command.Write("hello");
    match (write) {
        Command.Write(message) => { console.log(message); }
        _ => { console.log("write-miss"); }
    }
    match (Command.Quit) {
        Command.Quit => { console.log("quit"); }
        _ => { console.log("quit-miss"); }
    }
    const paste = WebEvent.Paste({ text: "hello", source: "clipboard" });
    match (paste) {
        WebEvent.Paste { text, source } => { console.log(text + ":" + source); }
        _ => { console.log("paste-miss"); }
    }
}"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let project_dir =
        std::env::temp_dir().join(format!("tyrus-web-algebraic-enum-{}", std::process::id()));
    std::fs::create_dir_all(project_dir.join("src"))
        .expect("temporary source directory should be created");
    let (app_js, _) =
        super::emit_web_bundle(&program, &project_dir, &[]).expect("web bundle should emit");
    std::fs::create_dir_all(project_dir.join("target/web"))
        .expect("temporary output directory should be created");
    std::fs::write(project_dir.join("target/web/app.mjs"), app_js)
        .expect("generated JavaScript should be written");
    let output = Command::new("node")
        .args(["target/web/app.mjs"])
        .current_dir(&project_dir)
        .output();
    match output {
        Ok(output) => {
            assert!(
                output.status.success(),
                "generated program should run: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(
                String::from_utf8_lossy(&output.stdout),
                "30\nhello\nquit\nhello:clipboard\n"
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("failed to execute generated JavaScript: {error}"),
    }
    std::fs::remove_dir_all(&project_dir).expect("temporary project should be removed");
}

#[test]
fn web_match_alternatives_emit_and_execute_combined_conditions() {
    let source = r#"function main(): void {
    const clientStatus = 404;
    match (clientStatus) {
        400 | 404 => { console.log("client error"); }
        _ => { console.log("client miss"); }
    }
    const serverStatus = 503;
    match (serverStatus) {
        500..=599 | 429 => { console.log("server error"); }
        _ => { console.log("server miss"); }
    }
}"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let project_dir =
        std::env::temp_dir().join(format!("tyrus-web-match-or-{}", std::process::id()));
    std::fs::create_dir_all(project_dir.join("src"))
        .expect("temporary source directory should be created");
    let (app_js, _) =
        super::emit_web_bundle(&program, &project_dir, &[]).expect("web bundle should emit");
    std::fs::create_dir_all(project_dir.join("target/web"))
        .expect("temporary output directory should be created");
    std::fs::write(project_dir.join("target/web/app.mjs"), app_js)
        .expect("generated JavaScript should be written");
    let output = Command::new("node")
        .args(["target/web/app.mjs"])
        .current_dir(&project_dir)
        .output();
    match output {
        Ok(output) => {
            assert!(
                output.status.success(),
                "generated program should run: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(
                String::from_utf8_lossy(&output.stdout),
                "client error\nserver error\n"
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("failed to execute generated JavaScript: {error}"),
    }
    std::fs::remove_dir_all(&project_dir).expect("temporary project should be removed");
}

#[test]
fn arrow_functions_emit_parseable_object_returns() {
    let source = "type Setup = { dispose: () => void; ready: boolean; }; const buildTestOwner = (disposeRoot: () => void, ready: boolean): Setup => ({ dispose: disposeRoot, ready }); function main() {}";
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let project_dir =
        std::env::temp_dir().join(format!("tyrus-web-arrow-object-{}", std::process::id()));
    std::fs::create_dir_all(project_dir.join("src"))
        .expect("temporary source directory should be created");
    let (app_js, _) =
        super::emit_web_bundle(&program, &project_dir, &[]).expect("web bundle should emit");
    assert!(
        app_js.contains("const buildTestOwner ="),
        "the object-returning arrow should be emitted"
    );
    let chunk_dir = project_dir.join("target/web");
    std::fs::create_dir_all(&chunk_dir).expect("temporary output directory should be created");
    std::fs::write(chunk_dir.join("app.js"), app_js)
        .expect("generated JavaScript should be written");
    let status = Command::new("node")
        .args(["--check", "target/web/app.js"])
        .current_dir(&project_dir)
        .status();
    match status {
        Ok(status) => assert!(
            status.success(),
            "generated JavaScript should parse in Node.js"
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("failed to check generated JavaScript: {error}"),
    }
    std::fs::remove_dir_all(&project_dir).expect("temporary project should be removed");
}

#[test]
fn async_result_matches_emit_and_execute_both_variants() {
    let source = r#"async function main(): Promise<void> {
    const result = await Promise.resolve({ tag: 0, value: 7 });
    match (result) {
        Ok(value) => { console.log(value); }
        Err(error) => { console.log(error.code); }
    }
    const failure = await Promise.resolve({ tag: 1, error: { code: "ERR_TEST" } });
    match (failure) {
        Ok(value) => { console.log(value); }
        Err(error) => { console.log(error.code); }
    }
}"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let project_dir =
        std::env::temp_dir().join(format!("tyrus-web-async-match-{}", std::process::id()));
    std::fs::create_dir_all(project_dir.join("src"))
        .expect("temporary source directory should be created");
    let (app_js, _) =
        super::emit_web_bundle(&program, &project_dir, &[]).expect("web bundle should emit");
    assert!(app_js.contains(".tag === 0"));
    assert!(app_js.contains(".tag === 1"));
    std::fs::create_dir_all(project_dir.join("target/web"))
        .expect("temporary output directory should be created");
    std::fs::write(project_dir.join("target/web/app.mjs"), app_js)
        .expect("generated JavaScript should be written");
    let output = Command::new("node")
        .args(["target/web/app.mjs"])
        .current_dir(&project_dir)
        .output();
    match output {
        Ok(output) => {
            assert!(
                output.status.success(),
                "generated program should run: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(String::from_utf8_lossy(&output.stdout), "7\nERR_TEST\n");
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("failed to run generated JavaScript: {error}"),
    }
    std::fs::remove_dir_all(&project_dir).expect("temporary project should be removed");
}

#[test]
fn web_match_emits_structural_range_and_guard_patterns() {
    let source = r#"function main(): void {
    const pair = [4, 9];
    match (pair) {
        [first, ...middle] => { console.log(first); console.log(middle.length); }
        _ => { console.log("array-miss"); }
    }
    const record = { kind: "ready", value: 13 };
    match (record) {
        { kind: "ready", value } => { console.log(value); }
        _ => { console.log("object-miss"); }
    }
    const score = 5;
    match (score) {
        1..=5 => { console.log("range"); }
        _ => { console.log("range-miss"); }
    }
    const result = { tag: 0, value: 7 };
    match (result) {
        Ok(value) if (value > 5) => { console.log(value); }
        _ => { console.log("guard-miss"); }
    }
}"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let project_dir =
        std::env::temp_dir().join(format!("tyrus-web-match-patterns-{}", std::process::id()));
    std::fs::create_dir_all(project_dir.join("src"))
        .expect("temporary source directory should be created");
    let (app_js, _) =
        super::emit_web_bundle(&program, &project_dir, &[]).expect("web bundle should emit");
    std::fs::create_dir_all(project_dir.join("target/web"))
        .expect("temporary output directory should be created");
    std::fs::write(project_dir.join("target/web/app.mjs"), app_js)
        .expect("generated JavaScript should be written");
    let output = Command::new("node")
        .args(["target/web/app.mjs"])
        .current_dir(&project_dir)
        .output();
    match output {
        Ok(output) => {
            assert!(
                output.status.success(),
                "generated program should run: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(
                String::from_utf8_lossy(&output.stdout),
                "4\n1\n13\nrange\n7\n"
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("failed to run generated JavaScript: {error}"),
    }
    std::fs::remove_dir_all(&project_dir).expect("temporary project should be removed");
}

#[test]
fn nested_reactive_component_slots_keep_route_replacement_anchors() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"class Node {{
  constructor(name, text = "", type = 1) {{ this.nodeName = name; this.nodeValue = text; this.nodeType = type; this.childNodes = []; this.parentNode = null; this.style = {{}}; }}
  appendChild(node) {{ if (node.parentNode) node.parentNode.removeChild(node); this.childNodes.push(node); node.parentNode = this; return node; }}
  removeChild(node) {{ const index = this.childNodes.indexOf(node); if (index >= 0) this.childNodes.splice(index, 1); node.parentNode = null; return node; }}
  replaceChildren(...nodes) {{ for (const child of this.childNodes) child.parentNode = null; this.childNodes = []; for (const node of nodes) this.appendChild(node); }}
  setAttribute() {{}} removeAttribute() {{}}
  get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.childNodes.map(child => child.textContent).join(""); }}
}}
const root = new Node("root");
const document = {{ querySelector() {{ return root; }}, createElement(name) {{ return new Node(name); }}, createTextNode(text) {{ return new Node("#text", String(text), 3); }} }};
{}
const [loaded, setLoaded] = signal(false);
const [route, setRoute] = signal("home");
const HomePage = () => h("p", {{}}, "Home page");
const InspectorPage = () => h("p", {{}}, "Inspector page");
const LazyHome = () => () => loaded() ? h(HomePage, {{}}) : h("p", {{}}, "Loading page…");
const RouteBoundary = () => () => route() === "home" ? h(LazyHome, {{}}) : h(InspectorPage, {{}});
const dispose = mount(root, h(RouteBoundary, {{}}));
const loadingVisible = root.textContent === "Loading page…";
setLoaded(true);
const loadedPageVisible = root.textContent === "Home page";
setRoute("inspector");
const routeReplacementVisible = root.textContent === "Inspector page";
dispose();
console.log(JSON.stringify({{ loadingVisible, loadedPageVisible, routeReplacementVisible, unmounted: root.textContent === "" }}));
"##,
        WEB_RUNTIME_PREAMBLE
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"loadingVisible":true,"loadedPageVisible":true,"routeReplacementVisible":true,"unmounted":true}"#
    );
}

#[test]
fn reactive_inspector_runtime_is_emitted_only_for_dev_builds() {
    let source = "function main() {}";
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let project_dir = std::env::temp_dir().join("tyrus-web-inspector-emission");
    let production = emit_web_bundle_with_devtools(&program, &project_dir, &[], false)
        .expect("production web bundle should emit");
    let development = emit_web_bundle_with_devtools(&program, &project_dir, &[], true)
        .expect("development web bundle should emit");
    assert!(!production.app_js.contains("__tyrus_debug_data"));
    assert!(!production.app_js.contains("__TYRUS_WEB_DEVTOOLS__"));
    assert!(development.app_js.contains("__tyrus_debug_data"));
    assert!(development.app_js.contains("__TYRUS_WEB_DEVTOOLS__"));
    assert!(development.app_js.contains("signal-update"));
    assert!(development.app_js.contains("effect-run"));
    assert!(
        development
            .app_js
            .contains("debugResource.status = \"pending\"")
    );
    assert!(development.app_js.contains("computed-unchanged"));
}

#[test]
fn development_bundle_emits_source_maps_for_tyrus_statements() {
    let root = std::env::temp_dir().join(format!("tyrus-web-source-map-{}", std::process::id()));
    let source_dir = root.join("src");
    std::fs::create_dir_all(&source_dir).expect("source directory should be created");
    let source = "const answer = 42;\nprint(answer);\n";
    std::fs::write(source_dir.join("main.tyr"), source).expect("source should be written");
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let mut program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    program.module_graph = vec![tyrus_core::ast::ModuleGraphModule {
        path: "src/main.tyr".to_string(),
        item_range: 0..program.items.len(),
        imports: Vec::new(),
        exports: Vec::new(),
    }];
    let bundle = emit_web_bundle_with_devtools(&program, &root, &[], true)
        .expect("development bundle should be emitted");
    let map = bundle
        .source_map
        .expect("development bundle should have a source map");
    let map: serde_json::Value =
        serde_json::from_str(&map).expect("source map should be valid JSON");
    assert_eq!(map["version"], 3);
    assert_eq!(map["file"], "app.js");
    assert_eq!(map["sources"][0], "src/main.tyr");
    assert_eq!(map["sourcesContent"][0], source);
    assert!(!map["x_tyrusMappings"].as_array().unwrap().is_empty());
    assert!(bundle.app_js.contains("sourceMappingURL=app.js.map"));
    assert!(bundle.app_js.contains("window.__TYRUS_WEB_SOURCE_MAPS__"));
    std::fs::remove_dir_all(root).expect("temporary project should be removed");
}

#[test]
fn reactive_inspector_traces_a_signal_computed_effect_chain_without_changing_execution() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r#"{}
const [source, setSource] = signal(1);
const doubled = computed(() => source() * 2);
const observed = [];
const dispose = effect(() => observed.push(doubled()));
setSource(2);
const [chooseLeft, setChooseLeft] = signal(true);
const [left] = signal(1);
const [right] = signal(2);
const branches = [];
const disposeDynamic = effect(() => branches.push(chooseLeft() ? left() : right()));
setChooseLeft(false);
const snapshot = __tyrus_debug_snapshot();
const computedRecord = snapshot.signals.find(item => item.kind === "computed");
const downstreamEffect = snapshot.effects.find(item => item.computedSignal === null);
const report = {{ value: computedRecord.value, observed: observed.slice(), tracedValue: computedRecord.value, dependencyRecorded: downstreamEffect.dependencies.includes(computedRecord.id), effectRuns: downstreamEffect.runs, updateEvents: snapshot.timeline.filter(item => item.type === "signal-update").length > 0, dynamicDependencies: snapshot.timeline.some(item => item.type === "dynamic-dependencies"), locationRecorded: Boolean(computedRecord.location && computedRecord.location.line > 0 && computedRecord.location.column > 0), branches }};
disposeDynamic();
dispose();
setSource(3);
report.noRunAfterDispose = observed.length === 2;
console.log(JSON.stringify(report));
"#,
        web_runtime_preamble_with_devtools()
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"value":4,"observed":[2,4],"tracedValue":4,"dependencyRecorded":true,"effectRuns":2,"updateEvents":true,"dynamicDependencies":true,"locationRecorded":true,"branches":[1,2],"noRunAfterDispose":true}"#
    );
}

#[test]
fn geolocation_watch_stops_with_its_owner_and_manual_clear_disables_late_callbacks() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r#"const watches = [];
const cleared = [];
const navigator = {{ geolocation: {{
  watchPosition(success) {{ const id = watches.length + 1; watches.push({{ id, success }}); return id; }},
  clearWatch(id) {{ cleared.push(id); }}
}} }};
{}
let callbacks = 0;
let callbackCleanup = false;
const dispose = createRoot((disposeRoot) => {{ watchPosition(() => {{ callbacks++; onCleanup(() => callbackCleanup = true); }}); return disposeRoot; }});
watches[0].success({{ coords: {{ latitude: 1, longitude: 2, accuracy: 3 }} }});
dispose();
watches[0].success({{ coords: {{ latitude: 4, longitude: 5, accuracy: 6 }} }});
const ownerCleanupWorks = callbacks === 1 && cleared.includes(1) && callbackCleanup;
const manualId = watchPosition(() => callbacks++);
clearWatch(manualId);
watches[1].success({{ coords: {{ latitude: 7, longitude: 8, accuracy: 9 }} }});
console.log(JSON.stringify({{ ownerCleanupWorks, manualCleanupWorks: callbacks === 1 && cleared.includes(manualId) }}));
"#,
        WEB_RUNTIME_PREAMBLE
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"ownerCleanupWorks":true,"manualCleanupWorks":true}"#
    );
}

#[test]
fn media_permission_probes_stop_every_returned_track() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r#"const stopped = {{ user: 0, display: 0 }};
const makeStream = (kind) => ({{ getTracks: () => [{{ stop: () => stopped[kind]++ }}, {{ stop: () => stopped[kind]++ }}] }});
const navigator = {{ mediaDevices: {{
  async getUserMedia() {{ return makeStream("user"); }},
  async getDisplayMedia() {{ return makeStream("display"); }}
}} }};
{}
const userGranted = await getUserMedia(true, true);
const displayGranted = await getDisplayMedia();
navigator.mediaDevices.getUserMedia = async () => {{ throw Object.assign(new Error("permission denied"), {{ name: "NotAllowedError" }}); }};
const userDenied = await getUserMedia(true, false);
navigator.mediaDevices.getDisplayMedia = async () => {{ throw Object.assign(new Error("selection cancelled"), {{ name: "AbortError" }}); }};
const displayCancelled = await getDisplayMedia();
globalThis.window = {{ isSecureContext: false }};
const insecureUserMedia = await getUserMedia(true, true);
navigator.mediaDevices.getUserMedia = undefined;
const unsupportedUserMedia = await getUserMedia(true, true);
console.log(JSON.stringify({{ userGranted: userGranted.value, displayGranted: displayGranted.value, userTracksStopped: stopped.user === 2, displayTracksStopped: stopped.display === 2, userDenied: userDenied.error.code, displayCancelled: displayCancelled.error.code, insecureUserMedia: insecureUserMedia.error.code, unsupportedUserMedia: unsupportedUserMedia.error.code }}));
"#,
        WEB_RUNTIME_PREAMBLE
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"userGranted":true,"displayGranted":true,"userTracksStopped":true,"displayTracksStopped":true,"userDenied":"ERR_WEB_MEDIA_PERMISSION_DENIED","displayCancelled":"ERR_WEB_DISPLAY_CAPTURE_ABORTED","insecureUserMedia":"ERR_WEB_MEDIA_SECURE_CONTEXT","unsupportedUserMedia":"ERR_WEB_MEDIA_UNSUPPORTED"}"#
    );
}

#[test]
fn socket_and_worker_callbacks_restore_their_owner_and_stop_after_disposal() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r#"const resources = [];
class MockResource {{ constructor(url) {{ this.url = url; resources.push(this); }} close() {{ this.closed = true; }} terminate() {{ this.closed = true; }} }}
globalThis.WebSocket = MockResource;
globalThis.EventSource = MockResource;
globalThis.Worker = MockResource;
{}
let callbackRuns = 0;
let callbackCleanup = 0;
const dispose = createRoot((disposeRoot) => {{
  createWebSocket("ws://example.test", () => {{ callbackRuns++; onCleanup(() => callbackCleanup++); }});
  createEventSource("https://example.test/events", () => {{ callbackRuns++; onCleanup(() => callbackCleanup++); }});
  createWorker("worker.js", () => {{ callbackRuns++; onCleanup(() => callbackCleanup++); }});
  return disposeRoot;
}});
for (const resource of resources) resource.onmessage({{ data: "before" }});
const callbacksRestoredOwner = callbackRuns === 3;
dispose();
for (const resource of resources) resource.onmessage({{ data: "after" }});
console.log(JSON.stringify({{ callbacksRestoredOwner, callbackCleanupRuns: callbackCleanup, resourcesClosed: resources.every(resource => resource.closed), callbacksIgnoredAfterDispose: callbackRuns === 3 }}));
"#,
        WEB_RUNTIME_PREAMBLE
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"callbacksRestoredOwner":true,"callbackCleanupRuns":3,"resourcesClosed":true,"callbacksIgnoredAfterDispose":true}"#
    );
}

#[test]
fn sanitize_html_removes_executable_markup_and_keeps_safe_formatting() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"function text(value) {{ return {{ nodeType: 3, nodeValue: value, childNodes: [] }}; }}
function element(name, attributes = [], children = []) {{
  return {{ nodeType: 1, localName: name, attributes: attributes.map(([name, value]) => ({{ name, value }})), childNodes: children }};
}}
const parsedBody = {{ childNodes: [
  text("Hello "),
  element("strong", [["onclick", "alert(1)"], ["style", "background:url(javascript:alert(1))"], ["id", "globalName"], ["class", "safe"]], [text("bold")]),
  element("script", [], [text("alert(1)")]),
  element("svg", [["onload", "alert(3)"]], [element("script", [], [text("svg-payload")]), element("a", [["xlink:href", "javascript:alert(4)"]], [text("svg text")])]),
  element("style", [], [text(".unsafe {{ color: red; }}")]),
  element("iframe", [], [text("embedded content")]),
  element("a", [["href", "java\nscript:alert(1)"], ["onclick", "alert(2)"]], [text("blocked link")]),
  element("a", [["href", "/docs"], ["target", "_BLANK"], ["rel", "opener external"]], [text("docs")]),
  element("x-widget", [], [element("em", [], [text("kept child")])]),
  element("img", [["src", "data:text/html,unsafe"], ["alt", "image"]])
] }};
class DOMParser {{ parseFromString() {{ return {{ body: parsedBody }}; }} }}
function escape(value) {{ return String(value).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/\"/g, "&quot;"); }}
function serialize(node) {{
  if (node.nodeType === 3) return escape(node.nodeValue);
  const attributes = Array.from(node.attributes.entries()).map(([name, value]) => ` ${{name}}="${{escape(value)}}"`).join("");
  if (["br", "hr", "img"].includes(node.localName)) return `<${{node.localName}}${{attributes}}>`;
  return `<${{node.localName}}${{attributes}}>${{node.childNodes.map(serialize).join("")}}</${{node.localName}}>`;
}}
const document = {{
  createTextNode(value) {{ return text(value); }},
  createElement(name) {{
    const attributes = new Map();
    const node = {{ nodeType: 1, localName: name, attributes, childNodes: [],
      appendChild(child) {{ this.childNodes.push(child); }},
      setAttribute(key, value) {{ attributes.set(key, value); }},
      getAttribute(key) {{ return attributes.has(key) ? attributes.get(key) : null; }},
      get innerHTML() {{ return this.childNodes.map(serialize).join(""); }}
    }};
    return node;
  }}
}};
{WEB_RUNTIME_PREAMBLE}
const safe = sanitizeHtml("untrusted input");
console.log(JSON.stringify({{ safe, rejectsJavascript: !__tyrus_safe_html_url("java\\nscript:alert(1)"), allowsRelative: __tyrus_safe_html_url("/docs"), rawHtmlPreservesSanitizedOutput: rawHtml(safe).__rawHtml === safe }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"safe":"Hello <strong class=\"safe\">bold</strong><a>blocked link</a><a href=\"/docs\" target=\"_BLANK\" rel=\"external noopener noreferrer\">docs</a><em>kept child</em><img alt=\"image\">","rejectsJavascript":true,"allowsRelative":true,"rawHtmlPreservesSanitizedOutput":true}"#
    );
}

#[test]
fn safe_html_uses_trusted_types_policy_and_escapes_without_dom() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const createdPolicies = [];
const trustedValues = [];
globalThis.trustedTypes = {{
  createPolicy(name, rules) {{
    createdPolicies.push(name);
    return {{ createHTML(value) {{ const safe = rules.createHTML(value); trustedValues.push(safe); return {{ toString() {{ return safe; }} }}; }} }};
  }}
}};
{WEB_RUNTIME_PREAMBLE}
const sanitized = sanitizeHtml("<script>alert(1)</script>");
const escaped = escapeHtmlToSafeHtml("<img src=x>");
const node = rawHtml(sanitized);
console.log(JSON.stringify({{ createdPolicies, trustedValues, sanitized: String(sanitized), escaped: String(escaped), rawHtml: renderToString(node) }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"createdPolicies":["tyrus-web"],"trustedValues":["&lt;script&gt;alert(1)&lt;/script&gt;","&lt;img src=x&gt;"],"sanitized":"&lt;script&gt;alert(1)&lt;/script&gt;","escaped":"&lt;img src=x&gt;","rawHtml":"&lt;script&gt;alert(1)&lt;/script&gt;"}"#
    );
}

#[test]
fn form_state_rejects_prototype_keys_and_preserves_submission_state() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"{WEB_RUNTIME_PREAMBLE}
const form = createForm('{{"name":"Ada","age":"0","__proto__":{{"polluted":true}}}}');
form("setValue", '{{"name":"Grace","age":"18","constructor":"blocked","__proto__":{{"polluted":true}}}}');
form("setValue", "not-json");
form("setError", '{{"name":"Required","prototype":"blocked"}}');
form("setTouched", "name");
form("setSubmitting", "true");
const stateBeforeReset = {{
  name: form("getValue", "name"),
  dirty: form("isDirty"),
  dangerousInitialValue: form("getValue", "__proto__"),
  dangerousUpdate: form("getValue", "constructor"),
  error: form("getError", "name"),
  valid: form("isValid"),
  touched: form("getTouched", "name"),
  submitting: form("isSubmitting"),
  prototypeUntouched: ({{}}).polluted === undefined
}};
form("touchAll");
const touchedAll = {{ name: form("getTouched", "name"), age: form("getTouched", "age") }};
form("clearErrors");
const afterClear = {{ valid: form("isValid"), touched: form("getTouched", "name") }};
form("reset");
console.log(JSON.stringify({{ stateBeforeReset, touchedAll, afterClear, reset: {{ name: form("getValue", "name"), age: form("getValue", "age"), submitting: form("isSubmitting"), touched: form("getTouched", "name") }} }}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"stateBeforeReset":{"name":"Grace","dirty":"true","dangerousInitialValue":"","dangerousUpdate":"","error":"Required","valid":"false","touched":"true","submitting":"true","prototypeUntouched":true},"touchedAll":{"name":"true","age":"true"},"afterClear":{"valid":"true","touched":"true"},"reset":{"name":"Ada","age":"0","submitting":"false","touched":"false"}}"#
    );
}

#[test]
fn form_helpers_preserve_repeated_fields_and_validate_numeric_boundaries() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"class HTMLFormElement {{}}
class File {{ constructor(name, type, size) {{ this.name = name; this.type = type; this.size = size; this.lastModified = 42; }} }}
class FormData {{
  constructor() {{}}
  forEach(callback) {{ callback("first", "tag"); callback("second", "tag"); callback("safe", "__proto__"); callback(new File("report.pdf", "application/pdf", 12), "attachment"); }}
}}
const formElement = new HTMLFormElement();
const document = {{ querySelector: () => formElement }};
{WEB_RUNTIME_PREAMBLE}
const formData = JSON.parse(getFormData("#form"));
const minZero = createFieldValidator("min", "0");
const maxZero = createFieldValidator("max", "0");
const minLengthZero = createFieldValidator("minLength", "0");
const invalidMin = createFieldValidator("min", "not-a-number");
console.log(JSON.stringify({{
  repeatedValues: formData.tag,
  safeSpecialField: formData.__proto__,
  fileMetadata: formData.attachment,
  minZeroAcceptsZero: minZero("0") === "",
  minZeroRejectsNegative: minZero("-1") !== "",
  maxZeroAcceptsZero: maxZero("0") === "",
  maxZeroRejectsPositive: maxZero("1") !== "",
  rejectsNonNumeric: minZero("abc") !== "",
  rejectsInvalidRuleParameter: invalidMin("1") !== "",
  zeroLengthBoundary: minLengthZero("") === ""
}}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"repeatedValues":["first","second"],"safeSpecialField":"safe","fileMetadata":{"name":"report.pdf","type":"application/pdf","size":12,"lastModified":42},"minZeroAcceptsZero":true,"minZeroRejectsNegative":true,"maxZeroAcceptsZero":true,"maxZeroRejectsPositive":true,"rejectsNonNumeric":true,"rejectsInvalidRuleParameter":true,"zeroLengthBoundary":true}"#
    );
}

#[test]
fn router_links_preserve_native_clicks_and_expose_accessible_active_state() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = [
            r##"let currentUrl = new URL("https://tyrus.test/start");
const pushes = [];
const browserLocation = {
  get href() { return currentUrl.href; },
  get origin() { return currentUrl.origin; },
  get protocol() { return currentUrl.protocol; },
  get pathname() { return currentUrl.pathname; },
  get search() { return currentUrl.search; },
  get hash() { return currentUrl.hash; },
  set hash(value) { currentUrl.hash = value; }
};
const window = {
  location: browserLocation,
  history: { pushState(_state, _title, to) { pushes.push(String(to)); currentUrl = new URL(to, currentUrl); } },
  addEventListener() {},
  removeEventListener() {}
};
function click(overrides = {}) {
  return { button: 0, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, ...overrides };
}
"##,
            WEB_RUNTIME_PREAMBLE,
            r##"
const callbackOrder = [];
const link = Link({ to: "/next", className: "nav-link", id: "next-link", "aria-label": "Next page", onClick: (event) => callbackOrder.push(event.defaultPrevented) }, ["Next"]);
const plainClick = click();
link.props.onClick(plainClick);
const plainNavigation = plainClick.defaultPrevented && browserLocation.pathname === "/next" && pushes.length === 1;
const nativeAttributesForwarded = link.props.id === "next-link" && link.props["aria-label"] === "Next page" && link.props.class === "nav-link";

const modifiedEvent = click({ ctrlKey: true });
Link({ to: "/modified" }).props.onClick(modifiedEvent);
const modifiedClickPreserved = !modifiedEvent.defaultPrevented && browserLocation.pathname === "/next";
const blankLink = Link({ to: "/new-tab", target: "_BLANK", rel: "opener external" });
const targetEvent = click();
blankLink.props.onClick(targetEvent);
const targetPreserved = !targetEvent.defaultPrevented && blankLink.props.rel === "external noopener";
const downloadEvent = click();
Link({ to: "/file", download: true }).props.onClick(downloadEvent);
const downloadPreserved = !downloadEvent.defaultPrevented;
const externalEvent = click();
Link({ to: "https://outside.test/page" }).props.onClick(externalEvent);
const externalPreserved = !externalEvent.defaultPrevented;
const fragmentEvent = click();
Link({ to: "/next#section" }).props.onClick(fragmentEvent);
const fragmentPreserved = !fragmentEvent.defaultPrevented;
const preventedEvent = click();
Link({ to: "/prevented", onClick: (event) => event.preventDefault() }).props.onClick(preventedEvent);
const userCanPreventNavigation = preventedEvent.defaultPrevented && browserLocation.pathname === "/next";
const callbackRunsBeforeRouter = callbackOrder[0] === false;

__tyrus_router_set_path("/docs/guide");
const nested = NavLink({ to: "/docs?tab=api", class: "nav-item", activeClass: "selected" }, ["Docs"]);
const nestedActive = nested.props.class() === "nav-item selected" && nested.props["aria-current"]() === "page";
const exact = NavLink({ to: "/docs", class: "nav-item", activeClass: "selected", exact: true }, ["Docs"]);
const exactInitiallyInactive = exact.props.class() === "nav-item" && exact.props["aria-current"]() === null;
__tyrus_router_set_path("/docs");
const exactUpdatesReactively = exact.props.class() === "nav-item selected" && exact.props["aria-current"]() === "page";
const customAriaCurrent = NavLink({ to: "/docs", "aria-current": "location" }).props["aria-current"]() === "location";

currentUrl.hash = "#/start";
__tyrus_router_set_path("/start");
const hashLink = Link({ to: "/hash-target" });
const hashHrefCorrect = hashLink.props.href === "#/hash-target";
const hashEvent = click();
hashLink.props.onClick(hashEvent);
const hashNavigation = hashEvent.defaultPrevented && browserLocation.hash === "#/hash-target";
let prefetchCount = 0;
const LazyRoute = () => null;
LazyRoute.__tyrusPrefetch = () => prefetchCount++;
Routes({}, [Route({ path: "/reports", component: LazyRoute })]);
const prefetchLink = Link({ to: "/reports", prefetch: true });
prefetchLink.props.onPointerEnter({ type: "pointerenter" });
const optInPrefetchWorks = prefetchCount === 1 && prefetchLink.props.prefetch === undefined;
prefetchLink.props.onFocus({ type: "focus" });
const focusPrefetchWorks = prefetchCount === 2;
NavLink({ to: "/reports", prefetch: true }).props.onPointerEnter({ type: "pointerenter" });
const navLinkPrefetchWorks = prefetchCount === 3;
Link({ to: "/reports" }).props.onPointerEnter?.({ type: "pointerenter" });
const prefetchIsOptIn = prefetchCount === 3;

console.log(JSON.stringify({ plainNavigation, nativeAttributesForwarded, modifiedClickPreserved, targetPreserved, downloadPreserved, externalPreserved, fragmentPreserved, userCanPreventNavigation, callbackRunsBeforeRouter, nestedActive, exactInitiallyInactive, exactUpdatesReactively, customAriaCurrent, hashHrefCorrect, hashNavigation, optInPrefetchWorks, focusPrefetchWorks, navLinkPrefetchWorks, prefetchIsOptIn }));
"##,
        ]
        .join("\n");
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"plainNavigation":true,"nativeAttributesForwarded":true,"modifiedClickPreserved":true,"targetPreserved":true,"downloadPreserved":true,"externalPreserved":true,"fragmentPreserved":true,"userCanPreventNavigation":true,"callbackRunsBeforeRouter":true,"nestedActive":true,"exactInitiallyInactive":true,"exactUpdatesReactively":true,"customAriaCurrent":true,"hashHrefCorrect":true,"hashNavigation":true,"optInPrefetchWorks":true,"focusPrefetchWorks":true,"navLinkPrefetchWorks":true,"prefetchIsOptIn":true}"#
    );
}

#[test]
fn click_away_respects_composed_paths_and_focus_trap_restores_focus() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"const window = {{ location: {{ pathname: "/", search: "", hash: "" }}, history: {{ pushState() {{}} }}, addEventListener() {{}}, removeEventListener() {{}} }};
const clickListeners = new Set();
const inside = {{ contains(target) {{ return target === this || target.parent === this; }} }};
const outside = {{}};
const previousFocus = {{ isConnected: true, focus() {{ document.activeElement = this; }} }};
const first = {{ focus() {{ document.activeElement = this; }} }};
const last = {{ focus() {{ document.activeElement = this; }} }};
let focusables = [first, last];
const trapListeners = new Map();
const attributes = new Set();
const container = {{
  addEventListener(name, callback) {{ trapListeners.set(name, callback); }},
  removeEventListener(name, callback) {{ if (trapListeners.get(name) === callback) trapListeners.delete(name); }},
  querySelectorAll() {{ return focusables; }},
  hasAttribute(name) {{ return attributes.has(name); }},
  setAttribute(name) {{ attributes.add(name); }},
  removeAttribute(name) {{ attributes.delete(name); }},
  focus() {{ document.activeElement = this; }}
}};
const document = {{
  activeElement: previousFocus,
  querySelector(selector) {{ return selector === "#inside" ? inside : (selector === "#trap" ? container : null); }},
  addEventListener(name, callback) {{ if (name === "click") clickListeners.add(callback); }},
  removeEventListener(name, callback) {{ if (name === "click") clickListeners.delete(callback); }}
}};
{WEB_RUNTIME_PREAMBLE}
let clickAwayCount = 0;
const disposeClickAway = createClickAwayListener("#inside", () => clickAwayCount++);
for (const listener of clickListeners) listener({{ target: outside, composedPath: () => [outside] }});
for (const listener of clickListeners) listener({{ target: outside, composedPath: () => [outside, inside] }});
for (const listener of clickListeners) listener({{ target: {{ parent: inside }} }});
disposeClickAway();
const clickAwayCountCorrect = clickAwayCount === 1 && clickListeners.size === 0;
const disposeTrap = createFocusTrapContainer("#trap");
const initialFocusIsInside = document.activeElement === first;
const preventable = () => ({{ prevented: false, preventDefault() {{ this.prevented = true; }} }});
document.activeElement = first;
const shiftAtFirst = preventable();
trapListeners.get("keydown")({{ ...shiftAtFirst, key: "Tab", shiftKey: true }});
const shiftWrapsToLast = document.activeElement === last;
document.activeElement = outside;
const outsideTab = preventable();
trapListeners.get("keydown")({{ ...outsideTab, key: "Tab", shiftKey: false }});
const outsideFocusReturnsInside = document.activeElement === first;
disposeTrap();
const focusRestored = document.activeElement === previousFocus;
focusables = [];
const disposeEmptyTrap = createFocusTrapContainer("#trap");
const emptyTrapIsFocusable = document.activeElement === container && attributes.has("tabindex");
disposeEmptyTrap();
console.log(JSON.stringify({{
  clickAwayCountCorrect,
  initialFocusIsInside,
  shiftWrapsToLast,
  outsideFocusReturnsInside,
  focusRestored,
  emptyTrapIsFocusable,
  temporaryTabIndexRemoved: !attributes.has("tabindex")
}}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"clickAwayCountCorrect":true,"initialFocusIsInside":true,"shiftWrapsToLast":true,"outsideFocusReturnsInside":true,"focusRestored":true,"emptyTrapIsFocusable":true,"temporaryTabIndexRemoved":true}"#
    );
}

#[test]
fn long_press_cancels_on_movement_and_cleans_up_owned_listeners() {
    let mut child = match Command::new("node")
        .args(["--input-type=module"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("failed to start Node.js: {error}"),
    };
    let script = format!(
        r##"let nextTimer = 1;
const timers = new Map();
const window = {{
  location: {{ pathname: "/", search: "", hash: "" }},
  history: {{ pushState() {{}} }},
  addEventListener() {{}},
  removeEventListener() {{}},
  setTimeout(callback, delay) {{
  const id = nextTimer++;
  timers.set(id, {{ callback, delay }});
  return id;
  }},
  clearTimeout(id) {{ timers.delete(id); }}
}};
const listeners = new Map();
const element = {{
  addEventListener(name, callback) {{ listeners.set(name, callback); }},
  removeEventListener(name, callback) {{ if (listeners.get(name) === callback) listeners.delete(name); }}
}};
const document = {{ querySelector(selector) {{ return selector === "#target" ? element : null; }} }};
{WEB_RUNTIME_PREAMBLE}
let fired = 0;
let dispose;
createRoot((release) => {{
  dispose = release;
  createLongPressListener("#target", 0, () => fired++);
}});
listeners.get("mousedown")();
const zeroDelayWasPreserved = [...timers.values()][0].delay === 0;
const firstTimer = [...timers.entries()][0];
timers.delete(firstTimer[0]);
firstTimer[1].callback();
listeners.get("touchstart")();
const movedTouchTimer = [...timers.keys()][0];
listeners.get("touchmove")();
const movementCancelledTouch = !timers.has(movedTouchTimer);
listeners.get("touchstart")();
const cancelledTouchTimer = [...timers.keys()][0];
listeners.get("touchcancel")();
const touchCancelClearedTimer = !timers.has(cancelledTouchTimer);
dispose();
console.log(JSON.stringify({{
  zeroDelayWasPreserved,
  fired,
  movementCancelledTouch,
  touchCancelClearedTimer,
  listenersRemoved: listeners.size === 0
}}));
"##
    );
    child
        .stdin
        .take()
        .expect("stdin should be available")
        .write_all(script.as_bytes())
        .expect("runtime test script should be written");
    let output = child.wait_with_output().expect("Node.js should finish");
    assert!(
        output.status.success(),
        "runtime test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        r#"{"zeroDelayWasPreserved":true,"fired":1,"movementCancelledTouch":true,"touchCancelClearedTimer":true,"listenersRemoved":true}"#
    );
}

#[test]
fn web_emitter_preserves_try_catch_and_finally_bodies() {
    let source = r#"async function load(): Promise<void> {
    try {
        await fetchData();
        setLoading(false);
    } catch (error: Error) {
        setLoading(false);
        report(error.message);
    } finally {
        finish();
    }
}"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        HashMap::new(),
        std::path::Path::new("."),
    );
    emitter.emit_program(&program);

    assert!(emitter.output.contains("await fetchData()"));
    assert!(emitter.output.contains("setLoading(false);"));
    assert!(emitter.output.contains("} catch (error) {"));
    assert!(emitter.output.contains("report(error.message);"));
    assert!(emitter.output.contains("} finally {"));
    assert!(emitter.output.contains("finish();"));
}

#[test]
fn web_emitter_unwraps_result_onfail_values() {
    let source = r#"async function load(): Promise<void> {
    const data: string = await fetchData() onfail {
        report(data.message);
        return;
    };
    consume(data);
}"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        HashMap::new(),
        std::path::Path::new("."),
    );
    emitter.emit_program(&program);

    assert!(emitter.output.contains("const __tyrus_result_at_"));
    assert!(emitter.output.contains(".tag === 1"));
    assert!(emitter.output.contains("const data = __tyrus_result_at_"));
    assert!(emitter.output.contains(".error;"));
    assert!(emitter.output.contains("report(data.message);"));
    assert!(emitter.output.contains("const data = __tyrus_result_at_"));
    assert!(emitter.output.contains(".value;"));
    assert!(emitter.output.contains("consume(data);"));
}

#[test]
fn web_emitter_preserves_resource_status_property_access() {
    let source = r#"const [profile] = resource((signal: unknown): Promise<string> => loadProfile(signal));
print(profile.status);
print(profile.loading);
print(profile.error);
const props = { onClick: profile.cancel };"#;
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        HashMap::new(),
        std::path::Path::new("."),
    );
    emitter.emit_program(&program);

    assert!(emitter.output.contains("profile.status"));
    assert!(emitter.output.contains("profile.loading"));
    assert!(emitter.output.contains("profile.error"));
    assert!(emitter.output.contains("onClick: profile.cancel"));
    assert!(!emitter.output.contains("profile().cancel"));
}

#[test]
fn web_emitter_inlines_only_explicit_public_environment_values() {
    let source = "print(process.env.TYRUS_PUBLIC_API_URL);";
    let tokens = tyrus_core::lexer::lex(source).expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");
    let public_env = vec![(
        "TYRUS_PUBLIC_API_URL".to_string(),
        Expr::synthetic(ExprKind::StrLit("https://api.example.test".to_string())),
    )];
    let public_env = public_env
        .into_iter()
        .map(|(name, value)| (name, emit_env_literal(&value).unwrap()))
        .collect();
    let mut emitter = WebEmitter::new(
        HashMap::new(),
        String::new(),
        public_env,
        std::path::Path::new("."),
    );
    emitter.emit_program(&program);

    assert!(
        emitter
            .output
            .contains("print(\"https://api.example.test\")")
    );
    assert!(!emitter.output.contains("process.env"));
}

#[test]
fn web_bundle_rejects_private_environment_access() {
    let tokens =
        tyrus_core::lexer::lex("print(process.env.PRIVATE_TOKEN);").expect("source should lex");
    let program = tyrus_core::parser::Parser::new(tokens)
        .parse_program()
        .expect("source should parse");

    let error = emit_web_bundle(&program, std::path::Path::new("target/test-web-env"), &[])
        .expect_err("private environment values must not enter browser bundles");
    assert!(error.contains("private `process.env` variables"));
}
