use egui::{
    Align, Button, CursorIcon, KeyboardShortcut, Label, Layout, MenuBar, PointerButton, Rect,
    ResizeDirection, Sense, Ui, ViewportCommand, WidgetInfo, WidgetType, pos2, vec2,
};

use super::MenuAction;
use crate::{
    cli::{Frame, NEW_WINDOW_FRAMES},
    native::{
        bindings::{self, Action},
        theme::Palette,
    },
    project::{ProjectCommand, ProjectConfig},
};

pub(crate) fn draw_bar(
    ui: &mut Ui,
    frame: Frame,
    title: &str,
    project: Option<&ProjectConfig>,
    palette: &Palette,
) -> Vec<MenuAction> {
    let mut picked = Vec::new();
    let mut item = |ui: &mut Ui, title: &str, action, shortcut: Option<Action>| {
        let mut button = Button::new(title);
        if let Some([press]) = shortcut.and_then(bindings::chord_of) {
            button = button.shortcut_text(
                ui.ctx()
                    .format_shortcut(&KeyboardShortcut::new(press.mods, press.key)),
            );
        }
        if ui.add(button).clicked() {
            picked.push(action);
            ui.close();
        }
    };

    egui::Panel::top("moontasks-menu-bar")
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(palette.header_bg)
                .inner_margin(egui::Margin::symmetric(8, 3)),
        )
        .show(ui, |ui| {
            MenuBar::new().ui(ui, |ui| {
                if project.is_some() {
                    ui.menu_button("File", |ui| {
                        item(ui, "New File", MenuAction::NewFile, None);
                        item(ui, "Open File…", MenuAction::OpenFile, None);
                        ui.separator();
                        item(
                            ui,
                            "Find File…",
                            MenuAction::FindFile,
                            Some(Action::FindFile),
                        );
                        item(
                            ui,
                            "Search Contents…",
                            MenuAction::SearchContent,
                            Some(Action::SearchContent),
                        );
                    });
                }
                ui.menu_button("View", |ui| {
                    if project.is_some() {
                        item(
                            ui,
                            "Command Palette",
                            MenuAction::OpenCommandPalette,
                            Some(Action::OpenPalette),
                        );
                    }
                    item(
                        ui,
                        "Switch Light and Dark",
                        MenuAction::ToggleTheme,
                        Some(Action::ToggleTheme),
                    );
                });
                if let Some(project) = project {
                    ui.menu_button("Project", |ui| {
                        item(ui, "Switch Project…", MenuAction::SwitchProject, None);
                        for target in &project.targets {
                            ui.menu_button(&target.name, |ui| {
                                for which in ProjectCommand::ALL {
                                    if target.line(which).is_some() {
                                        item(
                                            ui,
                                            &which.menu_label(),
                                            MenuAction::RunProject {
                                                target: target.name.clone(),
                                                which,
                                            },
                                            None,
                                        );
                                    }
                                }
                            });
                        }
                        ui.separator();
                        item(ui, "Project Settings…", MenuAction::OpenProject, None);
                    });
                    ui.menu_button("Tools", |ui| {
                        item(
                            ui,
                            "Review",
                            MenuAction::OpenReview,
                            Some(Action::OpenReview),
                        );
                        item(ui, "Tasks", MenuAction::OpenTasks, None);
                        item(ui, "Work Log", MenuAction::OpenWorkLog, None);
                        item(ui, "Wire", MenuAction::OpenWire, None);
                        item(
                            ui,
                            "Submodule Status",
                            MenuAction::OpenSubmodules,
                            Some(Action::OpenSubmodules),
                        );
                        ui.separator();
                        item(ui, "Generate Pass Key", MenuAction::GeneratePassKey, None);
                        item(ui, "Users", MenuAction::OpenUsers, None);
                        ui.separator();
                        item(ui, "Settings…", MenuAction::OpenSettings, None);
                        item(
                            ui,
                            "Install Desktop Launchers",
                            MenuAction::InstallLaunchers,
                            None,
                        );
                    });
                }
                ui.menu_button("Window", |ui| {
                    for offered in NEW_WINDOW_FRAMES {
                        item(
                            ui,
                            &format!("New {} Window", offered.display_name()),
                            MenuAction::NewWindow(*offered),
                            (*offered == frame).then_some(Action::NewWindow),
                        );
                    }
                    ui.separator();
                    if project.is_some() {
                        item(ui, "Restart", MenuAction::RestartWindow, None);
                        item(
                            ui,
                            "New Terminal Tab",
                            MenuAction::NewTab,
                            Some(Action::NewShellTab),
                        );
                    }
                    let close = if project.is_some() {
                        "Close Tab"
                    } else {
                        "Close Window"
                    };
                    item(ui, close, MenuAction::CloseTab, Some(Action::CloseTab));
                    ui.separator();
                    let fullscreen = ui.input(|input| input.viewport().fullscreen.unwrap_or(false));
                    let label = if fullscreen {
                        "Exit Full Screen"
                    } else {
                        "Enter Full Screen"
                    };
                    if ui.button(label).clicked() {
                        ui.ctx()
                            .send_viewport_cmd(ViewportCommand::Fullscreen(!fullscreen));
                        ui.close();
                    }
                    if project.is_some() {
                        ui.separator();
                        item(ui, "Uninstall moon", MenuAction::UninstallMoon, None);
                    }
                });
                window_controls(ui, title);
            });
        });
    picked
}

fn window_controls(ui: &mut Ui, title: &str) {
    let (maximized, fullscreen) = ui.input(|input| {
        let viewport = input.viewport();
        (
            viewport.maximized.unwrap_or(false),
            viewport.fullscreen.unwrap_or(false),
        )
    });
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let button_size = vec2(28.0, ui.spacing().interact_size.y);
        let (size_icon, size_label, size_command) = if fullscreen {
            ("▣", "Exit Full Screen", ViewportCommand::Fullscreen(false))
        } else if maximized {
            ("▣", "Restore", ViewportCommand::Maximized(false))
        } else {
            ("□", "Maximize", ViewportCommand::Maximized(true))
        };
        for (icon, label, command) in [
            ("×", "Close Window", ViewportCommand::Close),
            (size_icon, size_label, size_command.clone()),
            ("−", "Minimize", ViewportCommand::Minimized(true)),
        ] {
            let response = ui
                .add_sized(button_size, Button::new(icon).frame(false))
                .on_hover_text(label);
            response
                .widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
            if response.clicked() {
                ui.ctx().send_viewport_cmd(command);
            }
        }
        let title = ui.add_sized(
            vec2(ui.available_width(), button_size.y),
            Label::new(title)
                .truncate()
                .selectable(false)
                .halign(Align::Center)
                .sense(Sense::click_and_drag()),
        );
        if title.double_clicked() {
            ui.ctx().send_viewport_cmd(size_command);
        } else if title.drag_started_by(PointerButton::Primary) && !fullscreen {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
    });
}

pub(crate) fn resize_window(ui: &mut Ui) {
    if ui.input(|input| {
        let viewport = input.viewport();
        viewport.maximized.unwrap_or(false) || viewport.fullscreen.unwrap_or(false)
    }) {
        return;
    }

    let outer = ui.ctx().viewport_rect();
    let inner = outer.shrink(5.0);
    let x = [outer.left(), inner.left(), inner.right(), outer.right()];
    let y = [outer.top(), inner.top(), inner.bottom(), outer.bottom()];
    for (col, row, direction, cursor) in [
        (
            0,
            0,
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNorthWest,
        ),
        (1, 0, ResizeDirection::North, CursorIcon::ResizeNorth),
        (
            2,
            0,
            ResizeDirection::NorthEast,
            CursorIcon::ResizeNorthEast,
        ),
        (0, 1, ResizeDirection::West, CursorIcon::ResizeWest),
        (2, 1, ResizeDirection::East, CursorIcon::ResizeEast),
        (
            0,
            2,
            ResizeDirection::SouthWest,
            CursorIcon::ResizeSouthWest,
        ),
        (1, 2, ResizeDirection::South, CursorIcon::ResizeSouth),
        (
            2,
            2,
            ResizeDirection::SouthEast,
            CursorIcon::ResizeSouthEast,
        ),
    ] {
        let rect = Rect::from_min_max(pos2(x[col], y[row]), pos2(x[col + 1], y[row + 1]));
        let response = ui
            .interact(
                rect,
                ui.id().with(("window-resize", col, row)),
                Sense::drag(),
            )
            .on_hover_cursor(cursor);
        if response.drag_started_by(PointerButton::Primary) {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}
