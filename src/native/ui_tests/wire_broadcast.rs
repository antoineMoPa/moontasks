//! The line under `Tools › Wire` that tells every working agent - see [`crate::native::wire`].

use std::{
    fs,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use egui_kittest::{Harness, kittest::Queryable};

use crate::{
    api::AgentKind,
    moontasks::{
        store::{self, ColumnEnd, ColumnId, TaskResource, TaskResourceKind},
        wire_repo_path,
    },
    native::{app::App, theme::ThemeMode},
};

use super::{Fixture, app_for, settle};

/// What the test reads off the window after every frame.
#[derive(Default)]
struct Seen {
    draft: String,
    sending: bool,
    working_agents: Option<usize>,
    toasts: Vec<String>,
}

/// A window on the project with the wire opened once the review is up, and `typed` put in
/// the line under it whenever one is waiting there.
fn harness_on_the_wire(
    mut app: App,
    typed: Arc<Mutex<Option<String>>>,
    seen: Arc<Mutex<Seen>>,
) -> Harness<'static> {
    let pressed = AtomicBool::new(false);
    Harness::builder()
        .with_size(egui::vec2(1200.0, 520.0))
        .wgpu()
        .build_ui(move |ui| {
            let ready = matches!(app.model.stage, crate::native::model::Stage::Ready);
            if ready && !pressed.swap(true, Ordering::Relaxed) {
                app.open_wire();
            }
            if let Some(line) = typed.lock().expect("poisoned").take() {
                app.model.wire_broadcast.draft = line;
            }

            app.draw(ui);

            *seen.lock().expect("poisoned") = Seen {
                draft: app.model.wire_broadcast.draft.clone(),
                sending: app.model.wire_broadcast.sending,
                working_agents: app.model.wire_broadcast.working_agents,
                toasts: app
                    .model
                    .toasts
                    .iter()
                    .map(|toast| toast.text.clone())
                    .collect(),
            };
        })
}

/// A card in a column with an agent in a shell another process holds: one that is running,
/// so the agent reads as running, and that is no moon, so nothing typed reaches it.
fn add_card_with_an_agent(fixture: &Fixture, title: &str, column: &str) {
    let task_id = store::create_task(
        &fixture.root,
        title,
        &ColumnId::new(column),
        ColumnEnd::Bottom,
    )
    .expect("failed to create the card");
    let mut metadata = store::read_task(&fixture.root, &task_id).expect("failed to read the card");
    metadata.resources.push(TaskResource {
        id: "run".to_string(),
        kind: TaskResourceKind::Agent,
        agent: AgentKind::Claude,
        file_path: None,
        terminal_id: Some(format!("shell of {title}")),
        terminal_owner: Some(std::os::unix::process::parent_id()),
        agent_session_id: None,
        name: None,
        started_at_unix: 0,
        started_by_hook: None,
        for_review: None,
    });
    store::write_task(&fixture.root, &task_id, &metadata).expect("failed to write the card");
}

fn read_wire_on_disk(fixture: &Fixture) -> String {
    fs::read_to_string(fixture.root.join(wire_repo_path())).unwrap_or_default()
}

/// The wire's tab counts the agents a line would go to - the done card's is left out - and
/// `[send]` keeps the line on the wire signed by the person, clears the box, and names the
/// agent it could not reach.
#[test]
fn a_line_typed_under_the_wire_is_sent_to_the_working_agents_and_kept() {
    let fixture = Fixture::new("wire-broadcast");
    fixture.write("src/lib.rs", "pub fn one() {}\n");
    fixture.commit("Add the library");
    add_card_with_an_agent(&fixture, "Fix the races", "in_progress");
    add_card_with_an_agent(&fixture, "Bing bong", "done");

    let typed = Arc::new(Mutex::new(None));
    let seen = Arc::new(Mutex::new(Seen::default()));
    let mut harness = harness_on_the_wire(
        app_for(&fixture.root, ThemeMode::Dark),
        Arc::clone(&typed),
        Arc::clone(&seen),
    );

    let counted = settle(&mut harness, || {
        seen.lock().expect("poisoned").working_agents == Some(1)
    });
    assert!(
        counted,
        "expected one working agent, counted {:?}",
        seen.lock().expect("poisoned").working_agents
    );
    assert!(harness.query_by_label("1 working agent").is_some());

    *typed.lock().expect("poisoned") = Some("pull main before you continue".to_string());
    harness.run_steps(3);
    if let Ok(dir) = std::env::var("MOON_WIRE_SHOTS") {
        let image = harness.render().expect("the window could not be rendered");
        image
            .save(std::path::Path::new(&dir).join("wire-broadcast.png"))
            .expect("the screenshot could not be saved");
    }
    harness.get_by_label("[send]").click();

    let sent = settle(&mut harness, || {
        let seen = seen.lock().expect("poisoned");
        !seen.sending && seen.draft.is_empty()
    });
    let seen = seen.lock().expect("poisoned");
    assert!(sent, "the line stayed in the box; said {:?}", seen.toasts);
    assert!(
        read_wire_on_disk(&fixture).ends_with(" @you: pull main before you continue\n"),
        "the wire holds {:?}",
        read_wire_on_disk(&fixture)
    );
    assert!(
        seen.toasts
            .iter()
            .any(|toast| toast.contains("did not reach @fix-the-races")),
        "an agent no moon holds is named as unreached: {:?}",
        seen.toasts
    );
}
