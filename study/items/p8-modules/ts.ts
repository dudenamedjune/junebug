// module shapes/main
import * as geometry from "./geometry.ts";

const origin: geometry.Point = { x: 0, y: 0 };
const corner: geometry.Point = { x: 3, y: 4 };
console.log(`distance: ${geometry.distance(origin, corner).toFixed(1)}`);
