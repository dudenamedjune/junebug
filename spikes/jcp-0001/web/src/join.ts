import type { Node } from "./node.ts";

/** Hand-lowering of screens/join.jb. */

export type Join = { name: string; email: string; news: boolean; submitted: boolean };

export type JoinAction =
  | { kind: "typing"; field: string; value: string }
  | { kind: "switching"; field: string; value: boolean }
  | { kind: "submitting" };

export function start(): Join {
  return { name: "", email: "", news: false, submitted: false };
}

export function emailOk(email: string): boolean {
  return email.includes("@") && email.includes(".");
}

export function nameError(state: Join): string {
  if (state.submitted && state.name.trim() === "") return "name is required";
  return "";
}

export function emailError(state: Join): string {
  if (state.submitted && !emailOk(state.email)) return "email needs an @ and a dot";
  return "";
}

export function accepted(state: Join): boolean {
  return state.submitted && state.name.trim() !== "" && emailOk(state.email);
}

export function newsLine(state: Join): string {
  return state.news ? "we will write to you" : "we will not write to you";
}

export function confirmation(state: Join): Node<JoinAction> {
  return {
    kind: "stack",
    axis: "down",
    children: [
      { kind: "text", value: "you are on the list", role: "title" },
      { kind: "text", value: state.name, role: "body" },
      { kind: "text", value: newsLine(state), role: "smallPrint" },
    ],
  };
}

export function form(state: Join): Node<JoinAction> {
  // jb:screens/join.jb:41
  return {
    kind: "stack",
    axis: "down",
    children: [
      { kind: "text", value: "join the shelf", role: "title" },
      { kind: "text", value: "name", role: "label" },
      { kind: "field", field: "name", value: state.name, hint: "ada lovelace" },
      { kind: "text", value: nameError(state), role: "error" },
      { kind: "text", value: "email", role: "label" },
      { kind: "field", field: "email", value: state.email, hint: "ada@shelf.test" },
      { kind: "text", value: emailError(state), role: "error" },
      { kind: "switch", field: "news", value: state.news, label: "write to me" },
      { kind: "gap", size: 8 },
      { kind: "button", label: "join", enabled: true, action: { kind: "submitting" } },
    ],
  };
}

export function view(state: Join): Node<JoinAction> {
  return accepted(state) ? confirmation(state) : form(state);
}

export function update(state: Join, action: JoinAction): Join {
  switch (action.kind) {
    case "typing":
      if (action.field === "name") return { ...state, name: action.value };
      if (action.field === "email") return { ...state, email: action.value };
      return state;
    case "switching":
      if (action.field === "news") return { ...state, news: action.value };
      return state;
    case "submitting":
      return { ...state, submitted: true };
  }
}
