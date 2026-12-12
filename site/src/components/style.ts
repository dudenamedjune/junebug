import type { CSSProperties } from "react";

export const at = (index: number): CSSProperties => ({ "--i": index }) as CSSProperties;

export const barSize = (width: number, delay: number): CSSProperties =>
  ({ "--w": width, "--d": delay }) as CSSProperties;
