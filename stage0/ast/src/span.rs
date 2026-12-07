#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub file_id: u32,
    pub offset: usize,
    pub line: usize,
    pub col: usize,
    pub len: usize,
}

impl Span {
    pub fn new(file_id: u32, offset: usize, line: usize, col: usize, len: usize) -> Self {
        Self {
            file_id,
            offset,
            line,
            col,
            len,
        }
    }

    pub fn dummy() -> Self {
        Self {
            file_id: 0,
            offset: 0,
            line: 1,
            col: 1,
            len: 0,
        }
    }

    pub fn merge(self, end: Span) -> Span {
        if self.file_id != end.file_id || end.offset < self.offset {
            return self;
        }
        let end_pos = end.offset.saturating_add(end.len);
        Span {
            file_id: self.file_id,
            offset: self.offset,
            line: self.line,
            col: self.col,
            len: end_pos.saturating_sub(self.offset),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub id: u32,
    pub path: String,
    pub src: String,
}

impl SourceFile {
    pub fn new(id: u32, path: impl Into<String>, src: impl Into<String>) -> Self {
        Self {
            id,
            path: path.into(),
            src: src.into(),
        }
    }

    pub fn line_text(&self, line_num: usize) -> Option<&str> {
        if line_num == 0 {
            return None;
        }
        self.src.lines().nth(line_num - 1)
    }
}
