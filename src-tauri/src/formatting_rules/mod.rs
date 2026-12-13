mod default_rules;
mod digit_rules;
mod formatter;
mod helpers;
pub mod highlighter;
pub(crate) mod paragraph_capitals;
mod rule_regex;
mod store;
pub mod types;

pub(crate) use formatter::apply_custom_rule;
#[cfg(test)]
pub use formatter::apply_formatting;
pub use formatter::apply_formatting_traced;
pub(crate) use rule_regex::RuleRegex;
pub use store::{clear, load, save, update_default_rules};
pub use types::{BuiltInOptions, FormattingSettings, MatchMode};
