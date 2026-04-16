//! Output formatting: newline-separated (default) or NUL-separated (`--print0`).

use std::io::{self, Write};
use std::path::Path;

/// Choice of record separator between printed paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputStyle {
    /// One path per line, terminated by `\n`.
    Newline,
    /// One path per record, terminated by `\0`. For `xargs -0` pipelines.
    Null,
}

/// A tiny writer that knows how to terminate each path.
pub struct Formatter {
    style: OutputStyle,
}

impl Formatter {
    pub fn new(style: OutputStyle) -> Self {
        Formatter { style }
    }

    /// Serialize a slice of paths into `out`. Lossy on non-UTF-8 filenames
    /// which is fine for a teaching tool — fd itself prints UTF-8.
    pub fn write_all<W: Write>(&self, paths: &[impl AsRef<Path>], out: &mut W) -> io::Result<()> {
        let sep: u8 = match self.style {
            OutputStyle::Newline => b'\n',
            OutputStyle::Null => 0,
        };
        for p in paths {
            let s = p.as_ref().to_string_lossy();
            out.write_all(s.as_bytes())?;
            out.write_all(&[sep])?;
        }
        Ok(())
    }

    /// Serialize into a freshly allocated Vec<u8>. Used by unit tests and
    /// by callers who want to count bytes without a temp file.
    pub fn format(&self, paths: &[impl AsRef<Path>]) -> Vec<u8> {
        let mut buf = Vec::new();
        self.write_all(paths, &mut buf).expect("writing to Vec");
        buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn newline_style_terminates_each_path_with_newline() {
        let f = Formatter::new(OutputStyle::Newline);
        let out = f.format(&[PathBuf::from("a"), PathBuf::from("b/c")]);
        assert_eq!(out, b"a\nb/c\n");
    }

    #[test]
    fn null_style_uses_nul_byte() {
        let f = Formatter::new(OutputStyle::Null);
        let out = f.format(&[PathBuf::from("a"), PathBuf::from("b")]);
        assert_eq!(out, b"a\0b\0");
        assert!(!out.contains(&b'\n'));
    }

    #[test]
    fn empty_input_produces_empty_output() {
        let f = Formatter::new(OutputStyle::Newline);
        let out = f.format(&Vec::<PathBuf>::new());
        assert!(out.is_empty());
    }
}
