export function emailOk(email: string): boolean {
  return email.includes("@") && email.includes("shelf");
}

export function emailError(submitted: boolean, email: string): string {
  if (submitted && !emailOk(email)) return "use a shelf address";
  return "";
}
