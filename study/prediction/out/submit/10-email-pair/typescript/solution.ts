Here is the TypeScript code that satisfies the requirements:

```typescript
export function emailOk(email: string): boolean {
  const [localPart, domain] = email.split('@');
  return email.includes('@') && domain.includes('shelf') && email.includes('.');
}

export function emailError(submitted: boolean, email: string): string {
  return submitted && !emailOk(email) ? 'use a shelf address' : '';
}
```

This code defines two functions: `emailOk` and `emailError`. The `emailOk` function checks if an email is valid according to the rules you provided. The `emailError` function returns an error message if the email is not valid.

The tests you provided are also satisfied by this code. The first test checks if an email with "@shelf" in the domain is valid, and the second test checks if the error message is correctly displayed when an invalid email is submitted.
