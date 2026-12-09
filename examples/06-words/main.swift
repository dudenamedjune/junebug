// count words with a pipeline: no loops that accumulate, no mutation
let source = "the cat and the hat and the bat"
let words = source.split(separator: " ").map(String.init)
let counts = words.reduce(into: [(key: String, value: Int)]()) { seen, word in
    if let i = seen.firstIndex(where: { $0.key == word }) { seen[i].value += 1 } else { seen.append((word, 1)) }
}
let repeated = counts
    .filter { $0.value > 1 }
    .sorted { $0.value > $1.value }
    .map { "\($0.key) x\($0.value)" }
print("\(counts.count) distinct words")
print(repeated.joined(separator: ", "))
