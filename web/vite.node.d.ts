// The one Node function `vite.config.ts` uses, so that the type check needs no Node typings.
declare module 'node:fs' {
  export function readFileSync(path: URL): Uint8Array;
}
