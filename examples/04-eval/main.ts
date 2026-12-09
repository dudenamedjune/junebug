// a recursive enum, exhaustive match, and errors that travel with try
type Expr =
  | { kind: "num"; value: number }
  | { kind: "neg"; inner: Expr }
  | { kind: "add" | "mul" | "div"; left: Expr; right: Expr };

class DivByZero extends Error {}

function evaluate(expr: Expr): number {
  switch (expr.kind) {
    case "num": return expr.value;
    case "neg": return -evaluate(expr.inner);
    case "add": return evaluate(expr.left) + evaluate(expr.right);
    case "mul": return evaluate(expr.left) * evaluate(expr.right);
    case "div": {
      const divisor = evaluate(expr.right);
      if (divisor === 0) throw new DivByZero();
      return Math.trunc(evaluate(expr.left) / divisor);
    }
  }
}

function render(expr: Expr): string {
  switch (expr.kind) {
    case "num": return expr.value < 0 ? `(${expr.value})` : `${expr.value}`;
    case "neg": return `-${render(expr.inner)}`;
    case "add": return `(${render(expr.left)} + ${render(expr.right)})`;
    case "mul": return `${render(expr.left)} * ${render(expr.right)}`;
    case "div": return `${render(expr.left)} / ${render(expr.right)}`;
  }
}

const num = (value: number): Expr => ({ kind: "num", value });
const sum: Expr = { kind: "add", left: num(2), right: num(3) };
const sample: Expr = { kind: "mul", left: sum, right: { kind: "neg", inner: num(4) } };
const zero: Expr = { kind: "add", left: num(2), right: num(-2) };
const broken: Expr = { kind: "div", left: num(1), right: zero };
for (const expr of [sample, broken]) {
  try {
    console.log(`${render(expr)} = ${evaluate(expr)}`);
  } catch (error) {
    if (!(error instanceof DivByZero)) throw error;
    console.log(`${render(expr)} = error: division by zero`);
  }
}
