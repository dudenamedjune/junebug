Here is the TypeScript code that will pass the tests:

```typescript
type Save =
  | { kind: "saving" }
  | { kind: "failed"; detail: string }
  | { kind: "saved" };

export function afterHearing(save: Save, detail: string): Save {
  switch (save.kind) {
    case "saving":
      return { kind: "failed", detail };
    case "failed":
    case "saved":
      return save;
    default:
      throw new Error("Invalid save kind");
  }
}
```

This code defines a type `Save` that can be either `saving`, `failed`, or `saved`. The `afterHearing` function takes a `Save` and a `detail` string, and returns a `Save`. If the input `Save` is `saving`, it returns a `failed` save with the given detail. If the input `Save` is `
