Here is the TypeScript code that will pass the tests:

```typescript
export function statusText(count: number): string {
  if (count === 0) {
    return "nothing on the shelf";
  } else if (count === 1) {
    return "1 book";
  } else {
    return `${count} books`;
  }
}
```

This function takes a count as input and returns the appropriate status message. If the count is 0, it returns "nothing on the shelf". If the count is 1, it returns "1 book". Otherwise, it returns the count followed by " books".
