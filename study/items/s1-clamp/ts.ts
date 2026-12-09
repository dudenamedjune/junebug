function clamp(value: number, low: number, high: number): number {
  if (value < low) return low;
  if (value > high) return high;
  return value;
}

console.log(`${clamp(15, 0, 10)} ${clamp(-2, 0, 10)} ${clamp(7, 0, 10)}`);
