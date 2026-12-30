use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};
use stuff_stata_ast::token::{TokenKind, Tokens};
use stuff_stata_trivia::CommentRanges;

#[derive(Debug)]
pub struct Indexer {
    comment_ranges: CommentRanges,
    continuation_ranges: Vec<TextRange>,
    // Physical line and suffix ranges of genuine // noqa comments.
    noqa: Vec<(TextRange, TextRange)>,
    statement_ranges: Vec<TextRange>,
    protected_ranges: Vec<TextRange>,
}

impl Indexer {
    #[must_use]
    pub fn from_tokens(tokens: &Tokens, source: &str) -> Self {
        let mut comments = Vec::new();
        let mut continuation_ranges = Vec::new();
        let mut noqa = Vec::new();
        let mut statement_ranges = Vec::new();
        let mut protected_ranges = Vec::new();
        let mut statement = None;
        let mut after_lbrace = false;
        for token in tokens {
            let kind = token.kind();
            if kind.is_comment() {
                comments.push(token.range());
            }
            if kind == TokenKind::Continuation {
                continuation_ranges.push(token.range());
            } else if kind == TokenKind::Comment
                && let Some(suffix) = stuff_stata_trivia::noqa_suffix(&source[token.range()][2..])
            {
                // A line comment consumes the rest of the physical line.
                // Thus these reverse scans are disjoint even in semicolon mode.
                let start = source[..token.start().to_usize()]
                    .rfind(['\n', '\r'])
                    .map_or(0, |i| i + 1);
                let line = TextRange::new(source[..start].text_len(), token.end());
                let suffix = TextRange::new(token.end() - suffix.text_len(), token.end());
                noqa.push((line, suffix));
            }
            let boundary = if kind == TokenKind::Protected {
                protected_ranges.push(token.range());
                // Under #delimit ; the parser hands off a braced Mata body
                // immediately after '{'. Inline Mata and Python stay in the statement.
                statement.is_none() || after_lbrace
            } else {
                kind.is_boundary()
            };
            if boundary {
                if let Some(range) = statement.take() {
                    statement_ranges.push(range);
                }
            } else if !kind.is_trivia() {
                after_lbrace = kind == TokenKind::Lbrace;
                let range = statement.get_or_insert(token.range());
                *range = range.cover(token.range());
            }
        }
        if let Some(range) = statement {
            statement_ranges.push(range);
        }
        Self {
            comment_ranges: CommentRanges::new(comments),
            continuation_ranges,
            noqa,
            statement_ranges,
            protected_ranges,
        }
    }
    #[must_use]
    pub fn comment_ranges(&self) -> &CommentRanges {
        &self.comment_ranges
    }
    #[must_use]
    pub fn continuation_ranges(&self) -> &[TextRange] {
        &self.continuation_ranges
    }
    #[must_use]
    pub fn noqa_at(&self, offset: TextSize) -> Option<TextRange> {
        let i = self.noqa.partition_point(|(line, _)| line.end() <= offset);
        let &(line, suffix) = self.noqa.get(i)?;
        line.contains(offset).then_some(suffix)
    }
    /// Returns true if the range shares at least one byte with a physical noqa line.
    #[must_use]
    pub fn intersects_noqa(&self, range: TextRange) -> bool {
        if range.is_empty() {
            return false;
        }
        let i = self
            .noqa
            .partition_point(|(line, _)| line.end() <= range.start());
        self.noqa
            .get(i)
            .is_some_and(|(line, _)| line.start() < range.end())
    }
    #[must_use]
    pub fn statement_ranges(&self) -> &[TextRange] {
        &self.statement_ranges
    }
    #[must_use]
    pub fn protected_ranges(&self) -> &[TextRange] {
        &self.protected_ranges
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stuff_stata_ast::token::Token;
    use stuff_stata_parser::parse_module;

    fn assert_ranges(source: &str, statements: &[&str], protected: &[&str]) {
        let parsed = parse_module(source).unwrap();
        let index = Indexer::from_tokens(parsed.tokens(), source);
        let text = |ranges: &[TextRange]| ranges.iter().map(|&r| &source[r]).collect::<Vec<_>>();
        assert_eq!(text(index.statement_ranges()), statements, "{source}");
        assert_eq!(text(index.protected_ranges()), protected, "{source}");
    }

    #[test]
    fn braced_mata_has_separate_header_and_closing_statements() {
        assert_ranges("mata {\nx = 1\n}\n", &["mata {", "}"], &["x = 1\n"]);
        assert_ranges("mata {\n}\n", &["mata {", "}"], &[]);
        assert_ranges(
            "#delimit ;\nmata {;};\n",
            &["#delimit ;", "mata {", "}"],
            &[";"],
        );
        for end in ["};", "}"] {
            assert_ranges(
                &format!("#delimit ;\nqui mata {{\n    x = 1;\n{end}\ncount;"),
                &["#delimit ;", "qui mata {", "}", "count"],
                &["\n    x = 1;\n"],
            );
        }
    }

    #[test]
    fn inline_protected_code_stays_in_its_statement() {
        assert_ranges(
            "mata: x\nmata: ///\n    y\npython: z\n",
            &["mata: x", "mata: ///\n    y", "python: z"],
            &[" x", "    y", " z"],
        );
    }

    #[test]
    fn protected_blocks_are_excluded_from_statements() {
        assert_ranges(
            "mata:\nx = 1\nend\ninput x\n2\nend\n_byobs {\nupdate y = x\n} if x\n",
            &["mata:", "end", "input x", "end", "_byobs {", "} if x"],
            &["x = 1\n", "2\n", "update y = x\n"],
        );
        assert_ranges(
            "program define p\nend\nexit\nnotes\n",
            &["program define p", "end", "exit"],
            &["notes\n"],
        );
    }

    #[test]
    fn intersects_noqa_requires_shared_bytes() {
        let source = "\n// noqa\n";
        let line = TextRange::new(1.into(), 8.into());
        let tokens = Tokens::new(vec![Token::new(TokenKind::Comment, line)]);
        let index = Indexer::from_tokens(&tokens, source);

        for offset in [1, 4, 8] {
            assert!(!index.intersects_noqa(TextRange::empty(offset.into())));
        }
        assert!(!index.intersects_noqa(TextRange::up_to(line.start())));
        assert!(!index.intersects_noqa(TextRange::new(line.end(), source.text_len())));
        assert!(index.intersects_noqa(line));
    }
}
