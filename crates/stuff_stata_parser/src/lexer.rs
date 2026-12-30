use self::cursor::Cursor;
use crate::{Mode, ParseError, ParseErrorType};
use ruff_text_size::{Ranged, TextRange, TextSize};
use stuff_stata_ast::{
    Delimiter, ProtectedKind,
    token::{Token, TokenKind},
};
mod cursor;

#[derive(Debug)]
pub(crate) struct Lexer<'src> {
    cursor: Cursor<'src>,
    current: Token,
    delimiter: Delimiter,
    statement_start: bool,
    continuation: bool,
    directive: bool,
    /// Unmatched backticks before the next delimiter, in reverse source order.
    unmatched: Vec<TextSize>,
    errors: Vec<ParseError>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MacroContext {
    Local,
    BracedGlobal,
    Quoted { compound_depth: usize },
}

enum StarCommentEnd {
    Boundary,
    LineComment(TextSize),
    OpenQuote,
    AbsorbsEof,
}

/// Return the active `//` comment at the end of a newline-delimited star
/// comment, or an empty slice if one can be appended. A quote or continuation
/// that extends to the end of the token would absorb an appended marker.
#[must_use]
pub fn star_comment_tail(text: &str) -> Option<&str> {
    let mut lexer = Lexer::new(text, Mode::Module, TextSize::default());
    match lexer.star_comment() {
        StarCommentEnd::LineComment(start) => Some(&text[start.to_usize()..]),
        StarCommentEnd::Boundary => Some(""),
        StarCommentEnd::OpenQuote | StarCommentEnd::AbsorbsEof => None,
    }
}

fn is_name(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

// Each lead, lag or difference can have an order, as in L2D3S12.
fn is_time_series_operator(text: &str) -> bool {
    let operator = |b: u8| matches!(b.to_ascii_uppercase(), b'L' | b'F' | b'D' | b'S');
    let mut bytes = text.bytes();
    bytes.next().is_some_and(operator) && bytes.all(|b| operator(b) || b.is_ascii_digit())
}
fn is_newline(ch: char) -> bool {
    matches!(ch, '\r' | '\n')
}
fn is_space(ch: char) -> bool {
    ch.is_whitespace() && !is_newline(ch)
}

impl<'src> Lexer<'src> {
    pub(crate) fn new(source: &'src str, _mode: Mode, start_offset: TextSize) -> Self {
        let mut cursor = Cursor::new(source);
        cursor.advance(start_offset.to_usize());
        Self {
            cursor,
            current: Token::new(TokenKind::EndOfFile, TextRange::empty(start_offset)),
            delimiter: Delimiter::Cr,
            statement_start: true,
            continuation: false,
            directive: false,
            unmatched: Vec::new(),
            errors: Vec::new(),
        }
    }
    pub(crate) fn current(&self) -> Token {
        self.current
    }
    pub(crate) fn inline_protected(&mut self, kind: ProtectedKind) -> Option<Token> {
        let start = self.cursor.offset();
        let mut cursor = self.cursor.clone();
        cursor.eat_while(is_space);
        // A comment alone after the colon still opens a block. Look ahead
        // without consuming the header's trivia unless there is inline code.
        while cursor.eat("/*") {
            if !cursor.block_comment_body() {
                return None;
            }
            cursor.eat_while(is_space);
        }
        if cursor.rest().is_empty()
            || cursor.rest().starts_with(['\r', '\n'])
            || cursor.rest().starts_with("//")
            || self.delimiter == Delimiter::Semicolon && cursor.rest().starts_with(';')
        {
            return None;
        }
        self.cursor = cursor;
        let mut quoted = None;
        let mut python_comment = false;
        while let Some(c) = self.cursor.first() {
            // Stata handles spaced // and /// before handing the line to
            // either language, even in a Python # comment.
            if quoted.is_none() && is_space(c) {
                let mut next = self.cursor.clone();
                next.eat_while(is_space);
                if next.rest().starts_with("//") {
                    break;
                }
                self.cursor = next;
                continue;
            }
            if is_newline(c) {
                if self.delimiter == Delimiter::Cr {
                    break;
                }
                self.cursor.newline();
                python_comment = false;
                continue;
            }
            if python_comment {
                self.cursor.bump();
            } else if let Some(q) = quoted {
                self.cursor.bump();
                if c == q {
                    quoted = None;
                } else if c == '\\' && kind == ProtectedKind::Python {
                    self.cursor.bump();
                }
            } else if kind == ProtectedKind::Mata && self.cursor.eat("`\"") {
                self.mata_compound_string();
            } else if c == '"' || kind == ProtectedKind::Python && c == '\'' {
                quoted = Some(c);
                self.cursor.bump();
            } else if kind == ProtectedKind::Mata && self.cursor.rest().starts_with("/*") {
                let comment = self.cursor.offset();
                self.cursor.advance(2);
                self.block_comment(comment);
            } else if kind == ProtectedKind::Mata && self.cursor.rest().starts_with("//") {
                self.cursor.eat_while(|ch| !is_newline(ch));
            } else if c == ';' && self.delimiter == Delimiter::Semicolon {
                break;
            } else {
                python_comment = kind == ProtectedKind::Python && c == '#';
                self.cursor.bump();
            }
        }
        Some(Token::new(
            TokenKind::Protected,
            TextRange::new(start, self.cursor.offset()),
        ))
    }
    pub(crate) fn delimiter(&self) -> Delimiter {
        self.delimiter
    }
    pub(crate) fn finish(self) -> Vec<ParseError> {
        self.errors
    }

    fn unterminated_string(&self, range: TextRange) -> bool {
        self.errors.last().is_some_and(|error| {
            error.error == ParseErrorType::UnterminatedString && error.location == range
        })
    }

    /// Only the command grammar can distinguish literal text extending to the
    /// end of a command from a broken string expression.
    pub(crate) fn accept_line_literal(&mut self, range: TextRange) {
        if self.delimiter == Delimiter::Cr && self.unterminated_string(range) {
            self.errors.pop();
        }
    }

    pub(crate) fn next_token(
        &mut self,
        parse_characters: bool,
        percent_macros: bool,
        mata_end: bool,
    ) -> TokenKind {
        let start = self.cursor.offset();
        if self.statement_start && self.cursor.rest().starts_with('*') {
            let end = self.star_comment();
            self.current = Token::star_comment(
                TextRange::new(start, self.cursor.offset()),
                self.delimiter,
                matches!(end, StarCommentEnd::AbsorbsEof),
            );
            return TokenKind::StarComment;
        }
        let kind = if parse_characters && self.literal_backtick() {
            self.cursor.bump();
            TokenKind::Other
        } else if percent_macros && self.percent_macro() {
            TokenKind::LocalMacro
        } else {
            self.lex_token(start, mata_end)
        };
        let range = TextRange::new(start, self.cursor.offset());
        self.current = if kind == TokenKind::String && self.unterminated_string(range) {
            Token::unclosed_string(range)
        } else {
            Token::new(kind, range)
        };
        if kind.is_boundary() {
            self.statement_start = true;
        } else if !kind.is_trivia() {
            self.statement_start = false;
        }
        kind
    }

    // A gettoken separator can include a bare backtick. Keep macro openers
    // (including misspelled, unclosed names) and compound strings intact.
    fn literal_backtick(&self) -> bool {
        let Some(rest) = self.cursor.rest().strip_prefix('`') else {
            return false;
        };
        !rest.starts_with(is_name)
            && !rest.starts_with(['"', '`', '$', '=', ':'])
            && rest
                .chars()
                .find(|c| matches!(c, ')' | '\'' | '`' | '\r' | '\n'))
                == Some(')')
    }

    // Before version 3.2, %_n references a local and %`_%_n uses
    // its value to select a numbered argument. Neither needs a closer.
    fn percent_macro(&mut self) -> bool {
        let mut cursor = self.cursor.clone();
        if !(cursor.eat("%`_%_") || cursor.eat("%_")) {
            return false;
        }
        if cursor.first().is_some_and(is_name) {
            cursor.eat_while(is_name);
        } else if !cursor.eat("*") {
            return false;
        }
        self.cursor = cursor;
        true
    }
    fn error(&mut self, error: ParseErrorType, start: TextSize) {
        self.errors.push(ParseError {
            error,
            location: TextRange::new(start, self.cursor.offset()),
        });
    }
    fn lex_token(&mut self, start: TextSize, mata_end: bool) -> TokenKind {
        use TokenKind as K;
        let Some(ch) = self.cursor.first() else {
            return K::EndOfFile;
        };
        if start == TextSize::default() && self.cursor.eat("\u{feff}") {
            return K::Bom;
        }
        if self.cursor.newline() {
            if std::mem::take(&mut self.directive) {
                return K::Newline;
            }
            let continued = std::mem::take(&mut self.continuation);
            return if continued || self.delimiter == Delimiter::Semicolon && !mata_end {
                K::NonLogicalNewline
            } else {
                K::Newline
            };
        }
        if is_space(ch) {
            self.cursor.eat_while(is_space);
            return K::Whitespace;
        }
        if self.cursor.eat("/*") {
            // Stata skips a standalone comment through EOF. An inline
            // opener can swallow the preceding command, even a program's end.
            if self.statement_start && self.delimiter == Delimiter::Cr {
                if !self.cursor.block_comment_body() {
                    return K::BlockCommentToEof;
                }
            } else {
                self.block_comment(start);
            }
            return K::BlockComment;
        }
        // A leading block comment leaves us at statement start for * and
        // #delimit, but does not supply whitespace for // or ///.
        if self.cursor.rest().starts_with("//")
            && self.current.kind() != K::BlockComment
            && (self.statement_start
                || matches!(self.current.kind(), K::Whitespace | K::NonLogicalNewline))
        {
            self.continuation = self.cursor.eat("///");
            self.cursor.eat_while(|c| !is_newline(c));
            return if self.continuation {
                K::Continuation
            } else {
                K::Comment
            };
        }
        if self.statement_start && ch == '#' && self.directive() {
            self.directive = true;
            return K::Directive;
        }
        if self.cursor.eat("`\"") {
            self.string(start, true);
            return K::String;
        }
        self.cursor.bump();
        match ch {
            ';' if !self.directive && self.delimiter == Delimiter::Semicolon => K::Semicolon,
            '"' => {
                self.string(start, false);
                K::String
            }
            '`' => {
                if !self.scan_macro(MacroContext::Local) {
                    self.error(ParseErrorType::UnterminatedMacro, start);
                }
                K::LocalMacro
            }
            '$' if self.cursor.eat("{") => {
                if !self.scan_macro(MacroContext::BracedGlobal) {
                    self.error(ParseErrorType::UnterminatedMacro, start);
                }
                K::GlobalMacro
            }
            '$' if self.cursor.first().is_some_and(is_name) => {
                self.cursor.eat_while(is_name);
                K::GlobalMacro
            }
            '\\' => {
                self.macro_escape();
                K::Other
            }
            '(' => K::Lpar,
            ')' => K::Rpar,
            '[' => K::Lsqb,
            ']' => K::Rsqb,
            '{' => K::Lbrace,
            '}' => K::Rbrace,
            ',' => K::Comma,
            ':' => K::Colon,
            '=' if !self.cursor.eat("=") => K::Equal,
            '=' | '+' | '-' | '*' | '/' | '^' | '&' | '|' => K::Operator,
            '!' | '~' | '<' | '>' => {
                self.cursor.eat("=");
                K::Operator
            }
            // In L.x1e+2 the dot starts neither a missing value (.x)
            // nor a number. Keep the variable intact before lexing +2.
            '.' if self.current.kind() == K::Name
                && self
                    .cursor
                    .first()
                    .is_some_and(|c| c.is_alphabetic() || c == '_')
                && is_time_series_operator(self.cursor.text(self.current.range())) =>
            {
                K::Other
            }
            '0'..='9' | '.' => {
                self.number(ch);
                K::Number
            }
            c if is_name(c) => {
                self.cursor.eat_while(is_name);
                K::Name
            }
            _ => K::Other,
        }
    }

    fn block_comment(&mut self, start: TextSize) {
        if !self.cursor.block_comment_body() {
            self.error(ParseErrorType::UnterminatedComment, start);
        }
    }
    fn number(&mut self, first: char) {
        if first == '.' && self.cursor.first().is_some_and(|c| c.is_ascii_lowercase()) {
            self.cursor.bump();
            return;
        }
        if matches!(first, '0' | '1') && self.hex_float(first) {
            return;
        }
        self.cursor.eat_while(|c| c.is_ascii_digit());
        if first != '.' && self.cursor.eat(".") {
            self.cursor.eat_while(|c| c.is_ascii_digit());
        }
        let mut exponent = self.cursor.clone();
        if exponent.eat("e") || exponent.eat("E") {
            if !exponent.eat("-") {
                exponent.eat("+");
            }
            if exponent.first().is_some_and(|c| c.is_ascii_digit()) {
                exponent.eat_while(|c| c.is_ascii_digit());
                self.cursor = exponent;
            }
        }
    }

    // A %21x literal can look like a factor variable. Commit only after
    // matching the entire signed exponent, so 1.ax+2 and 1.x+2 stay distinct.
    fn hex_float(&mut self, first: char) -> bool {
        let mut cursor = self.cursor.clone();
        if !cursor.eat(".") {
            return false;
        }
        let fraction = cursor.hex_digits();
        if !(1..=13).contains(&fraction.len()) || !(cursor.eat("x") || cursor.eat("X")) {
            return false;
        }
        let negative = cursor.eat("-");
        if !negative && !cursor.eat("+") {
            return false;
        }
        let digits = cursor.hex_digits();
        if digits.len() > 3 || cursor.first().is_some_and(is_name) {
            return false;
        }
        let Ok(exponent @ 0..=0x3ff) = u16::from_str_radix(digits, 16) else {
            return false;
        };
        // Only zero has a leading 0, as in 0.0000000000000X-3ff.
        if first == '0' && !(negative && exponent == 0x3ff && fraction.bytes().all(|b| b == b'0')) {
            return false;
        }
        self.cursor = cursor;
        true
    }

    fn directive(&mut self) -> bool {
        let mut cursor = self.cursor.clone();
        cursor.bump();
        Self::directive_trivia(&mut cursor);
        let keyword = cursor.rest();
        cursor.eat_while(is_name);
        let keyword = &keyword[..keyword.len() - cursor.rest().len()];
        if keyword.is_empty() || !"delimit".starts_with(keyword) {
            return false;
        }

        // Include only internal trivia in the directive. Trailing comments
        // must remain visible to the formatter and suppression rules.
        self.cursor = cursor.clone();
        let mut spaced = Self::directive_trivia(&mut cursor);
        let delimiter = if cursor.eat("cr") && !cursor.first().is_some_and(is_name) {
            self.cursor = cursor.clone();
            spaced = Self::directive_trivia(&mut cursor);
            Delimiter::Cr
        } else {
            Delimiter::Semicolon
        };
        if cursor.eat(";") {
            self.cursor = cursor.clone();
            spaced = Self::directive_trivia(&mut cursor);
        }

        // Commit the change only after checking the whole directive. The
        // parser diagnoses unexpected tokens under the original delimiter.
        if cursor.first().is_none_or(is_newline) || spaced && cursor.rest().starts_with("//") {
            self.delimiter = delimiter;
        }
        true
    }

    /// Return whether the next character immediately follows whitespace.
    fn directive_trivia(cursor: &mut Cursor<'_>) -> bool {
        loop {
            let spaced = cursor.first().is_some_and(is_space);
            cursor.eat_while(is_space);
            let mut comment = cursor.clone();
            if !comment.eat("/*") || !comment.block_comment_body() {
                // Leave an unclosed comment for the regular lexer to diagnose.
                return spaced;
            }
            *cursor = comment;
        }
    }

    fn star_comment(&mut self) -> StarCommentEnd {
        // A star consumes a logical line. Keep continued text in the same
        // trivia token so downstream rules cannot edit it as executable code.
        let newline_ends = self.delimiter == Delimiter::Cr;
        let mut slash_allowed = false;
        let mut quoted = false;
        let mut compound_depth = 0;
        while let Some(c) = self.cursor.first() {
            if newline_ends && is_newline(c) {
                break;
            }
            let start = self.cursor.offset();
            if !quoted && self.cursor.eat("`\"") {
                compound_depth += 1;
            } else if compound_depth > 0 && self.cursor.eat("\"'") {
                compound_depth -= 1;
            } else if compound_depth == 0 && c == '"' {
                quoted = !quoted;
                self.cursor.bump();
            } else if quoted || compound_depth > 0 {
                self.cursor.bump();
            } else if !newline_ends && c == ';' {
                break;
            } else if self.cursor.eat("/*") {
                self.block_comment(start);
            } else if slash_allowed && self.cursor.eat("//") {
                let continued = self.cursor.eat("/");
                self.cursor.eat_while(|ch| !is_newline(ch));
                if newline_ends && !continued {
                    return StarCommentEnd::LineComment(start);
                }
                self.cursor.newline();
                if self.cursor.rest().is_empty() {
                    return StarCommentEnd::AbsorbsEof;
                }
                slash_allowed = true;
                continue;
            } else {
                self.cursor.bump();
            }
            slash_allowed = c.is_whitespace();
        }
        if !newline_ends && self.cursor.rest().is_empty() {
            StarCommentEnd::AbsorbsEof
        } else if quoted || compound_depth > 0 {
            StarCommentEnd::OpenQuote
        } else {
            StarCommentEnd::Boundary
        }
    }

    // Outside a macro, exactly one backslash escapes a macro opener.
    // Compound quote markers retain their meaning after any number of slashes.
    fn macro_escape(&mut self) {
        if self.cursor.first() == Some('\\') {
            self.cursor.eat_while(|c| c == '\\');
        } else if self.cursor.rest().starts_with(['`', '$'])
            && !self.cursor.rest().starts_with("`\"")
        {
            self.cursor.bump();
        }
    }

    fn scan_macro(&mut self, context: MacroContext) -> bool {
        let (open, close, mut compound_depth) = match context {
            MacroContext::Local => ('`', '\'', 0),
            MacroContext::BracedGlobal => ('{', '}', 0),
            MacroContext::Quoted { compound_depth } => ('`', '\'', compound_depth),
        };
        let probing = matches!(context, MacroContext::Quoted { .. });
        let mut depth = 1;
        let mut quoted = probing && compound_depth == 0;
        let mut slash_allowed = false;
        while let Some(mut c) = self.cursor.first() {
            if is_newline(c) {
                if self.delimiter == Delimiter::Cr {
                    break;
                }
                self.cursor.newline();
                slash_allowed = true;
                continue;
            }
            // Stata removes comments before expanding macros, except inside
            // strings. Keep the original bytes in the same uneditable token.
            let start = self.cursor.offset();
            if !quoted && compound_depth == 0 {
                if c == ';' && self.delimiter == Delimiter::Semicolon {
                    break;
                }
                if self.cursor.eat("/*") {
                    self.block_comment(start);
                    slash_allowed = false;
                    continue;
                }
                if slash_allowed && self.cursor.eat("//") {
                    if !self.cursor.eat("/") && self.delimiter == Delimiter::Cr {
                        return false;
                    }
                    self.cursor.eat_while(|ch| !is_newline(ch));
                    self.cursor.newline();
                    continue;
                }
            }

            // The backtick and apostrophe of compound quotes also count
            // towards the nesting of local macro references.
            if !quoted && self.cursor.eat("`\"") {
                compound_depth += 1;
            } else if compound_depth > 0 && self.cursor.eat("\"'") {
                compound_depth -= 1;
                c = '\'';
            } else {
                if compound_depth == 0 && c == '"' {
                    quoted = !quoted;
                }
                self.cursor.bump();
            }
            slash_allowed = c.is_whitespace();
            if c == open {
                depth += 1;
                if probing {
                    self.unmatched.push(start);
                }
            } else if c == close {
                depth -= 1;
                if depth == 0 {
                    return true;
                }
                if probing {
                    self.unmatched.pop();
                }
            }
        }
        false
    }

    fn quoted_macro(&mut self, compound_depth: usize) {
        let start = self.cursor.offset();
        self.cursor.bump();
        while self.unmatched.last().is_some_and(|&offset| offset < start) {
            self.unmatched.pop();
        }
        if self.unmatched.last() == Some(&start) {
            self.unmatched.pop();
            return;
        }
        let saved = self.cursor.clone();
        let errors = self.errors.len();
        let pending = self.unmatched.len();
        if self.scan_macro(MacroContext::Quoted { compound_depth }) {
            return;
        }
        // Reuse the openers left on the probe's stack in source order.
        // This avoids rescanning long runs of literal backticks and counts
        // neither backticks nor apostrophes inside skipped comments.
        self.unmatched[pending..].reverse();
        self.errors.truncate(errors);
        self.cursor = saved;
    }

    fn string(&mut self, start: TextSize, compound: bool) {
        let mut depth = usize::from(compound);
        while let Some(c) = self.cursor.first() {
            if is_newline(c) && self.delimiter == Delimiter::Cr {
                break;
            }
            if self.cursor.eat("`\"") {
                // In a plain string the backtick is literal and the quote
                // closes the string. Only compound quotes can nest.
                if depth == 0 {
                    return;
                }
                depth += 1;
            } else if depth > 0 && self.cursor.eat("\"'") {
                depth -= 1;
                if depth == 0 {
                    return;
                }
            } else if depth == 0 && self.cursor.eat("\"") {
                return;
            } else if c == '`' {
                // A quoted argument inside an extended macro can end in "'
                // without closing the surrounding compound string.
                self.quoted_macro(depth);
            } else if self.cursor.eat("\\") {
                self.macro_escape();
            } else {
                self.cursor.bump();
            }
        }
        self.error(ParseErrorType::UnterminatedString, start);
    }

    // A bare double quote inside compound Mata quotes is literal. In
    // particular, it cannot expose a following /// as a continuation.
    fn mata_compound_string(&mut self) {
        let mut depth = 1;
        while let Some(c) = self.cursor.first() {
            if self.delimiter == Delimiter::Cr && is_newline(c)
                || self.delimiter == Delimiter::Semicolon && c == ';'
            {
                break;
            }
            if self.cursor.eat("`\"") {
                depth += 1;
            } else if self.cursor.eat("\"'") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            } else {
                self.cursor.bump();
            }
        }
    }

    fn python_triple_quoted_string(&mut self, marker: &str) {
        while !self.cursor.rest().is_empty() && !self.cursor.eat(marker) {
            // Even in raw strings, an odd run of backslashes escapes the next quote.
            if self.cursor.bump() == Some('\\') {
                self.cursor.bump();
            }
        }
    }

    /// Embedded source is never lexed as Stata. Keep the closing marker for the parser.
    pub(crate) fn protected(&mut self, kind: ProtectedKind, braced: bool) -> (Token, bool) {
        let start = self.cursor.offset();
        if kind == ProtectedKind::Exit {
            self.cursor.advance(self.cursor.rest().len());
        }
        let mut found = false;
        let mut depth = usize::from(braced);
        let mut needs_semicolon = braced && self.delimiter == Delimiter::Semicolon;
        let python = kind == ProtectedKind::Python;
        // Python requires a standalone end at the start of a physical line.
        let mut continued = python && self.current.kind() == TokenKind::Semicolon;
        while !self.cursor.rest().is_empty() {
            if !std::mem::take(&mut continued) {
                if !python {
                    self.cursor.eat_while(is_space);
                }
                // A leading block comment is transparent to Mata's closing
                // keyword, even when it contains nested comments or newlines.
                if kind == ProtectedKind::Mata {
                    while self.cursor.eat("/*") {
                        if !self.cursor.block_comment_body() {
                            break;
                        }
                        self.cursor.eat_while(is_space);
                    }
                }
                let marker = if braced { "}" } else { "end" };
                if (!braced || depth == 1)
                    && self.cursor.rest().strip_prefix(marker).is_some_and(|tail| {
                        let mut rest = tail.trim_start_matches(is_space);
                        if kind == ProtectedKind::Mata
                            && !braced
                            && tail.starts_with(is_space)
                            && let Some(after) = rest.strip_prefix("mata")
                        {
                            rest = after.trim_start_matches(is_space);
                        }
                        rest.is_empty()
                            || rest.starts_with(['\r', '\n'])
                            || !python && (rest.starts_with("//") || rest.starts_with("/*"))
                            || self.delimiter == Delimiter::Semicolon && rest.starts_with(';')
                    })
                {
                    if needs_semicolon {
                        self.error(ParseErrorType::MissingSemicolon, start);
                    }
                    found = true;
                    break;
                }
            }
            let mut quote = None;
            while let Some(c) = self.cursor.first() {
                if self.cursor.newline() {
                    break;
                }
                if let Some(q) = quote {
                    self.cursor.bump();
                    if c == q {
                        quote = None;
                    } else if c == '\\' && python {
                        self.cursor.bump();
                    }
                } else if kind == ProtectedKind::Mata && self.cursor.eat("`\"") {
                    self.mata_compound_string();
                } else if kind == ProtectedKind::Mata && self.cursor.eat("/*") {
                    self.cursor.block_comment_body();
                } else if python && self.cursor.eat("\"\"\"") {
                    self.python_triple_quoted_string("\"\"\"");
                } else if python && self.cursor.eat("'''") {
                    self.python_triple_quoted_string("'''");
                } else if c == '"' || python && c == '\'' {
                    quote = Some(c);
                    self.cursor.bump();
                } else if python && c == '#'
                    || kind == ProtectedKind::Mata && self.cursor.rest().starts_with("//")
                {
                    continued =
                        kind == ProtectedKind::Mata && self.cursor.rest().starts_with("///");
                    self.cursor.eat_while(|c| !is_newline(c));
                } else if braced && c == '{' {
                    depth += 1;
                    self.cursor.bump();
                } else if braced && c == '}' {
                    depth = depth.saturating_sub(1);
                    self.cursor.bump();
                } else if !python && self.delimiter == Delimiter::Semicolon && self.cursor.eat(";")
                {
                    needs_semicolon = false;
                    break;
                } else {
                    self.cursor.bump();
                }
            }
        }
        (
            Token::new(
                TokenKind::Protected,
                TextRange::new(start, self.cursor.offset()),
            ),
            found,
        )
    }
}
