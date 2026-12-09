import { useState } from "react";

type Join = { name: string; email: string; news: boolean; submitted: boolean };
type Action = { kind: "submitting" } | { kind: "typing"; field: "name" | "email"; value: string } | { kind: "switching"; value: boolean };

function emailOk(email: string): boolean {
  return email.includes("@") && email.includes(".");
}

function nameError(state: Join): string {
  return state.submitted && state.name.trim() === "" ? "name is required" : "";
}

function emailError(state: Join): string {
  return state.submitted && !emailOk(state.email) ? "email needs an @ and a dot" : "";
}

function accepted(state: Join): boolean {
  return state.submitted && state.name.trim() !== "" && emailOk(state.email);
}

function newsLine(state: Join): string {
  return state.news ? "we will write to you" : "we will not write to you";
}

function update(state: Join, action: Action): Join {
  if (action.kind === "submitting") return { ...state, submitted: true };
  if (action.kind === "switching") return { ...state, news: action.value };
  if (action.field === "name") return { ...state, name: action.value };
  return { ...state, email: action.value };
}

export function JoinScreen() {
  const [state, setState] = useState<Join>({ name: "", email: "", news: false, submitted: false });
  if (accepted(state)) {
    return (
      <div>
        <h1>you are on the list</h1>
        <p>{state.name}</p>
        <p>{newsLine(state)}</p>
      </div>
    );
  }
  return (
    <form>
      <h1>join the shelf</h1>
      <label>
        name
        <input aria-label="name" value={state.name} placeholder="ada lovelace" onChange={(event) => setState(update(state, { kind: "typing", field: "name", value: event.target.value }))} />
      </label>
      {nameError(state) ? <p role="alert">{nameError(state)}</p> : null}
      <label>
        email
        <input aria-label="email" value={state.email} placeholder="ada@shelf.test" onChange={(event) => setState(update(state, { kind: "typing", field: "email", value: event.target.value }))} />
      </label>
      {emailError(state) ? <p role="alert">{emailError(state)}</p> : null}
      <label>
        <input type="checkbox" checked={state.news} onChange={(event) => setState(update(state, { kind: "switching", value: event.target.checked }))} />
        write to me
      </label>
      <button type="button" onClick={() => setState(update(state, { kind: "submitting" }))}>join</button>
    </form>
  );
}
