import { useState } from "react";

export function JoinScreen() {
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [news, setNews] = useState(false);
  const [submitted, setSubmitted] = useState(false);
  const emailOk = email.includes("@") && email.includes(".");
  const accepted = submitted && name.trim() !== "" && emailOk;
  if (accepted) {
    return (
      <div>
        <h1>you are on the list</h1>
        <p>{name}</p>
        <p>{news ? "we will write to you" : "we will not write to you"}</p>
      </div>
    );
  }
  return (
    <form>
      <h1>join the shelf</h1>
      <label>
        name
        <input aria-label="name" value={name} placeholder="ada lovelace" onChange={(event) => setName(event.target.value)} />
      </label>
      {submitted && name.trim() === "" ? <p role="alert">name is required</p> : null}
      <label>
        email
        <input aria-label="email" value={email} placeholder="ada@shelf.test" onChange={(event) => setEmail(event.target.value)} />
      </label>
      {submitted && !emailOk ? <p role="alert">email needs an @ and a dot</p> : null}
      <label>
        <input type="checkbox" checked={news} onChange={(event) => setNews(event.target.checked)} />
        write to me
      </label>
      <button type="button" onClick={() => setSubmitted(true)}>join</button>
    </form>
  );
}
