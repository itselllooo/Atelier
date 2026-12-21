//! Valve's text format (VDF), used by Steam's library and manifest files:
//!
//! ```text
//! "AppState"
//! {
//!     "appid"     "620"
//!     "name"      "Portal 2"
//! }
//! ```

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    Section(Vec<(String, Value)>),
}

impl Value {
    /// Steam isn't consistent about capital letters, so keys match either way.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries()
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Text(text) => Some(text),
            Value::Section(_) => None,
        }
    }

    /// Follows nested sections, for example `["AppState", "name"]`.
    pub fn at(&self, keys: &[&str]) -> Option<&Value> {
        keys.iter().try_fold(self, |value, key| value.get(key))
    }

    pub fn entries(&self) -> &[(String, Value)] {
        match self {
            Value::Section(entries) => entries,
            Value::Text(_) => &[],
        }
    }
}

pub fn parse(text: &str) -> Result<Value, String> {
    let mut tokens = Tokens {
        chars: text.trim_start_matches('\u{feff}').chars().peekable(),
        line: 1,
    };
    Ok(Value::Section(section(&mut tokens, false)?))
}

#[derive(Debug)]
enum Token {
    Text(String),
    Open,
    Close,
}

fn section(tokens: &mut Tokens<'_>, nested: bool) -> Result<Vec<(String, Value)>, String> {
    let mut entries = Vec::new();
    loop {
        match tokens.next()? {
            None if nested => return Err("the file ends in the middle of a section".into()),
            None => return Ok(entries),
            Some(Token::Close) if nested => return Ok(entries),
            Some(Token::Close) => return Err(tokens.at("a } that closes nothing")),
            Some(Token::Open) => return Err(tokens.at("a section without a name")),
            Some(Token::Text(key)) => {
                let value = match tokens.next()? {
                    Some(Token::Text(text)) => Value::Text(text),
                    Some(Token::Open) => Value::Section(section(tokens, true)?),
                    _ => return Err(tokens.at(&format!("\"{key}\" has no value"))),
                };
                entries.push((key, value));
            }
        }
    }
}

struct Tokens<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    line: usize,
}

impl Tokens<'_> {
    fn at(&self, problem: &str) -> String {
        format!("{problem} (line {})", self.line)
    }

    fn next(&mut self) -> Result<Option<Token>, String> {
        loop {
            let Some(c) = self.chars.next() else {
                return Ok(None);
            };
            match c {
                '\n' => self.line += 1,
                c if c.is_whitespace() => {}
                '/' if self.chars.peek() == Some(&'/') => {
                    while self.chars.next_if(|&c| c != '\n').is_some() {}
                }
                '{' => return Ok(Some(Token::Open)),
                '}' => return Ok(Some(Token::Close)),
                '"' => return self.quoted().map(|text| Some(Token::Text(text))),
                // Platform conditions like [$WIN32] after a value: ignored.
                '[' => while self.chars.next_if(|&c| c != ']').is_some() {},
                ']' => {}
                c => {
                    let mut text = String::from(c);
                    while let Some(c) = self
                        .chars
                        .next_if(|&c| !c.is_whitespace() && !matches!(c, '{' | '}' | '"'))
                    {
                        text.push(c);
                    }
                    return Ok(Some(Token::Text(text)));
                }
            }
        }
    }

    fn quoted(&mut self) -> Result<String, String> {
        let mut text = String::new();
        loop {
            match self.chars.next() {
                None => return Err(self.at("text in quotes that never ends")),
                Some('"') => return Ok(text),
                Some('\\') => match self.chars.next() {
                    Some('n') => text.push('\n'),
                    Some('t') => text.push('\t'),
                    Some(c @ ('\\' | '"')) => text.push(c),
                    Some(c) => {
                        text.push('\\');
                        text.push(c);
                    }
                    None => return Err(self.at("text in quotes that never ends")),
                },
                Some(c) => {
                    if c == '\n' {
                        self.line += 1;
                    }
                    text.push(c);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_sections() {
        let value = parse(
            "\u{feff}\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"UserConfig\"\n\t{\n\t\t\"language\"\t\t\"english\"\n\t}\n}\n",
        )
        .unwrap();
        assert_eq!(
            value.at(&["appstate", "APPID"]),
            Some(&Value::Text("620".into()))
        );
        assert_eq!(
            value
                .at(&["AppState", "UserConfig"])
                .unwrap()
                .text("language"),
            Some("english")
        );
    }

    #[test]
    fn reads_escapes_comments_and_conditions() {
        let value = parse(
            "// a comment\n\"a\" \"C:\\\\Games\\\\\\\"Quoted\\\"\" [$WIN32]\nbare value\n\"b\" { }",
        )
        .unwrap();
        assert_eq!(value.text("a"), Some("C:\\Games\\\"Quoted\""));
        assert_eq!(value.text("bare"), Some("value"));
        assert_eq!(value.get("b"), Some(&Value::Section(vec![])));
    }

    #[test]
    fn reports_broken_files() {
        assert!(parse("\"AppState\" { \"appid\" \"620\"").is_err());
        assert!(parse("\"name\" \"never closed").is_err());
        assert!(parse("\"AppState\" { \"appid\" }").is_err());
        assert!(parse("}").is_err());
    }
}
