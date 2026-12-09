// count words with a pipeline: no loops that accumulate, no mutation
const source = "the cat and the hat and the bat";
const counts = source.split(" ").reduce((seen, word) => seen.set(word, (seen.get(word) ?? 0) + 1), new Map<string, number>());
const repeated = [...counts.entries()]
  .filter(([, value]) => value > 1)
  .sort((a, b) => b[1] - a[1])
  .map(([key, value]) => `${key} x${value}`);
console.log(`${counts.size} distinct words`);
console.log(repeated.join(", "));
