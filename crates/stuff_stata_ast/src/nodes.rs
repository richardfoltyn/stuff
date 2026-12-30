use ruff_text_size::{Ranged, TextRange};
pub type Suite = Vec<Stmt>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mod {
    Module(ModModule),
}
impl Ranged for Mod {
    fn range(&self) -> TextRange {
        match self {
            Self::Module(node) => node.range,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Program(StmtProgram),
    Block(StmtBlock),
    If(StmtIf),
    Macro(StmtMacro),
    Directive(StmtDirective),
    Protected(StmtProtected),
    Command(Box<StmtCommand>),
}
impl Stmt {
    #[must_use]
    pub fn prefixes(&self) -> &[Prefix] {
        match self {
            Self::Program(node) => &node.prefixes,
            Self::Block(node) => &node.prefixes,
            Self::If(node) => &node.prefixes,
            Self::Macro(node) => &node.prefixes,
            Self::Command(node) => &node.prefixes,
            Self::Protected(node) => &node.prefixes,
            Self::Directive(_) => &[],
        }
    }
}

impl Ranged for Stmt {
    fn range(&self) -> TextRange {
        match self {
            Self::Program(node) => node.range,
            Self::Block(node) => node.range,
            Self::If(node) => node.range,
            Self::Macro(node) => node.range,
            Self::Directive(node) => node.range,
            Self::Protected(node) => node.range,
            Self::Command(node) => node.range,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Name(ExprName),
    Literal(ExprLiteral),
    Macro(ExprMacro),
    UnaryOp(ExprUnaryOp),
    BinOp(ExprBinOp),
    Call(ExprCall),
    Subscript(ExprSubscript),
    Group(ExprGroup),
    Opaque(ExprOpaque),
}
impl Ranged for Expr {
    fn range(&self) -> TextRange {
        match self {
            Self::Name(node) => node.range,
            Self::Literal(node) => node.range,
            Self::Macro(node) => node.range,
            Self::UnaryOp(node) => node.range,
            Self::BinOp(node) => node.range,
            Self::Call(node) => node.range,
            Self::Subscript(node) => node.range,
            Self::Group(node) => node.range,
            Self::Opaque(node) => node.range,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModModule {
    pub range: TextRange,
    pub body: Suite,
}
impl Ranged for ModModule {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtProgram {
    pub keyword: TextRange,
    pub define: Option<TextRange>,
    pub range: TextRange,
    pub prefixes: Vec<Prefix>,
    pub name: TextRange,
    pub header: TextRange,
    pub body: Suite,
    pub end: Option<TextRange>,
}
impl Ranged for StmtProgram {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtBlock {
    pub keyword: TextRange,
    pub range: TextRange,
    pub prefixes: Vec<Prefix>,
    pub kind: BlockKind,
    pub header: TextRange,
    pub condition: Option<Expr>,
    pub body: Suite,
    pub end: Option<TextRange>,
}
impl Ranged for StmtBlock {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtIf {
    pub range: TextRange,
    pub prefixes: Vec<Prefix>,
    pub condition: Option<Expr>,
    pub body: Box<Stmt>,
}
impl Ranged for StmtIf {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtMacro {
    pub keyword: TextRange,
    pub range: TextRange,
    pub prefixes: Vec<Prefix>,
    pub kind: MacroKind,
    pub name: TextRange,
    pub value: Option<TextRange>,
    pub expression: Option<Expr>,
}
impl Ranged for StmtMacro {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtDirective {
    pub range: TextRange,
    pub delimiter: Delimiter,
}
impl Ranged for StmtDirective {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtProtected {
    pub range: TextRange,
    pub prefixes: Vec<Prefix>,
    /// A computed condition obscures the start of the protected command.
    pub ambiguous: bool,
    pub kind: ProtectedKind,
    pub header: TextRange,
    pub body: TextRange,
    pub end: Option<TextRange>,
}
impl StmtProtected {
    #[must_use]
    pub fn new(
        kind: ProtectedKind,
        prefixes: Vec<Prefix>,
        header: TextRange,
        body: TextRange,
        end: Option<TextRange>,
    ) -> Self {
        Self {
            range: header.cover(end.unwrap_or(body)),
            prefixes,
            ambiguous: false,
            kind,
            header,
            body,
            end,
        }
    }

    /// Everything after the last editable prefix, including intervening trivia.
    #[must_use]
    pub fn unprefixed_range(&self) -> TextRange {
        let start = self.prefixes.last().map_or(self.start(), Ranged::end);
        TextRange::new(start, self.end())
    }
}
impl Ranged for StmtProtected {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StmtCommand {
    pub range: TextRange,
    pub prefixes: Vec<Prefix>,
    pub name: TextRange,
    pub subcommand: Option<TextRange>,
    pub arguments: Option<TextRange>,
    pub varlist: Option<TextRange>,
    pub weights: Vec<Weight>,
    pub expression: Option<Expr>,
    pub assignment: Option<Expr>,
    pub qualifier: Option<Expr>,
    pub in_range: Option<InRange>,
    pub using: Option<TextRange>,
    pub plots: Vec<Plot>,
    pub options: Vec<OptionArgument>,
    pub opaque: Vec<TextRange>,
}
impl Ranged for StmtCommand {
    fn range(&self) -> TextRange {
        self.range
    }
}
/// One parenthesized layer of a twoway command, including both parentheses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plot {
    pub range: TextRange,
    pub name: TextRange,
    pub expression: Option<Expr>,
    pub options: Vec<OptionArgument>,
}
impl Ranged for Plot {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefix {
    pub range: TextRange,
    pub name: TextRange,
    pub arguments: Option<TextRange>,
}
impl Ranged for Prefix {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weight {
    pub range: TextRange,
    pub names: Vec<TextRange>,
    pub expression: Option<Expr>,
    pub declaration: bool,
}
impl Weight {
    /// Resolve a static weight type without inferring a type for generic `weight`.
    #[must_use]
    pub fn canonical_name(name: &str) -> Option<&'static str> {
        stuff_stata_stdlib::builtins::weight(name)
    }
}
impl Ranged for Weight {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InRange {
    pub range: TextRange,
    pub first: Expr,
    pub last: Option<Expr>,
}
impl Ranged for InRange {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionArgument {
    pub range: TextRange,
    pub name: TextRange,
    pub argument: Option<TextRange>,
}
impl Ranged for OptionArgument {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprName {
    pub range: TextRange,
    pub id: String,
}
impl Ranged for ExprName {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprLiteral {
    pub range: TextRange,
    pub value: String,
}
impl Ranged for ExprLiteral {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprMacro {
    pub range: TextRange,
    pub spelling: String,
}
impl Ranged for ExprMacro {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprUnaryOp {
    pub range: TextRange,
    pub op: Operator,
    pub operand: Box<Expr>,
}
impl Ranged for ExprUnaryOp {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprBinOp {
    pub range: TextRange,
    pub left: Box<Expr>,
    pub op: Operator,
    pub right: Box<Expr>,
}
impl Ranged for ExprBinOp {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprCall {
    pub range: TextRange,
    pub func: Box<Expr>,
    pub arguments: Vec<Expr>,
}
impl Ranged for ExprCall {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprSubscript {
    pub range: TextRange,
    pub value: Box<Expr>,
    /// Observation index or matrix row.
    pub slice: Box<Expr>,
    pub column: Option<Box<Expr>>,
}
impl Ranged for ExprSubscript {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprGroup {
    pub range: TextRange,
    pub expression: Box<Expr>,
}
impl Ranged for ExprGroup {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprOpaque {
    pub range: TextRange,
}
impl Ranged for ExprOpaque {
    fn range(&self) -> TextRange {
        self.range
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockKind {
    If,
    ElseIf,
    Else,
    While,
    Foreach,
    Forvalues,
    Prefix,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MacroKind {
    Local,
    Global,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProtectedKind {
    Input,
    Mata,
    Python,
    /// Observation-wise update and score commands in an _byobs group.
    Byobs,
    /// Unread text after an unconditional top-level exit.
    Exit,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Delimiter {
    Cr,
    Semicolon,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operator {
    Or,
    And,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Add,
    Sub,
    Mult,
    Div,
    Pow,
    Not,
}
