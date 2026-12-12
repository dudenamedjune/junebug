import type { IconName } from "./Icon";
import { Icon } from "./Icon";
import { at } from "./style";

const CARDS: readonly {
  readonly icon: IconName;
  readonly title: string;
  readonly body: readonly { readonly code?: string; readonly text: string }[];
  readonly diag?: string;
}[] = [
  {
    icon: "lock",
    title: "Every value is immutable",
    body: [{ text: "No pointers. No global mutable state." }],
  },
  {
    icon: "exit",
    title: "Effects stay at the edge",
    body: [
      { code: "print", text: "" },
      { text: ", " },
      { code: "fs", text: "" },
      { text: ", " },
      { code: "clock", text: "" },
      { text: ", " },
      { code: "env", text: "" },
      { text: ", " },
      { code: "process", text: "" },
      { text: ", and " },
      { code: "stdin", text: "" },
      { text: " are tracked and pushed to the host." },
    ],
  },
  {
    icon: "shield",
    title: "Pure positions are enforced",
    body: [
      { text: "An effect in a lambda, a derived " },
      { code: "let", text: "" },
      { text: ", or a top-level " },
      { code: "let", text: "" },
      { text: " is a core error. No override." },
    ],
    diag: "JB2011",
  },
  {
    icon: "memo",
    title: "Memoization is sound",
    body: [
      { text: "Structural equality gives sound memoization and replay, with zero " },
      { code: "useMemo", text: "" },
      { text: " or " },
      { code: "useCallback", text: "" },
      { text: " escape hatches." },
    ],
  },
];

const CardBody = ({ parts }: { readonly parts: readonly { readonly code?: string; readonly text: string }[] }) => (
  <p>
    {parts.map((part, index) =>
      part.code !== undefined ? (
        <code className="inline" key={`${part.code}-${index}`}>
          {part.code}
        </code>
      ) : (
        <span key={`${part.text}-${index}`}>{part.text}</span>
      ),
    )}
  </p>
);

export const Purity = () => (
  <section className="sec" id="purity" aria-labelledby="purity-h">
    <div className="wrap">
      <div className="sec-head reveal">
        <span className="kicker">Purity</span>
        <h2 className="h-sec" id="purity-h">
          Purity by construction
        </h2>
        <p>The compiler checks purity at build time. A panic still halts the module through jb_panic.</p>
      </div>
      <ul className="grid-4">
        {CARDS.map((card, index) => (
          <li className="card cell reveal" style={at(index)} key={card.title}>
            <span className="glyph">
              <Icon name={card.icon} />
            </span>
            <h3>{card.title}</h3>
            <CardBody parts={card.body} />
            {card.diag !== undefined ? <span className="diag">{card.diag}</span> : null}
          </li>
        ))}
      </ul>
    </div>
  </section>
);
