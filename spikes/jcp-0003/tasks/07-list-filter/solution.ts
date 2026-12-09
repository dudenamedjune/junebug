export function kept(books: { title: string }[], query: string): { title: string }[] {
  const needle = query.toLowerCase();
  if (needle === "") return books;
  return books.filter((book) => book.title.toLowerCase().includes(needle));
}
