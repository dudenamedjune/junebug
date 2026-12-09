const n = Number(process.argv[2]);
const runs = Number(process.argv[3]);
const needle = process.argv[4];

function booksOf(count) {
  const out = new Array(count);
  for (let i = 0; i < count; i++) out[i] = { title: "Title-" + i, author: "Author-" + (i % 1000) };
  return out;
}

function match(rows, query) {
  const folded = query.toLowerCase();
  return rows.filter((row) => folded === ""
    || row.title.toLowerCase().includes(folded)
    || row.author.toLowerCase().includes(folded));
}

const rows = booksOf(n);
for (let i = 0; i < 3; i++) match(rows, needle);
const samples = [];
let count = 0;
for (let i = 0; i < runs; i++) {
  const t0 = performance.now();
  count = match(rows, needle).length;
  samples.push(performance.now() - t0);
}
process.stdout.write(JSON.stringify({ count, samples }));
