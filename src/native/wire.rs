//! Wire - opens the wire in a tab of the window, see `crate::moontasks::wire` for what it is.
//!
//! `Tools › Wire` and the palette's `wire` open the file its broadcasts are kept in, in a tab
//! that follows the file as agents post and that nothing can be saved from: `moon wire post`
//! is the file's only writer, and the tab says so - see `FileEditor::only_written_by`.
//!
//! The other half is the direct messages: lines a shell asked this window to type into one of
//! the shells it holds. Each is handed to the shell, which types it once nothing there is in
//! the way, and written in the window's Messages - what one agent said to another is there to
//! be read back, and nowhere else. Written there and not put up as a toast: agents talk among
//! themselves a good deal, and none of it is said to the person at the window.

use crate::native::app::App;

impl App {
    /// Open the file the wire's broadcasts are kept in, in the tab already on it or a new
    /// one. The file is made on the way on a board nobody has posted to yet, which is a call
    /// to the repo's side, so the tab opens once that comes back.
    pub(crate) fn open_wire(&mut self) {
        let session_id = self.model.root_session_id.clone();
        let for_call = session_id.clone();
        self.tasks.spawn(
            move |backend| backend.open_wire(&for_call),
            move |model, result| match result {
                Ok(file_path) => {
                    crate::native::file_pane::tab_on_file(model, session_id, file_path);
                }
                Err(error) => model.error(format!("could not open the wire: {error}")),
            },
        );
    }

    /// Hand the direct messages that arrived for this window's shells to those shells, in the
    /// order they arrived, and write each in the Messages. One that could not be handed over
    /// is a toast as well, since the agent that sent it was told it had gone.
    ///
    /// Written down as it is handed over, which is before it is typed: a shell holds a line
    /// back while its agent is asking for a person or somebody is typing in it - see `told`
    /// in `crate::terminal`.
    pub(crate) fn type_wired_lines(&mut self, wired: Vec<crate::instances::window::WiredLine>) {
        use crate::{
            moontasks::wire::{logged_line, typed_line},
            native::model::ToastKind,
        };

        for line in wired {
            let logged = logged_line(&line.sender, &line.recipient, &line.message);
            let typed = typed_line(&line.sender, &line.message);
            match self.backend().tell_terminal(&line.terminal_id, &typed) {
                Ok(()) => self.model.log_message(ToastKind::Info, logged),
                Err(error) => self
                    .model
                    .error(format!("could not deliver {logged}: {error}")),
            }
        }
    }
}

/// How often the count of working agents under the wire is asked for again while it shows.
const WORKING_AGENTS_COUNT_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

/// How tall the line under the wire is, its padding included.
pub(crate) const BROADCAST_COMPOSER_HEIGHT: f32 = 58.0;

/// What the task counting the working agents is known by, so only one runs at a time.
const COUNT_KEY: &str = "wire-working-agents";

/// The line under the wire's tab the person at the board tells every working agent with - see
/// `to_working_agents` in [`crate::moontasks::wire`].
#[derive(Default)]
pub(crate) struct BroadcastComposer {
    /// The line as typed so far.
    pub(crate) draft: String,
    /// How many agents the line would be told to, as last counted. `None` until the first
    /// count is in.
    pub(crate) working_agents: Option<usize>,
    last_counted: Option<std::time::Instant>,
    /// Whether a line has been sent and its answer is still on the way.
    pub(crate) sending: bool,
    /// Why the last line was not told, shown until the next one is sent.
    pub(crate) error: Option<String>,
    /// Set as a line is sent, for the box to take the keyboard back on the next frame.
    takes_keyboard: bool,
}

impl BroadcastComposer {
    /// Whether the line as typed can be sent right now.
    fn can_send_draft(&self) -> bool {
        !self.sending && !self.draft.trim().is_empty() && self.working_agents != Some(0)
    }

    /// What the line says about who it goes to.
    fn describe_recipients(&self) -> String {
        match self.working_agents {
            None => "working agents".to_string(),
            Some(0) => "no agent is working".to_string(),
            Some(1) => "1 working agent".to_string(),
            Some(count) => format!("{count} working agents"),
        }
    }
}

impl App {
    /// The line under the wire: who it goes to, then a box to type in and `[send]`. Enter sends.
    pub(crate) fn draw_broadcast_composer(&mut self, ui: &mut egui::Ui, session_id: &str) {
        use crate::native::{theme::SMALL_SIZE, widgets};
        use egui::{Align, Layout, RichText};

        self.count_working_agents(session_id);
        let palette = self.palette_of();
        widgets::divider(ui, &palette);
        ui.add_space(6.0);

        let composer = &mut self.model.wire_broadcast;
        let mut sent = false;
        // Who the line goes to, above the box it is typed in.
        ui.label(
            RichText::new(composer.describe_recipients())
                .size(SMALL_SIZE)
                .color(palette.muted),
        );
        ui.add_space(2.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let can_send = composer.can_send_draft();
            let send = ui
                .add_enabled_ui(can_send, |ui| {
                    widgets::quiet_button_colored(ui, "[send]", palette.accent)
                })
                .inner
                .on_hover_text(
                    "Type this line into the shell of every running agent whose card is not in DONE, and keep it on the wire signed @you",
                );
            sent |= send.clicked();
            let entry = ui.add(
                egui::TextEdit::singleline(&mut composer.draft)
                    .id_salt("wire-broadcast-draft")
                    .hint_text("Broadcast message to running agents")
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace)
                    .background_color(palette.composer_bg)
                    .margin(egui::Margin::symmetric(6, 4)),
            );
            let entered =
                entry.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if entered && can_send {
                sent = true;
            }
            // Enter ends a one-line entry; the box takes the keyboard back for the next line.
            if entered || std::mem::take(&mut composer.takes_keyboard) {
                entry.request_focus();
            }
        });
        if let Some(error) = &composer.error {
            ui.label(RichText::new(error).size(SMALL_SIZE).color(palette.warn));
        }
        if sent {
            self.tell_working_agents(session_id);
        }
    }

    /// Ask how many agents a line would be told to, now and then while the wire is shown.
    fn count_working_agents(&mut self, session_id: &str) {
        let composer = &mut self.model.wire_broadcast;
        let due = composer
            .last_counted
            .is_none_or(|last| last.elapsed() >= WORKING_AGENTS_COUNT_INTERVAL);
        if !due || self.tasks.is_busy(COUNT_KEY) {
            return;
        }
        composer.last_counted = Some(std::time::Instant::now());
        let session_id = session_id.to_string();
        self.tasks.spawn_keyed(
            Some(COUNT_KEY.to_string()),
            move |backend| backend.list_working_agents(&session_id),
            // A count that failed leaves the last one standing: the send says why for itself.
            |model, result| {
                if let Ok(handles) = result {
                    model.wire_broadcast.working_agents = Some(handles.len());
                }
            },
        );
    }

    /// Send the line as typed to every working agent. The draft is cleared once they have
    /// it, and kept with the reason when it was refused.
    pub(crate) fn tell_working_agents(&mut self, session_id: &str) {
        use crate::native::model::ToastKind;

        let composer = &mut self.model.wire_broadcast;
        if !composer.can_send_draft() {
            return;
        }
        composer.sending = true;
        composer.error = None;
        composer.takes_keyboard = true;
        let line = composer.draft.trim().to_string();
        let session_id = session_id.to_string();
        let sent = line.clone();
        self.tasks.spawn(
            move |backend| backend.tell_working_agents(&session_id, &line),
            move |model, result| {
                let composer = &mut model.wire_broadcast;
                composer.sending = false;
                // Counted again straight away: who is working may be why a line went astray.
                composer.last_counted = None;
                match result {
                    Ok(told) => {
                        if composer.draft.trim() == sent {
                            composer.draft.clear();
                        }
                        let handles: Vec<String> = told
                            .told
                            .iter()
                            .map(|handle| format!("@{handle}"))
                            .collect();
                        model.log_message(
                            ToastKind::Info,
                            format!("you → {}: {sent}", handles.join(", ")),
                        );
                        if !told.untold.is_empty() {
                            model.error(format!(
                                "the line did not reach {}",
                                told.untold.join("; ")
                            ));
                        }
                    }
                    Err(error) => composer.error = Some(format!("not sent: {error:#}")),
                }
            },
        );
    }
}
