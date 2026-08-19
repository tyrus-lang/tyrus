const API_BASE = '/api/playground';
const MAX_CODE_SIZE = 8192;

type Encoding = 'gzip' | 'none';

interface CompressedCode {
    data: string;
    encoding: Encoding;
}

export async function share(code: string): Promise<string> {
    if (code.length > MAX_CODE_SIZE) {
        throw new Error('Code exceeds maximum shareable size (8KB)');
    }

    const compressed = await compressCode(code);

    const response = await fetch(API_BASE, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
            code: compressed.data,
            permanent: false,
            encoding: compressed.encoding,
        }),
    });

    if (!response.ok) {
        const body = await response.json().catch(() => ({}));
        throw new Error(body.error || 'Failed to create share link');
    }

    const result = await response.json();
    return window.location.origin + '/?id=' + result.shortId;
}

export async function load(shortId: string): Promise<string> {
    const response = await fetch(API_BASE + '/' + shortId);
    if (!response.ok) {
        throw new Error('Snippet not found');
    }

    const data = await response.json();
    let code: string = data.code;

    if (data.encoding === 'gzip') {
        const binary = Uint8Array.from(atob(code), (c) => c.charCodeAt(0));
        const body = new Response(binary).body;
        if (!body) {
            throw new Error('Failed to read compressed snippet');
        }
        const decompressed = body.pipeThrough(new DecompressionStream('gzip'));
        code = await new Response(decompressed).text();
    }

    return code;
}

async function compressCode(code: string): Promise<CompressedCode> {
    const byteLength = new TextEncoder().encode(code).length;
    if (byteLength < 100) {
        return { data: code, encoding: 'none' };
    }

    try {
        const encoder = new TextEncoder();
        const data = encoder.encode(code);

        const cs = new CompressionStream('gzip');
        const writer = cs.writable.getWriter();
        writer.write(data);
        writer.close();

        const reader = cs.readable.getReader();
        const chunks: Uint8Array[] = [];

        while (true) {
            const chunk = await reader.read();
            if (chunk.done) break;
            chunks.push(chunk.value);
        }

        const totalLength = chunks.reduce((acc, c) => acc + c.length, 0);
        const result = new Uint8Array(totalLength);
        let offset = 0;

        for (const chunk of chunks) {
            result.set(chunk, offset);
            offset += chunk.length;
        }

        // Chunked instead of String.fromCharCode(...result): spreading the
        // whole array as call arguments risks "too many function arguments"
        // on engines with a lower argument-count ceiling than V8's.
        const CHUNK_SIZE = 8192;
        let binaryStr = '';
        for (let chunkStart = 0; chunkStart < result.length; chunkStart += CHUNK_SIZE) {
            binaryStr += String.fromCharCode(...result.subarray(chunkStart, chunkStart + CHUNK_SIZE));
        }
        const base64 = btoa(binaryStr);
        return { data: base64, encoding: 'gzip' };
    } catch {
        return { data: code, encoding: 'none' };
    }
}
