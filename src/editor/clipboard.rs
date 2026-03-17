#[derive(Default)]
pub struct Clipboard {
    internal: String,
    #[cfg(feature = "clipboard")]
    system: Option<arboard::Clipboard>,
}

impl Clipboard {
    pub fn new() -> Self {
        Self {
            internal: String::new(),
            #[cfg(feature = "clipboard")]
            system: arboard::Clipboard::new().ok(),
        }
    }

    pub fn set_text(&mut self, text: String) {
        self.internal = text.clone();
        #[cfg(feature = "clipboard")]
        if let Some(cb) = self.system.as_mut() {
            let _ = cb.set_text(text);
        }
    }

    pub fn get_text(&mut self) -> String {
        #[cfg(feature = "clipboard")]
        if let Some(cb) = self.system.as_mut() {
            if let Ok(t) = cb.get_text() {
                self.internal = t.clone();
                return t;
            }
        }
        self.internal.clone()
    }
}

