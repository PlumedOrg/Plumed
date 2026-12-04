//! A tiny TOML writer for the bug report (flat tables of strings, booleans
//! and integers), so no TOML dependency is needed.

#[derive(Default)]
pub struct Toml {
    out: String,
}

impl Toml {
    pub fn comment(&mut self, text: &str) {
        for line in text.lines() {
            self.out.push_str("# ");
            self.out.push_str(line);
            self.out.push('\n');
        }
    }

    pub fn table(&mut self, name: &str) {
        if !self.out.is_empty() {
            self.out.push('\n');
        }
        self.out.push('[');
        self.out.push_str(&key(name));
        self.out.push_str("]\n");
    }

    pub fn string(&mut self, name: &str, value: &str) {
        self.raw(name, &quote(value));
    }

    pub fn bool(&mut self, name: &str, value: bool) {
        self.raw(name, if value { "true" } else { "false" });
    }

    pub fn int(&mut self, name: &str, value: u64) {
        self.raw(name, &value.to_string());
    }

    fn raw(&mut self, name: &str, value: &str) {
        self.out.push_str(&key(name));
        self.out.push_str(" = ");
        self.out.push_str(value);
        self.out.push('\n');
    }

    pub fn finish(self) -> String {
        self.out
    }
}

/// A bare key when TOML allows it, else a quoted one (`"github.com"`).
fn key(name: &str) -> String {
    let bare = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    match bare {
        true => name.to_owned(),
        false => quote(name),
    }
}

/// A TOML basic string.
fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_tables_and_values() {
        let mut toml = Toml::default();
        toml.comment("Plumed");
        toml.table("app");
        toml.string("version", "1.9.0");
        toml.bool("grammar", true);
        toml.int("speed", 80);
        toml.table("connections");
        toml.string("github.com", "ok (120 ms)");
        assert_eq!(
            toml.finish(),
            "# Plumed\n\n[app]\nversion = \"1.9.0\"\ngrammar = true\nspeed = 80\n\n\
             [connections]\n\"github.com\" = \"ok (120 ms)\"\n"
        );
    }

    #[test]
    fn escapes_strings() {
        assert_eq!(quote("a\"b\\c\nd\u{7}"), "\"a\\\"b\\\\c\\nd\\u0007\"");
        assert_eq!(key("os_version"), "os_version");
        assert_eq!(key("models.plumed.fr"), "\"models.plumed.fr\"");
        assert_eq!(key(""), "\"\"");
    }
}
