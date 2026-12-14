use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::util::{is_ignored_dir, rel_path};

// ---------------------------------------------------------------------------
// Lexer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokKind {
    Name,
    Keyword,
    String,
    Number,
    Op,
    Comment,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Tok {
    pub kind: TokKind,
    pub text: String,
    pub line: u32,
    pub col: u32,
    pub start: usize,
    pub end: usize,
}

const KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if",
    "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn long_bracket_open(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut k = start + 1;
    let mut eq = 0;
    while bytes.get(k) == Some(&b'=') {
        eq += 1;
        k += 1;
    }
    if bytes.get(k) == Some(&b'[') {
        Some((k + 1, eq))
    } else {
        None
    }
}

fn find_long_close(bytes: &[u8], from: usize, eq: usize) -> Option<usize> {
    let mut k = from;
    while k < bytes.len() {
        if bytes[k] == b']' {
            let mut n = 0;
            let mut j = k + 1;
            while bytes.get(j) == Some(&b'=') {
                n += 1;
                j += 1;
            }
            if n == eq && bytes.get(j) == Some(&b']') {
                return Some(j + 1);
            }
        }
        k += 1;
    }
    None
}

/// Tokenize Lua source. Comments are emitted so callers can detect "cursor is
/// inside a comment"; analysis filters them out.
pub fn lex(src: &str) -> Vec<Tok> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut line = 1u32;
    let mut col = 0u32;

    macro_rules! advance_to {
        ($target:expr) => {{
            while i < $target && i < bytes.len() {
                if bytes[i] == b'\n' {
                    line += 1;
                    col = 0;
                } else {
                    col += 1;
                }
                i += 1;
            }
        }};
    }

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            col = 0;
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            col += 1;
            continue;
        }

        let start = i;
        let sline = line;
        let scol = col;

        if b == b'-' && bytes.get(i + 1) == Some(&b'-') {
            let mut j = i + 2;
            if let Some((content, eq)) = long_bracket_open(bytes, j) {
                j = find_long_close(bytes, content, eq).unwrap_or(bytes.len());
            } else {
                while j < bytes.len() && bytes[j] != b'\n' {
                    j += 1;
                }
            }
            advance_to!(j);
            out.push(Tok {
                kind: TokKind::Comment,
                text: src[start..i].to_string(),
                line: sline,
                col: scol,
                start,
                end: i,
            });
            continue;
        }

        if b == b'[' {
            if let Some((content, eq)) = long_bracket_open(bytes, i) {
                let end = find_long_close(bytes, content, eq).unwrap_or(bytes.len());
                advance_to!(end);
                out.push(Tok {
                    kind: TokKind::String,
                    text: src[start..i].to_string(),
                    line: sline,
                    col: scol,
                    start,
                    end: i,
                });
                continue;
            }
        }

        if b == b'"' || b == b'\'' {
            let quote = b;
            let mut j = i + 1;
            while j < bytes.len() {
                if bytes[j] == b'\\' {
                    j += 2;
                    continue;
                }
                if bytes[j] == quote {
                    j += 1;
                    break;
                }
                j += 1;
            }
            advance_to!(j);
            out.push(Tok {
                kind: TokKind::String,
                text: src[start..i].to_string(),
                line: sline,
                col: scol,
                start,
                end: i,
            });
            continue;
        }

        if b.is_ascii_digit() || (b == b'.' && bytes.get(i + 1).is_some_and(|c| c.is_ascii_digit())) {
            let mut j = i;
            if bytes.get(j) == Some(&b'0')
                && matches!(bytes.get(j + 1), Some(b'x') | Some(b'X'))
            {
                j += 2;
                while j < bytes.len() && bytes[j].is_ascii_hexdigit() {
                    j += 1;
                }
            } else {
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if bytes.get(j) == Some(&b'.') && bytes.get(j + 1) != Some(&b'.') {
                    j += 1;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                }
                if matches!(bytes.get(j), Some(b'e') | Some(b'E')) {
                    let mut k = j + 1;
                    if matches!(bytes.get(k), Some(b'+') | Some(b'-')) {
                        k += 1;
                    }
                    if bytes.get(k).is_some_and(|c| c.is_ascii_digit()) {
                        j = k;
                        while j < bytes.len() && bytes[j].is_ascii_digit() {
                            j += 1;
                        }
                    }
                }
            }
            advance_to!(j);
            out.push(Tok {
                kind: TokKind::Number,
                text: src[start..i].to_string(),
                line: sline,
                col: scol,
                start,
                end: i,
            });
            continue;
        }

        if is_name_start(b) {
            let mut j = i + 1;
            while j < bytes.len() && is_name_byte(bytes[j]) {
                j += 1;
            }
            let text = src[i..j].to_string();
            advance_to!(j);
            let kind = if KEYWORDS.contains(&text.as_str()) {
                TokKind::Keyword
            } else {
                TokKind::Name
            };
            out.push(Tok {
                kind,
                text,
                line: sline,
                col: scol,
                start,
                end: i,
            });
            continue;
        }

        let mut len = 1;
        let two = &src[i..(i + 2).min(src.len())];
        let three = &src[i..(i + 3).min(src.len())];
        if matches!(three, "..." | "<<=" | ">>=") {
            len = 3;
        } else if matches!(
            two,
            ".." | "==" | "~=" | "<=" | ">=" | "//" | "::" | "<<" | ">>" | "->"
        ) {
            len = 2;
        }
        let text = src[i..(i + len).min(src.len())].to_string();
        let target = i + len;
        advance_to!(target);
        out.push(Tok {
            kind: TokKind::Op,
            text,
            line: sline,
            col: scol,
            start,
            end: i,
        });
    }

    out
}

// ---------------------------------------------------------------------------
// Analysis
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct Symbol {
    pub name: String,
    pub kind: String,
    pub detail: String,
    pub file: String,
    pub line: u32,
}

#[derive(Debug, Default)]
pub struct FileAnalysis {
    pub symbols: Vec<Symbol>,
    pub globals: Vec<Symbol>,
    pub members: HashMap<String, HashMap<String, Symbol>>,
    /// `local X = require("mod")` -> X -> "mod"
    pub aliases: HashMap<String, String>,
}

fn push_member(
    members: &mut HashMap<String, HashMap<String, Symbol>>,
    receiver: &str,
    name: &str,
    symbol: Symbol,
) {
    members
        .entry(receiver.to_string())
        .or_default()
        .insert(name.to_string(), symbol);
}

pub fn analyze(file: &str, src: &str) -> FileAnalysis {
    let toks: Vec<Tok> = lex(src)
        .into_iter()
        .filter(|t| t.kind != TokKind::Comment)
        .collect();
    let mut out = FileAnalysis::default();

    let mut i = 0usize;
    while i < toks.len() {
        let tok = &toks[i];
        let prev = if i > 0 { Some(&toks[i - 1]) } else { None };

        if tok.kind == TokKind::Keyword && tok.text == "function" {
            let is_local = prev.is_some_and(|p| p.kind == TokKind::Keyword && p.text == "local");
            let j = i + 1;
            if j < toks.len() && toks[j].kind == TokKind::Name {
                let mut parts = vec![toks[j].text.clone()];
                let mut is_method = false;
                let mut k = j + 1;
                while k + 1 < toks.len()
                    && toks[k].kind == TokKind::Op
                    && (toks[k].text == "." || toks[k].text == ":")
                    && toks[k + 1].kind == TokKind::Name
                {
                    is_method = toks[k].text == ":";
                    parts.push(toks[k + 1].text.clone());
                    k += 2;
                }
                let mut params = Vec::new();
                if k < toks.len() && toks[k].text == "(" {
                    let mut p = k + 1;
                    let mut expect_name = true;
                    while p < toks.len() && toks[p].text != ")" {
                        if expect_name && toks[p].kind == TokKind::Name {
                            params.push(toks[p].text.clone());
                            expect_name = false;
                        } else if toks[p].text == "," {
                            expect_name = true;
                        } else if toks[p].text == "..." {
                            expect_name = false;
                        }
                        p += 1;
                    }
                }
                let signature = format!("{}({})", parts.join(if is_method { ":" } else { "." }), params.join(", "));
                let line = tok.line;
                let kind = if is_method { "method" } else { "function" };
                let name = parts.join(if is_method { ":" } else { "." });

                if parts.len() == 1 {
                    if is_local {
                        out.symbols.push(Symbol {
                            name: parts[0].clone(),
                            kind: "function".into(),
                            detail: format!("local function {signature}"),
                            file: file.into(),
                            line,
                        });
                    } else {
                        let symbol = Symbol {
                            name: parts[0].clone(),
                            kind: if is_method { "method".into() } else { "function".into() },
                            detail: signature,
                            file: file.into(),
                            line,
                        };
                        out.globals.push(symbol.clone());
                        out.symbols.push(symbol);
                    }
                } else {
                    let receiver = parts[..parts.len() - 1].join(".");
                    let member = parts.last().unwrap().clone();
                    let symbol = Symbol {
                        name: name.clone(),
                        kind: kind.into(),
                        detail: signature,
                        file: file.into(),
                        line,
                    };
                    push_member(&mut out.members, &receiver, &member, symbol.clone());
                    out.symbols.push(symbol);
                }
                for param in &params {
                    out.symbols.push(Symbol {
                        name: param.clone(),
                        kind: "variable".into(),
                        detail: "parameter".into(),
                        file: file.into(),
                        line,
                    });
                }
            }
        }

        if tok.kind == TokKind::Keyword && tok.text == "local" {
            let mut j = i + 1;
            if j < toks.len() && toks[j].kind == TokKind::Keyword && toks[j].text == "function" {
                // handled by the function branch above
            } else {
                let mut expect_name = true;
                while j < toks.len() {
                    let t = &toks[j];
                    if t.text == "=" || t.line > tok.line + 8 || t.kind == TokKind::Keyword {
                        break;
                    }
                    if expect_name && t.kind == TokKind::Name {
                        out.symbols.push(Symbol {
                            name: t.text.clone(),
                            kind: "variable".into(),
                            detail: "local variable".into(),
                            file: file.into(),
                            line: tok.line,
                        });
                        expect_name = false;
                    } else if t.text == "," {
                        expect_name = true;
                    } else {
                        break;
                    }
                    j += 1;
                }
            }
        }

        if tok.kind == TokKind::Keyword && tok.text == "for" {
            let mut j = i + 1;
            let mut expect_name = true;
            while j < toks.len() {
                let t = &toks[j];
                if t.text == "=" || (t.kind == TokKind::Keyword && (t.text == "in" || t.text == "do")) {
                    break;
                }
                if expect_name && t.kind == TokKind::Name {
                    out.symbols.push(Symbol {
                        name: t.text.clone(),
                        kind: "variable".into(),
                        detail: "loop variable".into(),
                        file: file.into(),
                        line: tok.line,
                    });
                    expect_name = false;
                } else if t.text == "," {
                    expect_name = true;
                }
                j += 1;
            }
        }

        // `local alias = require("module")`
        if tok.kind == TokKind::Name
            && tok.text == "require"
            && toks.get(i + 1).is_some_and(|t| t.text == "(")
            && toks.get(i + 2).is_some_and(|t| t.kind == TokKind::String)
            && i >= 3
            && toks[i - 3].kind == TokKind::Keyword
            && toks[i - 3].text == "local"
            && toks[i - 2].kind == TokKind::Name
            && toks[i - 1].text == "="
        {
            let raw = &toks[i + 2].text;
            let module = raw.trim_matches(|c| c == '"' || c == '\'').to_string();
            out.aliases.insert(toks[i - 2].text.clone(), module);
        }

        // Assignments (global, table field, table constructor fields).
        if tok.kind == TokKind::Name && !is_continuation(prev) {
            let mut parts = vec![tok.text.clone()];
            let mut k = i + 1;
            while k + 1 < toks.len()
                && toks[k].kind == TokKind::Op
                && (toks[k].text == "." || toks[k].text == ":")
                && toks[k + 1].kind == TokKind::Name
            {
                parts.push(toks[k + 1].text.clone());
                k += 2;
            }
            if k < toks.len() && toks[k].text == "=" && !is_bad_assignment_context(prev) {
                let line = tok.line;
                let receiver_chain = parts[..parts.len() - 1].join(".");
                let last = parts.last().unwrap().clone();
                if parts.len() == 1 {
                    let symbol = Symbol {
                        name: last,
                        kind: "variable".into(),
                        detail: "global variable".into(),
                        file: file.into(),
                        line,
                    };
                    out.globals.push(symbol.clone());
                    out.symbols.push(symbol);
                } else {
                    let symbol = Symbol {
                        name: parts.join("."),
                        kind: "field".into(),
                        detail: "field".into(),
                        file: file.into(),
                        line,
                    };
                    push_member(&mut out.members, &receiver_chain, &last, symbol.clone());
                    out.symbols.push(symbol);
                }

                // `M = { foo = 1, bar = function() end }`
                if toks.get(k + 1).is_some_and(|t| t.text == "{") {
                    collect_table_fields(&toks, k + 1, &receiver_chain, parts.len() == 1, file, line, &mut out);
                }
            }
        }

        i += 1;
    }

    out
}

/// Directories that are shown under "External Libraries" instead of the
/// regular project tree; the index gets them from libraries::external_sources.
fn is_external_rel(rel: &str) -> bool {
    matches!(
        rel.split('/').next(),
        Some(".lux" | "vendor" | "lua_modules" | "deps" | "rocks")
    )
}

fn is_continuation(prev: Option<&Tok>) -> bool {
    prev.is_some_and(|p| {
        p.kind == TokKind::Name
            || (p.kind == TokKind::Op && matches!(p.text.as_str(), "." | ":"))
    })
}

fn is_bad_assignment_context(prev: Option<&Tok>) -> bool {
    match prev {
        None => false,
        Some(p) => {
            (p.kind == TokKind::Keyword
                && matches!(
                    p.text.as_str(),
                    "local" | "for" | "if" | "elseif" | "while" | "return" | "until" | "in"
                ))
                || (p.kind == TokKind::Op && matches!(p.text.as_str(), "{" | ","))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_table_fields(
    toks: &[Tok],
    open: usize,
    receiver: &str,
    self_table: bool,
    file: &str,
    base_line: u32,
    out: &mut FileAnalysis,
) {
    let _ = base_line;
    let mut depth = 0i32;
    let mut j = open;
    while j < toks.len() {
        let t = &toks[j];
        if t.text == "{" {
            depth += 1;
        } else if t.text == "}" {
            depth -= 1;
            if depth == 0 {
                break;
            }
        } else if depth == 1
            && t.kind == TokKind::Name
            && toks
                .get(j + 1)
                .is_some_and(|n| n.text == "=" || n.text == ":")
        {
            let kind = if toks.get(j + 2).is_some_and(|n| n.text == "function") {
                "function"
            } else {
                "field"
            };
            let symbol = Symbol {
                name: t.text.clone(),
                kind: kind.into(),
                detail: if self_table { "table field" } else { "field" }.into(),
                file: file.into(),
                line: t.line,
            };
            if self_table {
                // The table is stored in a local/global whose name we do not
                // know here; the assignment pass will also record the fields
                // when written with an explicit receiver.
            }
            push_member(&mut out.members, receiver, &t.text, symbol.clone());
            out.symbols.push(symbol);
        }
        j += 1;
    }
}

// ---------------------------------------------------------------------------
// Builtins
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Builtin {
    pub kind: &'static str,
    pub signature: &'static str,
    pub doc: &'static str,
}

const BUILTIN_TABLE: &[(&str, &str, &str, &str)] = &[
    ("assert", "function", "assert(v [, message])", "Raises an error if v is false or nil."),
    ("collectgarbage", "function", "collectgarbage([opt [, arg]])", "Controls the garbage collector."),
    ("dofile", "function", "dofile([filename])", "Opens and executes a Lua file."),
    ("error", "function", "error(message [, level])", "Raises an error with the given message."),
    ("getmetatable", "function", "getmetatable(object)", "Returns the metatable of an object."),
    ("ipairs", "function", "ipairs(t)", "Iterates over integer keys 1..n."),
    ("load", "function", "load(chunk [, chunkname [, mode [, env]]])", "Loads a chunk from a string or reader."),
    ("loadfile", "function", "loadfile([filename [, mode [, env]]])", "Loads a chunk from a file."),
    ("loadstring", "function", "loadstring(string [, chunkname])", "Lua 5.1: loads a chunk from a string."),
    ("next", "function", "next(table [, index])", "Returns the next key/value pair of a table."),
    ("pairs", "function", "pairs(t)", "Iterates over all key/value pairs."),
    ("pcall", "function", "pcall(f [, arg1, ...])", "Calls f in protected mode."),
    ("print", "function", "print(...)", "Prints values to stdout."),
    ("rawequal", "function", "rawequal(v1, v2)", "Compares values without metamethods."),
    ("rawget", "function", "rawget(table, index)", "Gets a table value without metamethods."),
    ("rawset", "function", "rawset(table, index, value)", "Sets a table value without metamethods."),
    ("require", "function", "require(modname)", "Loads a module, returning its value."),
    ("select", "function", "select(index, ...)", "Returns arguments after index."),
    ("setmetatable", "function", "setmetatable(table, metatable)", "Sets a table metatable."),
    ("tonumber", "function", "tonumber(e [, base])", "Converts a value to a number."),
    ("tostring", "function", "tostring(v)", "Converts a value to a string."),
    ("type", "function", "type(v)", "Returns the type name of a value."),
    ("unpack", "function", "unpack(list [, i [, j]])", "Returns list elements i..j (5.1)."),
    ("xpcall", "function", "xpcall(f, msgh [, arg1, ...])", "Calls f with a message handler."),
    ("module", "function", "module(name [, ...])", "Lua 5.1 module declaration."),
    ("_G", "variable", "_G", "The global environment table."),
    ("_VERSION", "variable", "_VERSION", "Lua version string."),
    ("string.byte", "function", "string.byte(s [, i [, j]])", "Returns byte values of characters."),
    ("string.char", "function", "string.char(...)", "Builds a string from byte values."),
    ("string.dump", "function", "string.dump(function)", "Dumps a function as a binary chunk."),
    ("string.find", "function", "string.find(s, pattern [, init [, plain]])", "Finds the first match of a pattern."),
    ("string.format", "function", "string.format(formatstring, ...)", "Formats a string (printf style)."),
    ("string.gmatch", "function", "string.gmatch(s, pattern)", "Returns an iterator over pattern matches."),
    ("string.gsub", "function", "string.gsub(s, pattern, repl [, n])", "Replaces pattern matches."),
    ("string.len", "function", "string.len(s)", "Returns the string length in bytes."),
    ("string.lower", "function", "string.lower(s)", "Returns a lowercase copy."),
    ("string.match", "function", "string.match(s, pattern [, init])", "Returns captures of the first match."),
    ("string.rep", "function", "string.rep(s, n [, sep])", "Repeats a string n times."),
    ("string.reverse", "function", "string.reverse(s)", "Reverses a string."),
    ("string.sub", "function", "string.sub(s, i [, j])", "Returns a substring."),
    ("string.upper", "function", "string.upper(s)", "Returns an uppercase copy."),
    ("string.pack", "function", "string.pack(fmt, ...)", "Packs values into a binary string (5.3+)."),
    ("string.unpack", "function", "string.unpack(fmt, s [, pos])", "Unpacks values from a binary string."),
    ("string.byte", "function", "string.byte(s, i, j)", "Byte values."),
    ("table.concat", "function", "table.concat(list [, sep [, i [, j]]])", "Concatenates list elements."),
    ("table.insert", "function", "table.insert(list, [pos,] value)", "Inserts an element."),
    ("table.remove", "function", "table.remove(list [, pos])", "Removes and returns an element."),
    ("table.sort", "function", "table.sort(list [, comp])", "Sorts a list in place."),
    ("table.pack", "function", "table.pack(...)", "Packs arguments into a table (5.2+)."),
    ("table.unpack", "function", "table.unpack(list [, i [, j]])", "Unpacks list elements (5.2+)."),
    ("table.move", "function", "table.move(a1, f, e, t [, a2])", "Moves elements between tables."),
    ("math.abs", "function", "math.abs(x)", "Absolute value."),
    ("math.ceil", "function", "math.ceil(x)", "Smallest integer >= x."),
    ("math.floor", "function", "math.floor(x)", "Largest integer <= x."),
    ("math.max", "function", "math.max(x, ...)", "Maximum argument."),
    ("math.min", "function", "math.min(x, ...)", "Minimum argument."),
    ("math.random", "function", "math.random([m [, n]])", "Pseudo-random number."),
    ("math.randomseed", "function", "math.randomseed(x)", "Seeds the RNG."),
    ("math.sqrt", "function", "math.sqrt(x)", "Square root."),
    ("math.sin", "function", "math.sin(x)", "Sine (radians)."),
    ("math.cos", "function", "math.cos(x)", "Cosine (radians)."),
    ("math.tan", "function", "math.tan(x)", "Tangent (radians)."),
    ("math.log", "function", "math.log(x [, base])", "Logarithm."),
    ("math.exp", "function", "math.exp(x)", "e raised to x."),
    ("math.fmod", "function", "math.fmod(x, y)", "Remainder of x/y."),
    ("math.modf", "function", "math.modf(x)", "Integer and fractional parts."),
    ("math.tointeger", "function", "math.tointeger(x)", "Converts to an integer if possible."),
    ("math.type", "function", "math.type(x)", "Returns 'integer', 'float' or nil."),
    ("math.huge", "variable", "math.huge", "Floating point infinity."),
    ("math.pi", "variable", "math.pi", "The value of pi."),
    ("io.write", "function", "io.write(...)", "Writes to the default output."),
    ("io.read", "function", "io.read(...)", "Reads from the default input."),
    ("io.open", "function", "io.open(filename [, mode])", "Opens a file."),
    ("io.close", "function", "io.close([file])", "Closes a file."),
    ("io.lines", "function", "io.lines([filename, ...])", "Iterates over file lines."),
    ("io.flush", "function", "io.flush()", "Flushes the default output."),
    ("io.stdout", "variable", "io.stdout", "Standard output file handle."),
    ("io.stderr", "variable", "io.stderr", "Standard error file handle."),
    ("os.time", "function", "os.time([table])", "Current time or time from a table."),
    ("os.date", "function", "os.date([format [, time]])", "Formats a date/time."),
    ("os.clock", "function", "os.clock()", "CPU time used by the program."),
    ("os.getenv", "function", "os.getenv(varname)", "Reads an environment variable."),
    ("os.execute", "function", "os.execute([command])", "Runs a shell command."),
    ("os.exit", "function", "os.exit([code [, close]])", "Terminates the host program."),
    ("os.remove", "function", "os.remove(filename)", "Deletes a file."),
    ("os.rename", "function", "os.rename(oldname, newname)", "Renames a file."),
    ("os.tmpname", "function", "os.tmpname()", "Returns a temporary file name."),
    ("coroutine.create", "function", "coroutine.create(f)", "Creates a coroutine."),
    ("coroutine.resume", "function", "coroutine.resume(co, ...)", "Starts or continues a coroutine."),
    ("coroutine.yield", "function", "coroutine.yield(...)", "Suspends the running coroutine."),
    ("coroutine.status", "function", "coroutine.status(co)", "Returns coroutine status."),
    ("coroutine.wrap", "function", "coroutine.wrap(f)", "Creates a coroutine and returns a resume function."),
    ("coroutine.running", "function", "coroutine.running()", "Returns the running coroutine."),
    ("coroutine.isyieldable", "function", "coroutine.isyieldable()", "True if the current coroutine can yield."),
    ("debug.getinfo", "function", "debug.getinfo([thread,] f [, what])", "Returns information about a function or stack level."),
    ("debug.getlocal", "function", "debug.getlocal([thread,] level, local)", "Returns a local variable."),
    ("debug.setlocal", "function", "debug.setlocal(level, local, value)", "Sets a local variable."),
    ("debug.getupvalue", "function", "debug.getupvalue(f, up)", "Returns an upvalue."),
    ("debug.setupvalue", "function", "debug.setupvalue(f, up, value)", "Sets an upvalue."),
    ("debug.sethook", "function", "debug.sethook([thread,] hook, mask [, count])", "Sets a debug hook."),
    ("debug.traceback", "function", "debug.traceback([thread,] [message [, level]])", "Returns a stack traceback."),
    ("utf8.char", "function", "utf8.char(...)", "Encodes code points as UTF-8."),
    ("utf8.codepoint", "function", "utf8.codepoint(s [, i [, j]])", "Decodes UTF-8 code points."),
    ("utf8.len", "function", "utf8.len(s [, i [, j]])", "Counts UTF-8 characters."),
    ("utf8.offset", "function", "utf8.offset(s, n [, i])", "Byte offset of the n-th character."),
    ("package.path", "variable", "package.path", "The module search path."),
    ("package.cpath", "variable", "package.cpath", "The C module search path."),
    ("package.loaded", "variable", "package.loaded", "Table of loaded modules."),
    ("package.preload", "variable", "package.preload", "Table of module loaders."),
    ("package.config", "variable", "package.config", "Package configuration string."),
    ("package.loadlib", "function", "package.loadlib(libname, funcname)", "Loads a C library dynamically."),
    ("jit.on", "function", "jit.on([func [, recursive]])", "Turns the JIT compiler on (LuaJIT)."),
    ("jit.off", "function", "jit.off([func [, recursive]])", "Turns the JIT compiler off (LuaJIT)."),
    ("jit.flush", "function", "jit.flush([func [, recursive]])", "Flushes compiled traces (LuaJIT)."),
    ("jit.status", "function", "jit.status()", "Returns JIT status (LuaJIT)."),
    ("jit.version", "variable", "jit.version", "LuaJIT version string."),
    ("jit.arch", "variable", "jit.arch", "Target architecture (LuaJIT)."),
    ("jit.os", "variable", "jit.os", "Target operating system (LuaJIT)."),
    ("bit.band", "function", "bit.band(x1 [, x2, ...])", "Bitwise AND (LuaJIT)."),
    ("bit.bor", "function", "bit.bor(x1 [, x2, ...])", "Bitwise OR (LuaJIT)."),
    ("bit.bxor", "function", "bit.bxor(x1 [, x2, ...])", "Bitwise XOR (LuaJIT)."),
    ("bit.bnot", "function", "bit.bnot(x)", "Bitwise NOT (LuaJIT)."),
    ("bit.lshift", "function", "bit.lshift(x, n)", "Left shift (LuaJIT)."),
    ("bit.rshift", "function", "bit.rshift(x, n)", "Logical right shift (LuaJIT)."),
    ("bit.arshift", "function", "bit.arshift(x, n)", "Arithmetic right shift (LuaJIT)."),
    ("bit.rol", "function", "bit.rol(x, n)", "Rotate left (LuaJIT)."),
    ("bit.ror", "function", "bit.ror(x, n)", "Rotate right (LuaJIT)."),
    ("bit.bswap", "function", "bit.bswap(x)", "Byte swap (LuaJIT)."),
    ("bit.tohex", "function", "bit.tohex(x [, n])", "Hex string (LuaJIT)."),
    ("bit.tobit", "function", "bit.tobit(x)", "Normalises to a 32-bit integer (LuaJIT)."),
    ("ffi.cdef", "function", "ffi.cdef(def)", "Declares C types and functions (LuaJIT FFI)."),
    ("ffi.new", "function", "ffi.new(ct [, nelem] [, init...])", "Creates a cdata object (LuaJIT FFI)."),
    ("ffi.cast", "function", "ffi.cast(ct, init)", "Casts a value to a C type (LuaJIT FFI)."),
    ("ffi.typeof", "function", "ffi.typeof(ct)", "Creates a C type object (LuaJIT FFI)."),
    ("ffi.load", "function", "ffi.load(name [, global])", "Loads a dynamic C library (LuaJIT FFI)."),
    ("ffi.C", "variable", "ffi.C", "The default C namespace (LuaJIT FFI)."),
];

#[derive(Default)]
struct BuiltinIndex {
    globals: HashMap<String, Builtin>,
    members: HashMap<String, HashMap<String, Builtin>>,
}

fn builtins() -> &'static BuiltinIndex {
    static INDEX: OnceLock<BuiltinIndex> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = BuiltinIndex::default();
        for (name, kind, signature, doc) in BUILTIN_TABLE {
            let builtin = Builtin {
                kind,
                signature,
                doc,
            };
            if let Some((receiver, member)) = name.split_once('.') {
                index
                    .members
                    .entry(receiver.to_string())
                    .or_default()
                    .insert(member.to_string(), builtin);
            } else {
                index.globals.insert(name.to_string(), builtin);
            }
        }
        index
    })
}

// ---------------------------------------------------------------------------
// Workspace index
// ---------------------------------------------------------------------------

pub struct Index {
    pub workspace: PathBuf,
    pub files: HashMap<String, Vec<Symbol>>,
    pub globals: HashMap<String, Symbol>,
    pub members: HashMap<String, HashMap<String, Symbol>>,
    pub modules: Vec<String>,
    /// rel file path -> symbols defined by that module (for require aliases)
    pub module_symbols: HashMap<String, Vec<Symbol>>,
}

pub struct IntelService {
    cache: RwLock<Option<CacheEntry>>,
}

struct CacheEntry {
    index: Arc<Index>,
    built_at: Instant,
}

impl IntelService {
    pub fn new() -> Self {
        Self {
            cache: RwLock::new(None),
        }
    }

    pub fn invalidate(&self) {
        *self.cache.write() = None;
    }

    pub fn index(&self, state: &crate::state::AppState) -> Arc<Index> {
        let workspace = state.workspace();
        if let Some(entry) = self.cache.read().as_ref() {
            if entry.index.workspace == workspace
                && entry.built_at.elapsed() < Duration::from_secs(4)
            {
                return entry.index.clone();
            }
        }
        let built = Arc::new(build_index(&workspace, &crate::libraries::external_sources(state)));
        *self.cache.write() = Some(CacheEntry {
            index: built.clone(),
            built_at: Instant::now(),
        });
        built
    }
}

fn absorb(index: &mut Index, rel: String, src: &str) {
    let analysis = analyze(&rel, src);
    for symbol in &analysis.symbols {
        index.files.entry(rel.clone()).or_default().push(symbol.clone());
    }
    index.module_symbols.insert(rel.clone(), analysis.symbols.clone());
    for symbol in analysis.globals {
        index.globals.entry(symbol.name.clone()).or_insert(symbol);
    }
    for (receiver, members) in analysis.members {
        let target = index.members.entry(receiver).or_default();
        for (name, symbol) in members {
            target.entry(name).or_insert(symbol);
        }
    }
    index.modules.push(rel);
}

fn build_index(workspace: &Path, external: &[(String, String)]) -> Index {
    let mut index = Index {
        workspace: workspace.to_path_buf(),
        files: HashMap::new(),
        globals: HashMap::new(),
        members: HashMap::new(),
        modules: Vec::new(),
        module_symbols: HashMap::new(),
    };
    let mut files_seen = 0usize;
    let mut bytes_seen = 0usize;

    let walker = WalkDir::new(workspace)
        .max_depth(12)
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            if entry.file_type().is_dir() {
                !is_ignored_dir(&name)
            } else {
                entry.file_type().is_file()
            }
        });

    for entry in walker.flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("lua") {
            continue;
        }
        let size = entry.metadata().map(|m| m.len() as usize).unwrap_or(0);
        if size > 512 * 1024 {
            continue;
        }
        files_seen += 1;
        bytes_seen += size;
        if files_seen > 4000 || bytes_seen > 16 * 1024 * 1024 {
            break;
        }
        let Ok(src) = std::fs::read_to_string(path) else {
            continue;
        };
        let rel = rel_path(workspace, path);
        if is_external_rel(&rel) {
            continue;
        }
        absorb(&mut index, rel, &src);
    }

    for (rel, src) in external {
        if src.len() > 512 * 1024 {
            continue;
        }
        absorb(&mut index, rel.clone(), src);
    }

    index.modules.sort();
    index
}

// ---------------------------------------------------------------------------
// Completion / hover / diagnostics
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionRequest {
    pub path: String,
    #[serde(default)]
    pub content: Option<String>,
    pub line: u32,
    #[serde(default)]
    pub column: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionItem {
    pub label: String,
    pub kind: String,
    pub detail: String,
    pub documentation: String,
    pub insert_text: String,
    pub sort_text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionResponse {
    pub items: Vec<CompletionItem>,
    pub prefix: String,
}

fn content_of(state: &crate::state::AppState, request: &PositionRequest) -> Result<String, String> {
    if let Some(content) = &request.content {
        return Ok(content.clone());
    }
    if request.path.starts_with(crate::libraries::PREFIX) {
        return crate::libraries::read(state, &request.path);
    }
    let workspace = state.workspace();
    let path = crate::util::resolve_in_workspace(&workspace, &request.path)
        .map_err(|e| format!("{e:#}"))?;
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

pub fn cursor_offset(content: &str, line: u32, column: u32) -> usize {
    let mut offset = 0usize;
    for (index, text) in content.split_inclusive('\n').enumerate() {
        if index as u32 + 1 == line {
            let mut chars = 0u32;
            for (byte, _) in text.char_indices() {
                if chars == column {
                    return offset + byte;
                }
                chars += 1;
            }
            return offset + text.len();
        }
        offset += text.len();
    }
    content.len()
}

fn scan_word_back(content: &str, mut pos: usize) -> (usize, String) {
    let bytes = content.as_bytes();
    while pos > 0 && bytes[pos - 1].is_ascii_whitespace() {
        pos -= 1;
    }
    let end = pos;
    while pos > 0 && is_name_byte(bytes[pos - 1]) {
        pos -= 1;
    }
    (pos, content[pos..end].to_string())
}

fn receiver_before(content: &str, prefix_start: usize) -> Option<String> {
    let bytes = content.as_bytes();
    let mut pos = prefix_start;
    while pos > 0 && bytes[pos - 1].is_ascii_whitespace() {
        pos -= 1;
    }
    if pos == 0 || (bytes[pos - 1] != b'.' && bytes[pos - 1] != b':') {
        return None;
    }
    pos -= 1; // consume the dot
    let mut chain = String::new();
    loop {
        let (start, word) = scan_word_back(content, pos);
        if word.is_empty() {
            break;
        }
        if chain.is_empty() {
            chain = word;
        } else {
            chain = format!("{word}.{chain}");
        }
        pos = start;
        while pos > 0 && bytes[pos - 1].is_ascii_whitespace() {
            pos -= 1;
        }
        if pos > 0 && bytes[pos - 1] == b'.' {
            pos -= 1;
        } else {
            break;
        }
    }
    if chain.is_empty() { None } else { Some(chain) }
}

fn inside_string_or_comment(content: &str, offset: usize) -> Option<Tok> {
    lex(content).into_iter().find(|token| {
        (token.kind == TokKind::String || token.kind == TokKind::Comment)
            && token.start <= offset
            && offset <= token.end
    })
}

/// Best-effort type of a local/global receiver, used to offer string/table
/// members on variables such as `local s = "x"` -> `s:sub`.
fn receiver_type(content: &str, receiver: &str) -> Option<&'static str> {
    let toks: Vec<Tok> = lex(content)
        .into_iter()
        .filter(|t| t.kind != TokKind::Comment)
        .collect();
    for i in 0..toks.len().saturating_sub(2) {
        if toks[i].kind == TokKind::Name
            && toks[i].text == receiver
            && toks[i + 1].text == "="
        {
            if toks[i + 2].kind == TokKind::String {
                return Some("string");
            }
        }
    }
    None
}

fn module_matches(file: &str, module: &str) -> bool {
    let file = file
        .strip_prefix(crate::libraries::PREFIX)
        .and_then(|rest| rest.split_once('/').map(|(_, path)| path))
        .unwrap_or(file);
    let file = file.trim_end_matches(".lua").replace('\\', "/");
    let module = module.replace('.', "/").replace('\\', "/");
    file == module
        || file.ends_with(&format!("/{module}"))
        || file.ends_with(&format!("/{module}/init"))
}

fn resolve_module_symbol<'a>(
    index: &'a Index,
    module: &str,
    member: &str,
) -> Option<&'a Symbol> {
    for (file, symbols) in &index.module_symbols {
        if !module_matches(file, module) {
            continue;
        }
        for symbol in symbols {
            if symbol.name == member
                || symbol.name.ends_with(&format!(".{member}"))
                || symbol.name.ends_with(&format!(":{member}"))
            {
                return Some(symbol);
            }
        }
    }
    None
}

fn make_item(
    label: &str,
    kind: &str,
    detail: &str,
    documentation: &str,
    insert_text: Option<&str>,
    priority: u32,
) -> CompletionItem {
    CompletionItem {
        label: label.to_string(),
        kind: kind.to_string(),
        detail: detail.to_string(),
        documentation: documentation.to_string(),
        insert_text: insert_text.unwrap_or(label).to_string(),
        sort_text: format!("{priority:02}{}", label.to_lowercase()),
    }
}

pub fn complete(
    state: &crate::state::AppState,
    request: &PositionRequest,
) -> Result<CompletionResponse, String> {
    let content = content_of(state, request)?;
    let offset = cursor_offset(&content, request.line, request.column);
    let (prefix_start, prefix) = scan_word_back(&content, offset);

    if let Some(token) = inside_string_or_comment(&content, offset) {
        if token.kind == TokKind::String {
            let before = &content[..token.start];
            if before.trim_end().ends_with("require(") || before.trim_end().ends_with("require (") {
                let index = state.intel.index(state);
                let items = index
                    .modules
                    .iter()
                    .map(|module| {
                        let name = if let Some(rest) = module.strip_prefix(crate::libraries::PREFIX) {
                            rest.split_once('/')
                                .map(|(_, path)| {
                                    path.trim_end_matches(".lua")
                                        .trim_end_matches("/init")
                                        .replace('/', ".")
                                })
                                .unwrap_or_default()
                        } else {
                            module.trim_end_matches(".lua").trim_end_matches("/init").to_string()
                        };
                        make_item(&name, "module", "module", "Require this module", Some(&name), 5)
                    })
                    .filter(|item| !item.label.is_empty())
                    .collect();
                return Ok(CompletionResponse {
                    items,
                    prefix,
                });
            }
        }
        return Ok(CompletionResponse {
            items: Vec::new(),
            prefix,
        });
    }

    let index = state.intel.index(state);
    let current = analyze(&request.path, &content);
    let builtin = builtins();

    let mut items: HashMap<String, CompletionItem> = HashMap::new();
    {
        let mut push = |item: CompletionItem| {
            items.entry(item.label.clone()).or_insert(item);
        };

    if let Some(receiver) = receiver_before(&content, prefix_start) {
        let alias = current.aliases.get(&receiver).cloned();
        if let Some(module) = alias {
            // `local X = require("lib.mod")` -> offer the module's exported
            // functions, methods and fields.
            for (file, symbols) in &index.module_symbols {
                if !module_matches(file, &module) {
                    continue;
                }
                for symbol in symbols {
                    if !symbol.name.contains('.') && !symbol.name.contains(':') {
                        continue;
                    }
                    let label = symbol
                        .name
                        .rsplit(|c| c == '.' || c == ':')
                        .next()
                        .unwrap_or(&symbol.name)
                        .to_string();
                    push(make_item(
                        &label,
                        &symbol.kind,
                        &symbol.detail,
                        &format!("{} — {}:{}", symbol.detail, symbol.file, symbol.line),
                        None,
                        1,
                    ));
                }
            }
        } else {
            let lookup = receiver_type(&content, &receiver).unwrap_or(receiver.as_str());
            if let Some(members) = builtin.members.get(lookup) {
                for (name, b) in members {
                    push(make_item(name, b.kind, b.signature, b.doc, None, 3));
                }
            }
            if let Some(members) = index.members.get(lookup) {
                for (name, symbol) in members {
                    push(make_item(
                        name,
                        &symbol.kind,
                        &symbol.detail,
                        &format!("{} — {}:{}", symbol.detail, symbol.file, symbol.line),
                        None,
                        1,
                    ));
                }
            }
            // Also offer members recorded for the literal receiver name.
            if lookup != receiver.as_str() {
                if let Some(members) = index.members.get(&receiver) {
                    for (name, symbol) in members {
                        push(make_item(
                            name,
                            &symbol.kind,
                            &symbol.detail,
                            &format!("{} — {}:{}", symbol.detail, symbol.file, symbol.line),
                            None,
                            1,
                        ));
                    }
                }
            }
        }
    } else {
        // Locals and parameters from the current buffer.
        for symbol in &current.symbols {
            if symbol.line > request.line {
                continue;
            }
            if symbol.detail.starts_with("local") || symbol.detail.starts_with("parameter") || symbol.detail.starts_with("loop") {
                push(make_item(
                    &symbol.name,
                    "variable",
                    &symbol.detail,
                    &format!("{} (line {})", symbol.detail, symbol.line),
                    None,
                    0,
                ));
            }
        }
        // Globals from the workspace index and the current buffer.
        for (name, symbol) in &index.globals {
            push(make_item(
                name,
                &symbol.kind,
                &symbol.detail,
                &format!("{} — {}:{}", symbol.detail, symbol.file, symbol.line),
                None,
                4,
            ));
        }
        for symbol in &current.globals {
            push(make_item(
                &symbol.name,
                &symbol.kind,
                &symbol.detail,
                &format!("{} (line {})", symbol.detail, symbol.line),
                None,
                0,
            ));
        }
        // Builtin globals.
        for (name, b) in &builtin.globals {
            push(make_item(name, b.kind, b.signature, b.doc, None, 6));
        }
        // Keywords.
        for keyword in KEYWORDS {
            push(make_item(keyword, "keyword", "keyword", "", None, 9));
        }
        // Snippets.
        for (label, detail, body) in SNIPPETS {
            push(make_item(label, "snippet", detail, "", Some(body), 8));
        }
    }
    }

    let needle = prefix.to_lowercase();
    let mut starts = Vec::new();
    let mut contains = Vec::new();
    for item in items.into_values() {
        let label = item.label.to_lowercase();
        if needle.is_empty() || label.starts_with(&needle) {
            starts.push(item);
        } else if label.contains(&needle) {
            contains.push(item);
        }
    }
    let mut items = if starts.is_empty() { contains } else { starts };
    items.sort_by(|a, b| a.sort_text.cmp(&b.sort_text));
    items.truncate(200);

    Ok(CompletionResponse { items, prefix })
}

const SNIPPETS: &[(&str, &str, &str)] = &[
    ("function", "function definition", "function ${1:name}(${2:...})\n\t${0}\nend"),
    ("localfunction", "local function definition", "local function ${1:name}(${2:...})\n\t${0}\nend"),
    ("if", "if statement", "if ${1:condition} then\n\t${0}\nend"),
    ("ifelse", "if/else statement", "if ${1:condition} then\n\t${2}\nelse\n\t${0}\nend"),
    ("for", "numeric for loop", "for ${1:i} = ${2:1}, ${3:10} do\n\t${0}\nend"),
    ("forin", "generic for loop", "for ${1:k}, ${2:v} in pairs(${3:t}) do\n\t${0}\nend"),
    ("while", "while loop", "while ${1:condition} do\n\t${0}\nend"),
    ("repeat", "repeat loop", "repeat\n\t${0}\nuntil ${1:condition}"),
    ("pcall", "protected call", "local ok, ${1:result} = pcall(${2:fn})"),
    ("require", "require module", "local ${1:m} = require(\"${2:module}\")"),
    ("print", "print", "print(${0})"),
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HoverResult {
    pub contents: String,
    pub kind: String,
}

pub fn hover(
    state: &crate::state::AppState,
    request: &PositionRequest,
) -> Result<Option<HoverResult>, String> {
    let content = content_of(state, request)?;
    let offset = cursor_offset(&content, request.line, request.column);
    let toks: Vec<Tok> = lex(&content)
        .into_iter()
        .filter(|t| t.kind != TokKind::Comment)
        .collect();

    let mut index = None;
    for (i, tok) in toks.iter().enumerate() {
        if tok.start <= offset && offset <= tok.end {
            index = Some(i);
            break;
        }
    }
    let Some(mut i) = index else {
        return Ok(None);
    };
    while i > 0 && toks[i].kind == TokKind::Op && (toks[i].text == "." || toks[i].text == ":") {
        i -= 1;
    }
    if toks[i].kind != TokKind::Name {
        return Ok(None);
    }
    let mut parts = vec![toks[i].text.clone()];
    let mut k = i;
    while k >= 2
        && toks[k - 1].kind == TokKind::Op
        && (toks[k - 1].text == "." || toks[k - 1].text == ":")
        && toks[k - 2].kind == TokKind::Name
    {
        parts.insert(0, toks[k - 2].text.clone());
        k -= 2;
    }
    let chain = parts.join(".");
    let builtin = builtins();
    let current = analyze(&request.path, &content);

    if let Some(b) = builtin.globals.get(&chain) {
        return Ok(Some(HoverResult {
            contents: format!("```lua\n{}\n```\n\n{}", b.signature, b.doc),
            kind: b.kind.into(),
        }));
    }
    if let Some((receiver, member)) = chain.rsplit_once('.') {
        if let Some(b) = builtin.members.get(receiver).and_then(|m| m.get(member)) {
            return Ok(Some(HoverResult {
                contents: format!("```lua\n{}\n```\n\n{}", b.signature, b.doc),
                kind: b.kind.into(),
            }));
        }
        let index = state.intel.index(state);
        if let Some(module) = current.aliases.get(receiver) {
            if let Some(symbol) = resolve_module_symbol(&index, module, member) {
                return Ok(Some(HoverResult {
                    contents: format!(
                        "```lua\n{}\n```\n\n{}:{}",
                        symbol.detail, symbol.file, symbol.line
                    ),
                    kind: symbol.kind.clone(),
                }));
            }
        }
        if let Some(symbol) = index.members.get(receiver).and_then(|m| m.get(member)) {
            return Ok(Some(HoverResult {
                contents: format!(
                    "```lua\n{}\n```\n\n{}:{}",
                    symbol.detail, symbol.file, symbol.line
                ),
                kind: symbol.kind.clone(),
            }));
        }
    }

    let index = state.intel.index(state);
    if let Some(symbol) = index.globals.get(&chain) {
        return Ok(Some(HoverResult {
            contents: format!(
                "```lua\n{}\n```\n\n{}:{}",
                symbol.detail, symbol.file, symbol.line
            ),
            kind: symbol.kind.clone(),
        }));
    }

    let symbol = current
        .symbols
        .iter()
        .filter(|s| s.name == chain && s.line <= request.line)
        .last();
    if let Some(symbol) = symbol {
        return Ok(Some(HoverResult {
            contents: format!("```lua\n{}\n```\n\n{} (line {})", symbol.detail, symbol.name, symbol.line),
            kind: symbol.kind.clone(),
        }));
    }

    Ok(None)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionResult {
    pub file: String,
    pub line: u32,
    pub name: String,
}

pub fn definition(
    state: &crate::state::AppState,
    request: &PositionRequest,
) -> Result<Option<DefinitionResult>, String> {
    let content = content_of(state, request)?;
    let offset = cursor_offset(&content, request.line, request.column);
    let toks: Vec<Tok> = lex(&content)
        .into_iter()
        .filter(|t| t.kind != TokKind::Comment)
        .collect();
    let mut found = None;
    for (i, tok) in toks.iter().enumerate() {
        if tok.start <= offset && offset <= tok.end && tok.kind == TokKind::Name {
            found = Some(i);
            break;
        }
    }
    let Some(i) = found else {
        return Ok(None);
    };
    let mut parts = vec![toks[i].text.clone()];
    let mut k = i;
    while k >= 2
        && toks[k - 1].kind == TokKind::Op
        && (toks[k - 1].text == "." || toks[k - 1].text == ":")
        && toks[k - 2].kind == TokKind::Name
    {
        parts.insert(0, toks[k - 2].text.clone());
        k -= 2;
    }
    let chain = parts.join(".");

    let index = state.intel.index(state);
    let current = analyze(&request.path, &content);
    if let Some((receiver, member)) = chain.rsplit_once('.') {
        if let Some(module) = current.aliases.get(receiver) {
            if let Some(symbol) = resolve_module_symbol(&index, module, member) {
                return Ok(Some(DefinitionResult {
                    file: symbol.file.clone(),
                    line: symbol.line,
                    name: symbol.name.clone(),
                }));
            }
        }
        if let Some(symbol) = index.members.get(receiver).and_then(|m| m.get(member)) {
            return Ok(Some(DefinitionResult {
                file: symbol.file.clone(),
                line: symbol.line,
                name: symbol.name.clone(),
            }));
        }
    }
    if let Some(symbol) = index.globals.get(&chain) {
        return Ok(Some(DefinitionResult {
            file: symbol.file.clone(),
            line: symbol.line,
            name: symbol.name.clone(),
        }));
    }

    let local = current
        .symbols
        .iter()
        .filter(|s| s.name == chain && s.line <= request.line)
        .last();
    if let Some(symbol) = local {
        return Ok(Some(DefinitionResult {
            file: request.path.clone(),
            line: symbol.line,
            name: symbol.name.clone(),
        }));
    }
    Ok(None)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceHit {
    pub path: String,
    pub line: u32,
    pub column: u32,
    pub preview: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferencesResponse {
    pub symbol: String,
    pub hits: Vec<ReferenceHit>,
}

/// Workspace-wide occurrence search for the identifier under the caret.
/// Uses the lexer so comments and string literals are ignored.
pub fn references(
    state: &crate::state::AppState,
    request: &PositionRequest,
) -> Result<ReferencesResponse, String> {
    let content = content_of(state, request)?;
    let offset = cursor_offset(&content, request.line, request.column);
    let bytes = content.as_bytes();
    let mut start = offset;
    while start > 0 && is_name_byte(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = offset;
    while end < bytes.len() && is_name_byte(bytes[end]) {
        end += 1;
    }
    let symbol = content[start..end].to_string();
    if symbol.is_empty() {
        return Ok(ReferencesResponse { symbol, hits: Vec::new() });
    }

    let workspace = state.workspace();
    let mut hits = Vec::new();
    for (rel, source) in collect_sources(&workspace, state) {
        let source = if rel == request.path { content.clone() } else { source };
        let lines: Vec<&str> = source.lines().collect();
        for token in lex(&source) {
            if token.kind != TokKind::Name || token.text != symbol {
                continue;
            }
            let line = token.line;
            let preview = lines
                .get(line.saturating_sub(1) as usize)
                .map(|text| text.trim().chars().take(200).collect::<String>())
                .unwrap_or_default();
            hits.push(ReferenceHit {
                path: rel.clone(),
                line,
                column: token.col,
                preview,
            });
            if hits.len() >= 400 {
                break;
            }
        }
        if hits.len() >= 400 {
            break;
        }
    }
    hits.sort_by(|a, b| a.path.cmp(&b.path).then(a.line.cmp(&b.line)).then(a.column.cmp(&b.column)));
    Ok(ReferencesResponse { symbol, hits })
}

/// All readable Lua sources: workspace files + external library files.
fn collect_sources(workspace: &Path, state: &crate::state::AppState) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for rel in workspace_text_files(workspace) {
        if let Ok(text) = std::fs::read_to_string(workspace.join(&rel)) {
            out.push((rel, text));
        }
    }
    out.extend(crate::libraries::external_sources(state));
    out
}

fn workspace_text_files(workspace: &Path) -> Vec<String> {
    let mut files = Vec::new();
    for entry in WalkDir::new(workspace)
        .max_depth(16)
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            if entry.file_type().is_dir() {
                !is_ignored_dir(&name)
            } else {
                entry.file_type().is_file()
            }
        })
        .flatten()
    {
        if files.len() > 6000 {
            break;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("lua") {
            let rel = rel_path(workspace, path);
            if !is_external_rel(&rel) {
                files.push(rel);
            }
        }
    }
    files.sort();
    files
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub line: u32,
    pub column: u32,
    pub severity: &'static str,
    pub message: String,
    pub source: &'static str,
}

/// Compile the buffer with the embedded Lua VM to obtain syntax errors without
/// executing anything.
pub fn diagnostics(path: &str, content: &str) -> Vec<Diagnostic> {
    let lua = mlua::Lua::new();
    match lua
        .load(content)
        .set_name(format!("@{path}"))
        .into_function()
    {
        Ok(_) => Vec::new(),
        Err(err) => {
            let message = err.to_string();
            let line = extract_line(&message).unwrap_or(1);
            vec![Diagnostic {
                line,
                column: 0,
                severity: "error",
                message,
                source: "lua",
            }]
        }
    }
}

fn extract_line(message: &str) -> Option<u32> {
    let bytes = message.as_bytes();
    for (i, _) in message.match_indices(':') {
        let mut k = i + 1;
        let start = k;
        while k < bytes.len() && bytes[k].is_ascii_digit() {
            k += 1;
        }
        if k > start && bytes.get(k) == Some(&b':') {
            return message[start..k].parse().ok();
        }
    }
    None
}

// ---------------------------------------------------------------------------
// HTTP handlers
// ---------------------------------------------------------------------------

use axum::{Json, extract::State};

use crate::{error::ApiResult, state::AppState};

pub async fn complete_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PositionRequest>,
) -> ApiResult<Json<CompletionResponse>> {
    let state2 = state.clone();
    let result = tokio::task::spawn_blocking(move || complete(&state2, &request))
        .await
        .map_err(|e| crate::error::ApiError::internal(e.to_string()))?
        .map_err(crate::error::ApiError::bad_request)?;
    Ok(Json(result))
}

pub async fn hover_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PositionRequest>,
) -> ApiResult<Json<Option<HoverResult>>> {
    let state2 = state.clone();
    let result = tokio::task::spawn_blocking(move || hover(&state2, &request))
        .await
        .map_err(|e| crate::error::ApiError::internal(e.to_string()))?
        .map_err(crate::error::ApiError::bad_request)?;
    Ok(Json(result))
}

pub async fn definition_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PositionRequest>,
) -> ApiResult<Json<Option<DefinitionResult>>> {
    let state2 = state.clone();
    let result = tokio::task::spawn_blocking(move || definition(&state2, &request))
        .await
        .map_err(|e| crate::error::ApiError::internal(e.to_string()))?
        .map_err(crate::error::ApiError::bad_request)?;
    Ok(Json(result))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolsRequest {
    pub path: String,
    #[serde(default)]
    pub content: Option<String>,
}

pub async fn symbols_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SymbolsRequest>,
) -> ApiResult<Json<Vec<Symbol>>> {
    let content = if let Some(content) = request.content {
        content
    } else {
        let workspace = state.workspace();
        let path = crate::util::resolve_in_workspace(&workspace, &request.path)?;
        std::fs::read_to_string(path)?
    };
    Ok(Json(analyze(&request.path, &content).symbols))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsRequest {
    pub path: String,
    #[serde(default)]
    pub content: Option<String>,
}

pub async fn diagnostics_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<DiagnosticsRequest>,
) -> ApiResult<Json<Vec<Diagnostic>>> {
    let content = if let Some(content) = request.content {
        content
    } else {
        let workspace = state.workspace();
        let path = crate::util::resolve_in_workspace(&workspace, &request.path)?;
        std::fs::read_to_string(path)?
    };
    let path = request.path.clone();
    let result = tokio::task::spawn_blocking(move || diagnostics(&path, &content))
        .await
        .map_err(|e| crate::error::ApiError::internal(e.to_string()))?;
    Ok(Json(result))
}

pub async fn references_handler(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PositionRequest>,
) -> ApiResult<Json<ReferencesResponse>> {
    let state2 = state.clone();
    let result = tokio::task::spawn_blocking(move || references(&state2, &request))
        .await
        .map_err(|e| crate::error::ApiError::internal(e.to_string()))?
        .map_err(crate::error::ApiError::bad_request)?;
    Ok(Json(result))
}

pub fn router() -> axum::Router<Arc<AppState>> {
    use axum::routing::post;
    axum::Router::new()
        .route("/intel/complete", post(complete_handler))
        .route("/intel/hover", post(hover_handler))
        .route("/intel/definition", post(definition_handler))
        .route("/intel/symbols", post(symbols_handler))
        .route("/intel/diagnostics", post(diagnostics_handler))
        .route("/intel/references", post(references_handler))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyze_module_sample() {
        let src = "local M = {}\nfunction M.foo(a)\nend\nfunction M:bar(b)\nend\nglobal = 1\n";
        let analysis = analyze("m.lua", src);
        for symbol in &analysis.symbols {
            println!("SYM {} {} {} line {}", symbol.name, symbol.kind, symbol.detail, symbol.line);
        }
        for (receiver, members) in &analysis.members {
            println!("RECV {} -> {:?}", receiver, members.keys().collect::<Vec<_>>());
        }
        for global in &analysis.globals {
            println!("GLOBAL {}", global.name);
        }
        let toks = lex(src);
        println!("TOKS {:?}", toks.iter().map(|t| (t.kind, t.text.as_str(), t.line)).collect::<Vec<_>>());
    }
}
