var TyrusShare = (function () {
    var MAX_CODE_SIZE = 8192;

    function apiBase() {
        return (window.PLAYGROUND_API_URL || '') + '/api/playground';
    }

    async function share(code) {
        if (code.length > MAX_CODE_SIZE) {
            throw new Error('Code exceeds maximum shareable size (8KB)');
        }

        var compressed = await compressCode(code);

        var response = await fetch(apiBase(), {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                code: compressed.data,
                permanent: false,
                encoding: compressed.encoding
            })
        });

        if (!response.ok) {
            var body = await response.json().catch(function () { return {}; });
            throw new Error(body.error || 'Failed to create share link');
        }

        var result = await response.json();
        return window.location.origin + '/?id=' + result.shortId;
    }

    async function load(shortId) {
        var response = await fetch(apiBase() + '/' + shortId);
        if (!response.ok) {
            throw new Error('Snippet not found');
        }

        var data = await response.json();
        var code = data.code;

        if (data.encoding === 'gzip') {
            var binary = Uint8Array.from(atob(code), function (c) { return c.charCodeAt(0); });
            var stream = new Response(binary).body;
            var decompressed = stream.pipeThrough(new DecompressionStream('gzip'));
            code = await new Response(decompressed).text();
        }

        return code;
    }

    async function compressCode(code) {
        var byteLength = new TextEncoder().encode(code).length;
        if (byteLength < 100) {
            return { data: code, encoding: 'none' };
        }

        try {
            var encoder = new TextEncoder();
            var data = encoder.encode(code);

            var cs = new CompressionStream('gzip');
            var writer = cs.writable.getWriter();
            writer.write(data);
            writer.close();

            var reader = cs.readable.getReader();
            var chunks = [];

            while (true) {
                var chunk = await reader.read();
                if (chunk.done) break;
                chunks.push(chunk.value);
            }

            var totalLength = chunks.reduce(function (acc, c) { return acc + c.length; }, 0);
            var result = new Uint8Array(totalLength);
            var offset = 0;

            for (var i = 0; i < chunks.length; i++) {
                result.set(chunks[i], offset);
                offset += chunks[i].length;
            }

            // Chunked instead of String.fromCharCode.apply(null, result): spreading
            // the whole array as call arguments risks "too many function arguments"
            // on engines with a lower argument-count ceiling than V8's.
            var CHUNK_SIZE = 8192;
            var binaryStr = '';
            for (var chunkStart = 0; chunkStart < result.length; chunkStart += CHUNK_SIZE) {
                binaryStr += String.fromCharCode.apply(null, result.subarray(chunkStart, chunkStart + CHUNK_SIZE));
            }
            var base64 = btoa(binaryStr);
            return { data: base64, encoding: 'gzip' };
        } catch {
            return { data: code, encoding: 'none' };
        }
    }

    return { share: share, load: load };
})();
