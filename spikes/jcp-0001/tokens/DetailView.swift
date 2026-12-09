import SwiftUI

private struct Book {
    let title: String
    let author: String
    let summary: String
}

struct DetailView: View {
    let bookId: String
    let load: (String) async throws -> String
    @State private var status = "loading"
    @State private var error = ""
    @State private var book: Book?
    @State private var attempt = 0

    var body: some View {
        Group {
            if status == "loading" {
                ProgressView("loading the book")
            } else if status == "failed" {
                VStack(alignment: .leading) {
                    Text("could not load the book").font(.title)
                    Text(error)
                    Button("retry") { attempt += 1 }
                }
            } else if let book {
                ScrollView {
                    VStack(alignment: .leading) {
                        AsyncImage(url: URL(string: "shelf:/books/\(bookId)/cover"))
                        Text(book.title).font(.title)
                        Text(book.author)
                        Divider()
                        Text(book.summary)
                    }
                }
            }
        }
        .task(id: attempt) {
            status = "loading"
            do {
                let parts = try await load(bookId).split(separator: "|").map(String.init)
                book = Book(title: parts[0], author: parts[1], summary: parts[2])
                status = "ready"
            } catch {
                self.error = error.localizedDescription
                status = "failed"
            }
        }
    }
}
