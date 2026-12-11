import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import { useDispatch, useSelector } from "react-redux";

type JoinState = { name: string; email: string; news: boolean; submitted: boolean };

const join = createSlice({
  name: "join",
  initialState: { name: "", email: "", news: false, submitted: false } as JoinState,
  reducers: {
    setName(state, action: PayloadAction<string>) {
      state.name = action.payload;
    },
    setEmail(state, action: PayloadAction<string>) {
      state.email = action.payload;
    },
    setNews(state, action: PayloadAction<boolean>) {
      state.news = action.payload;
    },
    submit(state) {
      state.submitted = true;
    },
  },
});

const { setName, setEmail, setNews, submit } = join.actions;

function emailOk(email: string) {
  return email.includes("@") && email.includes(".");
}

export function JoinScreen() {
  const state = useSelector((root: { join: JoinState }) => root.join);
  const send = useDispatch();
  const accepted = state.submitted && state.name.trim() !== "" && emailOk(state.email);
  if (accepted) {
    return (
      <div>
        <h1>you are on the list</h1>
        <p>{state.name}</p>
        <p>{state.news ? "we will write to you" : "we will not write to you"}</p>
      </div>
    );
  }
  return (
    <form>
      <h1>join the shelf</h1>
      <label>
        name
        <input aria-label="name" value={state.name} placeholder="ada lovelace" onChange={(event) => send(setName(event.target.value))} />
      </label>
      {state.submitted && state.name.trim() === "" ? <p role="alert">name is required</p> : null}
      <label>
        email
        <input aria-label="email" value={state.email} placeholder="ada@shelf.test" onChange={(event) => send(setEmail(event.target.value))} />
      </label>
      {state.submitted && !emailOk(state.email) ? <p role="alert">email needs an @ and a dot</p> : null}
      <label>
        <input type="checkbox" checked={state.news} onChange={(event) => send(setNews(event.target.checked))} />
        write to me
      </label>
      <button type="button" onClick={() => send(submit())}>join</button>
    </form>
  );
}
