//! TypeScript: the types are taken out, and what is left runs as JavaScript (see js.rs).
//! Nothing checks whether the types are right.
use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};
use std::path::{Path, PathBuf};

/// Code without types, and which line of it came from which line as it was written.
#[derive(Debug, Default)]
pub struct Plain {
    pub code: String,
    lines: Vec<(u32, u32)>,
}
/// Does this script say that it is TypeScript? (Its first line does.)
pub fn is_ts(text: &str) -> bool {
    text.trim_start().to_lowercase().starts_with("// typescript")
}
/// Whether it can be read as JavaScript as it stands.
fn reads(code: &str) -> bool {
    Parser::new(&Allocator::default(), code, SourceType::script()).parse().diagnostics.is_empty()
}
/// The JavaScript in a piece of code: the same code, unless it says it is TypeScript, or can
/// be read as that and not as JavaScript.
pub fn plain(code: &str) -> Result<Plain, String> {
    let same = || Plain { code: code.to_string(), lines: vec![] };
    if is_ts(code) {
        without_types(code)
    } else if reads(code) {
        Ok(same())
    } else {
        // (a mistake is told by what runs it, when it is not TypeScript either)
        Ok(without_types(code).unwrap_or_else(|_| same()))
    }
}
fn without_types(code: &str) -> Result<Plain, String> {
    let room = Allocator::default();
    let line = |at: usize| code.get(..at).map(|t| t.matches('\n').count() + 1).unwrap_or(1);
    let said = |message: &str, at: Option<usize>| match at {
        Some(at) => format!("Line {}: {message}", line(at)),
        None => message.to_string(),
    };
    let read = Parser::new(&room, code, SourceType::ts().with_script(true)).parse();
    if let Some(d) = read.diagnostics.first() {
        return Err(said(&d.message, d.labels.first().map(|l| l.offset() as usize)));
    }
    let mut program = read.program;
    let found = SemanticBuilder::new().with_excess_capacity(2.0).with_enum_eval(true).build(&program);
    if let Some(d) = found.diagnostics.first() {
        return Err(said(&d.message, d.labels.first().map(|l| l.offset() as usize)));
    }
    let done = Transformer::new(&room, Path::new("script.ts"), &TransformOptions::default()).build_with_scoping(found.semantic.into_scoping(), &mut program);
    if let Some(d) = done.diagnostics.first() {
        return Err(said(&d.message, d.labels.first().map(|l| l.offset() as usize)));
    }
    let out = Codegen::new().with_options(CodegenOptions { source_map_path: Some(PathBuf::from("script.ts")), ..Default::default() }).build(&program);
    let lines = out.map.map(|m| m.get_tokens().map(|t| (t.get_dst_line() + 1, t.get_src_line() + 1)).collect()).unwrap_or_default();
    Ok(Plain { code: out.code, lines })
}
impl Plain {
    /// A message about a mistake, with the lines as they were written.
    pub fn say(&self, message: &str) -> String {
        if self.lines.is_empty() {
            return message.to_string();
        }
        // (positions stand as ":line:column" before a closing bracket)
        let mut out = String::new();
        for (i, part) in message.split(':').enumerate() {
            if i > 0 {
                out.push(':');
            }
            let next = message.split(':').nth(i + 1).is_some_and(|n| n.trim_start().starts_with(|c: char| c.is_ascii_digit()));
            match part.parse::<u32>().ok().filter(|_| next).and_then(|l| self.lines.iter().rev().find(|x| x.0 <= l)) {
                Some((_, l)) => out += &l.to_string(),
                None => out += part,
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::Snap;
    use crate::model::*;
    use std::collections::BTreeMap;

    #[test]
    fn typescript_runs_on_the_project() {
        let mut s = Snap::of(Doc::sample());
        let n = s.doc.elems.len();
        let code = "// TypeScript\n\
            // input Step = 2500\n\
            interface Post { category: string; points: number[][]; mark?: string }\n\
            type Ids = Array<number>;\n\
            enum Side { Left = 1, Right }\n\
            class Row<T extends Post> { constructor(private readonly list: T[], public side: Side = Side.Right) {} get all(): T[] { return this.list; } }\n\
            const posts: Post[] = [];\n\
            for (let i: number = 0; i < 3; i++) posts.push({ category: 'Structural Columns', points: [[20000 + i * (input.Step as number), 0]], mark: `T${i}` } satisfies Post);\n\
            const row = new Row<Post>(posts);\n\
            const made = bim.create_elements({ elements: row.all })!.ids as Ids;\n\
            print(Side[row.side]);\n\
            ({ count: made.length, side: row.side })";
        let r = crate::js::run(&mut s, code, &[("Step".to_string(), 2500.0)].into()).unwrap();
        assert_eq!(s.doc.elems.len(), n + 3);
        assert_eq!((r.said, r.value), (vec!["Right".to_string()], serde_json::json!({"count": 3, "side": 2})));
        // types without the first line that says so, and plain JavaScript beside it
        for (c, v) in [("const a: number = 2; a * 3", 6), ("const f = (x) => x + 1; f(4)", 5), ("let a = 1, b = 2, c = 3; (a < b > (c))\n? 1 : 7", 7)] {
            assert_eq!(crate::js::run(&mut s, c, &BTreeMap::new()).unwrap().value, serde_json::json!(v), "{c}");
        }
    }

    #[test]
    fn mistakes_name_the_line_that_was_written() {
        let mut s = Snap::of(Doc::sample());
        let mut e = |c: &str| crate::js::run(&mut s, c, &BTreeMap::new()).unwrap_err();
        let t = e("// TypeScript\ninterface A { b: number }\nconst a: A = ;\n");
        assert!(t.starts_with("Line 3:"), "{t}");
        let t = e("// TypeScript\ninterface A {\n  b: number\n}\nconst f = (a: A) => a.b.c.d;\nf({ b: 1 });");
        assert!(t.contains("TypeError"), "{t}");
        println!("{t}");
        println!("{}", e("const f = a => a.b.c.d;\n\n  f({ b: 1 });"));
    }
}
