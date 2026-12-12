import type { CodeLine } from "../data/marks";

export const CodeBlock = ({
  lines,
  prose = false,
  label,
}: {
  readonly lines: readonly CodeLine[];
  readonly prose?: boolean;
  readonly label: string;
}) => (
  <pre className={prose ? "code prose" : "code"} aria-label={label}>
    <code>
      {lines.map((line, index) => (
        <span className="ln" key={`${label}-${index}`}>
          {line.map((piece, pieceIndex) => (
            <span className={piece.mark === "plain" ? undefined : piece.mark} key={pieceIndex}>
              {piece.text}
            </span>
          ))}
        </span>
      ))}
    </code>
  </pre>
);
