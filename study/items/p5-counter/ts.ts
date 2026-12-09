// the elm architecture: state flows down into view, messages flow up into update
type Model = { readonly count: number; readonly step: number };
type Msg = { kind: "increment" } | { kind: "decrement" } | { kind: "setStep"; step: number } | { kind: "reset" };

const label = (model: Model) => (model.count < 0 ? "below zero" : "ok");

function update(model: Model, msg: Msg): Model {
  switch (msg.kind) {
    case "increment": return { ...model, count: model.count + model.step };
    case "decrement": return { ...model, count: model.count - model.step };
    case "setStep": return { ...model, step: msg.step };
    case "reset": return { count: 0, step: 1 };
  }
}

const view = (model: Model) => `count ${model.count} (step ${model.step}, ${label(model)})`;

const start: Model = { count: 0, step: 1 };
const messages: Msg[] = [{ kind: "increment" }, { kind: "setStep", step: 5 }, { kind: "increment" },
  { kind: "decrement" }, { kind: "decrement" }, { kind: "decrement" }, { kind: "reset" }];
const states = messages.reduce((acc, msg) => [...acc, update(acc[acc.length - 1], msg)], [start]);
for (const model of states) console.log(view(model));
