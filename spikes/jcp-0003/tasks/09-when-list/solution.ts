export function classify(size: number): string {
  if (size > 1000) return "huge";
  if (size > 100) return "big";
  return "small";
}
