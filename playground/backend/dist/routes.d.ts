import type { FastifyInstance } from "fastify";
declare const TYRUS_SANDBOX_ENVIRONMENT: readonly ["TYRUS_WASM_RUNTIME_LIB", "TYRUS_LLC", "TYRUS_WASM_LD", "LD_LIBRARY_PATH"];
export interface SandboxCheck {
    usable: boolean;
    reason?: string;
}
export declare function verifySandbox(): Promise<SandboxCheck>;
export declare function buildSandboxCommand(options: {
    useNsjail: boolean;
    tmpDir: string;
    tyrusBin: string;
    nsjailBin: string;
    environment?: Partial<Record<(typeof TYRUS_SANDBOX_ENVIRONMENT)[number], string>>;
    cgroupMount?: string;
    command?: string;
}): string;
export declare function playgroundRoutes(app: FastifyInstance): Promise<void>;
export {};
//# sourceMappingURL=routes.d.ts.map