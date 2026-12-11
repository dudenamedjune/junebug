use tree_sitter::Parser;
use tree_sitter_typescript::LANGUAGE_TSX;

#[derive(Clone, Debug)]
pub struct Leaf {
    pub text: String,
    pub kind: String,
    pub n_options: usize,
    pub n_syntax: usize,
    pub options: Vec<String>,
    pub forced: bool,
    pub syntax_forced: bool,
    pub row: usize,
    pub column: usize,
}

#[derive(Clone, Debug)]
pub struct TsxAnalysis {
    pub parsed: bool,
    pub error: Option<String>,
    pub tokens: usize,
    pub forced: usize,
    pub fraction: f64,
    pub syntax_forced: usize,
    pub syntax_fraction: f64,
    pub leaves: Vec<Leaf>,
}

pub fn analyze_tsx(src: &str) -> Result<TsxAnalysis, String> {
    let mut parser = Parser::new();
    let language = LANGUAGE_TSX.into();
    parser
        .set_language(&language)
        .map_err(|e| format!("tsx language: {e}"))?;
    let tree = parser
        .parse(src, None)
        .ok_or("tree-sitter returned no tree")?;
    let root = tree.root_node();
    let parsed = !root.has_error();
    let mut nodes = Vec::new();
    collect_leaves(root, &mut nodes);
    let mut leaves = Vec::new();
    let mut forced = 0;
    let mut syntax_forced_n = 0;
    for node in nodes {
        let state = node.parse_state();
        let mut options = Vec::new();
        if let Some(mut iter) = language.lookahead_iterator(state) {
            for sym in &mut iter {
                if let Some(name) = language.node_kind_for_id(sym) {
                    if name == "end" {
                        options.push("EOF".to_string());
                    } else {
                        options.push(name.to_string());
                    }
                }
            }
        }
        options.sort();
        options.dedup();
        let n_options = options.len();
        // tree-sitter lists comment extras in almost every state. Junebug's lexer
        // drops `--` comments before the parser, so the comparable count removes
        // those extras. Both counts are reported.
        let syntax: Vec<&String> = options
            .iter()
            .filter(|name| name.as_str() != "comment" && name.as_str() != "html_comment")
            .collect();
        let n_syntax = syntax.len();
        let is_forced = n_options == 1;
        let syntax_forced = n_syntax == 1;
        if is_forced {
            forced += 1;
        }
        if syntax_forced {
            syntax_forced_n += 1;
        }
        let start = node.start_position();
        let text = node.utf8_text(src.as_bytes()).unwrap_or("").to_string();
        leaves.push(Leaf {
            text,
            kind: node.kind().to_string(),
            n_options,
            n_syntax,
            options: if options.len() > 16 {
                options[..16].to_vec()
            } else {
                options
            },
            forced: is_forced,
            syntax_forced,
            row: start.row,
            column: start.column,
        });
    }
    let tokens = leaves.len();
    let error = if parsed {
        None
    } else {
        Some("tree-sitter reported a syntax error".to_string())
    };
    Ok(TsxAnalysis {
        parsed,
        error,
        tokens,
        forced,
        fraction: if tokens == 0 { 0.0 } else { forced as f64 / tokens as f64 },
        syntax_forced: syntax_forced_n,
        syntax_fraction: if tokens == 0 {
            0.0
        } else {
            syntax_forced_n as f64 / tokens as f64
        },
        leaves,
    })
}

fn collect_leaves<'a>(node: tree_sitter::Node<'a>, out: &mut Vec<tree_sitter::Node<'a>>) {
    if node.child_count() == 0 {
        if !node.is_extra() && !node.is_missing() && !node.is_error() {
            out.push(node);
        }
        return;
    }
    let mut walk = node.walk();
    for child in node.children(&mut walk) {
        collect_leaves(child, out);
    }
}
