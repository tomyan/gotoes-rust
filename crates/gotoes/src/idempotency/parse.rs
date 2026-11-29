//! Reads one JSON value from a text, accepting what Go's `encoding/json`
//! decoder accepts.
//!
//! The value is held as a list of nodes that name their children by
//! position, and is read and compared with loops, not recursion: Go accepts
//! 10000 levels of nesting, which recursion would need a large stack for.

use std::collections::BTreeMap;

use super::number::{self, Number};
use super::text;

/// The most arrays and objects that may be open at once. Go's decoder
/// refuses one more (`maxNestingDepth` in `encoding/json`).
const MAX_DEPTH: usize = 10_000;

/// One JSON value. An array or an object holds the positions of its
/// children in [`Document::nodes`].
pub(super) enum Node {
    Null,
    Bool(bool),
    Text(String),
    Number(Number),
    Array(Vec<usize>),
    /// Of a key written more than once, the last value, as in Go.
    Object(BTreeMap<String, usize>),
}

/// A JSON value: the node at `root` and the nodes below it.
pub(super) struct Document {
    pub(super) nodes: Vec<Node>,
    pub(super) root: usize,
}

/// Reads `input` as one JSON value with nothing but white space around it.
/// `None` when it is anything else.
pub(super) fn document(input: &[u8]) -> Option<Document> {
    let mut reader = Reader {
        rest: input,
        nodes: Vec::new(),
        open: Vec::new(),
    };
    let root = reader.root()?;
    Some(Document {
        nodes: reader.nodes,
        root,
    })
}

/// An array or object whose end has not been read.
enum Open {
    Array(Vec<usize>),
    /// The members so far, and the key whose value is being read.
    Object(BTreeMap<String, usize>, String),
}

impl Open {
    /// Adds a child, and returns the text that ends this array or object.
    fn add(&mut self, child: usize) -> &'static [u8] {
        match self {
            Open::Array(items) => {
                items.push(child);
                b"]"
            }
            Open::Object(members, key) => {
                members.insert(std::mem::take(key), child);
                b"}"
            }
        }
    }
}

/// What reading has reached.
enum Step {
    /// The value at this position is complete.
    Complete(usize),
    /// Another value comes next: the first of an array or object just
    /// opened, or the one after a comma.
    ValueNext,
}

struct Reader<'a> {
    /// The input not yet read.
    rest: &'a [u8],
    nodes: Vec<Node>,
    open: Vec<Open>,
}

impl Reader<'_> {
    /// Reads the whole input and returns the position of its one value.
    fn root(&mut self) -> Option<usize> {
        loop {
            if let Step::Complete(value) = self.value()?
                && let Step::Complete(root) = self.after_value(value)?
            {
                return Some(root);
            }
        }
    }

    /// Reads a value that is not an array or object, or the start of one
    /// that is.
    fn value(&mut self) -> Option<Step> {
        self.skip_space();
        let node = match self.rest.first()? {
            b'[' => return self.open(Open::Array(Vec::new()), b"]"),
            b'{' => return self.open(Open::Object(BTreeMap::new(), String::new()), b"}"),
            b'"' => Node::Text(self.string()?),
            b't' => self.word(b"true").map(|()| Node::Bool(true))?,
            b'f' => self.word(b"false").map(|()| Node::Bool(false))?,
            b'n' => self.word(b"null").map(|()| Node::Null)?,
            _ => {
                let (number, rest) = number::number(self.rest)?;
                self.rest = rest;
                Node::Number(number)
            }
        };
        Some(Step::Complete(self.push(node)))
    }

    /// Opens an array or object, whose first byte is next. It is complete
    /// at once when it is empty.
    fn open(&mut self, container: Open, end: &[u8]) -> Option<Step> {
        if self.open.len() == MAX_DEPTH {
            return None;
        }
        self.open.push(container);
        self.rest = self.rest.get(1..)?;
        self.skip_space();
        if self.word(end).is_some() {
            return self.close().map(Step::Complete);
        }
        self.key()?;
        Some(Step::ValueNext)
    }

    /// With a complete value: adds it to the array or object it is in, and
    /// closes each one that ends there. Complete when the value, or one it
    /// closed, is the whole input.
    fn after_value(&mut self, mut value: usize) -> Option<Step> {
        loop {
            self.skip_space();
            let Some(container) = self.open.last_mut() else {
                return self.rest.is_empty().then_some(Step::Complete(value));
            };
            let end = container.add(value);
            if self.word(b",").is_some() {
                self.key()?;
                return Some(Step::ValueNext);
            }
            self.word(end)?;
            value = self.close()?;
        }
    }

    /// In an object, reads the key of the next member and its colon. In an
    /// array, reads nothing.
    fn key(&mut self) -> Option<()> {
        if matches!(self.open.last(), Some(Open::Array(_))) {
            return Some(());
        }
        self.skip_space();
        let name = self.string()?;
        self.skip_space();
        self.word(b":")?;
        if let Some(Open::Object(_, key)) = self.open.last_mut() {
            *key = name;
        }
        Some(())
    }

    /// Makes the innermost open array or object a node.
    fn close(&mut self) -> Option<usize> {
        let node = match self.open.pop()? {
            Open::Array(items) => Node::Array(items),
            Open::Object(members, _) => Node::Object(members),
        };
        Some(self.push(node))
    }

    /// Reads a string, which must be next.
    fn string(&mut self) -> Option<String> {
        let (string, rest) = text::string(self.rest)?;
        self.rest = rest;
        Some(string)
    }

    /// Reads `word`, which must be next.
    fn word(&mut self, word: &[u8]) -> Option<()> {
        self.rest = self.rest.strip_prefix(word)?;
        Some(())
    }

    fn push(&mut self, node: Node) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// Passes JSON's white space: space, tab, line feed, carriage return.
    fn skip_space(&mut self) {
        let space = |byte: &&u8| matches!(byte, b' ' | b'\t' | b'\n' | b'\r');
        let passed = self.rest.iter().take_while(space).count();
        self.rest = &self.rest[passed..];
    }
}
