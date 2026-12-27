pub use ruff_formatter::FormatOptions;
use ruff_formatter::printer::{LineEnding, PrinterOptions};
pub use ruff_formatter::{IndentStyle, IndentWidth, LineWidth};

#[derive(Debug, Clone)]
pub struct StataFormatOptions {
    indent_style: IndentStyle,
    indent_width: IndentWidth,
    line_width: LineWidth,
    pub(crate) line_ending: LineEnding,
}

impl Default for StataFormatOptions {
    fn default() -> Self {
        Self {
            indent_style: IndentStyle::Space,
            indent_width: IndentWidth::try_from(4).unwrap(),
            line_width: LineWidth::try_from(88).unwrap(),
            line_ending: LineEnding::default(),
        }
    }
}

impl StataFormatOptions {
    #[must_use]
    pub fn with_indent_style(mut self, style: IndentStyle) -> Self {
        self.indent_style = style;
        self
    }

    #[must_use]
    pub fn with_indent_width(mut self, width: IndentWidth) -> Self {
        self.indent_width = width;
        self
    }

    #[must_use]
    pub fn with_line_width(mut self, width: LineWidth) -> Self {
        self.line_width = width;
        self
    }
}

impl FormatOptions for StataFormatOptions {
    fn indent_style(&self) -> IndentStyle {
        self.indent_style
    }
    fn indent_width(&self) -> IndentWidth {
        self.indent_width
    }
    fn line_width(&self) -> LineWidth {
        self.line_width
    }
    fn as_print_options(&self) -> PrinterOptions {
        PrinterOptions {
            indent_width: self.indent_width,
            line_width: self.line_width,
            indent_style: self.indent_style,
            line_ending: self.line_ending,
        }
    }
}
