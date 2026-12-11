Here is the TypeScript code that will pass the tests:

```typescript
export interface Book {
  title: string;
}

export function kept(books: Book[], query: string): Book[] {
  return books.filter(book => book.title.toLowerCase().includes(query.toLowerCase()));
}
```

This code defines an interface `Book` with a `title` property and a function `kept` that takes an array of `Book` objects and a `query` string. The `kept` function filters the books array to only include books whose title includes the query, ignoring case.
