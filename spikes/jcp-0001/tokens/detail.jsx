import { useEffect, useState } from "react";

export function DetailScreen({ bookId, load }) {
  const [status, setStatus] = useState("loading");
  const [error, setError] = useState("");
  const [book, setBook] = useState(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let live = true;
    setStatus("loading");
    load(bookId).then(
      (body) => {
        if (!live) return;
        const [title, author, summary] = body.split("|");
        setBook({ title, author, summary });
        setStatus("ready");
      },
      (reason) => {
        if (!live) return;
        setError(String(reason));
        setStatus("failed");
      },
    );
    return () => {
      live = false;
    };
  }, [bookId, attempt, load]);
  if (status === "loading") return <p role="progressbar">loading the book</p>;
  if (status === "failed") {
    return (
      <div>
        <h1>could not load the book</h1>
        <p role="alert">{error}</p>
        <button type="button" onClick={() => setAttempt((n) => n + 1)}>retry</button>
      </div>
    );
  }
  return (
    <article>
      <img alt={book.title} src={`shelf:/books/${bookId}/cover`} />
      <h1>{book.title}</h1>
      <p>{book.author}</p>
      <hr />
      <p>{book.summary}</p>
      <a href="#search">back to the shelf</a>
    </article>
  );
}
