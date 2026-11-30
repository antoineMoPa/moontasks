//! A hook's run read from its editor without starting it again, and an editor with unsaved
//! edits that asks before it lets them go.

use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable as _;

use super::{
    board_hooks::{HookedBoard, QA_HOOK, hooked_board, leave_a_screenshot},
    click_at, seeded_fixture, settle, type_letter,
};

fn open_the_editor(board: &mut HookedBoard) {
    let seen = board.seen.clone();
    assert!(
        settle(&mut board.harness, || {
            let seen = seen.lock().expect("poisoned");
            seen.hooks_read && seen.pill.is_some_and(|pill| pill.is_positive())
        }),
        "the column's hook never showed as a pill"
    );
    board.harness.run_steps(3);
    let pill = seen.lock().expect("poisoned").pill.expect("drawn");
    click_at(&mut board.harness, pill.center());
    assert!(
        settle(&mut board.harness, || seen
            .lock()
            .expect("poisoned")
            .editor_open),
        "the pill did not open its editor"
    );
    board.harness.run_steps(3);
}

fn is_editor_open(board: &HookedBoard) -> bool {
    board.seen.lock().expect("poisoned").editor_open
}

fn press_escape(board: &mut HookedBoard) {
    board.harness.key_press(egui::Key::Escape);
    board.harness.run_steps(3);
}

fn renders() -> bool {
    std::env::var("MOON_HOOKS_SHOTS").is_ok()
}

#[test]
fn a_hooks_editor_with_unsaved_edits_asks_before_it_closes() {
    let fixture = seeded_fixture("hooks-unsaved");
    let written = "---\nstart: claude\n---\nRun the tests.\n";
    fixture.write(QA_HOOK, written);
    let mut board = hooked_board(&fixture.root, renders());

    // Nothing edited: it closes without a word.
    open_the_editor(&mut board);
    press_escape(&mut board);
    assert!(!is_editor_open(&board), "an unedited editor asked");

    open_the_editor(&mut board);
    type_letter(&mut board.harness, egui::Key::Exclamationmark, "!");
    press_escape(&mut board);
    assert!(is_editor_open(&board), "Escape dropped the edits");
    leave_a_screenshot(&mut board.harness, "hook-editor-unsaved");
    assert!(board.harness.query_by_label("unsaved changes").is_some());

    board.harness.get_by_label("[keep editing]").click();
    board.harness.run_steps(3);
    assert!(is_editor_open(&board));
    assert!(board.harness.query_by_label("[discard]").is_none());

    // A click elsewhere asks too, and so does the editor's own pill.
    click_at(&mut board.harness, egui::pos2(300.0, 600.0));
    board.harness.run_steps(3);
    assert!(
        is_editor_open(&board),
        "a click elsewhere dropped the edits"
    );
    assert!(board.harness.query_by_label("[discard]").is_some());
    press_escape(&mut board);
    assert!(is_editor_open(&board), "Escape is keeping the edits");
    assert!(board.harness.query_by_label("[discard]").is_none());
    let pill = board.seen.lock().expect("poisoned").pill.expect("drawn");
    click_at(&mut board.harness, pill.center());
    board.harness.run_steps(3);
    assert!(is_editor_open(&board), "the pill dropped the edits");

    board.harness.get_by_label("[discard]").click();
    board.harness.run_steps(3);
    assert!(!is_editor_open(&board), "discarding did not close it");
    assert_eq!(
        std::fs::read_to_string(fixture.root.join(QA_HOOK)).unwrap(),
        written
    );
}

/// A harness's command is gone as soon as it ends, between two of the runner's looks: what it
/// printed is still in its hook's past sessions, and opens in a tab.
#[test]
fn what_an_ended_hook_command_printed_is_viewed_without_running_it_again() {
    let fixture = seeded_fixture("hooks-trace");
    fixture.write(QA_HOOK, "---\nstart: noter\n---\nSay it.\n");
    crate::settings::store(&crate::settings::Settings {
        harnesses: vec![crate::harnesses::Harness {
            name: "noter".to_string(),
            command: "echo ran >> {repo}/runs.txt; echo printed-by-$((40+2))".to_string(),
        }],
        ..Default::default()
    })
    .expect("the settings could not be written");
    fixture.write(
        ".moontasks/hooked-card-4444/metadata.json",
        "{\n  \"title\": \"Hooked card\",\n  \"status\": \"in_progress\",\n  \
         \"created_at_unix\": 1700000003,\n  \"resources\": []\n}\n",
    );
    let mut board = hooked_board(&fixture.root, renders());
    let seen = board.seen.clone();
    assert!(settle(&mut board.harness, || seen
        .lock()
        .expect("poisoned")
        .hooked_column_cards
        == 1));
    open_the_editor(&mut board);
    board.harness.get_by_label("[run now]").click();

    let outputs = fixture.root.join(".moontasks/hooks/outputs");
    let find_output = || {
        std::fs::read_dir(&outputs)
            .ok()?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|e| e == "txt"))
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline && find_output().is_none() {
        board.harness.step();
        std::thread::sleep(Duration::from_millis(50));
    }
    let output = find_output().expect("nothing was kept of the run");
    assert!(
        std::fs::read_to_string(&output)
            .unwrap()
            .contains("printed-by-42"),
        "the output was not kept"
    );

    // Starting it opened its tab; the editor is still on the board.
    for _ in 0..100 {
        board.harness.step();
        std::thread::sleep(Duration::from_millis(20));
    }
    if !is_editor_open(&board) {
        open_the_editor(&mut board);
    }
    leave_a_screenshot(&mut board.harness, "hook-editor-view");
    board.harness.get_by_label("view").click();
    assert!(
        settle(&mut board.harness, || seen
            .lock()
            .expect("poisoned")
            .open_files
            .iter()
            .any(|file| file.contains("hooks/outputs/"))),
        "view did not open what it printed: {:?}",
        seen.lock().expect("poisoned").editor_error
    );
    for _ in 0..50 {
        board.harness.step();
        std::thread::sleep(Duration::from_millis(20));
    }
    leave_a_screenshot(&mut board.harness, "hook-run-viewed");
    // The log is there without the file tree, which its button still brings up.
    assert!(board.harness.query_by_label("FILES").is_none());
    board.harness.get_by_label("[files]").click();
    board.harness.run_steps(3);
    assert!(board.harness.query_by_label("FILES").is_some());
    board.harness.get_by_label("[hide files]").click();
    board.harness.run_steps(3);
    assert!(board.harness.query_by_label("FILES").is_none());
    assert!(
        seen.lock().expect("poisoned").file_tree_shown,
        "the other file tabs lost their tree"
    );
    assert!(!is_editor_open(&board), "the editor stands over the tab");
    assert_eq!(
        std::fs::read_to_string(fixture.root.join("runs.txt")).unwrap(),
        "ran\n",
        "viewing ran it again"
    );
}
