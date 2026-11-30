//! The editor a hook's pill opens, under the pill: what it starts, its prompt, and for a
//! schedule its name and time. Saving writes the hook's file - see
//! [`crate::moontasks::hooks`] - so what is typed here and what is in the file are one thing.
//!
//! It stands over the board until it is saved, removed, or let go of with Escape or a click
//! anywhere else. Letting go of one with unsaved edits asks first.

use egui::{Align2, Context, Id, Rect, RichText, TextEdit, Ui, vec2};

use crate::{
    api::AgentKind,
    moontasks::{
        ColumnId,
        hooks::{
            ColumnHook, RemoveHookRequest, RunHookNowRequest, SaveHookRequest, Schedule,
            ScheduleEvery, TimeAsked, TimeOfDay, start_word,
        },
    },
    native::{
        app::App,
        board::{
            BoardAction, available_agents,
            cards::column_cards,
            past_hook_runs::{PastHookRun, collect_runs_of_hook, draw_past_sessions},
        },
        theme::{Palette, SMALL_SIZE},
        widgets,
    },
};

const WIDTH: f32 = 340.0;
/// How far under its pill the editor stands.
const GAP: f32 = 6.0;

/// Which hook an editor is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HookEditorTarget {
    Column(ColumnId),
    /// A schedule, by the name it was saved under - `None` for one not saved yet.
    Schedule(Option<String>),
}

/// What of a hook is typed and picked, as it was when its editor opened.
#[derive(PartialEq)]
struct HookFields {
    name: String,
    every: ScheduleEvery,
    at: String,
    start: AgentKind,
    harness: Option<String>,
    prompt: String,
}

/// The hook being edited, as it is being typed.
pub(crate) struct HookEditor {
    pub(crate) target: HookEditorTarget,
    name: String,
    every: ScheduleEvery,
    at: String,
    start: AgentKind,
    /// The harness it starts instead of `start` - see [`crate::harnesses`].
    harness: Option<String>,
    prompt: String,
    /// Whether the hook is saved already, which is what has a file to remove.
    saved_before: bool,
    /// The fields nobody has edited yet: anything else is an unsaved edit.
    opened_with: Option<HookFields>,
    /// Whether it was let go of with unsaved edits, and is asking what to do with them.
    asking_to_discard: bool,
    /// The pill it was opened from, which it stands under.
    anchor: Rect,
    /// What the last save or removal was refused with.
    pub(crate) error: Option<String>,
    /// The frame it opened on, whose click - the one on the pill - is not a click elsewhere.
    opened_on_frame: u64,
    /// Whether the prompt is to take the keyboard on the next frame.
    focus_prompt: bool,
    /// The same for a new schedule's title, which is the first thing it needs.
    focus_title: bool,
}

impl HookEditor {
    fn copy_fields(&self) -> HookFields {
        HookFields {
            name: self.name.clone(),
            every: self.every,
            at: self.at.clone(),
            start: self.start,
            harness: self.harness.clone(),
            prompt: self.prompt.clone(),
        }
    }

    pub(crate) fn has_unsaved_edits(&self) -> bool {
        self.opened_with
            .as_ref()
            .is_some_and(|opened_with| *opened_with != self.copy_fields())
    }
}

/// Open the editor of a hook under the pill it was pressed on - or put it away, if that hook's
/// editor is the one open. An editor with unsaved edits stays, and asks about them.
pub(crate) fn open_hook_editor(app: &mut App, target: HookEditorTarget, anchor: Rect) {
    if let Some(open) = app.model.board.hook_editor.as_mut()
        && open.has_unsaved_edits()
    {
        open.asking_to_discard = true;
        return;
    }
    if app
        .model
        .board
        .hook_editor
        .as_ref()
        .is_some_and(|open| open.target == target)
    {
        app.model.board.hook_editor = None;
        return;
    }
    let hooks = &app.model.board.hooks;
    let default_start = available_agents(app)
        .into_iter()
        .find(|agent| *agent != AgentKind::None)
        .unwrap_or(AgentKind::Claude);
    let mut editor = HookEditor {
        target: target.clone(),
        name: String::new(),
        every: ScheduleEvery::Day,
        at: "09:00".to_string(),
        start: default_start,
        harness: None,
        prompt: String::new(),
        saved_before: false,
        opened_with: None,
        asking_to_discard: false,
        anchor,
        error: None,
        opened_on_frame: 0,
        focus_prompt: true,
        focus_title: false,
    };
    match &target {
        HookEditorTarget::Column(column) => {
            if let Some(hook) = hooks.of_column(column) {
                editor.saved_before = true;
                editor.start = hook.start;
                editor.harness = hook.harness.clone();
                editor.prompt = hook.prompt.clone();
            }
        }
        HookEditorTarget::Schedule(Some(name)) => {
            if let Some(schedule) = hooks.schedules.iter().find(|s| s.name == *name) {
                editor.saved_before = true;
                editor.name = schedule.name.clone();
                editor.every = schedule.every;
                editor.at = schedule.at.written_for(schedule.every);
                editor.start = schedule.start;
                editor.harness = schedule.harness.clone();
                editor.prompt = schedule.prompt.clone();
            }
        }
        HookEditorTarget::Schedule(None) => {
            editor.focus_prompt = false;
            editor.focus_title = true;
        }
    }
    editor.opened_with = Some(editor.copy_fields());
    app.model.board.hook_editor = Some(editor);
}

/// The editor, if one is open, over the board.
pub(super) fn draw(
    app: &mut App,
    ctx: &Context,
    palette: &Palette,
    actions: &mut Vec<BoardAction>,
) {
    let mut starts = offered_starts(app);
    // What the hook starts is offered whether or not this machine has it: it is what the file
    // says, and a hook written elsewhere may name an agent this one lacks.
    if let Some(start) = app
        .model
        .board
        .hook_editor
        .as_ref()
        .map(|editor| editor.start)
        && !starts.agents.contains(&start)
    {
        starts.agents.insert(0, start);
    }
    let column_label = |column: &ColumnId| {
        app.model
            .board
            .columns
            .iter()
            .find(|known| known.id == *column)
            .map_or_else(|| column.to_string(), |known| known.label.clone())
    };
    let title = match app
        .model
        .board
        .hook_editor
        .as_ref()
        .map(|e| e.target.clone())
    {
        Some(HookEditorTarget::Column(column)) => {
            format!("When a card arrives in {}", column_label(&column))
        }
        Some(HookEditorTarget::Schedule(_)) => String::new(),
        None => return,
    };
    let run_on = choose_what_to_run_on(app);
    // The label its runs are marked with: the column's heading, or the schedule's name. A
    // schedule not saved yet has run nothing.
    let hook_label = match app.model.board.hook_editor.as_ref().map(|e| &e.target) {
        Some(HookEditorTarget::Column(column)) => Some(column_label(column)),
        Some(HookEditorTarget::Schedule(name)) => name.clone(),
        None => None,
    };
    let past_runs = hook_label
        .map(|label| collect_runs_of_hook(app, &label))
        .unwrap_or_default();
    let removing = app.model.board.pending_resource_delete.clone();
    let shows_past_runs = app
        .model
        .board
        .hook_editor
        .as_ref()
        .is_some_and(|editor| editor.saved_before);
    let frame_nr = ctx.cumulative_frame_nr();
    let Some(editor) = app.model.board.hook_editor.as_mut() else {
        return;
    };
    if editor.opened_on_frame == 0 {
        editor.opened_on_frame = frame_nr;
    }

    let (pivot, at) = match editor.target {
        HookEditorTarget::Column(_) => (
            Align2::RIGHT_TOP,
            editor.anchor.right_bottom() + vec2(0.0, GAP),
        ),
        HookEditorTarget::Schedule(_) => (
            Align2::LEFT_TOP,
            editor.anchor.left_bottom() + vec2(0.0, GAP),
        ),
    };
    let mut close = false;
    let area = egui::Area::new(Id::new("moontask-hook-editor"))
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(at)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(palette.panel)
                .stroke(egui::Stroke::new(1.0, palette.accent))
                .corner_radius(8)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_width(WIDTH);
                    close = draw_contents(ui, editor, &title, &starts, &run_on, palette, actions);
                    if shows_past_runs {
                        draw_past_runs_section(
                            ui,
                            &past_runs,
                            removing.as_deref(),
                            palette,
                            actions,
                        );
                    }
                });
        });

    let clicked_elsewhere = ctx.input(|input| {
        input.pointer.any_click()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|pos| !area.response.rect.contains(pos))
    });
    let escaped = ctx.input(|input| input.key_pressed(egui::Key::Escape));
    let let_go = escaped || (clicked_elsewhere && frame_nr != editor.opened_on_frame);
    if close {
        app.model.board.hook_editor = None;
    } else if let_go && editor.has_unsaved_edits() {
        // Escape answers the question it asked: the edits are kept.
        editor.asking_to_discard = !(escaped && editor.asking_to_discard);
    } else if let_go {
        app.model.board.hook_editor = None;
    }
}

/// Under the buttons, apart from what is typed: the hook's runs - see
/// [`super::past_hook_runs`].
fn draw_past_runs_section(
    ui: &mut Ui,
    runs: &[PastHookRun],
    removing: Option<&str>,
    palette: &Palette,
    actions: &mut Vec<BoardAction>,
) {
    ui.add_space(4.0);
    ui.separator();
    draw_past_sessions(ui, runs, removing, palette, actions);
}

/// What `[run now]` runs the open hook on, and how its hover says so.
struct RunOn {
    /// The card, by id.
    target: Option<String>,
    /// `None` when there is nothing to run on, which is the button greyed out.
    hover: Option<String>,
}

/// The card a column hook's `[run now]` runs on - the marked one in its column, or else its top
/// card. A schedule runs on the board.
fn choose_what_to_run_on(app: &App) -> RunOn {
    let board = &app.model.board;
    match board.hook_editor.as_ref().map(|editor| &editor.target) {
        Some(HookEditorTarget::Column(column)) => {
            let cards = column_cards(app, column);
            let card = cards
                .iter()
                .find(|card| board.marked.contains(&card.id))
                .or_else(|| cards.first());
            RunOn {
                target: card.map(|card| card.id.clone()),
                hover: card.map(|card| format!("Run it now on {:?}, as typed", card.title)),
            }
        }
        _ => RunOn {
            target: None,
            hover: Some("Run it now on the board, as typed".to_string()),
        },
    }
}

/// What a hook can start here.
struct OfferedStarts {
    /// The agents installed, then a shell.
    agents: Vec<AgentKind>,
    /// The person's harnesses, by name - see [`crate::harnesses`].
    harnesses: Vec<String>,
}

fn offered_starts(app: &App) -> OfferedStarts {
    let mut agents: Vec<AgentKind> = available_agents(app)
        .into_iter()
        .filter(|agent| *agent != AgentKind::None)
        .collect();
    agents.push(AgentKind::None);
    OfferedStarts {
        agents,
        harnesses: crate::native::board::harnesses_of(app)
            .iter()
            .map(|harness| harness.name.clone())
            .collect(),
    }
}

/// Answers whether the editor is to be put away.
fn draw_contents(
    ui: &mut Ui,
    editor: &mut HookEditor,
    title: &str,
    starts: &OfferedStarts,
    run_on: &RunOn,
    palette: &Palette,
    actions: &mut Vec<BoardAction>,
) -> bool {
    let is_schedule = matches!(editor.target, HookEditorTarget::Schedule(_));
    ui.spacing_mut().item_spacing.y = 8.0;

    if is_schedule {
        let title_box = ui.add(
            TextEdit::singleline(&mut editor.name)
                .hint_text("Title")
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(SMALL_SIZE + 1.0))
                .desired_width(f32::INFINITY),
        );
        if editor.focus_title {
            title_box.request_focus();
            editor.focus_title = false;
        }
        ui.horizontal(|ui| {
            muted(ui, "every", palette);
            for every in ScheduleEvery::ALL {
                if widgets::clickable(ui.selectable_label(editor.every == every, every.word()))
                    .clicked()
                    && editor.every != every
                {
                    editor.at = time_carried_over(&editor.at, editor.every, every);
                    editor.every = every;
                }
            }
            match editor.every.asks_for() {
                TimeAsked::Nothing => {}
                TimeAsked::MinutePast => {
                    muted(ui, "at", palette);
                    ui.add(
                        TextEdit::singleline(&mut editor.at)
                            .hint_text(":00")
                            .desired_width(30.0),
                    );
                }
                TimeAsked::TimeOfDay => {
                    muted(ui, "at", palette);
                    ui.add(
                        TextEdit::singleline(&mut editor.at)
                            .hint_text("08:30")
                            .desired_width(44.0),
                    );
                }
            }
        });
    } else {
        ui.label(
            RichText::new(title)
                .size(SMALL_SIZE + 0.5)
                .color(palette.ink),
        );
    }

    ui.horizontal_wrapped(|ui| {
        muted(ui, "start", palette);
        for agent in &starts.agents {
            let picked = editor.harness.is_none() && editor.start == *agent;
            if widgets::clickable(ui.selectable_label(picked, start_word(*agent))).clicked() {
                editor.start = *agent;
                editor.harness = None;
            }
        }
        let harnesses = &starts.harnesses;
        // The person's harnesses, and the one the hook names if this machine has none of
        // that name - so opening the editor does not quietly change what the hook starts.
        let named_elsewhere = editor
            .harness
            .clone()
            .filter(|name| !harnesses.contains(name));
        for name in harnesses.iter().chain(named_elsewhere.iter()) {
            let picked = editor.harness.as_ref() == Some(name);
            if widgets::clickable(ui.selectable_label(picked, name))
                .on_hover_text("One of your harnesses - see the settings pane")
                .clicked()
            {
                editor.start = AgentKind::None;
                editor.harness = Some(name.clone());
            }
        }
    });

    let hint = match (&editor.harness, editor.start) {
        (Some(_), _) => "Prompt - what its command reads as {prompt}",
        (None, AgentKind::None) => "Commands",
        _ => "Prompt",
    };
    let placeholders = match editor.target {
        HookEditorTarget::Schedule(_) => "{date} is filled in with today's date",
        HookEditorTarget::Column(_) => {
            "{title} {notes} {from} {folder} {id} are filled in from the card"
        }
    };
    let prompt = ui
        .add(
            TextEdit::multiline(&mut editor.prompt)
                .hint_text(hint)
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        )
        .on_hover_text(placeholders);
    if editor.focus_prompt {
        prompt.request_focus();
        editor.focus_prompt = false;
    }

    if let Some(error) = &editor.error {
        ui.label(
            RichText::new(error)
                .size(SMALL_SIZE - 1.0)
                .color(palette.warn),
        );
    }

    let mut close = false;
    // Edits typed back to what was saved leave nothing to ask about.
    editor.asking_to_discard &= editor.has_unsaved_edits();
    if editor.asking_to_discard {
        ui.horizontal(|ui| {
            muted(ui, "unsaved changes", palette);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                draw_save_button(ui, editor, palette, actions);
                if widgets::quiet_button(ui, "[keep editing]").clicked() {
                    editor.asking_to_discard = false;
                }
                close = widgets::quiet_button_colored(ui, "[discard]", palette.warn)
                    .on_hover_text("Close without saving")
                    .clicked();
            });
        });
        return close;
    }
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            draw_save_button(ui, editor, palette, actions);
            if let Some(removal) = request_to_remove(editor)
                && widgets::quiet_button_colored(ui, "[remove]", palette.muted)
                    .on_hover_text("Take this hook off the board, and its file with it")
                    .clicked()
            {
                actions.push(BoardAction::RemoveHook(removal));
                close = true;
            }
            // A hook not saved yet has nothing to run: it is saved first.
            if editor.saved_before {
                draw_run_now_button(ui, editor, run_on, palette, actions);
            }
        });
    });
    close
}

fn draw_save_button(
    ui: &mut Ui,
    editor: &mut HookEditor,
    palette: &Palette,
    actions: &mut Vec<BoardAction>,
) {
    if !widgets::quiet_button_colored(ui, "[save]", palette.accent).clicked() {
        return;
    }
    match request_to_save(editor) {
        Ok(request) => {
            editor.error = None;
            actions.push(BoardAction::SaveHook(request));
        }
        Err(error) => editor.error = Some(error),
    }
}

fn muted(ui: &mut Ui, text: &str, palette: &Palette) {
    ui.label(
        RichText::new(text)
            .size(SMALL_SIZE - 1.0)
            .color(palette.muted),
    );
}

/// The time as typed for one kind of schedule, kept as near as it goes when the schedule is
/// switched to another: `08:30` becomes `:30` for every hour, and `:30` becomes `09:30`.
fn time_carried_over(typed: &str, from: ScheduleEvery, to: ScheduleEvery) -> String {
    let at = TimeOfDay::parse_for(from, typed).unwrap_or(TimeOfDay { hour: 9, minute: 0 });
    let at = match from.asks_for() {
        TimeAsked::TimeOfDay => at,
        _ => TimeOfDay { hour: 9, ..at },
    };
    at.written_for(to)
}

/// The save the editor's fields make, or what is wrong with them.
fn request_to_save(editor: &HookEditor) -> Result<SaveHookRequest, String> {
    match &editor.target {
        HookEditorTarget::Column(column) => Ok(SaveHookRequest::Column {
            hook: ColumnHook {
                column: column.clone(),
                start: editor.start,
                harness: editor.harness.clone(),
                prompt: editor.prompt.clone(),
            },
        }),
        HookEditorTarget::Schedule(renamed_from) => {
            if editor.name.trim().is_empty() {
                return Err("A schedule needs a title".to_string());
            }
            let at = TimeOfDay::parse_for(editor.every, &editor.at).ok_or_else(|| match editor
                .every
                .asks_for()
            {
                TimeAsked::MinutePast => {
                    format!("{:?} is not a minute past the hour, such as :30", editor.at)
                }
                _ => format!("{:?} is not a time such as 08:30", editor.at),
            })?;
            Ok(SaveHookRequest::Schedule {
                schedule: Schedule {
                    name: editor.name.trim().to_string(),
                    every: editor.every,
                    at,
                    start: editor.start,
                    harness: editor.harness.clone(),
                    prompt: editor.prompt.clone(),
                },
                renamed_from: renamed_from.clone(),
            })
        }
    }
}

/// `[run now]`: fire a saved hook as typed, once, without saving the edits. Greyed out for a
/// column with no card to run on, and not offered at all for a hook not saved yet.
fn draw_run_now_button(
    ui: &mut Ui,
    editor: &mut HookEditor,
    run_on: &RunOn,
    palette: &Palette,
    actions: &mut Vec<BoardAction>,
) {
    let Some(hover) = &run_on.hover else {
        ui.add_enabled_ui(false, |ui| {
            widgets::quiet_button_colored(ui, "[run now]", palette.muted)
                .on_disabled_hover_text("There is no card in this column to run it on");
        });
        return;
    };
    if !widgets::quiet_button_colored(ui, "[run now]", palette.accent_2)
        .on_hover_text(hover)
        .clicked()
    {
        return;
    }
    match request_to_run_now(editor, run_on.target.clone()) {
        Ok(request) => {
            editor.error = None;
            actions.push(BoardAction::RunHookNow(request, editor.start));
        }
        Err(error) => editor.error = Some(error),
    }
}

/// The run the editor's fields make, on `target` - see [`RunOn`].
fn request_to_run_now(
    editor: &HookEditor,
    target: Option<String>,
) -> Result<RunHookNowRequest, String> {
    Ok(match request_to_save(editor)? {
        SaveHookRequest::Column { hook } => RunHookNowRequest::Column { hook, task: target },
        SaveHookRequest::Schedule { schedule, .. } => RunHookNowRequest::Schedule { schedule },
    })
}

/// The removal of the hook being edited, if it was saved before - a new one has nothing to
/// take away.
fn request_to_remove(editor: &HookEditor) -> Option<RemoveHookRequest> {
    if !editor.saved_before {
        return None;
    }
    match &editor.target {
        HookEditorTarget::Column(column) => Some(RemoveHookRequest::Column {
            column: column.clone(),
        }),
        HookEditorTarget::Schedule(Some(name)) => {
            Some(RemoveHookRequest::Schedule { name: name.clone() })
        }
        HookEditorTarget::Schedule(None) => None,
    }
}
