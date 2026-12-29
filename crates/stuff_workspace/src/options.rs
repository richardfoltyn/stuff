use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};
use stuff_linter::{RuleSelector, settings::types::OutputFormat};
use stuff_stata_formatter::options::{IndentStyle, IndentWidth, LineWidth};

pub type PerFileIgnores = BTreeMap<String, Vec<RuleSelector>>;

#[derive(Serialize)]
pub struct OptionField {
    pub doc: &'static str,
    pub default: &'static str,
    pub value_type: &'static str,
    pub example: String,
    pub scope: Option<&'static str>,
    pub deprecated: Option<&'static str>,
}

// Keep each help entry next to its deserialization type. Groups appear as
// dotted keys in the JSON index and as sections in the text index.
macro_rules! options {
    ($name:ident { $(
        $key:ident: $ty:ty => ($doc:literal, $default:literal, $kind:literal, $example:literal)
    ),* $(,)? } $(, $group:ident: $section:ident)*) => {
        #[derive(Debug, Default, Deserialize)]
        #[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
        pub struct $name {
            $(pub $key: $ty,)*
            $(pub $group: $section,)*
        }

        impl $name {
            #[must_use]
            pub fn metadata() -> BTreeMap<String, OptionField> {
                let mut fields = BTreeMap::new();
                $(
                    let key = stringify!($key).replace('_', "-");
                    let example = format!("{key} = {}", $example);
                    fields.insert(key, OptionField {
                        doc: $doc, default: $default, value_type: $kind, example,
                        scope: None, deprecated: None
                    });
                )*
                $(for (key, field) in $section::metadata() {
                    fields.insert(format!("{}.{key}", stringify!($group)), field);
                })*
                fields
            }
        }
    };
}

options!(Options {
    extend: Option<PathBuf> => ("Inherit settings from another TOML file, relative to this file.", "null", "str", "'../stuff.toml'"),
    cache_dir: Option<PathBuf> => ("Directory for file results, relative to the project root.", "'.stuff_cache'", "str", "'.cache/stuff'"),
    exclude: Option<Vec<String>> => ("Replace the paths skipped during discovery. Explicit files bypass exclusions unless force-exclude is enabled.", "['.git', '.hg', '.svn', '.venv', '.stuff_cache', 'node_modules', 'target', 'venv', 'build', 'dist']", "list[str]", "['vendor']"),
    extend_exclude: Vec<String> => ("Skip additional paths during discovery.", "[]", "list[str]", "['generated']"),
    force_exclude: Option<bool> => ("Apply exclusions to explicit paths and stdin filenames.", "false", "bool", "true"),
    respect_gitignore: Option<bool> => ("Honor .gitignore and other standard ignore files.", "true", "bool", "false"),
    fix: Option<bool> => ("Apply lint fixes before reporting remaining findings.", "false", "bool", "true"),
    fix_only: Option<bool> => ("Apply fixes without reporting remaining findings.", "false", "bool", "true"),
    unsafe_fixes: Option<bool> => ("Allow fixes that could change observable command text. Set false to hide hints.", "null", "bool", "true"),
    show_fixes: Option<bool> => ("List applied fixes by file and rule.", "false", "bool", "true"),
    output_format: Option<OutputFormat> => ("Choose the diagnostic format for check and format --check.", "'full'", "full | concise | json | json-lines", "'concise'"),
    line_length: Option<LineWidth> => ("Preferred line width in columns. A safe break may be unavailable.", "88", "int", "100"),
    indent_width: Option<IndentWidth> => ("Spaces per indentation level and visual width of a tab.", "4", "int", "2"),
}, lint: LintOptions, format: FormatOptions);

options!(LintOptions {
    exclude: Option<Vec<String>> => ("Skip additional paths when linting.", "[]", "list[str]", "['vendor']"),
    select: Option<Vec<RuleSelector>> => ("Replace the enabled rules. Use ALL, a family prefix or a code. More specific selectors win.", "['ALL']", "list[RuleSelector]", "['ABR']"),
    ignore: Vec<RuleSelector> => ("Disable matching rules. Ignores win ties within the same layer.", "[]", "list[RuleSelector]", "['C001']"),
    extend_select: Vec<RuleSelector> => ("Enable additional rules.", "[]", "list[RuleSelector]", "['ABR003']"),
    fixable: Option<Vec<RuleSelector>> => ("Replace the set of rules eligible for fixes.", "['ALL']", "list[RuleSelector]", "['C001']"),
    unfixable: Vec<RuleSelector> => ("Report matching rules without offering fixes.", "[]", "list[RuleSelector]", "['ABR003']"),
    extend_fixable: Vec<RuleSelector> => ("Allow fixes for additional rules.", "[]", "list[RuleSelector]", "['ABR002']"),
    per_file_ignores: Option<PerFileIgnores> => ("Disable rules on matching paths. Prefix a glob with ! to invert it.", "{}", "dict[str, list[RuleSelector]]", "{ '*.ado' = ['C001'] }"),
    extend_per_file_ignores: PerFileIgnores => ("Add path-specific ignores to the inherited mapping.", "{}", "dict[str, list[RuleSelector]]", "{ 'old/*.do' = ['ABR'] }"),
});

options!(FormatOptions {
    skip_magic_trailing_semicolon: Option<bool> => ("Reflow statements even when the terminating semicolon is on its own line.", "false", "bool", "true"),
    exclude: Option<Vec<String>> => ("Skip additional paths when formatting.", "[]", "list[str]", "['generated']"),
    indent_style: Option<IndentStyle> => ("Indent with spaces or one tab per level.", "'space'", "space | tab", "'tab'"),
});
