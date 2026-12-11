Here is the TypeScript code that solves the problem:

```typescript
class Member {
  name: string;
  city: string;

  constructor(name: string, city: string) {
    this.name = name;
    this.city = city;
  }

  cityMissing(): boolean {
    return this.city.trim() === "";
  }
}

export { Member };
```

And here are the tests:

```typescript
import assert from "node:assert/strict";
import test from "node:test";
import { Member } from "./solution.ts";

test("spaces are a missing city", () => {
  const member = new Member("John", "    ");
  assert.equal(member.cityMissing(), true);
});

test("ada is a city", () => {
  const member = new Member("John", "ada");
  assert.equal(member.cityMissing(), false);
