declare module '*/wasm-pkg/pipeline_wasm.js' {
  export default function init(
    input?: RequestInfo | URL | Response | BufferSource | WebAssembly.Module
  ): Promise<unknown>;
  export function convert_pipeline(requestJson: string): string;
  export function engine_metadata(): string;
}

declare module '*/seo/seo-data.mjs' {
  export const SITE_ORIGIN: string;
  export const SERVICE_NAME: string;
  export const VERSION: string;
  export const ENGINE_VERSION: string;
  export const IR_SCHEMA_VERSION: string;
  export const PLATFORMS: Array<{
    id: string;
    slug: string;
    name: string;
    file: string;
    runnerModelEn: string;
    runnerModelDe: string;
    secretsModelEn: string;
    secretsModelDe: string;
    approvalModelEn: string;
    approvalModelDe: string;
    linter: string;
  }>;
  export const DIRECTIONS: Array<{ slug: string; from: string; to: string }>;
  export const ROADMAP_PLATFORMS: Array<{
    name: string;
    status: string;
    noteEn: string;
    noteDe: string;
  }>;
  export function buildDirectionFeatures(
    fromId: string,
    toId: string
  ): Array<{
    featureEn: string;
    featureDe: string;
    status: string;
    statusEn: string;
    statusDe: string;
    notesEn: string;
    notesDe: string;
  }>;
}
