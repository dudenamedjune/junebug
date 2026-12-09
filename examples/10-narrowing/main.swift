// a check narrows the type: after `if let`, the optional is a plain value
struct User { let name: String; let email: String?; let age: Int? }

func contact(_ user: User) -> String {
    if let email = user.email, let age = user.age, age >= 18 {
        return "\(user.name) <\(email)>"
    }
    return "\(user.name): no contact"
}

func domain(_ user: User) -> String {
    guard let email = user.email else { return "none" }
    return email.split(separator: "@").last.map(String.init) ?? "none"
}

let users = [User(name: "ana", email: "ana@mail.com", age: 31), User(name: "bo", email: "bo@mail.com", age: 15), User(name: "cy", email: nil, age: 40)]
for user in users { print("\(contact(user)) / \(domain(user))") }
