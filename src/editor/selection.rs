#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub struct Cursor {
    pub line: usize,
    pub col: usize,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Selection {
    pub anchor: Cursor,
    pub active: Cursor,
}

impl Selection {
    pub fn new(anchor: Cursor, active: Cursor) -> Self {
        Self { anchor, active }
    }

    pub fn normalized(self) -> (Cursor, Cursor) {
        if (self.anchor.line, self.anchor.col) <= (self.active.line, self.active.col) {
            (self.anchor, self.active)
        } else {
            (self.active, self.anchor)
        }
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.active
    }
}

