//! Small Debug-safe wrapper around the OS clipboard.
pub(crate) struct SystemClipboard(arboard::Clipboard);

impl std::fmt::Debug for SystemClipboard {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SystemClipboard")
    }
}

impl SystemClipboard {
    pub(crate) fn read(&mut self) -> Option<String> {
        self.0.get_text().ok()
    }

    pub(crate) fn write(&mut self, text: &str) {
        let _ = self.0.set_text(text.to_owned());
    }
}

pub(crate) fn open() -> Option<SystemClipboard> {
    arboard::Clipboard::new().ok().map(SystemClipboard)
}
