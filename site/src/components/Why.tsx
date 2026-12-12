import { comment, literal, name, plain, stem, type CodeLine } from "../data/marks";
import { CodeBlock } from "./CodeBlock";
import { Icon } from "./Icon";
import { at, barSize } from "./style";

const profileLines: readonly CodeLine[] = [
  [stem("[capabilities]")],
  [name("require"), plain(" = "), literal("[]")],
  [comment("# pure module boundary. the host injects every side effect.")],
];

const checkLines: readonly CodeLine[] = [
  [literal("JB2021"), plain("  "), comment("secret leak rejection")],
  [literal("JB4101"), plain("  "), comment("quoted secret literal")],
  [literal("JB4003"), plain(": install and build scripts are not allowed.")],
];

const Bar = ({ label, width, delay, value, accent = false }: { readonly label: string; readonly width: number; readonly delay: number; readonly value: string; readonly accent?: boolean }) => (
  <div className="bar-row">
    <span className="k">{label}</span>
    <span className="bar-track">
      <span className={accent ? "bar-fill jb" : "bar-fill"} style={barSize(width, delay)} />
    </span>
    <span className="v">{value}</span>
  </div>
);

export const Why = () => (
  <section className="sec" id="why" aria-labelledby="why-h">
    <div className="wrap">
      <div className="sec-head reveal">
        <span className="kicker">Why Junebug</span>
        <h2 className="h-sec" id="why-h">
          Three reasons teams pick it
        </h2>
        <p>Each one points at the file that proves it.</p>
      </div>
      <div className="pillars">
        <article className="card pillar reveal" style={at(0)} id="pillar-factory">
          <h3>Single responsibility across the team</h3>
          <p>
            Junebug core owns pure domain logic, types, and state transitions. Thin ABI 1.0 host adapters own platform I/O and UI painting. Team profile <code className="inline">must</code>-rules enforce the boundary at build time, so it stops being a review comment.
          </p>
          <ul className="owns" aria-label="Who owns what">
            <li>
              <b>Junebug core</b>
              <span>pure domain logic, types, state transitions</span>
            </li>
            <li>
              <b>Host adapters</b>
              <span>platform I/O and UI painting</span>
            </li>
            <li>
              <b>Team profile</b>
              <span>
                <code className="inline">must</code>-rules checked at build time
              </span>
            </li>
          </ul>
          <div className="win" data-jb-theme="dark">
            <div className="win-bar sm">
              <span className="dots" aria-hidden="true"><i /><i /><i /></span>
              <span className="file">jb.toml</span>
            </div>
            <CodeBlock lines={profileLines} label="jb.toml capability boundary" />
          </div>
          <a className="link" href="https://github.com/dudenamedjune/junebug/tree/main/hosts/web" rel="noopener">
            See the web host
            <Icon name="arrow" small />
          </a>
        </article>
        <article className="card pillar reveal" style={at(1)} id="pillar-pq">
          <h3>Quantum-safe, and zero bytes when unused</h3>
          <p>
            NIST post-quantum crypto is built in. <code className="inline">ML-KEM-768/1024</code>, <code className="inline">ML-DSA-65/87</code>, <code className="inline">SLH-DSA-SHAKE-256s</code>, <code className="inline">XChaCha20-Poly1305</code>, <code className="inline">BLAKE3</code>, and <code className="inline">SHA-3-256</code>, with no RSA, ECDSA, or Ed25519.
          </p>
          <figure className="strip-d" aria-label="Dead-stripping. Programs that never import crypto never link jb-rt-crypto and add 0 bytes.">
            <div>
              <span className="row-l">01-hello and 06-words, no crypto import</span>
              <div className="bin">
                <span className="seg core">jb-rt</span>
                <span className="seg ghost">
                  <span>jb-rt-crypto, not linked</span>
                  <span className="zero">0 bytes</span>
                </span>
              </div>
            </div>
            <div>
              <span className="row-l">a program that imports crypto</span>
              <div className="bin">
                <span className="seg core">jb-rt</span>
                <span className="seg cr">jb-rt-crypto</span>
              </div>
            </div>
            <figcaption className="scale">Verified on the spike with 01-hello and 06-words. Segments are not to scale.</figcaption>
          </figure>
          <p>
            Secrets can&apos;t be printed (<code className="inline">JB2021</code>), and a quoted secret literal fails lint (<code className="inline">JB4101</code>). Signed packages run zero install or build scripts (<code className="inline">JB4003</code>, <code className="inline">SPEC.md §12.3</code>).
          </p>
          <div className="win" data-jb-theme="dark">
            <div className="win-bar sm">
              <span className="dots" aria-hidden="true"><i /><i /><i /></span>
              <span className="file">jb check</span>
            </div>
            <CodeBlock lines={checkLines} label="jb check diagnostics" />
          </div>
          <a className="link" href="https://github.com/dudenamedjune/junebug/blob/main/tools/pkg/src/manifest.rs" rel="noopener">
            Read the jb-pkg manifest rules
            <Icon name="arrow" small />
          </a>
        </article>
        <article className="card pillar reveal" style={at(2)} id="pillar-tokens">
          <h3>Token efficient</h3>
          <p>Real v0.3.0 counts from JCP-0010, in cl100k BPE tokens, compared with the previous Junebug syntax.</p>
          <div>
            <p className="big-n">-75%</p>
            <p className="ad-meta" style={{ marginTop: 6 }}>
              a counter screen, 177 → 45 BPE tokens and 25 → 5 lines. Separate from <code className="inline">examples/05-counter</code>.
            </p>
          </div>
          <div className="bars" role="img" aria-label="a counter screen. 177 tokens before, 45 tokens in v0.3.0. Separate from examples/05-counter.">
            <Bar label="before" width={100} delay={0} value="177" />
            <Bar label="v0.3.0" width={25.4} delay={1} value="45" accent />
          </div>
          <div>
            <p className="big-n">
              6<small>01-hello</small>
            </p>
            <p className="ad-meta" style={{ marginTop: 6 }}>
              <code className="inline">01-hello</code> is 6 tokens. <code className="inline">06-words</code> is 104 tokens.
            </p>
          </div>
          <div className="bars" role="img" aria-label="01-hello is 6 tokens. 06-words is 104 tokens.">
            <Bar label="01-hello" width={5.8} delay={2} value="6" accent />
            <Bar label="06-words" width={100} delay={3} value="104" />
          </div>
          <p>
            21 closed sentence frames, one canonical spelling, and a single-pass <code className="inline">jb check --json</code> leave little syntax to guess.
          </p>
          <p className="note" data-honest-note>
            The six logic examples grew 44%, 1313 → 1895. 06-words and the separate counter screen shrank.
          </p>
          <a className="link" href="https://github.com/dudenamedjune/junebug/blob/main/changes/JCP-0010.md" rel="noopener">
            See the counts in JCP-0010
            <Icon name="arrow" small />
          </a>
        </article>
      </div>
    </div>
  </section>
);
