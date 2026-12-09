import SwiftUI

struct JoinView: View {
    @State private var name = ""
    @State private var email = ""
    @State private var news = false
    @State private var submitted = false

    private var emailOk: Bool { email.contains("@") && email.contains(".") }
    private var accepted: Bool { submitted && !name.trimmingCharacters(in: .whitespaces).isEmpty && emailOk }

    var body: some View {
        if accepted {
            VStack(alignment: .leading) {
                Text("you are on the list").font(.title)
                Text(name)
                Text(news ? "we will write to you" : "we will not write to you")
            }
        } else {
            VStack(alignment: .leading) {
                Text("join the shelf").font(.title)
                Text("name")
                TextField("ada lovelace", text: $name)
                if submitted && name.trimmingCharacters(in: .whitespaces).isEmpty {
                    Text("name is required")
                }
                Text("email")
                TextField("ada@shelf.test", text: $email)
                if submitted && !emailOk {
                    Text("email needs an @ and a dot")
                }
                Toggle("write to me", isOn: $news)
                Button("join") { submitted = true }
            }
        }
    }
}
