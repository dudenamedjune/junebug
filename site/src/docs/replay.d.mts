export const PHASE_ONE: readonly string[];
export const RETRY_LINES: readonly string[];
export const linesFor: (statements: readonly string[], widgets: number) => readonly string[];
export const replyFor: (query: string) => { readonly status: number; readonly body: string };
