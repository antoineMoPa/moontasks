//! Clipboard results belong to this pane only: a late reply never replaces a newer copy.
use crate::api::display::{CLIPBOARD_LIMIT, DisplayClipboard};

#[derive(Default)]
pub(super) struct Clipboard {
    error: Option<String>,
    pending: Option<(u64, web_time::Instant)>,
    sequence: u64,
}
impl Clipboard {
    pub(super) fn begin(&mut self) -> Option<u64> {
        if self.pending.is_some() {
            return None;
        }
        self.sequence += 1;
        self.pending = Some((self.sequence, web_time::Instant::now()));
        self.error = None;
        Some(self.sequence)
    }
    pub(super) fn pasted(&mut self, text: &str) -> Option<u64> {
        if text.len() > CLIPBOARD_LIMIT {
            self.error = Some("Clipboard text exceeds 64 KiB".into());
            return None;
        }
        self.begin()
    }
    pub(super) fn received(&mut self, ctx: &egui::Context, reply: DisplayClipboard) {
        if self.pending.as_ref().is_none_or(|(id, _)| *id != reply.id) {
            return;
        }
        self.pending = None;
        self.error = reply.error;
        if let Some(text) = reply.text {
            ctx.copy_text(text);
        }
    }
    fn expire(&mut self) {
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, started)| started.elapsed() > std::time::Duration::from_secs(4))
        {
            self.pending = None;
            self.error = Some("Desktop clipboard transfer timed out. Try again.".into());
        }
    }
    pub(super) fn draw(&mut self, ctx: &egui::Context) {
        self.expire();
        if let Some(error) = self.error.clone() {
            egui::Window::new("Desktop clipboard")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(error);
                    if ui.button("Close").clicked() {
                        self.error = None;
                    }
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_replies_cannot_replace_a_new_copy_and_timeouts_allow_retry() {
        let mut clipboard = Clipboard::default();
        let first = clipboard.begin().unwrap();
        assert!(clipboard.begin().is_none());
        clipboard.pending.as_mut().unwrap().1 -= std::time::Duration::from_secs(5);
        let ctx = egui::Context::default();
        clipboard.expire();
        let second = clipboard.begin().unwrap();
        assert_ne!(first, second);
        clipboard.received(
            &ctx,
            DisplayClipboard {
                id: first,
                text: None,
                error: Some("late".into()),
            },
        );
        assert_eq!(clipboard.pending.as_ref().unwrap().0, second);
        assert!(clipboard.error.is_none());
        clipboard.received(
            &ctx,
            DisplayClipboard {
                id: second,
                text: None,
                error: None,
            },
        );
        assert!(clipboard.pending.is_none());
    }
    #[test]
    fn oversized_paste_is_rejected_before_sending() {
        let mut clipboard = Clipboard::default();
        assert!(clipboard.pasted(&"x".repeat(CLIPBOARD_LIMIT + 1)).is_none());
        assert!(clipboard.pending.is_none());
        assert!(clipboard.error.is_some());
    }
}
