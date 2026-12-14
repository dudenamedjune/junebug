//! Generate the documentation set from the grammar, the spec tables, and the checker.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use jb_check::node::Slot;
use jb_check::parse;

use crate::catalog::{self, task_error, task_node, task_word, BIND, CHOOSE, EACH, HELLO, NEXT};
use crate::ebnf::{self, Grammar, Rule};
use crate::engine::{self, render_demo, Task};
use crate::spec::{ErrorCode, Foreign, NodeKind, Spec};

const SOURCES: &[&str] = &[
    "grammar/syntax.ebnf",
    "grammar/lexical.ebnf",
    "SPEC.md",
    "tools/checker/src/parse.rs",
    "tools/checker/src/total/eval.rs",
];

const OWNERS: &[&str] = &[
    "tools/checker/src/lex.rs",
    "tools/checker/src/parse.rs",
    "tools/checker/src/node.rs",
    "tools/checker/src/check.rs",
    "tools/checker/src/shadow.rs",
    "tools/checker/src/total/types.rs",
    "tools/checker/src/total/eval.rs",
    "tools/lexer.py",
    "tools/parser.py",
];

const COLOR: &str =
    "type Color is one of\n  red\n  green\n  blue\n\nto probe()\n  Color.red < Color.green\n";
const VIEW: &str = "type Action is one of\n  increment\n\ntype Role is one of\n  title\n\nto screen(count: Int)\n  text(value: \"count {count}\", role: Role.title)\n";
const TESTP: &str = "to add(left: Int, right: Int) gives Int\n  left + right\n\ntest \"adds\"\n  expect(add(2, 3), 5)\n";
const GOOD_OR: &str = "to f(m: Int or nothing) gives Int\n  m or else 0\n";
const GOOD_FAIL: &str = "to main gives Int or Text\n  fail \"no\"\n";

struct Build {
    root: std::path::PathBuf,
    spec: Spec,
    grammar: Grammar,
    files: BTreeMap<String, String>,
    absent: Vec<String>,
    observed: Vec<String>,
}

struct Page {
    body: String,
}

pub fn files(root: &Path) -> Result<BTreeMap<String, String>, String> {
    for rel in OWNERS {
        if !root.join(rel).is_file() {
            return Err(format!("missing owner {rel}"));
        }
    }
    let spec = crate::spec::load(&read(root, "SPEC.md")?)?;
    let grammar = ebnf::load(
        &read(root, "grammar/syntax.ebnf")?,
        &read(root, "grammar/lexical.ebnf")?,
    )?;
    let mut build = Build {
        root: root.to_path_buf(),
        spec,
        grammar,
        files: BTreeMap::new(),
        absent: Vec::new(),
        observed: Vec::new(),
    };
    build.reference()?;
    build.guides()?;
    build.maps()?;
    build.prototypes()?;
    build.gaps()?;
    build.limits()?;
    build.index()?;
    Ok(build.files)
}

pub fn write(root: &Path, files: &BTreeMap<String, String>) -> Result<(), String> {
    for (rel, body) in files {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{rel}: {e}"))?;
        }
        std::fs::write(&path, body).map_err(|e| format!("{rel}: {e}"))?;
    }
    for prefix in ["docs", "site-prototype"] {
        remove_extra(root, &root.join(prefix), files)?;
    }
    Ok(())
}

impl Build {
    fn demo(&self, task: &Task) -> Result<String, String> {
        let demo = engine::prepare(task, &self.root)?;
        Ok(render_demo(&demo))
    }

    fn reference(&mut self) -> Result<(), String> {
        let words = self.grammar.words();
        let mut word_entries = Vec::new();
        for word in &words {
            let path = format!("docs/reference/words/{}.md", slug(word));
            let body = self.word_page(&path, word)?;
            word_entries.push((word.clone(), path.clone()));
            self.files.insert(path, body);
        }
        let nodes = self.spec.nodes.clone();
        let mut node_entries = Vec::new();
        for node in &nodes {
            let path = format!("docs/reference/nodes/{}.md", node.name);
            let body = self.node_page(&path, node)?;
            node_entries.push((node.name.clone(), path.clone()));
            self.files.insert(path, body);
        }
        let errors = self.spec.errors.clone();
        let mut error_entries = Vec::new();
        for err in &errors {
            let path = format!("docs/reference/errors/{}.md", err.code);
            let body = self.error_page(&path, err)?;
            error_entries.push((err.code.clone(), path.clone()));
            self.files.insert(path, body);
        }
        self.files.insert(
            "docs/reference/words.md".into(),
            catalog_index("Words", "docs/reference/words.md", &word_entries)?,
        );
        self.files.insert(
            "docs/reference/nodes.md".into(),
            catalog_index("Nodes", "docs/reference/nodes.md", &node_entries)?,
        );
        self.files.insert(
            "docs/reference/errors.md".into(),
            catalog_index("Errors", "docs/reference/errors.md", &error_entries)?,
        );
        Ok(())
    }

    fn word_page(&self, path: &str, word: &str) -> Result<String, String> {
        let mut page = Page::open(path, word, SOURCES, true);
        page.h2("Spelling");
        page.p(&format!("The spelling is `{word}`."))?;
        if self.grammar.phrases().iter().any(|p| p == word) {
            page.p("This phrase is one token.")?;
        } else {
            page.p("This word is one keyword.")?;
        }
        page.p(&format!(
            "The concept map files this word under {}.",
            concept(word)
        ))?;
        let rule_name = word_rule(word).unwrap_or("keyword");
        let rule = self
            .grammar
            .rule(rule_name)
            .or_else(|| self.grammar.rule_for_spelling(word))
            .ok_or_else(|| format!("no grammar rule for {word}"))?;
        grammar_section(&mut page, rule)?;
        meaning(&mut page, &self.spec, word)?;
        page.h2("Lowering");
        for line in lowering_lines(word) {
            page.p(line)?;
        }
        if let Some(node) = lowers_to(word) {
            if self.spec.nodes.iter().any(|n| n.name == node) {
                let href = rel_link(path, &format!("docs/reference/nodes/{node}.md"));
                page.raw(&format!("- [{node}]({href})\n\n"));
            }
        }
        llvm(&mut page)?;
        errors_section(&mut page, &self.spec, word, path)?;
        foreign_section(&mut page, &self.spec, word, path)?;
        page.h2("Example");
        let task = task_word(word).ok_or_else(|| format!("no task for {word}"))?;
        page.raw(&self.demo(&task)?);
        if word == "is one of" {
            page.raw("### enum order\n\n");
            page.raw(&self.demo(&Task::EvalProgram(COLOR.into()))?);
        }
        Ok(page.body)
    }

    fn node_page(&self, path: &str, node: &NodeKind) -> Result<String, String> {
        let mut page = Page::open(path, &node.name, SOURCES, true);
        page.h2("Spelling");
        page.p(&format!("The spelling is `{}`.", node.name))?;
        page.p("This is a syntax tree node kind.")?;
        page.p(&format!("This node is in the {} group.", node.group))?;
        if !node.fields.is_empty() {
            page.p("The fields from SPEC §6 are quoted below.")?;
            page.quote(&node.fields);
        }
        let rule = node_rule(&self.grammar, node)?;
        grammar_section(&mut page, rule)?;
        meaning(&mut page, &self.spec, &node.name)?;
        page.h2("Lowering");
        page.p(&format!("The syntax tree node is {}.", node.name))?;
        if node.name == "bin" {
            page.p("The bin node also covers or_expr, and_expr, cmp_op, mul_op, and orelse_expr.")?;
        }
        llvm(&mut page)?;
        errors_section(&mut page, &self.spec, &node.name, path)?;
        foreign_section(&mut page, &self.spec, &node.name, path)?;
        page.h2("Example");
        let task =
            task_node(&node.name).ok_or_else(|| format!("no task for node {}", node.name))?;
        page.raw(&self.demo(&task)?);
        if node.name == "bin" {
            for (label, task) in catalog::extra_bin_tasks() {
                if label == "add" {
                    continue;
                }
                page.raw(&format!("### {label}\n\n"));
                page.raw(&self.demo(&task)?);
            }
            let href = rel_link(path, "docs/reference/words/is-one-of.md");
            page.raw(&format!("- [is one of]({href})\n\n"));
        }
        if node.name == "float" {
            page.raw("### division by zero\n\n");
            page.raw(&self.demo(&Task::Eval("1.0 / 0.0".into()))?);
            page.raw("### negative zero\n\n");
            page.raw(&self.demo(&Task::Eval("-0.0 < 0.0".into()))?);
        }
        if node.name == "enum" {
            page.raw("### enum order\n\n");
            page.raw(&self.demo(&Task::EvalProgram(COLOR.into()))?);
        }
        if node.name == "let" {
            page.p("SPEC §6 shows this tree.")?;
            page.raw("```json\n{\"k\": \"let\", \"name\": \"total\", \"value\": {\"k\": \"bin\", \"op\": \"mul\", \"l\": {\"k\": \"name\", \"v\": \"price\"}, \"r\": {\"k\": \"int\", \"v\": 2}}}\n```\n\n");
        }
        Ok(page.body)
    }

    fn error_page(&mut self, path: &str, err: &ErrorCode) -> Result<String, String> {
        let task = task_error(&err.code).ok_or_else(|| format!("no task for {}", err.code))?;
        let demo = engine::prepare(&task, &self.root)?;
        if demo.info.contains("absent") {
            self.absent.push(err.code.clone());
        }
        if let Some(note) = &demo.note {
            self.observed.push(format!("{}: {note}", err.code));
        }
        let mut page = Page::open(path, &err.code, SOURCES, true);
        page.h2("Spelling");
        page.p(&format!("The code is {}.", err.code))?;
        page.p("The area is quoted below.")?;
        page.quote(&err.area);
        page.h2("Grammar");
        page.p("There is no grammar rule for an error code.")?;
        page.h2("Meaning");
        page.p("The code is defined in SPEC §11.5.")?;
        if let Some(text) = excerpt(&self.spec, "11.5") {
            page.quote(&text);
        }
        page.p("The spec summary is quoted below.")?;
        page.quote(&err.summary);
        page.h2("Lowering");
        page.p("An error code does not lower to a syntax tree node.")?;
        page.p("The program fails before a target sees it.")?;
        llvm(&mut page)?;
        page.h2("Errors");
        page.table(
            &["code", "fix"],
            &[vec![err.code.clone(), cell(fix_line(&err.code))]],
        );
        page.h2("Foreign spellings");
        let rows: Vec<&Foreign> = self
            .spec
            .foreign
            .iter()
            .filter(|row| norm_code(&row.code) == err.code)
            .collect();
        if rows.is_empty() {
            page.p("No row in SPEC §7.4 uses this code.")?;
        } else {
            let mut table = Vec::new();
            for row in rows {
                table.push(vec![
                    cell(&row.written.join(", ")),
                    cell(&row.answer),
                    cell(&row.fix),
                ]);
            }
            page.table(&["written", "answer", "fix"], &table);
        }
        page.h2("Example");
        page.raw(&render_demo(&demo));
        Ok(page.body)
    }

    fn guides(&mut self) -> Result<(), String> {
        self.files
            .insert("docs/tutorial/hello-to-store.md".into(), self.tutorial()?);
        self.files.insert(
            "docs/how-to/handle-a-failure.md".into(),
            self.howto_failure()?,
        );
        self.files
            .insert("docs/how-to/add-a-view.md".into(), self.howto_view()?);
        self.files
            .insert("docs/how-to/write-a-test.md".into(), self.howto_test()?);
        self.files.insert(
            "docs/how-to/read-a-diagnostic.md".into(),
            self.howto_diag()?,
        );
        self.files.insert(
            "docs/explanation/why-words-not-symbols.md".into(),
            self.explain_words()?,
        );
        self.files.insert(
            "docs/explanation/why-no-reassignment.md".into(),
            self.explain_bind()?,
        );
        self.files.insert(
            "docs/explanation/why-no-null.md".into(),
            self.explain_null()?,
        );
        Ok(())
    }

    fn tutorial(&self) -> Result<String, String> {
        let path = "docs/tutorial/hello-to-store.md";
        let mut page = Page::open(
            path,
            "From hello to a store",
            &[
                "SPEC.md",
                "grammar/syntax.ebnf",
                "examples/01-hello/main.jb",
                "examples/01-hello/expected.txt",
                "examples/02-config/main.jb",
                "examples/02-config/expected.txt",
                "examples/09-store/main.jb",
                "examples/09-store/expected.txt",
            ],
            true,
        );
        page.p("You will go from a printed line to a small store program.")?;
        page.p("Each step shows the program and its output.")?;
        page.p("The first steps run in the doc runner.")?;
        page.p("The last two steps parse here and match a saved output file.")?;
        page.h2("Print a line");
        page.p("You print one line of text.")?;
        page.raw(&self.demo(&Task::Run(HELLO.into()))?);
        page.h2("Bind a total");
        page.p("You bind total to the sum of two numbers.")?;
        page.raw(&self.demo(&Task::Run(BIND.into()))?);
        page.h2("Choose a branch");
        page.p("You print yes when the number is greater than zero.")?;
        page.raw(&self.demo(&Task::Run(CHOOSE.into()))?);
        page.h2("Walk a list");
        page.p("You print each word in a list.")?;
        page.raw(&self.demo(&Task::Run(EACH.into()))?);
        page.h2("Bind a new value");
        page.p("You do not change count.")?;
        page.p("You bind next from count.")?;
        page.raw(&self.demo(&Task::Run(NEXT.into()))?);
        page.h2("Read a config");
        page.p("The doc runner checks that this program parses.")?;
        page.p("It does not run print.")?;
        page.p("The lines below are examples/02-config/expected.txt.")?;
        page.p("The conformance suite prints that file with its TypeScript twin.")?;
        page.raw(&self.demo(&Task::Witness {
            jb: "examples/02-config/main.jb".into(),
            out: "examples/02-config/expected.txt".into(),
        })?);
        page.raw(&format!(
            "- [config program]({})\n\n",
            rel_link(path, "examples/02-config/main.jb")
        ));
        page.h2("Read a store");
        page.p("The doc runner checks that this program parses.")?;
        page.p("It does not run the store.")?;
        page.p("The lines below are examples/09-store/expected.txt.")?;
        page.p("The conformance suite prints that file with its TypeScript twin.")?;
        page.raw(&self.demo(&Task::Witness {
            jb: "examples/09-store/main.jb".into(),
            out: "examples/09-store/expected.txt".into(),
        })?);
        page.raw(&format!(
            "- [store program]({})\n\n",
            rel_link(path, "examples/09-store/main.jb")
        ));
        Ok(page.body)
    }

    fn howto_failure(&self) -> Result<String, String> {
        let path = "docs/how-to/handle-a-failure.md";
        let mut page = Page::open(path, "Handle a failure", SOURCES, true);
        page.p("Give the function an or type.")?;
        page.p("Use fail to return the failure.")?;
        page.p("Use or else to supply a value when the left side fails.")?;
        page.p("Use try to unwrap a success and return the failure.")?;
        page.p("This frontend does not run fail.")?;
        page.p("The formatter prints the program.")?;
        page.h2("A failure return");
        page.raw(&self.demo(&Task::Fmt(GOOD_FAIL.into()))?);
        page.h2("A default");
        page.raw(&self.demo(&Task::Fmt(GOOD_OR.into()))?);
        page.h2("A mismatched or else");
        page.raw(&self.demo(&task_error("JB2019").unwrap())?);
        let href = rel_link(path, "docs/reference/errors/JB2019.md");
        page.raw(&format!("- [JB2019]({href})\n\n"));
        Ok(page.body)
    }

    fn howto_view(&self) -> Result<String, String> {
        let path = "docs/how-to/add-a-view.md";
        let mut page = Page::open(path, "Add a view", SOURCES, true);
        page.p("A screen is an ordinary function.")?;
        page.p("The word screen is not in the grammar.")?;
        page.p("SPEC §14.6 says the result is a tree of plain data.")?;
        page.p("An adapter receives the nodes from SPEC §14.6.")?;
        page.p("It paints them.")?;
        page.p("This page does not call an adapter.")?;
        page.p("The formatter prints the function.")?;
        page.raw(&self.demo(&Task::Fmt(VIEW.into()))?);
        Ok(page.body)
    }

    fn howto_test(&self) -> Result<String, String> {
        let path = "docs/how-to/write-a-test.md";
        let mut page = Page::open(path, "Write a test", SOURCES, true);
        page.p("A test is a block named with test.")?;
        page.p("expect compares two values with is.")?;
        page.p("This frontend does not run jb test.")?;
        page.p("SPEC §9.9 names the output line.")?;
        page.p("The line starts with test, then the module and the name.")?;
        page.p("The formatter prints the test.")?;
        page.raw(&self.demo(&Task::Fmt(TESTP.into()))?);
        Ok(page.body)
    }

    fn howto_diag(&self) -> Result<String, String> {
        let path = "docs/how-to/read-a-diagnostic.md";
        let mut page = Page::open(path, "Read a diagnostic", SOURCES, true);
        page.p("code is the stable name.")?;
        page.p("message is one sentence.")?;
        page.p("fix is an edit when the tool can make one.")?;
        page.p("severity tells you whether the build fails.")?;
        page.p("This frontend prints the code and the message.")?;
        page.p("SPEC §11.4 also names file, line, and severity.")?;
        if let Some(text) = excerpt(&self.spec, "11.4") {
            page.quote(&text);
        }
        page.raw(&self.demo(&task_error("JB0002").unwrap())?);
        let href = rel_link(path, "docs/reference/errors/JB0002.md");
        page.raw(&format!("- [JB0002]({href})\n\n"));
        Ok(page.body)
    }

    fn explain_words(&self) -> Result<String, String> {
        let path = "docs/explanation/why-words-not-symbols.md";
        let mut page = Page::open(path, "Why words, not symbols", SOURCES, true);
        let row = self.spec.decision("d1").ok_or("missing d1")?;
        page.p("Decision d1 is in SPEC §17.1.")?;
        page.p("The token count was a tie.")?;
        page.p("The spec keeps words.")?;
        page.p("You can read a program out loud.")?;
        page.quote(&row.left);
        page.quote(&row.right);
        Ok(page.body)
    }

    fn explain_bind(&self) -> Result<String, String> {
        let path = "docs/explanation/why-no-reassignment.md";
        let mut page = Page::open(path, "Why no reassignment", SOURCES, true);
        let row = self.spec.decision("d3").ok_or("missing d3")?;
        page.p("Decision d3 is in SPEC §17.1.")?;
        page.p("A binding does not change.")?;
        page.p("You bind a new name.")?;
        page.p("You fold a list with reduce.")?;
        page.quote(&row.left);
        page.quote(&row.right);
        page.raw(&self.demo(&Task::Run(NEXT.into()))?);
        Ok(page.body)
    }

    fn explain_null(&self) -> Result<String, String> {
        let path = "docs/explanation/why-no-null.md";
        let mut page = Page::open(path, "Why no null", SOURCES, true);
        let row = self.spec.question("q14").ok_or("missing q14")?;
        page.p("Question q14 is in SPEC §17.3.")?;
        page.p("The spec keeps the name Nothing.")?;
        page.p("Section 17.1 has no decision row for null.")?;
        page.p("Section 7.4 rejects the spellings null, nil, and None.")?;
        page.p("The gap list records that missing decision.")?;
        page.quote(&row.left);
        page.quote(&row.right);
        page.raw(&format!("- [gaps]({})\n\n", rel_link(path, "docs/gaps.md")));
        Ok(page.body)
    }

    fn maps(&mut self) -> Result<(), String> {
        self.pipeline()?;
        self.concepts()?;
        self.rails()?;
        Ok(())
    }

    fn pipeline(&mut self) -> Result<(), String> {
        let path = "docs/map/pipeline.md";
        let mut page = Page::open(path, "Pipeline", SOURCES, true);
        page.p("The table names the file that owns each stage today.")?;
        page.p("A spec only stage has no crate.")?;
        page.p("The lexer in this repo is tools/checker/src/lex.rs.")?;
        page.p("tools/lexer.py is an earlier lexer.")?;
        page.p("The parser in this repo is tools/checker/src/parse.rs.")?;
        page.p("tools/parser.py is an earlier parser.")?;
        page.p("The checker covers profiles, shadowing, purity, and operator types.")?;
        page.p("The rest of the type checker is spec only.")?;
        page.p("No file defines an IR.")?;
        page.p("No file lowers a program to LLVM.")?;
        page.p("No file lowers a program to Wasm.")?;
        page.p("SPEC §2.6 names that release path.")?;
        if let Some(text) = excerpt(&self.spec, "2.6") {
            page.quote(&text);
        }
        page.p("An adapter paints a screen.")?;
        page.p("It is not a pipeline stage.")?;
        page.p("Read SPEC §14.8 for the boundary.")?;
        page.p("Spikes under spikes/ are measurements.")?;
        page.p("They are not the compiler.")?;
        page.raw("| stage | owner | status |\n| --- | --- | --- |\n");
        page.raw("| source text | the .jb file | present |\n");
        page.raw("| lexer | tools/checker/src/lex.rs | present |\n");
        page.raw("| parser | tools/checker/src/parse.rs | present |\n");
        page.raw("| syntax tree | tools/checker/src/node.rs | present |\n");
        page.raw(
            "| checker | tools/checker/src/check.rs and tools/checker/src/total/ | partial |\n",
        );
        page.raw("| IR | no file | spec only |\n");
        page.raw("| targets | no file | spec only |\n\n");
        let mermaid = "flowchart LR\n  source[source text] --> lexer --> parser --> tree[syntax tree] --> checker --> ir[IR] --> targets\n";
        page.raw(&format!("```mermaid\n{mermaid}```\n\n"));
        page.raw("![pipeline](pipeline.svg)\n\n");
        for rel in [
            "tools/checker/src/lex.rs",
            "tools/checker/src/parse.rs",
            "tools/checker/src/node.rs",
            "tools/checker/src/check.rs",
        ] {
            page.raw(&format!("- [{rel}]({})\n", rel_link(path, rel)));
        }
        page.raw("\n");
        self.files.insert(path.into(), page.body);
        self.files
            .insert("docs/map/pipeline.svg".into(), pipeline_svg());
        Ok(())
    }

    fn concepts(&mut self) -> Result<(), String> {
        let path = "docs/map/concepts.md";
        let mut page = Page::open(path, "Concepts", SOURCES, true);
        page.p("Each keyword and phrase maps to one concept.")?;
        page.p("Store, views, and effects have no keyword.")?;
        page.p("The names under those groups are library names from SPEC §14.")?;
        page.p("They are not keywords.")?;
        let mut groups: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
        for word in self.grammar.words() {
            groups.entry(concept(&word)).or_default().push(word);
        }
        let mut mermaid = String::from("flowchart LR\n");
        for (group, words) in &groups {
            mermaid.push_str(&format!("  {group}[{group}]\n"));
            for word in words {
                let id = mermaid_id(word);
                mermaid.push_str(&format!("  {id}[\"{word}\"] --> {group}\n"));
            }
            page.h2(group);
            for word in words {
                let href = rel_link(path, &format!("docs/reference/words/{}.md", slug(word)));
                page.raw(&format!("- [{word}]({href})\n"));
            }
            page.raw("\n");
        }
        mermaid.push_str("  store[store]\n  views[views]\n  effects[effects]\n");
        for (name, group) in [
            ("Store", "store"),
            ("send", "store"),
            ("rewound", "store"),
            ("update", "store"),
            ("screen", "views"),
            ("get", "effects"),
            ("wait", "effects"),
            ("save", "effects"),
            ("load", "effects"),
        ] {
            let id = mermaid_id(name);
            mermaid.push_str(&format!("  {id}[\"{name}\"] --> {group}\n"));
        }
        page.h2("store");
        page.p("Store, send, rewound, and update are library names.")?;
        page.h2("views");
        page.p("A screen is a function, not a keyword.")?;
        page.h2("effects");
        page.p("get, wait, save, and load are library names.")?;
        page.raw(&format!("```mermaid\n{mermaid}```\n\n"));
        page.raw("![concepts](concepts.svg)\n\n");
        self.files.insert(path.into(), page.body);
        self.files
            .insert("docs/map/concepts.svg".into(), concept_svg(&groups));
        Ok(())
    }

    fn rails(&mut self) -> Result<(), String> {
        let mut entries = Vec::new();
        let mut used = BTreeSet::new();
        let syntax = self.grammar.syntax.clone();
        let lexical = self.grammar.lexical.clone();
        for (file, rules) in [
            ("grammar/syntax.ebnf", syntax),
            ("grammar/lexical.ebnf", lexical),
        ] {
            for rule in rules {
                let mut name = rule.name.clone();
                if !used.insert(name.clone()) {
                    name = format!("lex-{}", rule.name);
                    used.insert(name.clone());
                }
                let path = format!("docs/map/rail/{name}.md");
                let mut page = Page::open(&path, &name, &[file, "SPEC.md"], true);
                page.p(&format!(
                    "The diagram is generated from the rule {}.",
                    rule.name
                ))?;
                let mermaid = ebnf::mermaid(&rule.expr);
                page.raw(&format!("```mermaid\n{mermaid}\n```\n\n"));
                page.raw(&format!("![{name}]({name}.svg)\n\n"));
                page.raw(&format!("```ebnf\n{}\n```\n\n", rule.raw.trim()));
                self.files
                    .insert(format!("docs/map/rail/{name}.svg"), ebnf::svg(&rule.expr));
                self.files.insert(path.clone(), page.body);
                entries.push((name, path));
            }
        }
        let path = "docs/map/grammar.md";
        let mut page = Page::open(
            path,
            "Grammar diagrams",
            &["grammar/syntax.ebnf", "grammar/lexical.ebnf", "SPEC.md"],
            true,
        );
        page.p("Each rule has a railroad diagram.")?;
        page.p("The diagram is mermaid plus an svg file.")?;
        for (name, target) in &entries {
            page.raw(&format!("- [{name}]({})\n", rel_link(path, target)));
        }
        page.raw("\n");
        self.files.insert(path.into(), page.body);
        Ok(())
    }

    fn prototypes(&mut self) -> Result<(), String> {
        for (dir, link_spec) in [
            ("site-prototype/markdown", true),
            ("site-prototype/mdbook/src", false),
        ] {
            self.files.insert(
                format!("{dir}/let.md"),
                self.small_let(&format!("{dir}/let.md"), link_spec)?,
            );
            self.files.insert(
                format!("{dir}/pipeline.md"),
                self.small_pipe(&format!("{dir}/pipeline.md"), link_spec)?,
            );
            self.files.insert(
                format!("{dir}/hello.md"),
                self.small_hello(&format!("{dir}/hello.md"), link_spec)?,
            );
        }
        self.files
            .insert("site-prototype/mdbook/src/SUMMARY.md".into(), summary_md()?);
        self.files.insert(
            "site-prototype/mdbook/book.toml".into(),
            "[book]\ntitle = \"junebug docs prototype\"\nsrc = \"src\"\nlanguage = \"en\"\n\n[build]\nbuild-dir = \"book\"\ncreate-missing = false\n".into(),
        );
        let keywords = self.grammar.keywords();
        let mut ebnf_page = Page::open(
            "site-prototype/from-ebnf/keywords.md",
            "Keywords from the grammar",
            SOURCES,
            true,
        );
        ebnf_page.p("This list is the keyword rule only.")?;
        ebnf_page.p("It omits node kinds.")?;
        ebnf_page.p("It omits JB codes.")?;
        for word in &keywords {
            ebnf_page.raw(&format!("- {word}\n"));
        }
        ebnf_page.raw("\n");
        let tree = parse(HELLO).map_err(|e| format!("hello parse: {}", e.msg))?;
        let mut kinds = BTreeSet::new();
        collect_kinds(&tree, &mut kinds);
        let mut parser_page = Page::open(
            "site-prototype/from-parser/hello-tree.md",
            "Nodes from one parse",
            SOURCES,
            true,
        );
        parser_page.p("This list is the node kinds in one hello program.")?;
        parser_page.p("It omits words that the program does not use.")?;
        parser_page.p("It omits JB codes.")?;
        for kind in &kinds {
            parser_page.raw(&format!("- {kind}\n"));
        }
        parser_page.raw("\n");
        parser_page.raw(&self.demo(&Task::Run(HELLO.into()))?);
        self.files.insert(
            "site-prototype/from-ebnf/keywords.md".into(),
            ebnf_page.body,
        );
        self.files.insert(
            "site-prototype/from-parser/hello-tree.md".into(),
            parser_page.body,
        );
        self.files.insert(
            "docs/prototype/comparison.md".into(),
            comparison(
                keywords.len(),
                self.grammar.words().len(),
                self.spec.nodes.len(),
                self.spec.errors.len(),
                kinds.len(),
            )?,
        );
        Ok(())
    }

    fn small_let(&self, path: &str, link_spec: bool) -> Result<String, String> {
        let mut page = Page::open(path, "let", SOURCES, link_spec);
        page.p("This small page shows one binding.")?;
        page.p("The full word page lives in the reference set.")?;
        page.raw(&self.demo(&Task::Run(BIND.into()))?);
        Ok(page.body)
    }

    fn small_pipe(&self, path: &str, link_spec: bool) -> Result<String, String> {
        let mut page = Page::open(path, "Pipeline prototype", SOURCES, link_spec);
        page.p("This diagram is the pipeline.")?;
        page.p("IR and targets are spec only.")?;
        page.raw("```mermaid\nflowchart LR\n  source[source text] --> lexer --> parser --> tree[syntax tree] --> checker --> ir[IR] --> targets\n```\n\n");
        Ok(page.body)
    }

    fn small_hello(&self, path: &str, link_spec: bool) -> Result<String, String> {
        let mut page = Page::open(path, "Hello", SOURCES, link_spec);
        page.p("This page prints one line.")?;
        page.raw(&self.demo(&Task::Run(HELLO.into()))?);
        Ok(page.body)
    }

    fn gaps(&mut self) -> Result<(), String> {
        let path = "docs/gaps.md";
        let mut page = Page::open(path, "Candidate buggies", SOURCES, true);
        page.p("These notes are candidates for June.")?;
        page.p("They are not filed changes.")?;
        page.h2("No per-node LLVM or Wasm form");
        page.p("SPEC §2.6 names LLVM and Wasm as the release path.")?;
        page.p("No section gives a per-node LLVM form.")?;
        page.p("No section gives a per-node Wasm form.")?;
        page.p("This is a candidate buggy.")?;
        page.h2("No IR between the checker and the targets");
        page.p("The pipeline has a checker and then a target.")?;
        page.p("No section defines an IR between them.")?;
        page.p("This is a candidate buggy.")?;
        page.h2("No decision record for null");
        page.p("Section 17.1 has no decision row for null.")?;
        page.p("Question q14 keeps the name Nothing.")?;
        page.p("Section 7.4 rejects the spellings null, nil, and None.")?;
        page.p("No decision says why there is no null value.")?;
        page.p("This is a candidate buggy.")?;
        page.h2("No adapter function signature");
        page.p("Section 14.8 says an adapter receives nodes.")?;
        page.p("It sends typing, switching, and hearing.")?;
        page.p("No section gives a function signature for that adapter.")?;
        page.p("This is a candidate buggy.")?;
        self.files.insert(path.into(), page.body);
        Ok(())
    }

    fn limits(&mut self) -> Result<(), String> {
        let path = "docs/limits.md";
        let mut page = Page::open(path, "Implementation limits", SOURCES, true);
        page.p("These limits are in this frontend.")?;
        page.p("They are not spec gaps.")?;
        page.p("The doc runner prints text, bindings, if, and for each.")?;
        page.p("It does not run the store.")?;
        page.p("It does not run tests.")?;
        page.p("It does not lower to LLVM or Wasm.")?;
        page.p("The operator checker evaluates the fenced expressions.")?;
        page.p("That is jb-check eval, not a full program runner.")?;
        page.p("Worked programs in the tutorial match a saved file.")?;
        page.p("The conformance suite prints that file with its TypeScript twin.")?;
        page.p("SPEC §2.6 says cranelift did not run.")?;
        if self.observed.is_empty() {
            page.p("No sample reported a different code than the spec.")?;
        } else {
            page.p("These samples report a different code than the spec names.")?;
            for note in &self.observed {
                page.p(note)?;
            }
        }
        page.p("These codes are specified.")?;
        page.p("This frontend does not report them for the sample program.")?;
        for code in &self.absent {
            page.raw(&format!("- {code}\n"));
        }
        page.raw("\n");
        self.files.insert(path.into(), page.body);
        Ok(())
    }

    fn index(&mut self) -> Result<(), String> {
        let path = "docs/README.md";
        let pages = self.files.keys().filter(|k| k.ends_with(".md")).count() + 1;
        let svgs = self.files.keys().filter(|k| k.ends_with(".svg")).count();
        let mut page = Page::open(path, "Junebug docs", SOURCES, true);
        page.p("These pages are generated.")?;
        page.p("Do not edit them by hand.")?;
        page.p("Edit the generator and run the command.")?;
        page.p(&format!("This set has {pages} markdown pages."))?;
        page.p(&format!("This set has {svgs} svg diagrams."))?;
        page.p(&format!("Word pages: {}.", self.grammar.words().len()))?;
        page.p(&format!("Node pages: {}.", self.spec.nodes.len()))?;
        page.p(&format!("Error pages: {}.", self.spec.errors.len()))?;
        page.p("GitHub Actions is not the gate for these docs.")?;
        page.p("Run the three commands on a local machine.")?;
        page.p("This branch does not publish a site.")?;
        page.p("Regenerate the docs with this command.")?;
        page.raw("```sh\ncargo run --manifest-path tools/Cargo.toml -p jb-docs -- generate\ncargo run --manifest-path tools/Cargo.toml -p jb-docs -- check\ncargo run --manifest-path tools/Cargo.toml -p jb-conformance -- doctest\n```\n\n");
        for (label, target) in [
            ("Words", "docs/reference/words.md"),
            ("Nodes", "docs/reference/nodes.md"),
            ("Errors", "docs/reference/errors.md"),
            ("Tutorial", "docs/tutorial/hello-to-store.md"),
            ("Handle a failure", "docs/how-to/handle-a-failure.md"),
            ("Add a view", "docs/how-to/add-a-view.md"),
            ("Write a test", "docs/how-to/write-a-test.md"),
            ("Read a diagnostic", "docs/how-to/read-a-diagnostic.md"),
            ("Why words", "docs/explanation/why-words-not-symbols.md"),
            (
                "Why no reassignment",
                "docs/explanation/why-no-reassignment.md",
            ),
            ("Why no null", "docs/explanation/why-no-null.md"),
            ("Pipeline", "docs/map/pipeline.md"),
            ("Concepts", "docs/map/concepts.md"),
            ("Grammar", "docs/map/grammar.md"),
            ("Gaps", "docs/gaps.md"),
            ("Limits", "docs/limits.md"),
            ("Prototype comparison", "docs/prototype/comparison.md"),
        ] {
            page.raw(&format!("- [{label}]({})\n", rel_link(path, target)));
        }
        page.raw("\n");
        self.files.insert(path.into(), page.body);
        Ok(())
    }
}

fn comparison(
    keywords: usize,
    words: usize,
    nodes: usize,
    codes: usize,
    tree_nodes: usize,
) -> Result<String, String> {
    let path = "docs/prototype/comparison.md";
    let mut page = Page::open(path, "Generator and site format", SOURCES, true);
    page.p("Two small prototypes sit next to the full set.")?;
    page.h2("Parser tree");
    page.p("The parser tree prototype reads one program.")?;
    page.p("It lists the node kinds in that tree.")?;
    page.p("A program that skips a word leaves that word out.")?;
    page.p("It does not read the error table.")?;
    page.p("It drifts when the parser lags the spec.")?;
    page.h2("EBNF text");
    page.p("The EBNF prototype reads the keyword rule.")?;
    page.p("It lists those keywords.")?;
    page.p("It does not list node kinds such as bin.")?;
    page.p("It does not list JB codes.")?;
    page.h2("Combined index");
    page.p("The shipped pages read a real EBNF parse.")?;
    page.p("They also read the spec tables for nodes, codes, and foreign spellings.")?;
    page.p("Each example is checked by the parser.")?;
    page.p("That is the low drift choice.")?;
    page.p("An EBNF only page misses nodes and codes.")?;
    page.p("A parser only page misses spec only codes.")?;
    page.h2("Site format");
    page.p("The shipped pages are markdown files in docs/.")?;
    page.p("The mdbook prototype copies three pages.")?;
    page.p("It also adds a summary file.")?;
    page.p("A second tool can fail to build.")?;
    page.p("The summary file can drift from the page list.")?;
    page.p("Plain markdown has no second tool.")?;
    page.h2("Counts");
    page.p(&format!("The keyword rule lists {keywords} keywords."))?;
    page.p(&format!("The hello tree lists {tree_nodes} node kinds."))?;
    page.p(&format!(
        "The shipped set lists {words} words, {nodes} nodes, and {codes} codes."
    ))?;
    page.p("The EBNF parse is one read of the grammar files.")?;
    page.p("The parser prototype is one parse of one file.")?;
    page.p("The shipped generator does both, plus the spec tables.")?;
    page.p("Plain markdown needs no extra tool.")?;
    page.p("mdbook needs a second tool.")?;
    page.p("The measured times are in docs/prototype/last-run.txt.")?;
    page.h2("Recommendation");
    page.p("Generate from the EBNF parse plus the spec tables.")?;
    page.p("Keep the parser as the witness for examples.")?;
    page.p("Ship plain markdown in docs/.")?;
    page.p("Do not publish a site from this branch.")?;
    for (label, target) in [
        ("EBNF prototype", "site-prototype/from-ebnf/keywords.md"),
        (
            "Parser prototype",
            "site-prototype/from-parser/hello-tree.md",
        ),
        ("Markdown prototype", "site-prototype/markdown/let.md"),
        ("mdbook prototype", "site-prototype/mdbook/src/let.md"),
    ] {
        page.raw(&format!("- [{label}]({})\n", rel_link(path, target)));
    }
    page.raw("\n");
    Ok(page.body)
}

fn summary_md() -> Result<String, String> {
    let mut page = Page::open(
        "site-prototype/mdbook/src/SUMMARY.md",
        "Summary",
        SOURCES,
        false,
    );
    page.p("This summary is the mdbook prototype.")?;
    page.raw("- [Let](let.md)\n- [Pipeline](pipeline.md)\n- [Hello](hello.md)\n\n");
    Ok(page.body)
}

fn catalog_index(title: &str, path: &str, entries: &[(String, String)]) -> Result<String, String> {
    let mut page = Page::open(path, title, SOURCES, true);
    page.p("Each link is one generated reference page.")?;
    page.p("The pages share one set of fields.")?;
    for (label, target) in entries {
        page.raw(&format!("- [{label}]({})\n", rel_link(path, target)));
    }
    page.raw("\n");
    Ok(page.body)
}

impl Page {
    fn open(path: &str, title: &str, sources: &[&str], link_spec: bool) -> Self {
        let mut body = String::new();
        body.push_str("# ");
        body.push_str(title);
        body.push_str("\n\nspec: 0.2.0\n\nsources: ");
        body.push_str(&sources.join(", "));
        body.push_str("\n\n");
        if link_spec {
            body.push_str(&format!("- [SPEC.md]({})\n\n", rel_link(path, "SPEC.md")));
        }
        Self { body }
    }

    fn h2(&mut self, title: &str) {
        self.body.push_str("## ");
        self.body.push_str(title);
        self.body.push_str("\n\n");
    }

    fn p(&mut self, text: &str) -> Result<(), String> {
        check_prose(text)?;
        self.body.push_str(text);
        self.body.push_str("\n\n");
        Ok(())
    }

    fn quote(&mut self, text: &str) {
        for line in text.lines() {
            self.body.push_str("> ");
            self.body.push_str(line.trim());
            self.body.push('\n');
        }
        self.body.push('\n');
    }

    fn raw(&mut self, text: &str) {
        self.body.push_str(text);
    }

    fn table(&mut self, headers: &[&str], rows: &[Vec<String>]) {
        self.body.push_str("| ");
        self.body.push_str(&headers.join(" | "));
        self.body.push_str(" |\n| ");
        self.body.push_str(
            &headers
                .iter()
                .map(|_| "---")
                .collect::<Vec<_>>()
                .join(" | "),
        );
        self.body.push_str(" |\n");
        for row in rows {
            self.body.push_str("| ");
            self.body.push_str(&row.join(" | "));
            self.body.push_str(" |\n");
        }
        self.body.push('\n');
    }
}

fn grammar_section(page: &mut Page, rule: &Rule) -> Result<(), String> {
    page.h2("Grammar");
    page.p(&format!("The grammar rule is {}.", rule.name))?;
    page.raw(&format!("```ebnf\n{}\n```\n\n", rule.raw.trim()));
    Ok(())
}

fn meaning(page: &mut Page, spec: &Spec, name: &str) -> Result<(), String> {
    page.h2("Meaning");
    let (ty, ev) = sections(name);
    page.p(&format!("The type rule is in SPEC §{ty}."))?;
    if let Some(text) = excerpt(spec, ty) {
        page.quote(&text);
    }
    if ty != ev {
        page.p(&format!("The evaluation rule is in SPEC §{ev}."))?;
        if let Some(text) = excerpt(spec, ev) {
            page.quote(&text);
        }
    }
    for line in extras(name) {
        page.p(line)?;
    }
    Ok(())
}

fn llvm(page: &mut Page) -> Result<(), String> {
    page.p("SPEC §2.6 names native code through LLVM, and Wasm.")?;
    page.p("It does not give a per-node LLVM form.")?;
    page.p("It does not give a per-node Wasm form.")?;
    page.p("This page does not invent one.")?;
    Ok(())
}

fn errors_section(page: &mut Page, spec: &Spec, name: &str, path: &str) -> Result<(), String> {
    page.h2("Errors");
    let codes = related(spec, name);
    if codes.is_empty() {
        page.p("No routed code is attached to this spelling.")?;
        return Ok(());
    }
    let mut rows = Vec::new();
    for code in codes {
        let summary = spec
            .errors
            .iter()
            .find(|e| e.code == code)
            .map(|e| e.summary.clone())
            .unwrap_or_default();
        let href = rel_link(path, &format!("docs/reference/errors/{code}.md"));
        rows.push(vec![
            format!("[{code}]({href})"),
            cell(&summary),
            cell(fix_line(&code)),
        ]);
    }
    page.table(&["code", "summary", "fix"], &rows);
    Ok(())
}

fn foreign_section(page: &mut Page, spec: &Spec, name: &str, path: &str) -> Result<(), String> {
    page.h2("Foreign spellings");
    let hits = foreign_for(spec, name);
    if hits.is_empty() {
        page.p("No row in SPEC §7.4 names this spelling.")?;
        return Ok(());
    }
    let mut rows = Vec::new();
    for hit in hits {
        let href = rel_link(path, &format!("docs/reference/errors/{}.md", hit.code));
        rows.push(vec![
            cell(&hit.written.join(", ")),
            format!("[{}]({href})", hit.code),
            cell(&hit.answer),
        ]);
    }
    page.table(&["written", "code", "answer"], &rows);
    Ok(())
}

struct Hit {
    written: Vec<String>,
    code: String,
    answer: String,
}

fn foreign_for(spec: &Spec, spelling: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    for row in &spec.foreign {
        let code = norm_code(&row.code);
        let ticks = tick_list(&row.answer);
        if ticks.len() == row.written.len() && ticks.iter().any(|t| t == spelling) {
            let written = row
                .written
                .iter()
                .zip(&ticks)
                .filter(|(_, answer)| answer.as_str() == spelling)
                .map(|(written, _)| written.clone())
                .collect::<Vec<_>>();
            if !written.is_empty() {
                hits.push(Hit {
                    written,
                    code,
                    answer: row.answer.clone(),
                });
                continue;
            }
        }
        if ticks.iter().any(|t| t == spelling) {
            hits.push(Hit {
                written: row.written.clone(),
                code,
                answer: row.answer.clone(),
            });
            continue;
        }
        let hinted = row
            .written
            .iter()
            .filter(|w| hint(w) == Some(spelling))
            .cloned()
            .collect::<Vec<_>>();
        if !hinted.is_empty() {
            hits.push(Hit {
                written: hinted,
                code,
                answer: row.answer.clone(),
            });
        }
    }
    hits
}

fn hint(written: &str) -> Option<&'static str> {
    match written {
        "const" => Some("let"),
        "fn" | "function" | "def" => Some("to"),
        "struct" | "class" | "enum" => Some("type"),
        "while" => Some("for each"),
        "import" => Some("use"),
        "switch" => Some("match"),
        "null" | "nil" | "None" => Some("nothing"),
        _ => None,
    }
}

fn tick_list(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(start) = rest.find('`') {
        rest = &rest[start + 1..];
        if let Some(end) = rest.find('`') {
            out.push(rest[..end].to_string());
            rest = &rest[end + 1..];
        } else {
            break;
        }
    }
    out
}

fn related(spec: &Spec, name: &str) -> Vec<String> {
    let mut codes = Vec::new();
    for hit in foreign_for(spec, name) {
        if spec.errors.iter().any(|e| e.code == hit.code) {
            push_code(&mut codes, &hit.code);
        }
    }
    for code in routes(name) {
        if spec.errors.iter().any(|e| e.code == *code) {
            push_code(&mut codes, code);
        }
    }
    codes
}

fn push_code(out: &mut Vec<String>, code: &str) {
    if !out.iter().any(|c| c == code) {
        out.push(code.to_string());
    }
}

fn routes(name: &str) -> &'static [&'static str] {
    match name {
        "let" => &["JB2012", "JB1003", "JB2011"],
        "be" => &["JB1002", "JB0002"],
        "and" | "or" | "not" => &["JB2016"],
        "is" | "is not" => &["JB2003"],
        "mod" => &["JB5003", "JB5001"],
        "or else" => &["JB2019", "JB2020"],
        "try" => &["JB2018", "JB2007"],
        "if" | "else" => &["JB2014", "JB3001", "JB2003"],
        "match" | "arm" => &["JB2001", "JB2002"],
        "for each" | "for" | "in" => &["JB2012"],
        "nothing" => &["JB1005"],
        "to" | "fn" => &["JB1005"],
        "use" => &["JB1005", "JB4003", "JB4002"],
        "export" => &["JB4004"],
        "gives" => &["JB2014"],
        "with" => &["JB2009"],
        "type" | "protocol" | "struct" => &["JB2010"],
        "has" | "field" => &["JB2010", "JB2009"],
        "guard" => &["JB1004"],
        "fail" => &["JB2006"],
        "of" => &["JB2013", "JB2017"],
        "bin" => &["JB2016", "JB2003", "JB5001", "JB5003", "JB2019", "JB2020"],
        "index" => &["JB5002"],
        "lambda" => &["JB2011", "JB2012"],
        "call" => &["JB2008", "JB2011"],
        "name" => &["JB2005", "JB2012", "JB0003"],
        "tmaybe" => &["JB2013"],
        "true" | "false" | "bool" => &["JB2016", "JB2003"],
        "int" | "float" | "neg" => &["JB5001", "JB5003", "JB2003"],
        "self" | "member" => &["JB2009"],
        _ => &[],
    }
}

fn fix_line(code: &str) -> &'static str {
    match code {
        "JB0001" => "Remove the bad character or the unknown escape.",
        "JB0002" => "Write the junebug word for that operator.",
        "JB0003" => "Rename the binding. A keyword is not a name.",
        "JB1001" => "Parenthesize the expression, or write it as two steps.",
        "JB1002" => "Bind a new name. A name does not change.",
        "JB1003" => "Write let. There is no var.",
        "JB1004" => "End the function with the value. There is no return.",
        "JB1005" => "Write the junebug word named in the message.",
        "JB2001" => "Add an arm for each missing case.",
        "JB2002" => "Delete the arm that can never match.",
        "JB2003" => "Use one type. is does not convert.",
        "JB2004" => "Give the empty literal a type from context.",
        "JB2005" => "Declare the name, or fix the spelling.",
        "JB2006" => "Make the failure type match the gives clause.",
        "JB2007" => "Give the function the same or type as the try.",
        "JB2008" => "Label every stored field in declaration order.",
        "JB2009" => "Name a stored field. A derived let is not stored.",
        "JB2010" => "Add each missing protocol requirement.",
        "JB2011" => "Move the effect into a named function statement.",
        "JB2012" => "Rename the later binding. A name is bound once.",
        "JB2013" => "Write two different types on the two sides of or.",
        "JB2014" => "End the function with a value of the gives type.",
        "JB2015" => "Break the cycle in the top-level lets.",
        "JB2016" => "Pass Bool to and, or, and not.",
        "JB2017" => "Do not use Float as a Map or Set key.",
        "JB2018" => "Pass an or type to try.",
        "JB2019" => "Pass an or type to the left of or else.",
        "JB2020" => "Make the right side match the left or type.",
        "JB3001" => "Flatten the nested if. The profile forbids it.",
        "JB3002" => "Prefer guard for the early exit.",
        "JB3103" => "Use a fact from the closed list.",
        "JB4002" => "Break the import cycle.",
        "JB4003" => "Point use at a module that exists.",
        "JB4004" => "Export the name, or use it in its own module.",
        "JB5001" => "Stay inside the Int range.",
        "JB5002" => "Use an index that is in range.",
        "JB5003" => "Do not divide or take mod by zero.",
        _ => "SPEC §11.5 names the code and does not attach a span edit.",
    }
}

fn lowering_lines(word: &str) -> &'static [&'static str] {
    match word {
        "and" => &["The syntax tree node is bin.", "The op field is and."],
        "or" => &["The syntax tree node is bin.", "The op field is or."],
        "or else" => &["The syntax tree node is bin.", "The op field is orelse."],
        "is" => &["The syntax tree node is bin.", "The op field is eq."],
        "is not" => &["The syntax tree node is bin.", "The op field is ne."],
        "mod" => &["The syntax tree node is bin.", "The op field is mod."],
        "not" => &["The syntax tree node is not."],
        "if" | "then" | "else" => &["The syntax tree node is if."],
        "for each" | "in" => &["The syntax tree node is for."],
        "is one of" => &["The syntax tree node is enum."],
        "to" | "gives" | "where" => &["The syntax tree node is fn."],
        "let" | "be" => &["The syntax tree node is let."],
        "true" | "false" => &["The syntax tree node is bool."],
        "of" => &["The word of marks type arguments on a tname node."],
        "has" => &["The syntax tree node is struct or field."],
        "type" => &["The syntax tree node is struct, enum, or protocol."],
        "use" | "as" => &["The syntax tree node is use."],
        "export" => &["export is a field on a declaration node."],
        "with" => &["The syntax tree node is with."],
        "fail" => &["The syntax tree node is fail."],
        "try" => &["The syntax tree node is try."],
        "nothing" => &["The syntax tree node is nothing."],
        "self" => &["The syntax tree node is self."],
        "match" => &["The syntax tree node is match."],
        "protocol" => &["The syntax tree node is protocol."],
        "test" => &["The syntax tree node is test."],
        "guard" => &["The syntax tree node is guard."],
        _ => &["The syntax tree keeps this word on its node."],
    }
}

fn lowers_to(word: &str) -> Option<&'static str> {
    Some(match word {
        "and" | "or" | "or else" | "is" | "is not" | "mod" => "bin",
        "if" | "then" | "else" => "if",
        "for each" | "in" => "for",
        "is one of" => "enum",
        "to" | "gives" | "where" => "fn",
        "let" | "be" => "let",
        "true" | "false" => "bool",
        "of" => "tname",
        "has" | "type" => "struct",
        "use" | "as" => "use",
        "not" => "not",
        "fail" => "fail",
        "try" => "try",
        "nothing" => "nothing",
        "self" => "self",
        "match" => "match",
        "protocol" => "protocol",
        "test" => "test",
        "guard" => "guard",
        "with" => "with",
        _ => return None,
    })
}

fn concept(word: &str) -> &'static str {
    match word {
        "fail" | "try" | "or else" => "failures",
        "type" | "has" | "is one of" | "of" | "protocol" | "where" | "gives" => "types",
        "use" | "as" | "export" | "test" => "modules",
        _ => "values",
    }
}

fn extras(name: &str) -> &'static [&'static str] {
    match name {
        "mod" | "int" => &[
            "mod takes the sign of the dividend, so -5 mod 2 is -1.",
            "Integer overflow panics with JB5001.",
            "Division by zero panics with JB5003.",
        ],
        "float" => &[
            "Float division by zero gives inf.",
            "The printer writes inf.",
            "Negative zero is not less than zero.",
            "The test -0.0 <= 0.0 is true.",
        ],
        "bin" => &[
            "Adding two Int values gives their sum.",
            "Subtracting two Int values gives their difference.",
            "mod takes the sign of the dividend, so -5 mod 2 is -1.",
            "Float division by zero gives inf.",
            "The printer writes inf.",
            "Negative zero is not less than zero.",
            "The test -0.0 <= 0.0 is true.",
            "and is true only when both operands are true.",
            "and is false when either operand is false.",
            "or is true when one operand is true.",
            "not true is false.",
            "is not is false when the two values are equal.",
            "Enum case order is documented on the is one of page.",
        ],
        "and" => &[
            "and is true only when both operands are true.",
            "and is false when either operand is false.",
        ],
        "or" => &["or is true when one operand is true."],
        "not" => &["not true is false.", "not false is true."],
        "is" => &["The word is is true when the two values are equal."],
        "is not" => &["is not is false when the two values are equal."],
        "is one of" | "enum" => &[
            "The first declared case is the lowest.",
            "A case declared later is greater.",
        ],
        _ => &[],
    }
}

fn sections(name: &str) -> (&'static str, &'static str) {
    match name {
        "let" | "be" => ("8.8", "9.2"),
        "and" | "or" | "not" => ("8.9", "9.3"),
        "is" | "is not" => ("8.9", "9.6"),
        "mod" | "int" | "float" | "bool" | "true" | "false" | "neg" => ("8.1", "9.8"),
        "nothing" => ("8.1", "8.6"),
        "fail" => ("8.6", "9.4"),
        "try" | "or else" | "if" | "else" | "then" | "guard" | "for each" | "for" | "in" => {
            ("9.4", "9.4")
        }
        "match" | "arm" | "pwild" | "pnothing" | "plit" | "pcase" => ("9.5", "9.5"),
        "to" | "gives" | "fn" | "lambda" | "call" => ("8.7", "9.1"),
        "type" | "has" | "struct" | "field" => ("8.2", "8.10"),
        "is one of" | "enum" | "case" => ("8.3", "9.5"),
        "protocol" => ("8.4", "8.4"),
        "where" | "of" => ("8.5", "8.5"),
        "with" => ("8.2.4", "8.2.4"),
        "self" | "member" => ("8.2.3", "8.2.3"),
        "use" | "as" => ("12.1", "12.1"),
        "export" => ("12.2", "12.2"),
        "test" => ("9.9", "9.9"),
        "comment" => ("4.5", "4.5"),
        "blank" => ("4.7", "4.7"),
        "name" => ("4.2", "9.2"),
        "index" => ("9.8", "9.8"),
        "text" => ("8.1", "4.4"),
        "list" => ("14.3", "14.3"),
        "tref" | "tname" | "tmaybe" | "tresult" | "tfn" => ("8.6", "8.7"),
        "do" | "module" => ("6.1", "9.1"),
        "bin" => ("8.1", "9.3"),
        _ => ("6.1", "9.1"),
    }
}

fn word_rule(word: &str) -> Option<&'static str> {
    Some(match word {
        "let" | "be" => "let_decl",
        "to" | "gives" => "fn_head",
        "if" | "else" => "if_stmt",
        "then" => "inline_if",
        "and" => "and_expr",
        "or" => "or_expr",
        "not" => "not_expr",
        "is" | "is not" => "cmp_op",
        "mod" => "mul_op",
        "or else" => "orelse_expr",
        "for each" | "in" => "for_stmt",
        "match" => "match_stmt",
        "fail" => "fail_expr",
        "try" => "unary_expr",
        "nothing" | "true" | "false" | "self" => "primary",
        "type" | "has" => "struct_decl",
        "is one of" => "enum_decl",
        "protocol" => "protocol_decl",
        "where" => "where_clause",
        "of" => "type_vars",
        "use" | "as" => "use_decl",
        "export" => "item",
        "test" => "test_decl",
        "with" => "postfix",
        "guard" => "guard_stmt",
        _ => return None,
    })
}

fn node_rule<'a>(grammar: &'a Grammar, node: &NodeKind) -> Result<&'a Rule, String> {
    let from = node.from.split(',').next().unwrap_or("").trim();
    if !from.is_empty() {
        if let Some(rule) = grammar.rule(from) {
            return Ok(rule);
        }
    }
    let name = match node.name.as_str() {
        "int" | "float" | "bool" | "nothing" | "self" | "name" | "tref" => "primary",
        "text" => "text",
        "list" => "list_lit",
        "bin" => "add_expr",
        "not" => "not_expr",
        "neg" | "try" => "unary_expr",
        "fail" => "fail_expr",
        "member" | "call" | "index" => "postfix_expr",
        "with" => "postfix",
        "lambda" => "lambda",
        "if" => "if_stmt",
        "pwild" | "pnothing" | "plit" | "pcase" => "pattern",
        "tname" => "type_name",
        "tmaybe" | "tresult" => "type",
        "tfn" => "fn_type",
        "do" => "expr_stmt",
        "guard" => "guard_stmt",
        "for" => "for_stmt",
        "match" => "match_stmt",
        "arm" => "arm",
        "comment" | "blank" => "trivia",
        _ => "module",
    };
    grammar
        .rule(name)
        .ok_or_else(|| format!("no grammar rule {name} for {}", node.name))
}

fn excerpt(spec: &Spec, id: &str) -> Option<String> {
    let text = spec.subsection(id)?;
    let mut buf = String::new();
    for line in text.lines().skip(1) {
        let trim = line.trim();
        if trim.is_empty()
            || trim.starts_with('|')
            || trim.starts_with("```")
            || trim.starts_with('#')
        {
            if buf.split_whitespace().count() > 12 {
                break;
            }
            continue;
        }
        if !buf.is_empty() {
            buf.push(' ');
        }
        buf.push_str(trim.trim_start_matches(['-', '*']).trim());
        if buf.chars().count() > 420 {
            break;
        }
    }
    let clip = clip(&buf, 420);
    if clip.to_lowercase().contains("host plugin") || clip.split_whitespace().count() < 8 {
        return None;
    }
    Some(clip)
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out = String::new();
    for word in s.split_whitespace() {
        if out.chars().count() + word.chars().count() + 1 > max {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out.push_str(" …");
    out
}

fn check_prose(text: &str) -> Result<(), String> {
    if text.contains('—') || text.contains(" but ") || text.to_lowercase().contains("host plugin")
    {
        return Err(format!("prose rejected: {text}"));
    }
    for sentence in split_sentences(text) {
        let n = sentence.split_whitespace().count();
        if n > 25 {
            return Err(format!("{n} words: {sentence}"));
        }
        if sentence.contains(';') {
            return Err(format!("semicolon: {sentence}"));
        }
        let lower = sentence.to_lowercase();
        for banned in ["don't", "can't", "it's", "doesn't", "isn't", "won't"] {
            if lower.contains(banned) {
                return Err(format!("contraction: {sentence}"));
            }
        }
    }
    Ok(())
}

fn split_sentences(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        cur.push(chars[i]);
        let boundary = matches!(chars[i], '.' | '?' | '!')
            && chars.get(i + 1) == Some(&' ')
            && chars
                .get(i.wrapping_sub(1))
                .is_none_or(|c| !c.is_ascii_digit());
        if boundary {
            out.push(cur.trim().to_string());
            cur.clear();
            i += 1;
        }
        i += 1;
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn cell(s: &str) -> String {
    s.replace('|', "/").replace('\n', " ")
}

fn norm_code(s: &str) -> String {
    let s = s.trim().trim_matches('`').trim();
    s.split_whitespace()
        .next()
        .unwrap_or(s)
        .trim_matches('`')
        .to_string()
}

fn slug(s: &str) -> String {
    s.replace(' ', "-")
}

fn rel_link(from: &str, to: &str) -> String {
    let from_dir: Vec<&str> = parent(from).split('/').filter(|s| !s.is_empty()).collect();
    let to_parts: Vec<&str> = to.split('/').filter(|s| !s.is_empty()).collect();
    let mut i = 0;
    while i < from_dir.len() && i < to_parts.len() && from_dir[i] == to_parts[i] {
        i += 1;
    }
    let mut out = Vec::new();
    for _ in i..from_dir.len() {
        out.push("..");
    }
    for part in &to_parts[i..] {
        out.push(*part);
    }
    if out.is_empty() {
        to_parts.last().copied().unwrap_or(to).to_string()
    } else {
        out.join("/")
    }
}

fn parent(path: &str) -> &str {
    match path.rfind('/') {
        Some(i) => &path[..i],
        None => "",
    }
}

fn mermaid_id(s: &str) -> String {
    let mut id = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c);
        } else {
            id.push('_');
        }
    }
    if id.is_empty() {
        id.push_str("n");
    }
    id
}

fn collect_kinds(n: &jb_check::node::Node, out: &mut BTreeSet<String>) {
    out.insert(n.k());
    for (key, slot) in n.fields() {
        if key == "k" {
            continue;
        }
        match slot {
            Slot::Node(child) => collect_kinds(&child, out),
            Slot::List(children) => {
                for child in children {
                    collect_kinds(&child, out);
                }
            }
            _ => {}
        }
    }
}

fn pipeline_svg() -> String {
    let labels = [
        "source text",
        "lexer",
        "parser",
        "syntax tree",
        "checker",
        "IR",
        "targets",
    ];
    let mut body = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"980\" height=\"90\">\n<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n",
    );
    for (i, label) in labels.iter().enumerate() {
        let x = 16 + i * 138;
        let dash = if i >= 5 {
            " stroke-dasharray=\"4 3\""
        } else {
            ""
        };
        body.push_str(&format!(
            "<rect x=\"{x}\" y=\"20\" width=\"120\" height=\"48\" fill=\"white\" stroke=\"black\"{dash}/>\n"
        ));
        body.push_str(&format!(
            "<text x=\"{}\" y=\"48\" font-family=\"sans-serif\" font-size=\"12\">{}</text>\n",
            x + 8,
            xml(label)
        ));
        if i + 1 < labels.len() {
            let x1 = x + 120;
            let x2 = x + 138;
            body.push_str(&format!(
                "<line x1=\"{x1}\" y1=\"44\" x2=\"{x2}\" y2=\"44\" stroke=\"black\"/>\n"
            ));
        }
    }
    body.push_str("</svg>\n");
    body
}

fn concept_svg(groups: &BTreeMap<&str, Vec<String>>) -> String {
    let mut lines = Vec::new();
    for (group, words) in groups {
        lines.push(format!("{group}: {}", words.join(", ")));
    }
    lines.push("store: Store, send, rewound, update".into());
    lines.push("views: screen".into());
    lines.push("effects: get, wait, save, load".into());
    let height = 36 + lines.len() * 28;
    let mut body = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"880\" height=\"{height}\">\n<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n"
    );
    for (i, line) in lines.iter().enumerate() {
        let y = 32 + i * 28;
        body.push_str(&format!(
            "<text x=\"16\" y=\"{y}\" font-family=\"sans-serif\" font-size=\"14\">{}</text>\n",
            xml(line)
        ));
    }
    body.push_str("</svg>\n");
    body
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn read(root: &Path, rel: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn remove_extra(root: &Path, dir: &Path, files: &BTreeMap<String, String>) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    for ent in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = ent.map_err(|e| e.to_string())?.path();
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if rel == "docs/study"
            || rel.starts_with("docs/study/")
            || rel == "docs/adr"
            || rel.starts_with("docs/adr/")
            || rel == "docs/plans"
            || rel.starts_with("docs/plans/")
            || rel == "docs/prototype/last-run.txt"
            || rel.starts_with("site-prototype/mdbook/book")
        {
            continue;
        }
        if path.is_dir() {
            remove_extra(root, &path, files)?;
            if std::fs::read_dir(&path)
                .map(|mut d| d.next().is_none())
                .unwrap_or(false)
            {
                let _ = std::fs::remove_dir(&path);
            }
        } else if !files.contains_key(&rel) {
            std::fs::remove_file(&path).map_err(|e| format!("{rel}: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_cover_and_pass_checks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let files = files(&root).unwrap_or_else(|e| panic!("{e}"));
        for item in crate::study::items() {
            let needle = item.source.trim();
            for (path, body) in &files {
                if path.ends_with(".md") && body.contains(needle) {
                    panic!("{path} contains study item {}", item.id);
                }
            }
        }
        let audit = crate::check::audit(&files, &root);
        if !audit.problems.is_empty() {
            let n = audit.problems.len();
            let shown = audit
                .problems
                .iter()
                .take(40)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
            panic!("{n} problems\n{shown}");
        }
        assert!(audit.pass > 0, "doctest ran nothing");
        assert_eq!(audit.fail, 0);
    }
}
