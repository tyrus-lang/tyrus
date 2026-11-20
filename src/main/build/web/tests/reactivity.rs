use super::*;

#[test]
fn transitions_track_concurrent_tasks_and_normalize_thenables() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const deferred = () => {{
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {{ resolve = res; reject = rej; }});
  return {{ promise, resolve, reject }};
}};
const first = deferred();
const second = deferred();
const firstTask = startTransition(() => first.promise);
const secondTask = startTransition(() => second.promise);
const globalPendingDuringBoth = isGlobalPending();
first.resolve("first");
await firstTask;
const globalPendingAfterFirst = isGlobalPending();
second.reject(new Error("second failed"));
let rejection;
try {{ await secondTask; }} catch (error) {{ rejection = error.message; }}
const globalPendingAfterBoth = isGlobalPending();
const [localPending, run] = transition();
const localFirst = deferred();
const localSecond = deferred();
const localFirstTask = run(() => ({{ then: (resolve) => localFirst.promise.then(resolve) }}));
const localSecondTask = run(() => localSecond.promise);
const localPendingDuringBoth = localPending();
localFirst.resolve("local first");
await localFirstTask;
const localPendingAfterFirst = localPending();
localSecond.resolve("local second");
await localSecondTask;
const localPendingAfterBoth = localPending();
let syncError;
try {{ await run(() => {{ throw new Error("sync failed"); }}); }} catch (error) {{ syncError = error.message; }}
console.log(JSON.stringify({{
  globalPendingDuringBoth, globalPendingAfterFirst, globalPendingAfterBoth,
  localPendingDuringBoth, localPendingAfterFirst, localPendingAfterBoth,
  rejection, syncError
}}));
"#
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
        r#"{"globalPendingDuringBoth":true,"globalPendingAfterFirst":true,"globalPendingAfterBoth":false,"localPendingDuringBoth":true,"localPendingAfterFirst":true,"localPendingAfterBoth":false,"rejection":"second failed","syncError":"sync failed"}"#
    );
}

#[test]
fn browser_transitions_yield_once_and_skip_callbacks_after_owner_disposal() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const timers = new Map();
let nextTimer = 1;
globalThis.window = {{
  setTimeout(callback) {{ const id = nextTimer++; timers.set(id, callback); return id; }},
  clearTimeout(id) {{ timers.delete(id); }}
}};
const flushTimers = () => {{ const callbacks = [...timers.values()]; timers.clear(); for (const callback of callbacks) callback(); }};
const [pending, run] = transition();
let called = false;
const task = run(() => {{ called = true; }});
const pendingBeforeDispatch = pending();
const calledBeforeDispatch = called;
flushTimers();
await task;
let scheduledRejection;
const rejectedTask = run(() => Promise.reject(new Error("scheduled failure")));
flushTimers();
try {{ await rejectedTask; }} catch (error) {{ scheduledRejection = error.message; }}
let cleanupRan = false;
let disposeTransitionOwner;
const ownerTask = createRoot(dispose => {{
  disposeTransitionOwner = dispose;
  return startTransition(() => onCleanup(() => cleanupRan = true));
}});
flushTimers();
await ownerTask;
disposeTransitionOwner();
let disposedCallbackRan = false;
const cancelledTask = createRoot(dispose => {{
  const result = startTransition(() => disposedCallbackRan = true);
  dispose();
  return result;
}});
await cancelledTask;
console.log(JSON.stringify({{
  pendingBeforeDispatch, calledBeforeDispatch, calledAfterDispatch: called,
  scheduledRejection, cleanupRan, disposedCallbackRan, pendingAfterCompletion: pending()
}}));
"#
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
        r#"{"pendingBeforeDispatch":true,"calledBeforeDispatch":false,"calledAfterDispatch":true,"scheduledRejection":"scheduled failure","cleanupRan":true,"disposedCallbackRan":false,"pendingAfterCompletion":false}"#
    );
}

#[test]
fn create_root_registers_cleanups_after_await_without_crossing_owners() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const deferred = () => {{ let resolve; const promise = new Promise(done => resolve = done); return {{ promise, resolve }}; }};
const firstWork = deferred();
const secondWork = deferred();
const cleanups = [];
let disposeFirst;
let disposeSecond;
const firstTask = createRoot((dispose, registerCleanup) => {{
  disposeFirst = dispose;
  return (async () => {{ await firstWork.promise; registerCleanup(() => cleanups.push("first")); }})();
}});
const secondTask = createRoot((dispose, registerCleanup) => {{
  disposeSecond = dispose;
  return (async () => {{ await secondWork.promise; registerCleanup(() => cleanups.push("second")); }})();
}});
disposeFirst();
firstWork.resolve();
await firstTask;
const disposedOwnerCleanupRanImmediately = cleanups.join(",") === "first";
secondWork.resolve();
await secondTask;
disposeSecond();
const independentOwnerCleanupRanOnDisposal = cleanups.join(",") === "first,second";
let cleanupAfterFailureRan = false;
const disposeWithFailure = createRoot((dispose, registerCleanup) => {{
  registerCleanup(() => {{ throw new Error("cleanup failure"); }});
  registerCleanup(() => cleanupAfterFailureRan = true);
  return dispose;
}});
disposeWithFailure();
const legacyDispose = createRoot(dispose => dispose);
legacyDispose();
console.log(JSON.stringify({{ disposedOwnerCleanupRanImmediately, independentOwnerCleanupRanOnDisposal, cleanupFailureDoesNotSkipEarlierCleanup: cleanupAfterFailureRan, legacyCallbackStillWorks: typeof legacyDispose === "function" }}));
"#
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
        r#"{"disposedOwnerCleanupRanImmediately":true,"independentOwnerCleanupRanOnDisposal":true,"cleanupFailureDoesNotSkipEarlierCleanup":true,"legacyCallbackStillWorks":true}"#
    );
}

#[test]
fn resource_ignores_stale_results_and_results_after_owner_disposal() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const deferred = () => {{
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {{ resolve = res; reject = rej; }});
  return {{ promise, resolve, reject }};
}};
const requests = [];
const signals = [];
let unhandledRejections = 0;
process.on("unhandledRejection", () => {{ unhandledRejections += 1; }});
let read;
let reload;
const dispose = createRoot((disposeRoot) => {{
  [read, reload] = resource((signal) => {{
    const request = deferred();
    requests.push(request);
    signals.push(signal);
    return request.promise;
  }});
  return disposeRoot;
}});
const obsolete = requests[0];
reload();
const firstAbortedAfterReload = signals[0].aborted;
requests[1].resolve("latest");
await Promise.resolve();
obsolete.reject(new Error("obsolete"));
await Promise.resolve();
const valueAfterRace = read();
const pendingAfterRace = read.loading;
reload();
const secondAbortedAfterReload = signals[1].aborted;
requests[2].reject(new Error("current failure"));
await Promise.resolve();
const currentFailure = read.error && read.error.message;
const pendingAfterFailure = read.loading;
reload();
dispose();
const thirdAbortedAfterDispose = signals[3].aborted;
requests[3].resolve("after-dispose");
await Promise.resolve();
const fetchOptions = [];
globalThis.window = {{
  fetch: async (_url, options) => {{
    fetchOptions.push(options);
    return {{ ok: true, json: async () => "ok", text: async () => "ok" }};
  }}
}};
const forwardedSignal = new AbortController().signal;
const getValue = await fetchJson("/resource", forwardedSignal);
const postValue = await postJson("/resource", {{ value: 1 }}, forwardedSignal);
const putValue = await putJson("/resource", {{ value: 2 }}, forwardedSignal);
const patchValue = await patchJson("/resource", {{ value: 3 }}, forwardedSignal);
const deleteValue = await deleteJson("/resource", forwardedSignal);
const textValue = await fetchText("/resource", forwardedSignal);
window.fetch = async () => ({{ ok: false, status: 503, statusText: "Unavailable" }});
const httpFailure = await fetchJson("/unavailable");
const putHttpFailure = await putJson("/unavailable", {{ value: 1 }});
const textHttpFailure = await fetchText("/unavailable");
window.fetch = async () => {{ throw new Error("offline"); }};
const networkFailure = await postJson("/offline", {{ value: 1 }});
window.fetch = async () => ({{ ok: true, json: async () => {{ throw new Error("invalid json"); }} }});
const jsonFailure = await fetchJson("/invalid-json");
const circular = {{}};
circular.self = circular;
const serializationFailure = await postJson("/circular", circular);
window.fetch = async () => {{ throw Object.assign(new Error("aborted"), {{ name: "AbortError" }}); }};
const abortedFailure = await fetchJson("/aborted");
console.log(JSON.stringify({{
  valueAfterRace,
  errorAfterRace: read.error === null,
  pendingAfterRace,
  currentFailure,
  pendingAfterFailure,
  firstAbortedAfterReload,
  secondAbortedAfterReload,
  thirdAbortedAfterDispose,
  fetchJsonForwardsSignal: fetchOptions[0].signal === forwardedSignal,
  postJsonForwardsSignal: fetchOptions[1].signal === forwardedSignal,
  putJsonForwardsSignal: fetchOptions[2].signal === forwardedSignal,
  patchJsonForwardsSignal: fetchOptions[3].signal === forwardedSignal,
  deleteJsonForwardsSignal: fetchOptions[4].signal === forwardedSignal,
  fetchTextForwardsSignal: fetchOptions[5].signal === forwardedSignal,
  fetchHelpersReturnResult: getValue.tag === 0 && getValue.value === "ok" && postValue.tag === 0 && postValue.value === "ok" && putValue.tag === 0 && patchValue.tag === 0 && deleteValue.tag === 0 && textValue.tag === 0 && textValue.value === "ok",
  httpFailure: httpFailure.tag === 1 && httpFailure.error.code === "ERR_WEB_FETCH_HTTP",
  putHttpFailure: putHttpFailure.tag === 1 && putHttpFailure.error.code === "ERR_WEB_PUT_HTTP",
  textHttpFailure: textHttpFailure.tag === 1 && textHttpFailure.error.code === "ERR_WEB_TEXT_HTTP",
  networkFailure: networkFailure.tag === 1 && networkFailure.error.code === "ERR_WEB_POST_REQUEST",
  jsonFailure: jsonFailure.tag === 1 && jsonFailure.error.code === "ERR_WEB_FETCH_JSON",
  serializationFailure: serializationFailure.tag === 1 && serializationFailure.error.code === "ERR_WEB_POST_SERIALIZE",
  abortedFailure: abortedFailure.tag === 1 && abortedFailure.error.code === "ERR_WEB_FETCH_ABORTED",
  valueAfterDispose: read(),
  unhandledRejections
}}));
"#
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
        r#"{"valueAfterRace":"latest","errorAfterRace":true,"pendingAfterRace":false,"currentFailure":"current failure","pendingAfterFailure":false,"firstAbortedAfterReload":true,"secondAbortedAfterReload":false,"thirdAbortedAfterDispose":true,"fetchJsonForwardsSignal":true,"postJsonForwardsSignal":true,"putJsonForwardsSignal":true,"patchJsonForwardsSignal":true,"deleteJsonForwardsSignal":true,"fetchTextForwardsSignal":true,"fetchHelpersReturnResult":true,"httpFailure":true,"putHttpFailure":true,"textHttpFailure":true,"networkFailure":true,"jsonFailure":true,"serializationFailure":true,"abortedFailure":true,"valueAfterDispose":"latest","unhandledRejections":0}"#
    );
}

#[test]
fn create_task_enforces_latest_parallel_queue_cancel_and_owner_disposal() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const deferred = () => {{ let resolve; const promise = new Promise(done => resolve = done); return {{ promise, resolve }}; }};
const flush = async () => {{ await Promise.resolve(); await Promise.resolve(); await Promise.resolve(); }};
const latestRequests = [];
const latest = createTask((signal) => {{ const request = deferred(); latestRequests.push({{ signal, ...request }}); return request.promise; }});
latest.run();
await flush();
latest.run();
await flush();
const latestAbortedOld = latestRequests[0].signal.aborted;
latestRequests[1].resolve({{ tag: 0, value: 2 }});
latestRequests[0].resolve({{ tag: 0, value: 1 }});
await flush();
const latestState = latest.status === "success" && latest.value === 2 && !latest.pending;
const failureTask = createTask(() => Promise.resolve({{ tag: 1, error: {{ code: "ERR_TEST" }} }}));
failureTask.run();
await flush();
const resultFailureIsTyped = failureTask.status === "failure" && failureTask.error.code === "ERR_TEST" && failureTask.exception === undefined;
const parallelRequests = [];
const parallel = createTask((signal) => {{ const request = deferred(); parallelRequests.push({{ signal, ...request }}); return request.promise; }}, "parallel");
parallel.run();
parallel.run();
await flush();
parallelRequests[1].resolve({{ tag: 0, value: 20 }});
await flush();
const parallelKeepsOlderWorkPending = parallel.pending && parallel.value === 20;
parallelRequests[0].resolve({{ tag: 0, value: 10 }});
await flush();
const parallelIgnoresObsoleteCompletion = !parallel.pending && parallel.value === 20;
const queueRequests = [];
const queued = createTask((signal) => {{ const request = deferred(); queueRequests.push({{ signal, ...request }}); return request.promise; }}, "queue");
queued.run();
queued.run();
await flush();
const queueIsSerial = queueRequests.length === 1 && queued.pending;
queueRequests[0].resolve({{ tag: 0, value: 30 }});
await flush();
const queueStartedNext = queueRequests.length === 2;
queueRequests[1].resolve({{ tag: 0, value: 40 }});
await flush();
const queueCommitsLastQueued = queued.status === "success" && queued.value === 40 && !queued.pending;
const cancelRequests = [];
const cancellable = createTask((signal) => {{ const request = deferred(); cancelRequests.push({{ signal, ...request }}); return request.promise; }});
cancellable.run();
await flush();
cancellable.cancel();
cancelRequests[0].resolve({{ tag: 0, value: 50 }});
await flush();
const cancelInvalidatesLateResults = cancelRequests[0].signal.aborted && cancellable.status === "cancelled" && !cancellable.pending && cancellable.value === undefined;
let disposeTask;
let disposeSignal;
const ownerTask = createRoot((dispose) => {{
  disposeTask = createTask((signal) => {{ disposeSignal = signal; return new Promise(() => {{}}); }});
  disposeTask.run();
  return dispose;
}});
await flush();
ownerTask();
const disposalAbortsTask = disposeSignal.aborted && !disposeTask.pending;
let componentSignal;
const componentTask = createTask((signal) => new Promise(() => componentSignal = signal));
let disposeComponent;
const componentChildren = createRoot((dispose) => {{
  disposeComponent = dispose;
  return Task({{ task: componentTask }}, ["task child"]);
}});
await flush();
const taskComponentStartsIdleHandle = componentChildren[0] === "task child" && componentTask.status === "pending";
disposeComponent();
const taskComponentCancelsOnOwnerDisposal = componentSignal.aborted && componentTask.status === "cancelled";
let invalidConcurrencyRejected = false;
try {{ createTask(() => Promise.resolve({{ tag: 0, value: 1 }}), "sometimes"); }} catch (_) {{ invalidConcurrencyRejected = true; }}
console.log(JSON.stringify({{ latestAbortedOld, latestState, resultFailureIsTyped, parallelKeepsOlderWorkPending, parallelIgnoresObsoleteCompletion, queueIsSerial, queueStartedNext, queueCommitsLastQueued, cancelInvalidatesLateResults, disposalAbortsTask, taskComponentStartsIdleHandle, taskComponentCancelsOnOwnerDisposal, invalidConcurrencyRejected }}));
"#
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
        r#"{"latestAbortedOld":true,"latestState":true,"resultFailureIsTyped":true,"parallelKeepsOlderWorkPending":true,"parallelIgnoresObsoleteCompletion":true,"queueIsSerial":true,"queueStartedNext":true,"queueCommitsLastQueued":true,"cancelInvalidatesLateResults":true,"disposalAbortsTask":true,"taskComponentStartsIdleHandle":true,"taskComponentCancelsOnOwnerDisposal":true,"invalidConcurrencyRejected":true}"#
    );
}

#[test]
fn resource_manual_cancel_is_terminal_and_can_be_refetched() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const requests = [];
let read;
let refetch;
const dispose = createRoot((disposeRoot) => {{
  [read, refetch] = resource((signal) => new Promise((resolve) => requests.push({{ signal, resolve }})), "cached");
  return disposeRoot;
}});
read.cancel();
const cancelled = read.status === "cancelled" && !read.loading && read() === "cached" && requests[0].signal.aborted;
requests[0].resolve("stale");
await Promise.resolve();
await Promise.resolve();
const staleValueIgnored = read() === "cached" && read.status === "cancelled";
read.cancel();
const repeatedCancelIsIdempotent = requests[0].signal.aborted;
refetch();
const refetchRestarts = requests.length === 2 && read.status === "pending" && read.loading;
requests[1].resolve("fresh");
await Promise.resolve();
await Promise.resolve();
const resultCommitted = read() === "fresh" && read.status === "success";
dispose();
console.log(JSON.stringify({{ cancelled, staleValueIgnored, repeatedCancelIsIdempotent, refetchRestarts, resultCommitted }}));
"#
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
        r#"{"cancelled":true,"staleValueIgnored":true,"repeatedCancelIsIdempotent":true,"refetchRestarts":true,"resultCommitted":true}"#
    );
}

#[test]
fn resource_exposes_pending_success_and_error_states_across_refetch() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const requests = [];
let read;
let refetch;
const dispose = createRoot((disposeRoot) => {{
  [read, refetch] = resource(() => new Promise((resolve, reject) => requests.push({{ resolve, reject }})), "cached");
  return disposeRoot;
}});
const initial = {{ status: read.status, loading: read.loading, value: read(), error: read.error }};
requests[0].resolve("first");
await Promise.resolve();
await Promise.resolve();
const loaded = {{ status: read.status, loading: read.loading, value: read(), error: read.error }};
refetch();
const refreshing = {{ status: read.status, loading: read.loading, value: read() }};
requests[1].reject(new Error("offline"));
await Promise.resolve();
await Promise.resolve();
const failed = {{ status: read.status, loading: read.loading, value: read(), error: read.error.message }};
dispose();
console.log(JSON.stringify({{ initial, loaded, refreshing, failed }}));
"#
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
        r#"{"initial":{"status":"pending","loading":true,"value":"cached","error":null},"loaded":{"status":"success","loading":false,"value":"first","error":null},"refreshing":{"status":"pending","loading":true,"value":"first"},"failed":{"status":"error","loading":false,"value":"first","error":"offline"}}"#
    );
}

#[test]
fn resource_mutate_cancels_pending_work_and_commits_a_successful_value() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
const requests = [];
let read;
let refetch;
const dispose = createRoot((disposeRoot) => {{
  [read, refetch] = resource((signal) => new Promise((resolve, reject) => requests.push({{ signal, resolve, reject }})), "cached");
  return disposeRoot;
}});
requests[0].reject(new Error("offline"));
await Promise.resolve();
await Promise.resolve();
const failedBeforeMutation = read.status === "error" && read.error.message === "offline";
refetch();
const pendingBeforeMutation = read.status === "pending" && read.loading;
read.mutate("local");
const committedMutation = read.status === "success" && !read.loading && read.error === null && read() === "local";
const activeRequestAborted = requests[1].signal.aborted;
requests[1].resolve("stale");
await Promise.resolve();
await Promise.resolve();
const staleResultIgnored = read() === "local";
refetch();
const refetchAfterMutation = requests.length === 3 && read.status === "pending" && read() === "local";
requests[2].resolve("fresh");
await Promise.resolve();
await Promise.resolve();
const latestResultApplied = read.status === "success" && read() === "fresh";
dispose();
read.mutate("after-dispose");
const mutationAfterDisposeIgnored = read() === "fresh";
console.log(JSON.stringify({{ failedBeforeMutation, pendingBeforeMutation, committedMutation, activeRequestAborted, staleResultIgnored, refetchAfterMutation, latestResultApplied, mutationAfterDisposeIgnored }}));
"#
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
        r#"{"failedBeforeMutation":true,"pendingBeforeMutation":true,"committedMutation":true,"activeRequestAborted":true,"staleResultIgnored":true,"refetchAfterMutation":true,"latestResultApplied":true,"mutationAfterDisposeIgnored":true}"#
    );
}

#[test]
fn suspense_tracks_late_promises_and_disposes_fallback_and_content_owners() {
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
        r##"
class Node {{
  constructor(name, text = "", type = 1) {{ this.nodeName = name; this.nodeValue = text; this.nodeType = type; this.childNodes = []; this.parentNode = null; this.listeners = {{}}; this.style = {{}}; this.classList = {{ toggle() {{}} }}; }}
  appendChild(node) {{ if (node.nodeType === 11) {{ for (const child of [...node.childNodes]) this.appendChild(child); node.childNodes = []; return node; }} if (node.parentNode) node.parentNode.removeChild(node); this.childNodes.push(node); node.parentNode = this; return node; }}
  replaceChildren(...nodes) {{ for (const child of this.childNodes) child.parentNode = null; this.childNodes = []; for (const node of nodes) this.appendChild(node); }}
  replaceChild(next, old) {{ const index = this.childNodes.indexOf(old); if (index >= 0) {{ this.childNodes[index] = next; old.parentNode = null; next.parentNode = this; }} return old; }}
  removeChild(node) {{ const index = this.childNodes.indexOf(node); if (index >= 0) this.childNodes.splice(index, 1); node.parentNode = null; return node; }}
  addEventListener(name, handler) {{ this.listeners[name] = handler; }}
  dispatch(name) {{ return this.listeners[name] && this.listeners[name]({{ type: name, target: this }}); }}
  setAttribute() {{}} removeAttribute() {{}}
  get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.childNodes.map(child => child.textContent).join(""); }}
}}
const container = new Node("root");
const document = {{ querySelector() {{ return container; }}, createElement(name) {{ return new Node(name); }}, createTextNode(text) {{ return new Node("#text", String(text), 3); }}, createDocumentFragment() {{ return new Node("#fragment", "", 11); }} }};
const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:", search: "" }}, history: {{ pushState() {{}} }}, addEventListener() {{}}, removeEventListener() {{}} }};
{WEB_RUNTIME_PREAMBLE}
const deferred = () => {{ let resolve; const promise = new Promise(done => resolve = done); return {{ promise, resolve }}; }};
const eventWork = deferred();
const mountWork = deferred();
const effectWork = deferred();
let fallbackCleanups = 0;
let contentCleanups = 0;
const Fallback = () => {{ onCleanup(() => fallbackCleanups++); return h("p", {{}}, "waiting"); }};
const Content = () => {{ const [effectStarted, setEffectStarted] = signal(false); onCleanup(() => contentCleanups++); effect(() => effectStarted() ? effectWork.promise : undefined); onMount(() => mountWork.promise); return h("button", {{ onClick: () => {{ setEffectStarted(true); return eventWork.promise; }} }}, "ready"); }};
const unmount = mount(container, Suspense({{ fallback: Fallback }}, [h(Content, {{}})]));
const initialContentVisible = container.textContent === "ready";
container.childNodes[0].childNodes[0].childNodes[0].dispatch("click");
const fallbackVisibleAfterEventPromise = container.textContent === "waiting";
await Promise.resolve();
eventWork.resolve();
await Promise.resolve();
await Promise.resolve();
mountWork.resolve();
await Promise.resolve();
await Promise.resolve();
const fallbackRemainsWhileEffectWorkPending = container.textContent === "waiting";
effectWork.resolve();
await Promise.resolve();
await Promise.resolve();
const contentRestored = container.textContent === "ready";
const fallbackDisposed = fallbackCleanups;
unmount();
console.log(JSON.stringify({{ initialContentVisible, fallbackVisibleAfterEventPromise, fallbackRemainsWhileEffectWorkPending, contentRestored, fallbackDisposed, contentDisposed: contentCleanups }}));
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
        r#"{"initialContentVisible":true,"fallbackVisibleAfterEventPromise":true,"fallbackRemainsWhileEffectWorkPending":true,"contentRestored":true,"fallbackDisposed":1,"contentDisposed":1}"#
    );
}

#[test]
fn nested_suspense_boundaries_track_and_restore_their_own_content() {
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
        r##"
class Node {{
  constructor(name, text = "", type = 1) {{ this.nodeName = name; this.nodeValue = text; this.nodeType = type; this.childNodes = []; this.parentNode = null; this.listeners = {{}}; this.style = {{}}; this.classList = {{ toggle() {{}} }}; }}
  appendChild(node) {{ if (node.nodeType === 11) {{ for (const child of [...node.childNodes]) this.appendChild(child); node.childNodes = []; return node; }} if (node.parentNode) node.parentNode.removeChild(node); this.childNodes.push(node); node.parentNode = this; return node; }}
  replaceChildren(...nodes) {{ for (const child of this.childNodes) child.parentNode = null; this.childNodes = []; for (const node of nodes) this.appendChild(node); }}
  replaceChild(next, old) {{ const index = this.childNodes.indexOf(old); if (index >= 0) {{ this.childNodes[index] = next; old.parentNode = null; next.parentNode = this; }} return old; }}
  removeChild(node) {{ const index = this.childNodes.indexOf(node); if (index >= 0) this.childNodes.splice(index, 1); node.parentNode = null; return node; }}
  setAttribute() {{}} removeAttribute() {{}}
  get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.childNodes.map(child => child.textContent).join(""); }}
}}
const container = new Node("root");
const document = {{ querySelector() {{ return container; }}, createElement(name) {{ return new Node(name); }}, createTextNode(text) {{ return new Node("#text", String(text), 3); }}, createDocumentFragment() {{ return new Node("#fragment", "", 11); }} }};
{WEB_RUNTIME_PREAMBLE}
const deferred = () => {{ let resolve; const promise = new Promise(done => resolve = done); return {{ promise, resolve }}; }};
const outerWork = deferred();
const innerWork = deferred();
const OuterPending = () => h("p", {{}}, "outer pending");
const InnerPending = () => h("i", {{}}, "inner pending");
const InnerContent = () => {{ resource(() => innerWork.promise); return h("b", {{}}, "inner ready"); }};
const OuterContent = () => {{
  resource(() => outerWork.promise);
  return h("main", {{}}, [
    h("span", {{}}, "shell"),
    Suspense({{ fallback: InnerPending }}, [h(InnerContent, {{}})])
  ]);
}};
const unmount = mount(container, Suspense({{ fallback: OuterPending }}, [h(OuterContent, {{}})]));
const outerFallbackInitiallyVisible = container.textContent === "outer pending";
outerWork.resolve("outer");
await Promise.resolve(); await Promise.resolve(); await Promise.resolve();
const innerFallbackVisibleAfterOuterSettles = container.textContent === "shellinner pending";
innerWork.resolve("inner");
await Promise.resolve(); await Promise.resolve(); await Promise.resolve();
const nestedContentRestored = container.textContent === "shellinner ready";
unmount();
console.log(JSON.stringify({{ outerFallbackInitiallyVisible, innerFallbackVisibleAfterOuterSettles, nestedContentRestored }}));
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
        r#"{"outerFallbackInitiallyVisible":true,"innerFallbackVisibleAfterOuterSettles":true,"nestedContentRestored":true}"#
    );
}

#[test]
fn render_to_string_serializes_suspense_without_waiting_for_resources() {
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
        r#"{WEB_RUNTIME_PREAMBLE}
let resolveWork;
const work = new Promise(resolve => resolveWork = resolve);
const Content = () => {{
  const [value] = resource(() => work);
  return h("p", {{}}, value() ?? "pending");
}};
const html = renderToString(Suspense({{ fallback: h("p", {{}}, "waiting") }}, [h(Content, {{}})]));
resolveWork("ready");
await Promise.resolve(); await Promise.resolve();
console.log(JSON.stringify({{ html, remainsStatic: html === "<p>pending</p>" }}));
"#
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
        r#"{"html":"<p>pending</p>","remainsStatic":true}"#
    );
}

#[test]
fn error_boundary_captures_sync_async_and_nested_failures() {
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
        r##"
class Node {{
  constructor(name, text = "", type = 1) {{ this.nodeName = name; this.nodeValue = text; this.nodeType = type; this.childNodes = []; this.parentNode = null; this.listeners = {{}}; this.style = {{}}; this.classList = {{ toggle() {{}} }}; }}
  appendChild(node) {{ if (node.nodeType === 11) {{ for (const child of [...node.childNodes]) this.appendChild(child); node.childNodes = []; return node; }} this.childNodes.push(node); node.parentNode = this; return node; }}
  replaceChildren(...nodes) {{ for (const child of this.childNodes) child.parentNode = null; this.childNodes = []; for (const node of nodes) this.appendChild(node); }}
  replaceChild(next, old) {{ const index = this.childNodes.indexOf(old); if (index >= 0) {{ this.childNodes[index] = next; old.parentNode = null; next.parentNode = this; }} return old; }}
  addEventListener(name, handler) {{ this.listeners[name] = handler; }}
  dispatch(name) {{ return this.listeners[name] && this.listeners[name]({{ type: name, target: this }}); }}
  setAttribute() {{}} removeAttribute() {{}}
  get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.childNodes.map(child => child.textContent).join(""); }}
}}
const container = new Node("root");
const document = {{ querySelector() {{ return container; }}, createElement(name) {{ return new Node(name); }}, createTextNode(text) {{ return new Node("#text", String(text), 3); }}, createDocumentFragment() {{ return new Node("#fragment", "", 11); }} }};
{WEB_RUNTIME_PREAMBLE}
let fail = true;
const childView = () => ({{ tag: "button", props: {{ onClick: () => {{ if (fail) throw new Error("sync event failure"); }} }}, children: ["child"], __isVNode: true }});
let resetBoundary;
const boundaryView = () => ErrorBoundary({{ fallback: (error, reset) => {{ resetBoundary = reset; return {{ tag: "button", props: {{ onClick: reset }}, children: [error.message], __isVNode: true }}; }} }}, [childView()]);
const unmount = mount(container, boundaryView());
container.childNodes[0].childNodes[0].dispatch("click");
const syncCaptured = container.textContent === "sync event failure";
fail = false;
resetBoundary();
const resetRestoredChildren = container.textContent === "child";
unmount();
const asyncBoundary = ErrorBoundary({{ fallback: (error) => ({{ tag: "p", props: {{}}, children: [error.message], __isVNode: true }}) }}, [{{ tag: "button", props: {{ onClick: () => Promise.reject(new Error("async event failure")) }}, children: ["async"], __isVNode: true }}]);
mount(container, asyncBoundary);
container.childNodes[0].childNodes[0].dispatch("click");
await Promise.resolve();
await Promise.resolve();
const asyncCaptured = container.textContent === "async event failure";
const ResourceChild = () => {{ resource(() => Promise.reject(new Error("resource failure"))); return "pending"; }};
mount(container, ErrorBoundary({{ fallback: (error) => ({{ tag: "p", props: {{}}, children: [error.message], __isVNode: true }}) }}, [{{ tag: ResourceChild, props: {{}}, children: [], __isVNode: true }}]));
await Promise.resolve();
await Promise.resolve();
const resourceCaptured = container.textContent === "resource failure";
const EffectChild = () => {{ effect(() => Promise.reject(new Error("effect failure"))); return h("p", {{}}, "pending effect"); }};
mount(container, ErrorBoundary({{ fallback: (error) => h("p", {{}}, error.message) }}, [Suspense({{ fallback: h("p", {{}}, "waiting") }}, [h(EffectChild, {{}})])]));
await Promise.resolve();
await Promise.resolve();
await Promise.resolve();
const rejectedEffectCaptured = container.textContent === "effect failure";
const InnerFailure = () => {{ throw new Error("inner failure"); }};
mount(container, ErrorBoundary({{ fallback: () => h("p", {{}}, "outer fallback") }}, [ErrorBoundary({{ fallback: (error) => h("p", {{}}, error.message) }}, [h(InnerFailure, {{}})])]));
const nestedBoundaryText = container.textContent;
const nestedBoundaryIsolated = nestedBoundaryText === "inner failure";
console.log(JSON.stringify({{ syncCaptured, resetRestoredChildren, asyncCaptured, resourceCaptured, rejectedEffectCaptured, nestedBoundaryIsolated, nestedBoundaryText }}));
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
        r#"{"syncCaptured":true,"resetRestoredChildren":true,"asyncCaptured":true,"resourceCaptured":true,"rejectedEffectCaptured":true,"nestedBoundaryIsolated":true,"nestedBoundaryText":"inner failure"}"#
    );
}

#[test]
fn mount_returns_idempotent_disposer_and_releases_replaced_roots() {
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
        r##"const container = {{
  children: [],
  replaceChildren(...nodes) {{
    for (const child of this.children) child.parentNode = null;
    this.children = nodes;
    for (const node of nodes) node.parentNode = this;
  }}
}};
const document = {{
  querySelector(selector) {{ return selector === "#app" ? container : null; }},
  createTextNode(value) {{ return {{ nodeType: 3, nodeValue: value, parentNode: null }}; }}
}};
{WEB_RUNTIME_PREAMBLE}
const view = (component) => ({{ tag: component, props: {{}}, children: [], __isVNode: true }});
let cleanupCount = 0;
const First = () => {{ onCleanup(() => cleanupCount++); return "first"; }};
const Second = () => {{ onCleanup(() => cleanupCount++); return "second"; }};
const firstUnmount = mount("#app", view(First));
const firstMounted = container.children[0].nodeValue;
const secondUnmount = mount("#app", view(Second));
const cleanupAfterReplacement = cleanupCount;
const secondMounted = container.children[0].nodeValue;
firstUnmount();
const secondSurvivesStaleUnmount = container.children[0].nodeValue;
secondUnmount();
secondUnmount();
const containerCleared = container.children.length === 0;
const Broken = () => {{ onCleanup(() => cleanupCount++); throw new Error("render failed"); }};
try {{ mount("#app", view(Broken)); }} catch (_) {{}}
console.log(JSON.stringify({{
  firstMounted,
  cleanupAfterReplacement,
  secondMounted,
  secondSurvivesStaleUnmount,
  containerCleared,
  cleanupCount,
  failedMountClearedContainer: container.children.length === 0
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
        r#"{"firstMounted":"first","cleanupAfterReplacement":1,"secondMounted":"second","secondSurvivesStaleUnmount":"second","containerCleared":true,"cleanupCount":3,"failedMountClearedContainer":true}"#
    );
}

#[test]
fn svg_elements_render_in_the_svg_namespace_with_svg_attributes() {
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
        r##"function makeNode(name, namespaceURI, nodeType = 1, nodeValue = "") {{
  return {{
    name, namespaceURI, nodeType, nodeValue, attributes: {{}}, children: [], style: {{}},
    setAttribute(key, value) {{ this.attributes[key] = String(value); }},
    removeAttribute(key) {{ delete this.attributes[key]; }},
    appendChild(child) {{ this.children.push(child); child.parentNode = this; return child; }},
    classList: {{ toggle() {{}} }}
  }};
}}
const document = {{
  createElement(name) {{ return makeNode(name, "http://www.w3.org/1999/xhtml"); }},
  createElementNS(namespaceURI, name) {{ return makeNode(name, namespaceURI); }},
  createTextNode(value) {{ return makeNode("#text", null, 3, String(value)); }},
  createDocumentFragment() {{ return makeNode("#fragment", null, 11); }}
}};
{WEB_RUNTIME_PREAMBLE}
const icon = render(h("svg", {{ class: "counter-icon", width: 18 }}, h("path", {{ d: "M5 12h14", "stroke-width": 2 }})));
console.log(JSON.stringify({{
  svgNamespace: icon.namespaceURI,
  pathNamespace: icon.children[0].namespaceURI,
  svgClass: icon.attributes.class,
  pathData: icon.children[0].attributes.d,
  strokeWidth: icon.children[0].attributes["stroke-width"]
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
        r#"{"svgNamespace":"http://www.w3.org/2000/svg","pathNamespace":"http://www.w3.org/2000/svg","svgClass":"counter-icon","pathData":"M5 12h14","strokeWidth":"2"}"#
    );
}

#[test]
fn owner_disposal_clears_owned_timers_and_releases_fired_timeouts() {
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
        r##"let nextTimerId = 1;
const activeIntervals = new Set();
const activeTimeouts = new Map();
const clearedIntervals = [];
const clearedTimeouts = [];
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  setInterval(callback) {{ const id = nextTimerId++; activeIntervals.add(id); return id; }},
  clearInterval(id) {{ activeIntervals.delete(id); clearedIntervals.push(id); }},
  setTimeout(callback) {{ const id = nextTimerId++; activeTimeouts.set(id, callback); return id; }},
  clearTimeout(id) {{ activeTimeouts.delete(id); clearedTimeouts.push(id); }}
}};
{WEB_RUNTIME_PREAMBLE}
let intervalId;
let timeoutId;
let manuallyClearedTimeoutId;
const dispose = createRoot((disposeRoot) => {{
  intervalId = setInterval(() => {{}}, 1000);
  timeoutId = setTimeout(() => {{}}, 1000);
  manuallyClearedTimeoutId = setTimeout(() => {{}}, 1000);
  clearTimeout(manuallyClearedTimeoutId);
  return disposeRoot;
}});
const firedTimeout = activeTimeouts.get(timeoutId);
activeTimeouts.delete(timeoutId);
firedTimeout();
dispose();
dispose();
console.log(JSON.stringify({{
  intervalId,
  timeoutId,
  manuallyClearedTimeoutId,
  activeIntervals: activeIntervals.size,
  activeTimeouts: activeTimeouts.size,
  clearedIntervals,
  clearedTimeouts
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
        r#"{"intervalId":1,"timeoutId":2,"manuallyClearedTimeoutId":3,"activeIntervals":0,"activeTimeouts":0,"clearedIntervals":[1],"clearedTimeouts":[3]}"#
    );
}

#[test]
fn rendered_event_handlers_restore_and_release_their_owner() {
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
        r##"function makeTarget() {{
  const listeners = new Map();
  return {{
    listeners,
    addEventListener(name, handler) {{ if (!listeners.has(name)) listeners.set(name, new Set()); listeners.get(name).add(handler); }},
    removeEventListener(name, handler) {{ listeners.get(name)?.delete(handler); }},
    dispatch(name, event = {{}}) {{ for (const handler of listeners.get(name) || []) handler.call(this, Object.assign({{ target: this }}, event)); }},
    count(name) {{ return listeners.get(name)?.size || 0; }}
  }};
}}
const window = Object.assign(makeTarget(), {{ location: {{ hash: "", pathname: "/", protocol: "http:", search: "" }} }});
const document = {{ createElement() {{ return Object.assign(makeTarget(), {{ appendChild() {{}}, style: {{}}, classList: {{ toggle() {{}} }} }}); }}, createTextNode(value) {{ return {{ nodeType: 3, nodeValue: value }}; }} }};
{WEB_RUNTIME_PREAMBLE}
let dispose;
let disposeHeadingPeer;
let button;
let readField;
let readHeading;
const outsideOwnerHeading = getDeviceHeading();
const listenersOutsideOwner = window.count("deviceorientation");
createRoot((disposeRoot) => {{
  getDeviceHeading();
  disposeHeadingPeer = disposeRoot;
}});
createRoot((disposeRoot) => {{
  dispose = disposeRoot;
  const [field, setField] = signal("");
  readField = field;
  getDeviceHeading();
  readHeading = getDeviceHeading;
  button = render(h("button", {{ onClick: () => deviceOrientation(() => {{}}), "bind:value": field }}));
}});
const clickHandler = button.listeners.get("click").values().next().value;
button.dispatch("click");
window.dispatch("deviceorientation", {{ alpha: 90 }});
button.value = "typed";
button.dispatch("input");
const listenersWhileMounted = button.count("click") + button.count("input") + window.count("deviceorientation");
const bindingUpdated = readField() === "typed";
const headingUpdated = readHeading() === 270;
dispose();
const listenersAfterOwnerDispose = button.count("click") + button.count("input") + window.count("deviceorientation");
disposeHeadingPeer();
const listenersAfterLastOwnerDispose = button.count("click") + button.count("input") + window.count("deviceorientation");
clickHandler.call(button, {{ target: button }});
const listenersAfterStaleCallback = button.count("click") + button.count("input") + window.count("deviceorientation");
console.log(JSON.stringify({{ outsideOwnerHeading, listenersOutsideOwner, listenersWhileMounted, bindingUpdated, headingUpdated, listenersAfterOwnerDispose, listenersAfterLastOwnerDispose, listenersAfterStaleCallback }}));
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
        r#"{"outsideOwnerHeading":0,"listenersOutsideOwner":0,"listenersWhileMounted":4,"bindingUpdated":true,"headingUpdated":true,"listenersAfterOwnerDispose":1,"listenersAfterLastOwnerDispose":0,"listenersAfterStaleCallback":0}"#
    );
}

#[test]
fn owner_disposal_releases_public_event_and_observer_subscriptions() {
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
        r##"function makeTarget() {{
  const listeners = new Map();
  return {{
    listeners,
    addEventListener(name, handler) {{
      if (!listeners.has(name)) listeners.set(name, new Set());
      listeners.get(name).add(handler);
    }},
    removeEventListener(name, handler) {{ listeners.get(name)?.delete(handler); }},
    dispatch(name, event = {{}}) {{ for (const handler of listeners.get(name) || []) handler(event); }},
    count(name) {{ return listeners.get(name)?.size || 0; }}
  }};
}}
const window = Object.assign(makeTarget(), {{
  innerWidth: 800,
  innerHeight: 600,
  scrollX: 0,
  scrollY: 0,
  location: {{ hash: "", pathname: "/", protocol: "http:" }}
}});
const element = makeTarget();
const document = Object.assign(makeTarget(), {{
  querySelector(selector) {{ return selector === "#observed" ? element : null; }}
}});
const resizeObservers = [];
class ResizeObserver {{
  constructor(callback) {{ this.callback = callback; this.disconnected = false; resizeObservers.push(this); }}
  observe() {{}}
  disconnect() {{ this.disconnected = true; }}
}}
window.ResizeObserver = ResizeObserver;
const mutationObservers = [];
class MutationObserver {{
  constructor(callback) {{ this.callback = callback; this.disconnected = false; mutationObservers.push(this); }}
  observe() {{}}
  disconnect() {{ this.disconnected = true; }}
}}
const intersectionObservers = [];
class IntersectionObserver {{
  constructor(callback) {{ this.callback = callback; this.disconnected = false; intersectionObservers.push(this); }}
  observe() {{}}
  disconnect() {{ this.disconnected = true; }}
}}
window.IntersectionObserver = IntersectionObserver;
class BroadcastChannel {{
  constructor() {{ this.target = makeTarget(); }}
  addEventListener(name, handler) {{ this.target.addEventListener(name, handler); }}
  removeEventListener(name, handler) {{ this.target.removeEventListener(name, handler); }}
  postMessage() {{}}
}}
{WEB_RUNTIME_PREAMBLE}
let disposeVisibility;
let channel;
let readWindowSize;
let readWindowScroll;
let readPeerWindowValues;
let onlineCleanupCount = 0;
let primaryOwner;
let observerCallbackCount = 0;
let observerOwnerRestored = true;
let observerCleanupCount = 0;
let broadcastCallbackCount = 0;
let broadcastOwnerRestored = false;
let visibilityCallbackCount = 0;
windowSize();
windowScroll();
const listenersOutsideOwner = window.count("resize") + window.count("scroll");
const dispose = createRoot((disposeRoot) => {{
  primaryOwner = currentOwner;
  disposeVisibility = onVisibilityChange(() => visibilityCallbackCount++);
  onOnlineChange(() => onCleanup(() => onlineCleanupCount++));
  createResizeObserver("#observed", () => {{
    observerCallbackCount++;
    observerOwnerRestored = observerOwnerRestored && currentOwner === primaryOwner;
    onCleanup(() => observerCleanupCount++);
  }});
  createIntersectionObserver("#observed", () => {{
    observerCallbackCount++;
    observerOwnerRestored = observerOwnerRestored && currentOwner === primaryOwner;
    onCleanup(() => observerCleanupCount++);
  }});
  createMutationObserver("#observed", () => {{
    observerCallbackCount++;
    observerOwnerRestored = observerOwnerRestored && currentOwner === primaryOwner;
    onCleanup(() => observerCleanupCount++);
  }});
  const [width, height] = windowSize();
  const [scrollX, scrollY] = windowScroll();
  readWindowSize = () => [width(), height()];
  readWindowScroll = () => [scrollX(), scrollY()];
  broadcastSubscribe("owner-test", () => {{
    broadcastCallbackCount++;
    broadcastOwnerRestored = currentOwner === primaryOwner;
    onCleanup(() => observerCleanupCount++);
  }});
  channel = __get_or_create_broadcast("owner-test");
  return disposeRoot;
}});
const disposePeer = createRoot((disposeRoot) => {{
  onOnlineChange(() => onCleanup(() => onlineCleanupCount++));
  const [width, height] = windowSize();
  const [scrollX, scrollY] = windowScroll();
  windowSize();
  windowScroll();
  readPeerWindowValues = () => [width(), height(), scrollX(), scrollY()];
  return disposeRoot;
}});
const sharedListenersWhileOwnersActive = window.count("resize") === 1 && window.count("scroll") === 1 && window.count("online") === 1 && window.count("offline") === 1;
window.dispatch("online");
document.dispatch("visibilitychange");
resizeObservers[0].callback([{{ contentRect: {{ width: 7, height: 9 }} }}]);
intersectionObservers[0].callback([{{ isIntersecting: true }}]);
mutationObservers[0].callback([{{ addedNodes: [{{}}], removedNodes: [] }}]);
channel.target.dispatch("message", {{ data: "before-dispose" }});
const observerCallbacksBeforeDispose = observerCallbackCount;
const broadcastCallbacksBeforeDispose = broadcastCallbackCount;
disposeVisibility();
disposeVisibility();
const visibilityAfterManualDispose = document.count("visibilitychange");
window.innerWidth = 1024.9;
window.innerHeight = 768.9;
window.dispatch("resize");
window.scrollX = 35.9;
window.scrollY = 80.9;
window.dispatch("scroll");
const windowValuesUpdated = JSON.stringify(readWindowSize()) === "[1024,768]" && JSON.stringify(readWindowScroll()) === "[35,80]";
dispose();
dispose();
resizeObservers[0].callback([{{ contentRect: {{ width: 8, height: 10 }} }}]);
intersectionObservers[0].callback([{{ isIntersecting: false }}]);
mutationObservers[0].callback([{{ addedNodes: [{{}}], removedNodes: [] }}]);
channel.target.dispatch("message", {{ data: "late" }});
document.dispatch("visibilitychange");
const lateEventsSuppressed = observerCallbackCount === observerCallbacksBeforeDispose && broadcastCallbackCount === broadcastCallbacksBeforeDispose && visibilityCallbackCount === 1;
const listenersAfterFirstOwnerDispose = window.count("resize") + window.count("scroll");
const onlineListenersAfterFirstOwnerDispose = window.count("online") + window.count("offline");
const onlineCleanupAfterFirstOwnerDispose = onlineCleanupCount;
const peerValuesUpdated = JSON.stringify(readPeerWindowValues()) === "[1024,768,35,80]";
disposePeer();
const onlineCleanupAfterLastOwnerDispose = onlineCleanupCount;
console.log(JSON.stringify({{
  visibilityAfterManualDispose,
  visibilityAfterOwnerDispose: document.count("visibilitychange"),
  onlineAfterOwnerDispose: window.count("online"),
  offlineAfterOwnerDispose: window.count("offline"),
  resizeAfterOwnerDispose: window.count("resize"),
  scrollAfterOwnerDispose: window.count("scroll"),
  listenersOutsideOwner,
  sharedListenersWhileOwnersActive,
  windowValuesUpdated,
  peerValuesUpdated,
  listenersAfterFirstOwnerDispose,
  onlineListenersAfterFirstOwnerDispose,
  onlineCleanupAfterFirstOwnerDispose,
  onlineCleanupAfterLastOwnerDispose,
  observerCallbacksBeforeDispose,
  observerOwnerRestored,
  observerCleanupCount,
  lateEventsSuppressed,
  mutationObserverDisconnected: mutationObservers[0].disconnected,
  intersectionObserverDisconnected: intersectionObservers[0].disconnected,
  resizeObserverDisconnected: resizeObservers[0].disconnected,
  broadcastCallbackCount,
  broadcastOwnerRestored,
  broadcastListenersAfterOwnerDispose: channel.target.count("message")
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
        r#"{"visibilityAfterManualDispose":0,"visibilityAfterOwnerDispose":0,"onlineAfterOwnerDispose":0,"offlineAfterOwnerDispose":0,"resizeAfterOwnerDispose":0,"scrollAfterOwnerDispose":0,"listenersOutsideOwner":0,"sharedListenersWhileOwnersActive":true,"windowValuesUpdated":true,"peerValuesUpdated":true,"listenersAfterFirstOwnerDispose":2,"onlineListenersAfterFirstOwnerDispose":2,"onlineCleanupAfterFirstOwnerDispose":1,"onlineCleanupAfterLastOwnerDispose":2,"observerCallbacksBeforeDispose":3,"observerOwnerRestored":true,"observerCleanupCount":4,"lateEventsSuppressed":true,"mutationObserverDisconnected":true,"intersectionObserverDisconnected":true,"resizeObserverDisconnected":true,"broadcastCallbackCount":1,"broadcastOwnerRestored":true,"broadcastListenersAfterOwnerDispose":0}"#
    );
}

#[test]
fn owner_disposal_closes_web_sockets_and_terminates_workers() {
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
        r##"const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:" }}, history: {{ pushState() {{}} }}, addEventListener() {{}}, removeEventListener() {{}} }};
const sockets = [];
class WebSocket {{
  static OPEN = 1;
  constructor(url) {{ this.url = url; this.readyState = 1; this.closed = false; sockets.push(this); }}
  close() {{ this.closed = true; this.readyState = 3; }}
  send() {{}}
}}
const workerInstances = [];
class Worker {{
  static failCreation = false;
  constructor(url) {{ if (Worker.failCreation) throw new Error("worker unavailable"); this.url = url; this.terminated = false; this.postCount = 0; workerInstances.push(this); }}
  postMessage(payload) {{ this.payload = payload; this.postCount++; }}
  terminate() {{ this.terminated = true; }}
}}
{WEB_RUNTIME_PREAMBLE}
let sendToWorker;
const disposeResources = createRoot((disposeRoot) => {{
  createWebSocket("wss://example.test", () => {{}});
  sendToWorker = createWorker("worker.js", () => {{}});
  return disposeRoot;
}});
disposeResources();
disposeResources();
sendToWorker("after-dispose");
let resolvePoolDisposal;
const poolDisposal = createRoot((disposeRoot) => {{
  const runTask = createWorkerPool("pool-worker.js", 2);
  const taskResults = [runTask("active-1"), runTask("active-2"), runTask("queued")]
    .map((promise) => promise.then((result) => result.tag === 1 ? "error" : "fulfilled", () => "rejected"));
  resolvePoolDisposal = async () => {{
    disposeRoot();
    return Promise.all(taskResults);
  }};
  return disposeRoot;
}});
const poolResults = await resolvePoolDisposal();
poolDisposal();
Worker.failCreation = true;
const unavailablePool = createWorkerPool("unavailable-worker.js", 1);
const unavailablePoolResult = await unavailablePool("unavailable");
console.log(JSON.stringify({{
  socketsClosed: sockets.every((socket) => socket.closed),
  workerTerminated: workerInstances[0].terminated,
  workerPostCountAfterDisposal: workerInstances[0].postCount,
  poolWorkersTerminated: workerInstances.slice(1).every((worker) => worker.terminated),
  poolWorkerCount: workerInstances.length - 1,
  poolTaskResults: poolResults,
  unavailablePoolErrorCode: unavailablePoolResult.error?.code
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
        r#"{"socketsClosed":true,"workerTerminated":true,"workerPostCountAfterDisposal":0,"poolWorkersTerminated":true,"poolWorkerCount":2,"poolTaskResults":["error","error","error"],"unavailablePoolErrorCode":"ERR_WEB_WORKER_POOL_UNAVAILABLE"}"#
    );
}

#[test]
fn owner_disposal_cancels_worker_queues_and_suppresses_late_socket_callbacks() {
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
        r##"const window = {{ location: {{ hash: "", pathname: "/", protocol: "http:" }}, history: {{ pushState() {{}} }}, addEventListener() {{}}, removeEventListener() {{}} }};
const sockets = [];
class WebSocket {{
  static OPEN = 1;
  constructor(url) {{ this.url = url; this.readyState = 1; this.closed = false; this.sendCount = 0; sockets.push(this); }}
  close() {{ this.closed = true; this.readyState = 3; }}
  send() {{ this.sendCount++; }}
}}
const workers = [];
class Worker {{
  constructor(url) {{ this.url = url; this.terminated = false; workers.push(this); }}
  postMessage(payload) {{ this.payload = payload; }}
  terminate() {{ this.terminated = true; }}
}}
const broadcastChannels = [];
class BroadcastChannel {{
  constructor(name) {{ this.name = name; this.closed = false; this.postCount = 0; broadcastChannels.push(this); }}
  postMessage() {{ this.postCount++; }}
  close() {{ this.closed = true; }}
}}
const sharedWorkers = [];
class SharedWorker {{
  constructor(url) {{
    this.url = url;
    this.port = {{
      closed: false,
      postCount: 0,
      start() {{}},
      close() {{ this.closed = true; }},
      postMessage() {{ this.postCount++; }}
    }};
    sharedWorkers.push(this);
  }}
}}
{WEB_RUNTIME_PREAMBLE}
let socketOwner;
let socket;
let send;
let sendBroadcast;
let sendShared;
let broadcastChannel;
let sharedWorker;
let callbackCount = 0;
let callbackOwnerRestored = false;
let cleanupCount = 0;
let broadcastCallbackCount = 0;
let broadcastOwnerRestored = false;
let sharedCallbackCount = 0;
let sharedOwnerRestored = false;
const disposeSocket = createRoot((disposeRoot) => {{
  socketOwner = currentOwner;
  send = createWebSocketClient("wss://example.test", () => {{}}, () => {{
    callbackCount++;
    callbackOwnerRestored = currentOwner === socketOwner;
    onCleanup(() => cleanupCount++);
  }}, () => {{}});
  socket = sockets[0];
  sendBroadcast = createBroadcastChannel("owner-channel", () => {{
    broadcastCallbackCount++;
    broadcastOwnerRestored = currentOwner === socketOwner;
  }});
  broadcastChannel = broadcastChannels[0];
  sendShared = createSharedWorker("shared-worker.js", () => {{
    sharedCallbackCount++;
    sharedOwnerRestored = currentOwner === socketOwner;
  }});
  sharedWorker = sharedWorkers[0];
  socket.onmessage({{ data: "before-dispose" }});
  broadcastChannel.onmessage({{ data: "before-dispose" }});
  sharedWorker.port.onmessage({{ data: "before-dispose" }});
  return disposeRoot;
}});
const callbackBeforeDispose = callbackCount;
const broadcastCallbacksBeforeDispose = broadcastCallbackCount;
const sharedCallbacksBeforeDispose = sharedCallbackCount;
disposeSocket();
socket.onmessage({{ data: "late" }});
send("after-dispose");
broadcastChannel.onmessage({{ data: "late" }});
sharedWorker.port.onmessage({{ data: "late" }});
sendBroadcast("after-dispose");
sendShared("after-dispose");

let disposeQueue;
let queueRunner;
const queueRoot = createRoot((disposeRoot) => {{
  queueRunner = createWorkerTaskQueue("queue-worker.js", 1);
  const results = [queueRunner("active"), queueRunner("queued")]
    .map((promise) => promise.then((result) => result.tag === 1 ? "error" : "fulfilled", () => "rejected"));
  disposeQueue = async () => {{
    disposeRoot();
    return Promise.all(results);
  }};
  return disposeRoot;
}});
const queueResults = await disposeQueue();
queueRoot();
const lateQueueResult = await queueRunner("late");
const disposedQueueErrorCode = lateQueueResult.error?.code;
console.log(JSON.stringify({{
  callbackBeforeDispose,
  callbackAfterLateEvent: callbackCount,
  callbackOwnerRestored,
  cleanupCount,
  socketClosed: socket.closed,
  socketSendCountAfterDispose: socket.sendCount,
  broadcastCallbacksBeforeDispose,
  broadcastCallbackCount,
  broadcastOwnerRestored,
  broadcastClosed: broadcastChannel.closed,
  broadcastSendCountAfterDispose: broadcastChannel.postCount,
  sharedCallbacksBeforeDispose,
  sharedCallbackCount,
  sharedOwnerRestored,
  sharedPortClosed: sharedWorker.port.closed,
  sharedSendCountAfterDispose: sharedWorker.port.postCount,
  queueResults,
  queueWorkerTerminated: workers[0].terminated,
  disposedQueueErrorCode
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
        r#"{"callbackBeforeDispose":1,"callbackAfterLateEvent":1,"callbackOwnerRestored":true,"cleanupCount":1,"socketClosed":true,"socketSendCountAfterDispose":0,"broadcastCallbacksBeforeDispose":1,"broadcastCallbackCount":1,"broadcastOwnerRestored":true,"broadcastClosed":true,"broadcastSendCountAfterDispose":0,"sharedCallbacksBeforeDispose":1,"sharedCallbackCount":1,"sharedOwnerRestored":true,"sharedPortClosed":true,"sharedSendCountAfterDispose":0,"queueResults":["error","error"],"queueWorkerTerminated":true,"disposedQueueErrorCode":"ERR_WEB_WORKER_DISPOSED"}"#
    );
}

#[test]
fn show_branch_disposal_cleans_component_owner_and_nested_effects() {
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
        r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    listeners: new Map(),
    parentNode: null,
    style: {{}},
    appendChild(node) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index < 0) throw new Error("child not found");
      if (next.parentNode) next.parentNode.removeChild(next);
      this.children[index] = next;
      previous.parentNode = null;
      next.parentNode = this;
      return previous;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const container = makeNode(1, "main");
const document = {{
  querySelector(selector) {{ return selector === "#app" ? container : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
const [visible, setVisible] = signal(true);
const [observed, setObserved] = signal(0);
let cleanupCount = 0;
let branchEffectRuns = 0;
const Branch = () => {{
  onCleanup(() => cleanupCount++);
  effect(() => {{ observed(); branchEffectRuns++; }});
  return "active";
}};
mount("#app", Show({{ when: visible, fallback: "hidden" }}, [{{
  tag: Branch,
  props: {{}},
  children: [],
  __isVNode: true
}}]));
const initialText = container.children[0].textContent;
setVisible(false);
const textAfterBranchRemoval = container.children[0].textContent;
setObserved(1);
console.log(JSON.stringify({{
  initialText,
  textAfterBranchRemoval,
  cleanupCount,
  branchEffectRunsAfterRemoval: branchEffectRuns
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
        r#"{"initialText":"active","textAfterBranchRemoval":"hidden","cleanupCount":1,"branchEffectRunsAfterRemoval":1}"#
    );
}

#[test]
fn switch_replacement_disposes_inactive_match_owners() {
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
        r##"function makeNode(nodeType, value) {{
  return {{
    nodeType,
    nodeValue: value,
    children: [],
    parentNode: null,
    style: {{}},
    get childNodes() {{ return this.children; }},
    appendChild(node) {{ this.children.push(node); node.parentNode = this; }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index < 0) throw new Error("child not found");
      this.children[index] = next;
      previous.parentNode = null;
      next.parentNode = this;
    }},
    removeChild(node) {{ this.children.splice(this.children.indexOf(node), 1); node.parentNode = null; }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const container = makeNode(1, null);
const document = {{
  querySelector(selector) {{ return selector === "#switch" ? container : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
const [firstSelected, setFirstSelected] = signal(true);
let firstCleanupCount = 0;
let secondCleanupCount = 0;
const First = () => {{ onCleanup(() => firstCleanupCount++); return "first"; }};
const Second = () => {{ onCleanup(() => secondCleanupCount++); return "second"; }};
const vnode = Switch({{ fallback: "none" }}, [
  Match({{ when: firstSelected }}, [{{ tag: First, props: {{}}, children: [], __isVNode: true }}]),
  Match({{ when: () => !firstSelected() }}, [{{ tag: Second, props: {{}}, children: [], __isVNode: true }}])
]);
const unmount = mount("#switch", vnode);
const firstText = container.children[0].textContent;
setFirstSelected(false);
const secondText = container.children[0].textContent;
const firstDisposedOnSwitch = firstCleanupCount;
unmount();
const [dynamicSelection, setDynamicSelection] = signal(true);
let dynamicFirstCleanupCount = 0;
let dynamicSecondCleanupCount = 0;
const DynamicFirst = () => {{ onCleanup(() => dynamicFirstCleanupCount++); return "dynamic-first"; }};
const DynamicSecond = () => {{ onCleanup(() => dynamicSecondCleanupCount++); return "dynamic-second"; }};
const dynamicUnmount = mount("#switch", Dynamic({{ component: () => dynamicSelection() ? DynamicFirst : DynamicSecond }}));
const dynamicFirstText = container.children[0].textContent;
setDynamicSelection(false);
const dynamicSecondText = container.children[0].textContent;
const dynamicFirstDisposedOnSwitch = dynamicFirstCleanupCount;
dynamicUnmount();
const [dynamicAccessorSelection, setDynamicAccessorSelection] = signal(true);
let accessorFirstCleanupCount = 0;
let accessorSecondCleanupCount = 0;
const AccessorFirst = () => {{ onCleanup(() => accessorFirstCleanupCount++); return "accessor-first"; }};
const AccessorSecond = () => {{ onCleanup(() => accessorSecondCleanupCount++); return "accessor-second"; }};
const accessorProps = {{}};
Object.defineProperty(accessorProps, "component", {{ get() {{ return dynamicAccessorSelection() ? AccessorFirst : AccessorSecond; }} }});
const accessorUnmount = mount("#switch", Dynamic(accessorProps));
const accessorFirstText = container.children[0].textContent;
setDynamicAccessorSelection(false);
const accessorSecondText = container.children[0].textContent;
const accessorFirstDisposedOnSwitch = accessorFirstCleanupCount;
const accessorServerHtml = renderToString(Dynamic(accessorProps));
accessorUnmount();
console.log(JSON.stringify({{
  firstText,
  secondText,
  firstDisposedOnSwitch,
  secondDisposedOnUnmount: secondCleanupCount,
  dynamicFirstText,
  dynamicSecondText,
  dynamicFirstDisposedOnSwitch,
  dynamicSecondDisposedOnUnmount: dynamicSecondCleanupCount,
  accessorFirstText,
  accessorSecondText,
  accessorFirstDisposedOnSwitch,
  accessorSecondDisposedOnUnmount: accessorSecondCleanupCount,
  accessorServerHtml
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
        r#"{"firstText":"first","secondText":"second","firstDisposedOnSwitch":1,"secondDisposedOnUnmount":1,"dynamicFirstText":"dynamic-first","dynamicSecondText":"dynamic-second","dynamicFirstDisposedOnSwitch":1,"dynamicSecondDisposedOnUnmount":1,"accessorFirstText":"accessor-first","accessorSecondText":"accessor-second","accessorFirstDisposedOnSwitch":1,"accessorSecondDisposedOnUnmount":1,"accessorServerHtml":"accessor-second"}"#
    );
}

#[test]
fn virtual_window_clamps_scroll_and_numeric_inputs_to_valid_bounds() {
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
const result = {{
  beyondEnd: calculateVirtualWindow(3, 20, 100, 99999, 1),
  empty: calculateVirtualWindow(0, 20, 100, 99999, 1),
  negative: calculateVirtualWindow(-4, 0, -1, -8, -5),
  fractional: calculateVirtualWindow(10.9, 10.9, 20.9, 34.9, 1.9),
  overflow: calculateVirtualWindow(2147483647, 2147483647, 100, 2147483647, 3),
  nonFinite: calculateVirtualWindow(Infinity, Infinity, Infinity, Infinity, Infinity)
}};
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
        r#"{"beyondEnd":{"startIndex":0,"endIndex":3,"offsetY":0,"totalHeight":60},"empty":{"startIndex":0,"endIndex":0,"offsetY":0,"totalHeight":0},"negative":{"startIndex":0,"endIndex":0,"offsetY":0,"totalHeight":0},"fractional":{"startIndex":2,"endIndex":6,"offsetY":20,"totalHeight":100},"overflow":{"startIndex":0,"endIndex":7,"offsetY":0,"totalHeight":2147483647},"nonFinite":{"startIndex":0,"endIndex":0,"offsetY":0,"totalHeight":0}}"#
    );
}

#[test]
fn virtual_for_renders_only_the_scrolled_keyed_window() {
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
        r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType, tagName: name, nodeValue: value, children: [], listeners: new Map(), style: {{}}, attributes: {{}}, parentNode: null,
    get childNodes() {{ return this.children; }}, get lastChild() {{ return this.children[this.children.length - 1] || null; }},
    setAttribute(name, value) {{ this.attributes[name] = value; }}, removeAttribute(name) {{ delete this.attributes[name]; }},
    addEventListener(name, callback) {{ this.listeners.set(name, callback); }}, removeEventListener(name, callback) {{ if (this.listeners.get(name) === callback) this.listeners.delete(name); }},
    appendChild(node) {{ if (node.nodeType === 11) {{ for (const nested of [...node.children]) this.appendChild(nested); return node; }} if (node.parentNode) node.parentNode.removeChild(node); this.children.push(node); node.parentNode = this; return node; }},
    insertBefore(node, reference) {{ if (node.parentNode) node.parentNode.removeChild(node); const index = reference ? this.children.indexOf(reference) : this.children.length; this.children.splice(index < 0 ? this.children.length : index, 0, node); node.parentNode = this; return node; }},
    replaceChild(next, previous) {{ const index = this.children.indexOf(previous); if (index < 0) throw new Error("child not found"); if (next.parentNode) next.parentNode.removeChild(next); this.children[index] = next; previous.parentNode = null; next.parentNode = this; return previous; }},
    removeChild(node) {{ const index = this.children.indexOf(node); if (index >= 0) this.children.splice(index, 1); node.parentNode = null; return node; }},
    replaceChildren(...nodes) {{ for (const node of this.children) node.parentNode = null; this.children = []; for (const node of nodes) this.appendChild(node); }}
  }};
}}
const root = makeNode(1, "main");
const document = {{ querySelector(selector) {{ return selector === "#virtual" ? root : null; }}, createElement(name) {{ return makeNode(1, name); }}, createTextNode(value) {{ return makeNode(3, null, value); }}, createDocumentFragment() {{ return makeNode(11, null); }} }};
{WEB_RUNTIME_PREAMBLE}
const records = Array.from({{ length: 10000 }}, (_, id) => ({{ id, label: `Record ${{id}}` }}));
let rendered = 0;
const renderRow = (item, index) => h("div", {{}}, `${{index}}:${{item.label}}`);
let oversizedContentRejected = false;
let excessiveOverscanRejected = false;
try {{ renderToString(VirtualFor({{ each: records, itemHeight: 300000, height: 100, keyBy: "id" }}, [renderRow])); }} catch {{ oversizedContentRejected = true; }}
try {{ renderToString(VirtualFor({{ each: records, itemHeight: 20, height: 100, overscan: 1001, keyBy: "id" }}, [renderRow])); }} catch {{ excessiveOverscanRejected = true; }}
const dispose = mount("#virtual", VirtualFor({{ each: records, itemHeight: 20, height: 100, overscan: 1, keyBy: "id" }}, [(item, index) => {{ rendered++; return renderRow(item, index); }}]));
const viewport = root.children[0];
const initialCount = viewport.children[1].children.length;
viewport.scrollTop = 2000;
viewport.listeners.get("scroll")();
const afterScrollCount = viewport.children[1].children.length;
const slots = viewport.children[1].children;
const firstRow = slots[0].children[0];
const firstScrolledRow = firstRow.children[0].nodeValue;
const topSpacer = viewport.children[0].style.height;
const bottomSpacer = viewport.children[2].style.height;
let arrowPrevented = false;
viewport.listeners.get("keydown")({{ target: viewport, key: "ArrowDown", preventDefault() {{ arrowPrevented = true; }} }});
const arrowScrollTop = viewport.scrollTop;
const arrowFirstRow = viewport.children[1].children[0].children[0].children[0].nodeValue;
let nestedPrevented = false;
viewport.listeners.get("keydown")({{ target: {{}}, key: "End", preventDefault() {{ nestedPrevented = true; }} }});
const nestedKeyIgnored = viewport.scrollTop === arrowScrollTop && !nestedPrevented;
let endPrevented = false;
viewport.listeners.get("keydown")({{ target: viewport, key: "End", preventDefault() {{ endPrevented = true; }} }});
const endScrollTop = viewport.scrollTop;
const endFirstRow = viewport.children[1].children[0].children[0].children[0].nodeValue;
const result = {{ initialCount, afterScrollCount, firstScrolledRow, topSpacer, bottomSpacer, arrowScrollTop, arrowFirstRow, arrowPrevented, nestedKeyIgnored, endScrollTop, endFirstRow, endPrevented, oversizedContentRejected, excessiveOverscanRejected, rendered }};
dispose();
result.listenerRemovedOnDispose = !viewport.listeners.has("scroll");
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
        r#"{"initialCount":7,"afterScrollCount":7,"firstScrolledRow":"99:Record 99","topSpacer":"1980px","bottomSpacer":"197880px","arrowScrollTop":2020,"arrowFirstRow":"100:Record 100","arrowPrevented":true,"nestedKeyIgnored":true,"endScrollTop":199900,"endFirstRow":"9994:Record 9994","endPrevented":true,"oversizedContentRejected":true,"excessiveOverscanRejected":true,"rendered":27,"listenerRemovedOnDispose":true}"#
    );
}

#[test]
fn for_reconciles_keyed_items_and_disposes_removed_item_scopes() {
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
        r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    listeners: new Map(),
    get childNodes() {{ return this.children; }},
    get firstChild() {{ return this.children[0] || null; }},
    get lastChild() {{ return this.children[this.children.length - 1] || null; }},
    parentNode: null,
    style: {{}},
    value: "",
    selectionStart: 0,
    selectionEnd: 0,
    focus() {{ document.activeElement = this; }},
    setSelectionRange(start, end) {{ this.selectionStart = start; this.selectionEnd = end; }},
    setAttribute() {{}},
    removeAttribute() {{}},
    addEventListener(name, callback) {{ this.listeners.set(name, callback); }},
    removeEventListener(name, callback) {{ if (this.listeners.get(name) === callback) this.listeners.delete(name); }},
    appendChild(node) {{
      if (node.nodeType === 11) {{
        for (const child of [...node.children]) this.appendChild(child);
        return node;
      }}
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    insertBefore(node, reference) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      const index = reference ? this.children.indexOf(reference) : this.children.length;
      this.children.splice(index < 0 ? this.children.length : index, 0, node);
      node.parentNode = this;
      return node;
    }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index < 0) throw new Error("child not found");
      if (next.parentNode) next.parentNode.removeChild(next);
      this.children[index] = next;
      previous.parentNode = null;
      next.parentNode = this;
      return previous;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }}
  }};
}}
const container = makeNode(1, "main");
const document = {{
  activeElement: null,
  querySelector(selector) {{ return selector === "#app" ? container : selector === "#nested" ? nestedContainer : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }},
  createDocumentFragment() {{ return makeNode(11, null); }}
}};
const nestedContainer = makeNode(1, "main");
{WEB_RUNTIME_PREAMBLE}
const first = {{ id: "first", label: "First" }};
const second = {{ id: "second", label: "Second" }};
const [items, setItems] = signal([first, second]);
const disposedItems = [];
let activated = "none";
let currentCallback = () => {{ activated = "old"; }};
const originalConsoleError = console.error;
const runtimeErrors = [];
console.error = (...args) => runtimeErrors.push(args.map(value => value && value.stack ? value.stack : String(value)).join(" "));
const Row = (props) => {{
  const [expanded, setExpanded] = signal(false);
  if (props.item.extraSignal) signal(false);
  onCleanup(() => disposedItems.push(props.item.id));
  return {{
    tag: props.item.rootTag || "input",
    props: {{ value: props.item.reactiveValue ? () => `${{props.item.label}}:${{String(props.index)}}:${{String(expanded())}}` : `${{props.item.label}}:${{String(props.index)}}:${{String(expanded())}}`, onClick: () => {{ setExpanded(value => !value); props.onActivate(props.item.id); }} }},
    children: [],
    __isVNode: true
  }};
}};
const list = For(
  {{ get each() {{ return items(); }}, keyBy: "id", fallback: "empty" }},
  [(item, index) => ({{ tag: Row, props: {{ item, index, onActivate: currentCallback }}, children: [], __isVNode: true }})]
);
const dispose = mount("#app", list);
const wrapper = container.children[0];
const firstSlot = wrapper.children[0];
const secondSlot = wrapper.children[1];
if (!firstSlot) throw new Error(runtimeErrors.join(" | "));
const firstDom = firstSlot.children[0];
firstDom.focus();
firstDom.setSelectionRange(2, 4);
firstDom.listeners.get("click")();
currentCallback = () => {{ activated = "new"; }};
const firstUpdated = {{ id: "first", label: "First Updated" }};
setItems([second, firstUpdated]);
const reorderedSlotsStable = wrapper.children[0] === secondSlot && wrapper.children[1] === firstSlot;
const keyedDomStable = firstSlot.children[0] === firstDom;
const updatedIndexText = firstDom.value;
const focusAndSelectionPreserved = document.activeElement === firstDom && firstDom.selectionStart === 2 && firstDom.selectionEnd === 4;
firstDom.listeners.get("click")();
const updatedEventHandler = activated === "new";
setItems([firstUpdated]);
const retainedSlotStable = wrapper.children[0] === firstSlot && wrapper.children.length === 1;
firstSlot.children[0].focus();
firstSlot.children[0].setSelectionRange(1, 3);
setItems([{{ ...firstUpdated, rootTag: "textarea" }}]);
const changedRoot = firstSlot.children[0];
const changedRootFocusAndSelectionPreserved = changedRoot.tagName === "textarea" && document.activeElement === changedRoot && changedRoot.selectionStart === 1 && changedRoot.selectionEnd === 3;
setItems([{{ ...firstUpdated, reactiveValue: true }}]);
const reactiveRoot = firstSlot.children[0];
setItems([{{ ...firstUpdated, label: "Dynamic Updated", reactiveValue: true }}]);
const dynamicRootUpdated = firstSlot.children[0] !== reactiveRoot && firstSlot.children[0].value === "Dynamic Updated:0:false" && document.activeElement === firstSlot.children[0] && firstSlot.children[0].selectionStart === 1 && firstSlot.children[0].selectionEnd === 3;
const [nestedItems, setNestedItems] = signal([{{ id: "nested-first", label: "Nested first" }}, {{ id: "nested-second", label: "Nested second" }}]);
const disposedNestedComponents = [];
const NestedCounter = (props) => {{
  const [count, setCount] = signal(0);
  onCleanup(() => disposedNestedComponents.push(props.id));
  return {{ tag: "button", props: {{ onClick: () => setCount(value => value + 1) }}, children: [`${{props.label}}:${{String(count())}}`], __isVNode: true }};
}};
const NestedAlternate = (props) => {{
  const [count, setCount] = signal(10);
  onCleanup(() => disposedNestedComponents.push(`alternate:${{props.id}}`));
  return {{ tag: "button", props: {{ onClick: () => setCount(value => value + 1) }}, children: [`Alternate:${{String(count())}}`], __isVNode: true }};
}};
const NestedRow = (props) => {{
  const [count, setCount] = signal(0);
  return {{ tag: "section", props: {{ class: "nested-row" }}, children: [
    {{ tag: props.item.alternate ? NestedAlternate : NestedCounter, props: {{ id: props.item.id, label: props.item.label }}, children: [], __isVNode: true }},
    {{ tag: "button", props: {{ onClick: () => setCount(value => value + 1) }}, children: [() => String(count())], __isVNode: true }},
    {{ tag: "span", props: {{}}, children: [props.item.label], __isVNode: true }}
  ], __isVNode: true }};
}};
const nestedList = For({{ get each() {{ return nestedItems(); }}, keyBy: "id" }}, [(item, index) => ({{ tag: NestedRow, props: {{ item, index }}, children: [], __isVNode: true }})]);
const disposeNested = mount("#nested", nestedList);
const nestedFirstSlot = nestedContainer.children[0].children[0];
const nestedSection = nestedFirstSlot.children[0];
const nestedCounterSlot = nestedSection.children[0];
const nestedCounterButton = nestedCounterSlot.children[0];
const nestedButton = nestedSection.children[1];
nestedCounterButton.listeners.get("click")();
nestedButton.listeners.get("click")();
setNestedItems([{{ id: "nested-second", label: "Nested second" }}, {{ id: "nested-first", label: "Nested first updated" }}]);
const nestedRowDomStable = nestedContainer.children[0].children[1].children[0] === nestedSection;
const nestedCounterSlotStable = nestedSection.children[0] === nestedCounterSlot;
const nestedCounterButtonStable = nestedCounterSlot.children[0] === nestedCounterButton;
const nestedStableDom = nestedRowDomStable && nestedCounterSlotStable && nestedCounterButtonStable;
const nestedTextUpdated = nestedSection.children[2].children[0].nodeValue === "Nested first updated" && nestedCounterButton.children[0].nodeValue === "Nested first updated:1";
const updatedNestedSection = nestedFirstSlot.children[0];
const updatedNestedCounterButton = updatedNestedSection.children[0].children[0];
const updatedNestedButton = updatedNestedSection.children[1];
updatedNestedCounterButton.listeners.get("click")();
updatedNestedButton.listeners.get("click")();
const nestedSignalAndHandlerPreserved = updatedNestedButton.children[0].children[0].nodeValue === "2" && updatedNestedCounterButton.children[0].nodeValue === "Nested first updated:2";
setNestedItems([{{ id: "nested-first", label: "Nested first updated", alternate: true }}, {{ id: "nested-second", label: "Nested second" }}]);
const nestedTypeChangeText = nestedFirstSlot.children[0].children[0].children[0].children[0].nodeValue;
const nestedTypeChangeCleanup = disposedNestedComponents.join(",");
const nestedTypeChangeReset = nestedTypeChangeText === "Alternate:10" && nestedTypeChangeCleanup === "nested-first";
nestedFirstSlot.children[0].children[0].children[0].listeners.get("click")();
const nestedTypeChangeHandler = nestedFirstSlot.children[0].children[0].children[0].children[0].nodeValue === "Alternate:11";
setNestedItems([{{ id: "nested-second", label: "Nested second" }}]);
const nestedRemovedCleanupOnce = disposedNestedComponents.join(",") === "nested-first,alternate:nested-first";
disposeNested();
setItems([]);
const fallbackText = wrapper.children[0].nodeValue;
const cleanupBeforeInvalidKeys = [...disposedItems].sort().join(",");
setItems([{{ id: "duplicate", label: "One" }}, {{ id: "duplicate", label: "Two" }}]);
const invalidKeysPreserveFallback = wrapper.children[0].nodeValue === "empty";
setItems([{{ id: "signal-order", label: "Stable", extraSignal: false }}]);
setItems([{{ id: "signal-order", label: "Changed", extraSignal: true }}]);
const signalOrderReported = runtimeErrors.some((message) => message.includes("signal() in the same order"));
dispose();
console.error = originalConsoleError;
console.log(JSON.stringify({{
  reorderedSlotsStable,
  keyedDomStable,
  updatedIndexText,
  focusAndSelectionPreserved,
  updatedEventHandler,
  retainedSlotStable,
  changedRootFocusAndSelectionPreserved,
  dynamicRootUpdated,
  nestedStableDom,
  nestedTextUpdated,
  nestedSignalAndHandlerPreserved,
  nestedTypeChangeReset,
  nestedTypeChangeHandler,
  nestedTypeChangeText,
  nestedTypeChangeCleanup,
  nestedRemovedCleanupOnce,
  fallbackText,
  cleanupBeforeInvalidKeys,
  invalidKeysPreserveFallback,
  invalidKeyReported: runtimeErrors.some((message) => message.includes("must be unique")),
  signalOrderReported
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
        r#"{"reorderedSlotsStable":true,"keyedDomStable":true,"updatedIndexText":"First Updated:1:true","focusAndSelectionPreserved":true,"updatedEventHandler":true,"retainedSlotStable":true,"changedRootFocusAndSelectionPreserved":true,"dynamicRootUpdated":true,"nestedStableDom":true,"nestedTextUpdated":true,"nestedSignalAndHandlerPreserved":true,"nestedTypeChangeReset":true,"nestedTypeChangeHandler":true,"nestedTypeChangeText":"Alternate:10","nestedTypeChangeCleanup":"nested-first","nestedRemovedCleanupOnce":true,"fallbackText":"empty","cleanupBeforeInvalidKeys":"first,second","invalidKeysPreserveFallback":true,"invalidKeyReported":true,"signalOrderReported":true}"#
    );
}

#[test]
fn owner_disposal_cancels_frames_and_closes_event_sources_and_animations() {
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
        r##"let nextId = 1;
const frames = new Map();
const idleTasks = new Map();
const canceledFrames = [];
const canceledIdleTasks = [];
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  requestAnimationFrame(callback) {{ const id = nextId++; frames.set(id, callback); return id; }},
  cancelAnimationFrame(id) {{ frames.delete(id); canceledFrames.push(id); }},
  requestIdleCallback(callback) {{ const id = nextId++; idleTasks.set(id, callback); return id; }},
  cancelIdleCallback(id) {{ idleTasks.delete(id); canceledIdleTasks.push(id); }},
  setTimeout() {{ return nextId++; }},
  clearTimeout() {{}},
  setInterval() {{ return nextId++; }},
  clearInterval() {{}}
}};
const eventSources = [];
class EventSource {{
  constructor(url) {{ this.url = url; this.closed = false; eventSources.push(this); }}
  close() {{ this.closed = true; }}
}}
let animationCancelCount = 0;
const animatedElement = {{
  animate() {{ return {{ cancel() {{ animationCancelCount++; }} }}; }}
}};
const document = {{ querySelector(selector) {{ return selector === "#animated" ? animatedElement : null; }} }};
{WEB_RUNTIME_PREAMBLE}
let firedFrames = 0;
let manualFrame;
let pendingFrame;
let idleId;
const disposeFirst = createRoot((disposeRoot) => {{
  const earlyFrame = requestAnimationFrame(() => {{}});
  cancelAnimationFrame(earlyFrame);
  const firedFrame = requestAnimationFrame(() => firedFrames++);
  pendingFrame = requestAnimationFrame(() => {{}});
  idleId = requestIdleCallback(() => {{}});
  createEventSource("https://example.test/events", () => {{}});
  animateElement("#animated", "[]", "");
  manualFrame = firedFrame;
  return disposeRoot;
}});
const firedCallback = frames.get(manualFrame);
frames.delete(manualFrame);
firedCallback(16);
disposeFirst();
const dispose = createRoot((disposeRoot) => {{
  requestAnimationFrame(() => {{}});
  requestIdleCallback(() => {{}});
  createEventSource("https://example.test/second", () => {{}});
  return disposeRoot;
}});
dispose();
dispose();
console.log(JSON.stringify({{
  firedFrames,
  canceledFrames,
  canceledIdleTasks,
  allEventSourcesClosed: eventSources.every((source) => source.closed),
  animationCancelCount,
  pendingFrame,
  idleId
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
    let result: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(result["firedFrames"], 1);
    assert_eq!(result["canceledFrames"], serde_json::json!([1, 3, 5]));
    assert_eq!(result["canceledIdleTasks"], serde_json::json!([4, 6]));
    assert_eq!(result["allEventSourcesClosed"], true);
    assert_eq!(result["animationCancelCount"], 1);
}

#[test]
fn shared_accessibility_region_and_spatial_audio_follow_owner_lifetimes() {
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
        r##"let nextTimerId = 1;
const clearedTimeouts = [];
const window = {{
  location: {{ hash: "", pathname: "/", protocol: "http:" }},
  setTimeout() {{ return nextTimerId++; }},
  clearTimeout(id) {{ clearedTimeouts.push(id); }},
  setInterval() {{ return nextTimerId++; }},
  clearInterval() {{}}
}};
const audioContexts = [];
class AudioContextMock {{
  constructor() {{ this.closed = false; this.destination = {{}}; this.panner = null; audioContexts.push(this); }}
  createMediaElementSource() {{ return {{ connect() {{}} }}; }}
  createPanner() {{
    this.panner = {{ positionX: {{ value: 0 }}, positionY: {{ value: 0 }}, positionZ: {{ value: 0 }}, connect() {{}} }};
    return this.panner;
  }}
  close() {{ this.closed = true; return Promise.resolve(); }}
}}
window.AudioContext = AudioContextMock;
function makeNode() {{
  return {{
    children: [], parentNode: null, style: {{}}, attributes: {{}}, textContent: "",
    setAttribute(key, value) {{ this.attributes[key] = value; }},
    appendChild(node) {{ this.children.push(node); node.parentNode = this; }},
    removeChild(node) {{ this.children.splice(this.children.indexOf(node), 1); node.parentNode = null; }}
  }};
}}
const body = makeNode();
const audioElement = {{}};
const document = {{
  body,
  getElementById(id) {{ return body.children.find((node) => node.id === id) || null; }},
  createElement() {{ return makeNode(); }},
  querySelector(selector) {{ return selector === "#audio" ? audioElement : null; }}
}};
{WEB_RUNTIME_PREAMBLE}
let announceFirst;
let disposeAudioOwner;
const disposeFirst = createRoot((disposeRoot) => {{
  announceFirst = createA11yAnnouncer();
  announceFirst("first announcement", "polite");
  const setPosition = createSpatialAudio("#audio", 1, 2, 3);
  disposeAudioOwner = () => {{
    setPosition(8, 9, 10);
    return audioContexts[0].panner.positionX.value;
  }};
  return disposeRoot;
}});
let announceSecond;
const disposeSecond = createRoot((disposeRoot) => {{
  announceSecond = createA11yAnnouncer();
  announceSecond("second announcement", "assertive");
  return disposeRoot;
}});
disposeFirst();
const regionRetainedAfterFirstDispose = body.children.length === 1;
announceFirst("ignored after disposal", "polite");
const firstAudioContextClosed = audioContexts[0].closed;
const audioSetterInactiveAfterDispose = disposeAudioOwner() === 1;
disposeSecond();
const regionRemovedAfterLastDispose = body.children.length === 0;
announceSecond("ignored after disposal", "polite");
console.log(JSON.stringify({{
  regionRetainedAfterFirstDispose,
  regionRemovedAfterLastDispose,
  firstAudioContextClosed,
  audioSetterInactiveAfterDispose,
  clearedTimeoutCount: clearedTimeouts.length,
  noTimersAfterDisposal: clearedTimeouts.length === 2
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
    let result: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("runtime test should return JSON");
    assert_eq!(result["regionRetainedAfterFirstDispose"], true);
    assert_eq!(result["regionRemovedAfterLastDispose"], true);
    assert_eq!(result["firstAudioContextClosed"], true);
    assert_eq!(result["audioSetterInactiveAfterDispose"], true);
    assert_eq!(result["noTimersAfterDisposal"], true);
}

#[test]
fn portal_scope_cleans_child_resources_and_external_dom() {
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
        r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    parentNode: null,
    style: {{}},
    appendChild(node) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const app = makeNode(1, "main");
const overlayTarget = makeNode(1, "aside");
const document = {{
  body: overlayTarget,
  querySelector(selector) {{ return selector === "#app" ? app : selector === "#overlay" ? overlayTarget : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }},
  createComment(value) {{ return makeNode(8, null, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
let childCleanupCount = 0;
const PortalChild = () => {{
  onCleanup(() => childCleanupCount++);
  return "portal content";
}};
const unmount = mount("#app", Portal({{ mount: "#overlay" }}, [{{
  tag: PortalChild,
  props: {{}},
  children: [],
  __isVNode: true
}}]));
const portalAttached = overlayTarget.children.length === 1;
const appMarkerRetained = app.children.length === 1;
unmount();
unmount();
console.log(JSON.stringify({{
  portalAttached,
  appMarkerRetained,
  portalRemoved: overlayTarget.children.length === 0,
  appCleared: app.children.length === 0,
  childCleanupCount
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
        r#"{"portalAttached":true,"appMarkerRetained":true,"portalRemoved":true,"appCleared":true,"childCleanupCount":1}"#
    );
}

#[test]
fn show_tracks_getter_props_when_mounting_and_unmounting_portals() {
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
        r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    parentNode: null,
    style: {{}},
    appendChild(node) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index >= 0) {{
        previous.parentNode = null;
        if (next.parentNode) next.parentNode.removeChild(next);
        this.children[index] = next;
        next.parentNode = this;
      }}
      return previous;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const app = makeNode(1, "main");
const overlayTarget = makeNode(1, "aside");
const document = {{
  body: overlayTarget,
  querySelector(selector) {{ return selector === "#app" ? app : selector === "#overlay" ? overlayTarget : null; }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }},
  createComment(value) {{ return makeNode(8, null, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
const [isOpen, setIsOpen] = signal(false);
const unmount = mount("#app", Show({{ get when() {{ return isOpen(); }} }}, [
  Portal({{ mount: "#overlay" }}, ["dialog"])
]));
const initiallyClosed = overlayTarget.children.length === 0;
setIsOpen(true);
const openedOnSignalChange = overlayTarget.children.length === 1;
setIsOpen(false);
const closedOnSignalChange = overlayTarget.children.length === 0;
unmount();
console.log(JSON.stringify({{ initiallyClosed, openedOnSignalChange, closedOnSignalChange }}));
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
        r#"{"initiallyClosed":true,"openedOnSignalChange":true,"closedOnSignalChange":true}"#
    );
}

#[test]
fn route_changes_dispose_previous_component_owners() {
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
        r##"function makeNode(nodeType, name, value) {{
  return {{
    nodeType,
    tagName: name,
    nodeValue: value,
    children: [],
    parentNode: null,
    style: {{}},
    setAttribute() {{}},
    appendChild(node) {{
      if (node.parentNode) node.parentNode.removeChild(node);
      this.children.push(node);
      node.parentNode = this;
      return node;
    }},
    replaceChild(next, previous) {{
      const index = this.children.indexOf(previous);
      if (index < 0) throw new Error("child not found");
      if (next.parentNode) next.parentNode.removeChild(next);
      this.children[index] = next;
      previous.parentNode = null;
      next.parentNode = this;
      return previous;
    }},
    removeChild(node) {{
      const index = this.children.indexOf(node);
      if (index >= 0) this.children.splice(index, 1);
      node.parentNode = null;
      return node;
    }},
    replaceChildren(...nodes) {{
      for (const node of this.children) node.parentNode = null;
      this.children = [];
      for (const node of nodes) this.appendChild(node);
    }},
    get textContent() {{ return this.nodeType === 3 ? this.nodeValue : this.children.map(child => child.textContent).join(""); }}
  }};
}}
const app = makeNode(1, "main");
const secondApp = makeNode(1, "main");
const window = {{
  location: {{ hash: "", pathname: "/app/first", protocol: "http:", origin: "http://localhost", search: "", href: "http://localhost/app/first" }},
  listeners: new Map(),
  addEventListener(name, callback) {{ this.listeners.set(name, callback); }},
  removeEventListener(name, callback) {{ if (this.listeners.get(name) === callback) this.listeners.delete(name); }},
  dispatchEvent(event) {{ const callback = this.listeners.get(event.type); if (callback) callback(event); }}
}};
const historyEntries = ["/app/first"];
let historyIndex = 0;
const applyHistoryPath = (path) => {{
  const url = new URL(path, "http://localhost");
  Object.assign(window.location, {{ pathname: url.pathname, search: url.search, hash: url.hash, href: url.toString() }});
}};
window.history = {{
  pushState(_state, _title, path) {{
    historyEntries.splice(historyIndex + 1);
    historyEntries.push(path);
    historyIndex++;
    applyHistoryPath(path);
  }},
  back() {{ if (historyIndex > 0) {{ historyIndex--; applyHistoryPath(historyEntries[historyIndex]); window.dispatchEvent({{ type: "popstate" }}); }} }},
  forward() {{ if (historyIndex + 1 < historyEntries.length) {{ historyIndex++; applyHistoryPath(historyEntries[historyIndex]); window.dispatchEvent({{ type: "popstate" }}); }} }}
}};
const document = {{
  querySelector(selector) {{ return selector === "#app" ? app : (selector === "#second" ? secondApp : null); }},
  createElement(name) {{ return makeNode(1, name); }},
  createTextNode(value) {{ return makeNode(3, null, value); }}
}};
{WEB_RUNTIME_PREAMBLE}
let firstCleanupCount = 0;
let secondCleanupCount = 0;
let orgLayoutCleanupCount = 0;
let projectLayoutCleanupCount = 0;
const FirstRoute = () => {{ onCleanup(() => firstCleanupCount++); return h("span", {{}}, "first"); }};
const SecondRoute = () => {{ onCleanup(() => secondCleanupCount++); return h("span", {{}}, "second"); }};
const FilesRoute = (props) => h("span", {{}}, "files:" + props.params["*"]);
const OrgLayout = (props) => {{ onCleanup(() => orgLayoutCleanupCount++); return h("section", {{}}, "org:" + props.params.orgId, h(Outlet, {{}}, [])); }};
const ProjectLayout = (props) => {{ onCleanup(() => projectLayoutCleanupCount++); return h("article", {{}}, "project:" + props.params.projectId, h(Outlet, {{}}, [])); }};
const TaskRoute = (props) => h("span", {{}}, "task:" + props.params.taskId + ":" + props.params.orgId + ":" + props.params.projectId);
const routeTree = Routes({{}}, [
  Route({{ path: "/first", component: FirstRoute }}, []),
  Route({{ path: "/second", component: SecondRoute }}, []),
  Route({{ path: "/orgs/:orgId", component: OrgLayout }}, [
    Route({{ path: "projects/:projectId", component: ProjectLayout }}, [
      Route({{ path: "tasks/:taskId", component: TaskRoute }}, [])
    ])
  ]),
  Route({{ path: "/files/*", component: FilesRoute }}, [])
]);
const unmount = mount("#app", h(Router, {{ base: "/app/" }}, routeTree));
const initialRoute = app.textContent;
const baseHref = __tyrus_link_href("/second?tab=two#panel");
const baseHrefIsPrefixed = baseHref === "/app/second?tab=two#panel";
navigate("/second?tab=two#panel");
const updatedRoute = app.textContent;
const cleanupAfterNavigation = firstCleanupCount;
const queryAndHashPreserved = location().search() === "?tab=two" && location().hash() === "#panel";
window.history.back();
const backNavigationRestoredRoute = app.textContent === "first";
window.history.forward();
const forwardNavigationRestoredRoute = app.textContent === "second";
navigate("/files/docs/chapter?tab=two#section");
const wildcardRouteCapturedRemainder = app.textContent === "files:docs/chapter";
const wildcardHelperCapturedRemainder = JSON.parse(matchRoute("/files/*", "/files/docs/chapter?tab=two#section"))["*"] === "docs/chapter";
navigate("/orgs/acme/projects/42/tasks/7");
const threeLevelOutletsRenderMergedParams = app.textContent === "org:acmeproject:42task:7:acme:42";
const nestedRouteStaticHtml = renderToString(routeTree);
const nestedRouteStaticRenderingMatches = nestedRouteStaticHtml === "<section>org:acme<article>project:42<span>task:7:acme:42</span></article></section>";
const normalizedQueryAndHash = __tyrus_normalize_route_path("/second///?tab=one#details") === "/second";
const malformedParameterIsNoMatch = __tyrus_match_path("/item/:id", "/item/%E0%A4%A") === null;
const listenersBeforeUnmount = Number(window.listeners.has("popstate")) + Number(window.listeners.has("hashchange"));
const secondUnmount = mount("#second", h(Router, {{}}, []));
unmount();
const listenersAfterFirstUnmount = Number(window.listeners.has("popstate")) + Number(window.listeners.has("hashchange"));
secondUnmount();
const listenersAfterLastUnmount = Number(window.listeners.has("popstate")) + Number(window.listeners.has("hashchange"));
const nestedLayoutsDisposed = orgLayoutCleanupCount === 1 && projectLayoutCleanupCount === 1;
console.log(JSON.stringify({{
  initialRoute,
  baseHref,
  baseHrefIsPrefixed,
  updatedRoute,
  cleanupAfterNavigation,
  secondCleanupAcrossHistory: secondCleanupCount,
  queryAndHashPreserved,
  backNavigationRestoredRoute,
  forwardNavigationRestoredRoute,
  wildcardRouteCapturedRemainder,
  wildcardHelperCapturedRemainder,
  threeLevelOutletsRenderMergedParams,
  nestedRouteStaticRenderingMatches,
  normalizedQueryAndHash,
  malformedParameterIsNoMatch,
  listenersBeforeUnmount,
  listenersAfterFirstUnmount,
  listenersAfterLastUnmount,
  nestedLayoutsDisposed,
  appCleared: app.children.length === 0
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
        r#"{"initialRoute":"first","baseHref":"/app/second?tab=two#panel","baseHrefIsPrefixed":true,"updatedRoute":"second","cleanupAfterNavigation":1,"secondCleanupAcrossHistory":2,"queryAndHashPreserved":true,"backNavigationRestoredRoute":true,"forwardNavigationRestoredRoute":true,"wildcardRouteCapturedRemainder":true,"wildcardHelperCapturedRemainder":true,"threeLevelOutletsRenderMergedParams":true,"nestedRouteStaticRenderingMatches":true,"normalizedQueryAndHash":true,"malformedParameterIsNoMatch":true,"listenersBeforeUnmount":2,"listenersAfterFirstUnmount":2,"listenersAfterLastUnmount":0,"nestedLayoutsDisposed":true,"appCleared":true}"#
    );
}
