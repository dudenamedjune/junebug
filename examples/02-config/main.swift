// parse "key = value" lines; every failure is a value, never an exception
enum ConfigError: Error {
    case badLine(line: Int, content: String)
    case badNumber(line: Int, content: String)
}

struct Entry {
    let key: String
    let value: Int
}

func describe(_ error: ConfigError) -> String {
    switch error {
    case let .badLine(line, content): return "line \(line): expected key = value, got \"\(content)\""
    case let .badNumber(line, content): return "line \(line): not a number: \"\(content)\""
    }
}

func trimmed(_ s: Substring) -> String { s.trimmingCharacters(in: .whitespaces) }

func isContent(_ line: String) -> Bool {
    let t = trimmed(Substring(line))
    return !t.isEmpty && !t.hasPrefix("#")
}

func parseLine(_ number: Int, _ content: String) -> Result<Entry, ConfigError> {
    let parts = content.split(separator: "=", omittingEmptySubsequences: false)
    guard parts.count == 2 else { return .failure(.badLine(line: number, content: content)) }
    let raw = trimmed(parts[1])
    guard let value = Int(raw) else { return .failure(.badNumber(line: number, content: raw)) }
    return .success(Entry(key: trimmed(parts[0]), value: value))
}

func parseConfig(_ source: String) -> Result<[Entry], ConfigError> {
    var entries: [Entry] = []
    let lines = source.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
    for (index, line) in lines.enumerated() where isContent(line) {
        switch parseLine(index + 1, trimmed(Substring(line))) {
        case let .success(entry): entries.append(entry)
        case let .failure(error): return .failure(error)
        }
    }
    return .success(entries)
}

import Foundation
let good = "# limits\nwidth = 80\nheight = 24"
let bad = "width = 80\ndepth = deep"
for source in [good, bad] {
    switch parseConfig(source) {
    case let .success(entries): print(entries.map { "\($0.key) -> \($0.value)" }.joined(separator: ", "))
    case let .failure(error): print("error: \(describe(error))")
    }
}
