//! When-clauses, such as `editorTextFocus && !editorReadonly`. Follows VS Code 1.150.0's
//! `src/vs/platform/contextkey/common/{contextkey,scanner}.ts`. Matching with a regular
//! expression (`=~`) is not supported: no context key has a text to match yet.

use std::collections::{BTreeSet, HashMap};

/// What is true at the place that has the focus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context(HashMap<String, Option<String>>);

impl Context {
    /// Makes a key true.
    pub fn set_flag(&mut self, key: impl Into<String>) {
        self.0.insert(key.into(), None);
    }

    pub fn set_text(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.0.insert(key.into(), Some(value.into()));
    }

    /// As in JavaScript, where an empty text is false.
    fn is_true(&self, key: &str) -> bool {
        let value = self.0.get(key);
        value.is_some_and(|value| value.as_deref() != Some(""))
    }

    fn text(&self, key: &str) -> Option<&str> {
        self.0.get(key)?.as_deref()
    }
}

/// One comparison. The order is that of VS Code's types.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Term {
    Has(String),
    Not(String),
    Equals(String, String),
    NotEquals(String, String),
    In(String, String),
    NotIn(String, String),
    Greater(String, String),
    GreaterEquals(String, String),
    Smaller(String, String),
    SmallerEquals(String, String),
}

impl Term {
    fn negate(self) -> Self {
        match self {
            Term::Has(key) => Term::Not(key),
            Term::Not(key) => Term::Has(key),
            Term::Equals(key, value) => Term::NotEquals(key, value),
            Term::NotEquals(key, value) => Term::Equals(key, value),
            Term::In(key, list) => Term::NotIn(key, list),
            Term::NotIn(key, list) => Term::In(key, list),
            Term::Greater(key, value) => Term::SmallerEquals(key, value),
            Term::GreaterEquals(key, value) => Term::Smaller(key, value),
            Term::Smaller(key, value) => Term::GreaterEquals(key, value),
            Term::SmallerEquals(key, value) => Term::Greater(key, value),
        }
    }

    fn matches(&self, context: &Context) -> bool {
        let compare = |key: &str, value: &str, test: fn(&f64, &f64) -> bool| {
            let number = context.text(key).and_then(|text| text.parse().ok());
            let both = number.zip(value.parse().ok());
            both.is_some_and(|(number, value)| test(&number, &value))
        };
        match self {
            Term::Has(key) => context.is_true(key),
            Term::Not(key) => !context.is_true(key),
            Term::Equals(key, value) => context.text(key) == Some(value),
            Term::NotEquals(key, value) => context.text(key) != Some(value),
            // No context key is a list yet.
            Term::In(..) => false,
            Term::NotIn(..) => true,
            Term::Greater(key, value) => compare(key, value, f64::gt),
            Term::GreaterEquals(key, value) => compare(key, value, f64::ge),
            Term::Smaller(key, value) => compare(key, value, f64::lt),
            Term::SmallerEquals(key, value) => compare(key, value, f64::le),
        }
    }
}

/// A clause, worked out to alternatives that each are a list of terms: `a && b || c`. Without
/// alternatives it is never true, and an alternative without terms is always true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct When(BTreeSet<BTreeSet<Term>>);

/// Always true.
impl Default for When {
    fn default() -> Self {
        Self::constant(true)
    }
}

impl When {
    /// Reads a clause. The error is for the user.
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.trim().is_empty() {
            return Err("The when-clause is empty.".into());
        }
        let mut parser = Parser {
            tokens: scan(text)?,
            next: 0,
        };
        let when = parser.or()?;
        match parser.peek() {
            (_, Token::End) => Ok(when),
            token => Err(unexpected(token)),
        }
    }

    pub fn matches(&self, context: &Context) -> bool {
        let all = |terms: &BTreeSet<Term>| terms.iter().all(|term| term.matches(context));
        self.0.iter().any(all)
    }

    /// Whether `other` is true whenever this is, as far as the clauses themselves tell.
    pub fn implies(&self, other: &Self) -> bool {
        let included = |terms| other.0.iter().any(|weaker| weaker.is_subset(terms));
        self.0.iter().all(included)
    }

    fn constant(value: bool) -> Self {
        Self(value.then(BTreeSet::new).into_iter().collect())
    }

    fn term(term: Term) -> Self {
        Self([[term].into()].into())
    }

    fn has(key: &str) -> Self {
        match key {
            "isWindows" => Self::constant(cfg!(windows)),
            "isLinux" => Self::constant(cfg!(target_os = "linux")),
            "isMac" | "isMacNative" => Self::constant(cfg!(target_os = "macos")),
            "isWeb" | "isIOS" => Self::constant(false),
            _ => Self::term(Term::Has(key.into())),
        }
    }

    fn or(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        // `a || !a`
        let always = self.0.iter().filter(|terms| terms.len() == 1).any(|terms| {
            let negated = terms.iter().cloned().map(Term::negate).collect();
            self.0.contains(&negated)
        });
        if always { Self::constant(true) } else { self }
    }

    fn and(self, other: Self) -> Self {
        let mut all = BTreeSet::new();
        for a in &self.0 {
            for b in &other.0 {
                let terms: BTreeSet<Term> = a.union(b).cloned().collect();
                // Without `a && !a`.
                if !terms.iter().any(|t| terms.contains(&t.clone().negate())) {
                    all.insert(terms);
                }
            }
        }
        Self(all)
    }

    fn negate(self) -> Self {
        let negated = self.0.into_iter().map(|terms| {
            let terms = terms.into_iter().map(|term| Self::term(term.negate()));
            terms.fold(Self::constant(false), Self::or)
        });
        negated.fold(Self::constant(true), Self::and)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Operator(&'static str),
    Word(String),
    Quoted(String),
    End,
}

/// The longest first, and how the parser knows them. VS Code accepts JavaScript's `===` too.
const OPERATORS: [(&str, &str); 14] = [
    ("===", "=="),
    ("!==", "!="),
    ("==", "=="),
    ("!=", "!="),
    ("=~", "=~"),
    ("<=", "<="),
    (">=", ">="),
    ("&&", "&&"),
    ("||", "||"),
    ("<", "<"),
    (">", ">"),
    ("!", "!"),
    ("(", "("),
    (")", ")"),
];

/// The tokens of a clause and where they start. The last is `End`.
fn scan(text: &str) -> Result<Vec<(usize, Token)>, String> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        if first.is_whitespace() {
            at += first.len_utf8();
            continue;
        }
        let operator = OPERATORS.iter().find(|(op, _)| rest.starts_with(op));
        let (length, token) = if let Some((op, name)) = operator {
            (op.len(), Token::Operator(name))
        } else if first == '\'' {
            let Some(end) = rest[1..].find('\'') else {
                return Err(format!("A quote is not closed: {rest}"));
            };
            (end + 2, Token::Quoted(rest[1..=end].into()))
        } else if is_word(first) && first != '/' {
            let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            (end, Token::Word(rest[..end].into()))
        } else {
            return Err(format!("Unexpected '{first}' at {}.", at + 1));
        };
        tokens.push((at, token));
        at += length;
    }
    tokens.push((at, Token::End));
    Ok(tokens)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || "_<>-./\\:*?+[]^,#@;\"%$".contains(c)
}

fn unexpected((at, token): &(usize, Token)) -> String {
    let text = match token {
        Token::Operator(text) => text,
        Token::Word(text) | Token::Quoted(text) => text.as_str(),
        Token::End => return "The when-clause stops too early.".into(),
    };
    format!("Unexpected '{text}' at {}.", at + 1)
}

type MakeTerm = fn(String, String) -> Term;

struct Parser {
    tokens: Vec<(usize, Token)>,
    next: usize,
}

impl Parser {
    /// There always is one: nothing takes the `End`.
    fn peek(&self) -> &(usize, Token) {
        &self.tokens[self.next]
    }

    /// Takes the next token if it is this operator or word.
    fn take(&mut self, text: &str) -> bool {
        let found = match &self.peek().1 {
            Token::Operator(operator) => *operator == text,
            Token::Word(word) => word == text,
            Token::Quoted(_) | Token::End => false,
        };
        self.next += usize::from(found);
        found
    }

    fn expect(&mut self, text: &str) -> Result<(), String> {
        if self.take(text) {
            return Ok(());
        }
        Err(unexpected(self.peek()))
    }

    fn or(&mut self) -> Result<When, String> {
        let mut when = self.and()?;
        while self.take("||") {
            when = when.or(self.and()?);
        }
        Ok(when)
    }

    fn and(&mut self) -> Result<When, String> {
        let mut when = self.term()?;
        while self.take("&&") {
            when = when.and(self.term()?);
        }
        Ok(when)
    }

    fn term(&mut self) -> Result<When, String> {
        if !self.take("!") {
            return self.operand(true);
        }
        // `!a == b` is an error, as in VS Code.
        Ok(self.operand(false)?.negate())
    }

    fn operand(&mut self, compare: bool) -> Result<When, String> {
        if self.take("(") {
            let when = self.or()?;
            self.expect(")")?;
            return Ok(when);
        }
        for value in [true, false] {
            if self.take(&value.to_string()) {
                return Ok(When::constant(value));
            }
        }
        let key = match self.peek() {
            (_, Token::Word(word)) if word != "in" && word != "not" => word.clone(),
            token => return Err(unexpected(token)),
        };
        self.next += 1;
        if compare {
            self.comparison(key)
        } else {
            Ok(When::has(&key))
        }
    }

    fn comparison(&mut self, key: String) -> Result<When, String> {
        if self.take("=~") {
            return Err("Regular expressions (=~) are not supported yet.".into());
        }
        if self.take("not") {
            self.expect("in")?;
            return Ok(When::term(Term::NotIn(key, self.value().0)));
        }
        for (operator, equal) in [("==", true), ("!=", false)] {
            if self.take(operator) {
                let when = match self.value() {
                    (value, false) if value == "true" => When::has(&key),
                    (value, false) if value == "false" => When::has(&key).negate(),
                    (value, _) => When::term(Term::Equals(key, value)),
                };
                return Ok(if equal { when } else { when.negate() });
            }
        }
        let others: [(&str, MakeTerm); 5] = [
            ("in", Term::In),
            ("<=", Term::SmallerEquals),
            (">=", Term::GreaterEquals),
            ("<", Term::Smaller),
            (">", Term::Greater),
        ];
        for (operator, term) in others {
            if self.take(operator) {
                return Ok(When::term(term(key, self.value().0)));
            }
        }
        Ok(When::has(&key))
    }

    /// The right side of a comparison, and whether it was in quotes. As in VS Code it can be
    /// missing.
    fn value(&mut self) -> (String, bool) {
        let value = match &self.peek().1 {
            Token::Word(word) => (word.clone(), false),
            Token::Quoted(text) => (text.clone(), true),
            Token::Operator(_) | Token::End => return (String::new(), false),
        };
        self.next += 1;
        value
    }
}

/// Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/platform/contextkey/test/common/{parser,contextkey}.test.ts`, and
/// `contextIsEntirelyIncluded` in
/// `src/vs/platform/keybinding/test/common/keybindingResolver.test.ts`.
#[cfg(test)]
mod tests {
    use super::*;

    fn term_text(term: &Term) -> String {
        match term {
            Term::Has(key) => key.clone(),
            Term::Not(key) => format!("!{key}"),
            Term::Equals(key, value) => format!("{key} == '{value}'"),
            Term::NotEquals(key, value) => format!("{key} != '{value}'"),
            Term::In(key, list) => format!("{key} in '{list}'"),
            Term::NotIn(key, list) => format!("{key} not in '{list}'"),
            Term::Greater(key, value) => format!("{key} > {value}"),
            Term::GreaterEquals(key, value) => format!("{key} >= {value}"),
            Term::Smaller(key, value) => format!("{key} < {value}"),
            Term::SmallerEquals(key, value) => format!("{key} <= {value}"),
        }
    }

    /// As VS Code writes it: single terms first.
    fn text(when: &When) -> String {
        let mut all: Vec<_> = when.0.iter().collect();
        all.sort_by_key(|terms| terms.len() > 1);
        let join = |terms: &BTreeSet<Term>| {
            let terms: Vec<String> = terms.iter().map(term_text).collect();
            terms.join(" && ")
        };
        let all: Vec<String> = all.into_iter().map(join).collect();
        all.join(" || ")
    }

    #[test]
    fn clauses_are_worked_out() {
        for (clause, expected) in [
            ("foo", "foo"),
            ("!foo", "!foo"),
            ("foo || (bar || baz)", "bar || baz || foo"),
            (
                "(foo || bar) && (jee || jar)",
                "bar && jar || bar && jee || foo && jar || foo && jee",
            ),
            ("foo.bar==enabled", "foo.bar == 'enabled'"),
            ("foo.bar == 'enabled'", "foo.bar == 'enabled'"),
            ("foo.bar:zed==completed", "foo.bar:zed == 'completed'"),
            ("a && b || c", "c || a && b"),
            (
                "fooBar && baz.jar && fee.bee<K-loo+1>",
                "baz.jar && fee.bee<K-loo+1> && fooBar",
            ),
            ("foo.barBaz<C-r> < 2", "foo.barBaz<C-r> < 2"),
            ("foo.bar >= -1", "foo.bar >= -1"),
            ("foo.bar <= -1", "foo.bar <= -1"),
            ("view == a-b\u{a0}&& c-d", "c-d && view == 'a-b'"),
            ("!cmake:hide && cmake:on", "cmake:on && !cmake:hide"),
            ("!(foo && bar)", "!bar || !foo"),
            (
                "!(foo && bar || boar) || deer",
                "deer || !bar && !boar || !boar && !foo",
            ),
            ("!(!foo)", "foo"),
            ("state == \"stopped\"", "state == '\"stopped\"'"),
            ("a == true && b != true", "a && !b"),
            ("a == 'true'", "a == 'true'"),
            ("languageId == in", "languageId == 'in'"),
            ("a === b && c !== d", "a == 'b' && c != 'd'"),
            ("a not in b", "a not in 'b'"),
            ("foo ==", "foo == ''"),
            ("true && a", "a"),
        ] {
            assert_eq!(text(&When::parse(clause).unwrap()), expected, "{clause}");
        }
        assert_eq!(When::parse("a || !a"), Ok(When::constant(true)));
        assert_eq!(When::parse("a && !a"), Ok(When::constant(false)));
    }

    #[test]
    fn mistakes_are_reported() {
        for (clause, part) in [
            ("", "empty"),
            ("/foo", "'/' at 1"),
            ("!b == 'true'", "'==' at 4"),
            ("!foo &&  in bar", "'in' at 10"),
            ("vim<c-r> == 1 && vim<2<=3", "'=' at 24"),
            ("foo && 'bar", "quote"),
            ("config.foo &&  &&bar", "'&&' at 16"),
            ("!!foo", "'!' at 2"),
            (" viewItem == VSCode WorkSpace", "'WorkSpace' at 21"),
            ("(a && b", "too early"),
            ("a =~ /b/", "'/' at 6"),
            ("a =~ 'b'", "Regular expressions"),
        ] {
            let error = When::parse(clause).unwrap_err();
            assert!(error.contains(part), "{clause}: {error}");
        }
    }

    #[test]
    fn a_clause_is_true_or_false_in_a_context() {
        let mut context = Context::default();
        context.set_flag("a");
        context.set_text("b", "b");
        context.set_text("d", "d");
        context.set_text("n", "5");
        context.set_text("empty", "");
        for (clause, expected) in [
            ("a", true),
            ("!a", false),
            ("a == true", true),
            ("a == 'true'", false),
            ("missing", false),
            ("!missing", true),
            ("missing == ''", false),
            ("empty", false),
            ("b == b && !c || d == e", true),
            ("b != b || c", false),
            ("b != c", true),
            ("n > 4 && n >= 5 && n < 6 && n <= 5", true),
            ("n > 5 || b < 3 || missing < 3", false),
            ("b in d", false),
            ("b not in d", true),
            ("true", true),
            ("false", false),
            ("isWindows", cfg!(windows)),
            ("!isWindows", !cfg!(windows)),
        ] {
            let when = When::parse(clause).unwrap();
            assert_eq!(when.matches(&context), expected, "{clause}");
        }
    }

    #[test]
    fn one_clause_implies_another() {
        let when = |clause| When::parse(clause).unwrap();
        for (a, b) in [
            ("true", "true"),
            ("key1", "true"),
            ("key1", "key1"),
            ("!key1", "!key1"),
            ("key1 && key1 && key2 && key2", "key2"),
            ("key1 && key2", "key1"),
            ("key1", "key1 || key2"),
            ("key1 || !key1", "key2 || !key2"),
            ("key1", "key1 || key2 && key3"),
        ] {
            assert!(when(a).implies(&when(b)), "{a} implies {b}");
        }
        for (a, b) in [
            ("key1", "!key1"),
            ("!key1", "key1"),
            ("key1 && key2", "key3"),
            ("key1", "key2"),
            ("key1 || key2", "key2"),
            ("true", "key2"),
        ] {
            assert!(!when(a).implies(&when(b)), "{a} does not imply {b}");
        }
    }
}
