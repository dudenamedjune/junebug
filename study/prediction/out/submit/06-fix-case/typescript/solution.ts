Here is the TypeScript code that will pass the provided tests:

```typescript
export type Status =
  | { kind: "saving" }
  | { kind: "saved" }
  | { kind: "failed"; detail: string };

export function label(status: Status): string {
  switch (status.kind) {
    case "saving":
    case "saved":
      return status.kind;
    case "failed":
      return status.detail;
  }
}
```

This code defines a `Status` type that can be either `{ kind: "saving" }`, `{ kind: "saved" }`, or `{ kind: "failed"; detail: string }`. The `label` function takes a `Status` and returns a string. If the status is `{ kind: "failed"; detail: string }`, it returns the detail string. Otherwise, it returns the kind string.
