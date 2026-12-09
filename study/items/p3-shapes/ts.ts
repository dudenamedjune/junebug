// swift-style protocols and value structs; derived values are computed, never stored
interface Shape {
  readonly area: number;
  readonly name: string;
}
const describe = (shape: Shape) => `${shape.name} with area ${shape.area.toFixed(2)}`;

class Circle implements Shape {
  readonly radius: number;
  constructor(radius: number) { this.radius = radius; }
  get area() { return 3.14159 * this.radius * this.radius; }
  get name() { return "circle"; }
}

class Rect implements Shape {
  readonly width: number;
  readonly height: number;
  constructor(width: number, height: number) { this.width = width; this.height = height; }
  get area() { return this.width * this.height; }
  get name() { return this.width === this.height ? "square" : "rect"; }
}

function biggest<T extends Shape>(shapes: T[]): T | undefined {
  return [...shapes].sort((a, b) => a.area - b.area).at(-1);
}

const shapes: Shape[] = [new Circle(1), new Rect(2, 3), new Rect(2, 2)];
for (const shape of shapes) console.log(describe(shape));
const big = biggest(shapes);
console.log(`biggest: ${big?.name ?? "none"}`);
