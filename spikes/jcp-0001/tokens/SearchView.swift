import SwiftUI

private struct Book: Identifiable {
    let id: String
    let title: String
    let author: String
}

private let catalog = [
    Book(id: "river", title: "the river", author: "june"),
    Book(id: "lamp", title: "a lamp in the stacks", author: "sam"),
    Book(id: "salt", title: "salt and paper", author: "june"),
    Book(id: "quiet", title: "quiet hours", author: "ada"),
]

struct SearchView: View {
    @State private var query = ""
    @State private var selected = ""

    private var found: [Book] {
        let needle = query.trimmingCharacters(in: .whitespaces).lowercased()
        return catalog.filter { needle.isEmpty || $0.title.lowercased().contains(needle) || $0.author.lowercased().contains(needle) }
    }

    private var status: String {
        switch found.count {
        case 0: return "no books match"
        case 1: return "1 book"
        default: return "\(found.count) books"
        }
    }

    var body: some View {
        VStack(alignment: .leading) {
            Text("shelf").font(.title)
            TextField("search books", text: $query)
            Text(status)
            if let book = catalog.first(where: { $0.id == selected }) {
                Text("selected: \(book.title)")
            }
            List(found) { book in
                Button(book.title) { selected = book.id }
                Text(book.author)
            }
        }
    }
}
