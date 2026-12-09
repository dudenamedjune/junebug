// module shapes/geometry: only exported names are visible to other modules
export type Point = { readonly x: number; readonly y: number };

export function distance(start: Point, end: Point): number {
  return Math.sqrt(square(start.x - end.x) + square(start.y - end.y));
}

function square(value: number): number {
  return value * value;
}
