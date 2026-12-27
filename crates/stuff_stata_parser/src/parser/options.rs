use crate::Mode;

#[derive(Clone, Copy, Debug, Default)]
pub struct ParseOptions {
    pub(crate) mode: Mode,
}
impl From<Mode> for ParseOptions {
    fn from(mode: Mode) -> Self {
        Self { mode }
    }
}
