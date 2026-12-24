//! Minimal Valve KeyValues (VDF/ACF) parser.
//!
//! Only the subset needed for `libraryfolders.vdf` and `appmanifest_*.acf`:
//! nested objects and string values, quoted or bare tokens, `//` comments.

use crate::error::{Error, Result};

/// A VDF value: either a string leaf or a nested object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VdfValue {
    Str(String),
    Obj(VdfObject),
}

/// Ordered key/value map (VDF preserves order; lookups are case-insensitive).
pub type VdfObject = Vec<(String, VdfValue)>;

/// Case-insensitive object lookup.
#[must_use]
pub fn get<'a>(object: &'a VdfObject, key: &str) -> Option<&'a VdfValue> {
    object
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v)
}

/// Case-insensitive lookup of a string-valued member.
#[must_use]
pub fn get_str<'a>(object: &'a VdfObject, key: &str) -> Option<&'a str> {
    match get(object, key)? {
        VdfValue::Str(s) => Some(s),
        VdfValue::Obj(_) => None,
    }
}

/// Case-insensitive lookup of an object-valued member.
#[must_use]
pub fn get_obj<'a>(object: &'a VdfObject, key: &str) -> Option<&'a VdfObject> {
    match get(object, key)? {
        VdfValue::Obj(o) => Some(o),
        VdfValue::Str(_) => None,
    }
}

/// Parse a VDF document with a single root key/value pair.
pub fn parse(input: &str) -> Result<VdfValue> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    parser.skip_trivia()?;
    let root_key = parser.next_string()?;
    let value = parser.parse_value()?;
    parser.skip_trivia()?;
    if parser.pos != parser.bytes.len() {
        return Err(Error::Vdf(format!(
            "trailing content at byte {}",
            parser.pos
        )));
    }
    Ok(VdfValue::Obj(vec![(root_key, value)]))
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_trivia(&mut self) -> Result<()> {
        loop {
            while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                self.pos += 1;
            }
            if self.bytes[self.pos..].starts_with(b"//") {
                while let Some(b) = self.peek() {
                    self.pos += 1;
                    if b == b'\n' {
                        break;
                    }
                }
                continue;
            }
            return Ok(());
        }
    }

    fn next_string(&mut self) -> Result<String> {
        self.skip_trivia()?;
        match self.peek() {
            Some(b'"') => self.quoted_string(),
            Some(b'{') | Some(b'}') => Err(Error::Vdf(format!(
                "unexpected '{}' at byte {}",
                self.peek().unwrap_or_default() as char,
                self.pos
            ))),
            Some(_) => self.bare_token(),
            None => Err(Error::Vdf("unexpected end of input".into())),
        }
    }

    fn parse_value(&mut self) -> Result<VdfValue> {
        self.skip_trivia()?;
        if self.peek() == Some(b'{') {
            self.pos += 1;
            let mut object: VdfObject = Vec::new();
            loop {
                self.skip_trivia()?;
                match self.peek() {
                    None => return Err(Error::Vdf("unterminated object".into())),
                    Some(b'}') => {
                        self.pos += 1;
                        return Ok(VdfValue::Obj(object));
                    }
                    _ => {
                        let key = self.next_string()?;
                        let value = self.parse_value()?;
                        object.push((key, value));
                    }
                }
            }
        } else {
            Ok(VdfValue::Str(self.next_string()?))
        }
    }

    fn quoted_string(&mut self) -> Result<String> {
        debug_assert_eq!(self.peek(), Some(b'"'));
        self.pos += 1;
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err(Error::Vdf("unterminated quoted string".into())),
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    match self.peek() {
                        Some(b'"') => out.push('"'),
                        Some(b'\\') => out.push('\\'),
                        Some(b'n') => out.push('\n'),
                        Some(b't') => out.push('\t'),
                        Some(other) => out.push(other as char),
                        None => return Err(Error::Vdf("unterminated escape".into())),
                    }
                    self.pos += 1;
                }
                Some(_) => {
                    let rest = std::str::from_utf8(&self.bytes[self.pos..])
                        .map_err(|_| Error::Vdf("invalid utf-8 in string".into()))?;
                    let ch = rest
                        .chars()
                        .next()
                        .ok_or_else(|| Error::Vdf("unterminated quoted string".into()))?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn bare_token(&mut self) -> Result<String> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'{' | b'}') {
                break;
            }
            self.pos += 1;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| Error::Vdf("invalid utf-8 in token".into()))?;
        Ok(text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"/home/user/.local/share/Steam"
		"label"		""
		"apps"
		{
			"1066890"		"153020435527"
			"228980"		"691308658"
		}
	}
	// a comment
	"1"
	{
		"path"		"/mnt/games/SteamLibrary"
		"apps"
		{
			"228980"		"691308658"
		}
	}
}
"#;

    #[test]
    fn parses_libraryfolders_shape() {
        let root = parse(SAMPLE).unwrap();
        let VdfValue::Obj(root_obj) = root else {
            panic!("root should be object");
        };
        let folders = get_obj(&root_obj, "libraryfolders").unwrap();
        assert_eq!(folders.len(), 2);
        let first = get_obj(folders, "0").unwrap();
        assert_eq!(
            get_str(first, "path").unwrap(),
            "/home/user/.local/share/Steam"
        );
        let apps = get_obj(first, "apps").unwrap();
        assert_eq!(get_str(apps, "1066890").unwrap(), "153020435527");
    }

    #[test]
    fn parses_old_flat_libraryfolders_format() {
        let old = r#""libraryfolders" { "TimeNextStatsReport" "123" "ContentStatsID" "-1" "1" "/mnt/second" }"#;
        let VdfValue::Obj(root) = parse(old).unwrap() else {
            panic!();
        };
        let folders = get_obj(&root, "libraryfolders").unwrap();
        assert_eq!(get_str(folders, "1").unwrap(), "/mnt/second");
    }

    #[test]
    fn unescapes_windows_paths_and_quotes() {
        let vdf =
            r#""AppState" { "installdir" "Automobilista 2" "path" "C:\\Program Files\\Game" }"#;
        let VdfValue::Obj(root) = parse(vdf).unwrap() else {
            panic!();
        };
        let app = get_obj(&root, "AppState").unwrap();
        assert_eq!(get_str(app, "path").unwrap(), r"C:\Program Files\Game");
        assert_eq!(get_str(app, "installdir").unwrap(), "Automobilista 2");
    }

    #[test]
    fn rejects_malformed_documents() {
        for bad in [
            "",
            "\"key\"",
            "\"key\" {",
            "\"key\" \"unterminated",
            "\"key\" { \"k\" \"v\" }}",
            "\"key\" {} trailing",
        ] {
            assert!(parse(bad).is_err(), "should reject {bad:?}");
        }
    }
}
