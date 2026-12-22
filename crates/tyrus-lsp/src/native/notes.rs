/// What an export does, shown after its signature.
#[allow(clippy::too_many_lines)]
pub(super) fn export_note(module: &str, name: &str) -> Option<&'static str> {
    Some(match (module, name) {
        ("tyrus:algorithm", "aStarInfo") => "A* shortest-path metrics",
        ("tyrus:algorithm", "ahoCorasickInfo") => "multi-pattern automaton metrics",
        ("tyrus:algorithm", "bellmanFordInfo") => {
            "Bellman-Ford passes, relaxations and negative-cycle evidence"
        }
        ("tyrus:algorithm", "bfsInfo") => "breadth-first traversal metrics",
        ("tyrus:algorithm", "biconnectedComponentsInfo") => "component result and low-link metrics",
        ("tyrus:algorithm", "binarySearchInfo") => "binary search snapshot and metrics",
        ("tyrus:algorithm", "boruvkaInfo") => "Boruvka phase metrics",
        ("tyrus:algorithm", "boyerMooreInfo") => "bad-character search metrics",
        ("tyrus:algorithm", "bubbleSortInfo") => {
            "sorted and original snapshots with deterministic Bubble Sort metrics"
        }
        ("tyrus:algorithm", "centroidDecomposition") => {
            "centroid decomposition over a tree (parentOf, depth)"
        }
        ("tyrus:algorithm", "dfsInfo") => "depth-first traversal metrics",
        ("tyrus:algorithm", "dijkstraInfo") => "Dijkstra shortest-path metrics",
        ("tyrus:algorithm", "dinicInfo") => "maximum-flow snapshot and level-graph metrics",
        ("tyrus:algorithm", "edmondsBlossomInfo") => "matching and augmenting-path metrics",
        ("tyrus:algorithm", "edmondsKarpInfo") => "maximum-flow snapshot and BFS metrics",
        ("tyrus:algorithm", "exponentialSearchInfo") => {
            "exponential range and binary search metrics"
        }
        ("tyrus:algorithm", "findBridgesInfo") => "bridge result and low-link metrics",
        ("tyrus:algorithm", "findCutVerticesInfo") => "articulation result and low-link metrics",
        ("tyrus:algorithm", "fleuryEulerianInfo") => "Eulerian path and bridge-choice metrics",
        ("tyrus:algorithm", "floydWarshallInfo") => {
            "Floyd-Warshall all-pairs distances and update metrics"
        }
        ("tyrus:algorithm", "heavyLightDecomposition") => {
            "heavy-light decomposition over a tree (queryPath, position, head)"
        }
        ("tyrus:algorithm", "hierholzerEulerianInfo") => "Eulerian path and stack metrics",
        ("tyrus:algorithm", "hungarianInfo") => "assignment and matrix metrics",
        ("tyrus:algorithm", "iddfsInfo") => "iterative-deepening traversal metrics",
        ("tyrus:algorithm", "interpolationSearchInfo") => "interpolation probes and estimates",
        ("tyrus:algorithm", "johnsonInfo") => "Johnson all-pairs distances and execution metrics",
        ("tyrus:algorithm", "kmpSearchInfo") => "prefix-function search metrics",
        ("tyrus:algorithm", "kruskalInfo") => "Kruskal construction metrics",
        ("tyrus:algorithm", "lcaBinaryLifting") => {
            "lowest common ancestor tables built with binary lifting (query)"
        }
        ("tyrus:algorithm", "levenshteinInfo") => "edit-distance metrics",
        ("tyrus:algorithm", "minCostMaxFlowInfo") => "flow and cost metrics",
        ("tyrus:algorithm", "minCutInfo") => "cut partitions and flow snapshot",
        ("tyrus:algorithm", "primInfo") => "Prim construction metrics",
        ("tyrus:algorithm", "pushRelabelInfo") => "maximum-flow snapshot and discharge metrics",
        ("tyrus:algorithm", "quickselectInfo") => "quickselect snapshot and partition metrics",
        ("tyrus:algorithm", "rabinKarpInfo") => "rolling-hash search metrics",
        ("tyrus:algorithm", "spfaInfo") => "SPFA queue and shortest-path metrics",
        ("tyrus:algorithm", "steinerTreeInfo") => "Steiner tree result and problem limits",
        ("tyrus:algorithm", "suffixArray") => {
            "starting indices of every suffix sorted lexicographically (direct O(n² log n) construction)"
        }
        ("tyrus:algorithm", "suffixArrayInfo") => {
            "deterministic suffix sorting rounds and comparison metrics"
        }
        ("tyrus:algorithm", "suffixTreeUkkonen") => {
            "suffix tree over a string built with Ukkonen's linear-time algorithm (getSuffixArray)"
        }
        ("tyrus:algorithm", "zAlgorithmInfo") => "Z-table construction metrics",
        ("tyrus:cli", "isTTY") => "true when stdout is an interactive terminal",
        ("tyrus:crypto", "argon2") => {
            "bounded asynchronous Argon2id hash/verify and work-factor migration checks"
        }
        ("tyrus:crypto", "cipher") => {
            "versioned AES-256-GCM envelopes, 32-byte keys, and optional authenticated AAD"
        }
        ("tyrus:crypto", "digest") => "create, sha256, sha384, sha512, md5 (legacy checksums only)",
        ("tyrus:crypto", "hmac") => "sha256, sha384, sha512",
        ("tyrus:crypto", "jwt") => {
            "allowlisted HMAC, RSA, ECDSA, and EdDSA signing/verification plus hardened JWK/JWKS verification; decodeUnverified returns attacker-controlled claims"
        }
        ("tyrus:crypto", "rand") => "uuidv7, uuidv4, ulid, randomBytes, randomInt, randomFloat",
        ("tyrus:crypto", "timingSafeEqual") => {
            "constant-time for equal lengths; length is not concealed"
        }
        ("tyrus:encoding", "base32") => {
            "canonical uppercase base32 encoding with padding and strict decoding"
        }
        ("tyrus:encoding", "base64") => {
            "standard base64 encoding with RFC 4648 padding and strict decoding"
        }
        ("tyrus:encoding", "base64Url") => {
            "unpadded URL-safe base64 encoding (`-`/`_`) and strict decoding"
        }
        ("tyrus:encoding", "hex") => "canonical lowercase hexadecimal encoding and strict decoding",
        ("tyrus:encoding", "radix") => "integer formatting and parsing in bases 2, 8, 10, and 16",
        ("tyrus:encoding", "utf16") => {
            "UTF-16 code units and explicit little-endian or big-endian byte conversion"
        }
        ("tyrus:encoding", "utf8") => "UTF-8 byte encoding and strict or lossy decoding",
        ("tyrus:http", "fetch") => {
            "with fetch.stream for a streaming response and fetch.get, fetch.post, fetch.put, fetch.patch, fetch.delete, fetch.head, fetch.options, fetch.connect, fetch.query and fetch.trace for each method"
        }
        ("tyrus:math", "E") => "base of natural logarithms",
        ("tyrus:math", "EPSILON") => "smallest difference between 1 and the next representable f64",
        ("tyrus:math", "LN10") => "natural logarithm of 10",
        ("tyrus:math", "LN2") => "natural logarithm of 2",
        ("tyrus:math", "LOG10E") => "base-10 logarithm of E",
        ("tyrus:math", "LOG2E") => "base-2 logarithm of E",
        ("tyrus:math", "PHI") => "the golden ratio, (1 + sqrt(5)) / 2",
        ("tyrus:math", "PI") => "ratio of circumference to diameter",
        ("tyrus:math", "SQRT2") => "square root of 2",
        ("tyrus:math", "TAU") => "two times PI (full circle in radians)",
        ("tyrus:utils", "styleText") => "or styleText.<style>...(text) for chained styles",
        _ => return None,
    })
}
