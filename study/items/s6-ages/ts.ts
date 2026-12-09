type AgeError = { kind: "notNumber"; text: string } | { kind: "tooOld"; age: number };
type Result<T, E> = { ok: true; value: T } | { ok: false; error: E };

function parseAge(text: string): Result<number, AgeError> {
  const age = /^-?\d+$/.test(text) ? Number(text) : NaN;
  if (Number.isNaN(age)) return { ok: false, error: { kind: "notNumber", text } };
  if (!(age < 130)) return { ok: false, error: { kind: "tooOld", age } };
  return { ok: true, value: age };
}

for (const input of ["42", "abc", "200"]) {
  const result = parseAge(input);
  if (result.ok) console.log(`age ${result.value}`);
  else console.log(`rejected ${input}`);
}
