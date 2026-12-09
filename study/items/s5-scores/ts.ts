const scores = [72, 95, 88, 40, 100];
const passed = scores.filter((score) => score >= 80);
const best = passed.reduce((high, score) => (score > high ? score : high), 0);
console.log(`${passed.length} passed, best ${best}`);
