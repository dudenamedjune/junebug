// a check narrows the type: after `!== null`, the maybe is a plain value
type User = { readonly name: string; readonly email: string | null; readonly age: number | null };

function contact(user: User): string {
  if (user.email !== null && user.age !== null && user.age >= 18) {
    return `${user.name} <${user.email}>`;
  }
  return `${user.name}: no contact`;
}

function domain(user: User): string {
  if (user.email === null) return "none";
  return user.email.split("@").at(-1) ?? "none";
}

const users: User[] = [
  { name: "ana", email: "ana@mail.com", age: 31 },
  { name: "bo", email: "bo@mail.com", age: 15 },
  { name: "cy", email: null, age: 40 },
];
for (const user of users) console.log(`${contact(user)} / ${domain(user)}`);
