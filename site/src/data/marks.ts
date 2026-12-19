export type Mark = "hl-stem" | "hl-name" | "hl-literal" | "hl-action" | "hl-comment" | "plain";

export type Piece = { readonly mark: Mark; readonly text: string };
export type CodeLine = readonly Piece[];

export const stem = (text: string): Piece => ({ mark: "hl-stem", text });
export const name = (text: string): Piece => ({ mark: "hl-name", text });
export const literal = (text: string): Piece => ({ mark: "hl-literal", text });
export const action = (text: string): Piece => ({ mark: "hl-action", text });
export const comment = (text: string): Piece => ({ mark: "hl-comment", text });
export const plain = (text: string): Piece => ({ mark: "plain", text });
