export function statusText(count: number): string {
  if (count === 0) return "nothing on the shelf";
  if (count === 1) return "1 book";
  return `${count} books`;
}
