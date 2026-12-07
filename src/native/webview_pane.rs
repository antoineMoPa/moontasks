//! Webview pane - shows an agent's visualization, or a markdown file's rendered page, in the
//! system's webview, WKWebView on macOS and WebKitGTK on Linux/X11.
//!
//! The page is not drawn by egui. A webview is a native view of its own, put in the window as
//! a child of the view eframe draws into, and laid over the pane: egui only keeps the room for
//! it. So the two halves of a pane meet once a frame, after the workspace is drawn - the pane
//! writes down the rect it was given, and [`App::place_webviews`] moves the webview onto it,
//! hides the ones whose pane was not drawn, and lets go of the ones whose pane is gone.
//!
//! A native view is drawn over the whole wgpu surface, whatever egui paints there after it.
//! That is why the webviews are hidden while the palette or the find bar is up: those are
//! drawn over the panes, and would be drawn under the page.
//!
//! The page is the visualization's - see [`crate::native::visualizations`] - or, on a file
//! tab showing its preview, the markdown file's - see `file_pane::markdown_page`. A webview is
//! only made once its page has arrived, and loads the page again each time a newer one does.

use std::{collections::HashMap, path::Path};

use egui::{Align2, FontId, Rect, Sense, Ui};
use egui_frames::PaneId;

use crate::native::{app::App, model::Model, panes::Pane, theme, widgets};

#[cfg(target_os = "linux")]
mod linux;

#[derive(Default)]
pub(crate) struct Webviews {
    drawn: HashMap<PaneId, Rect>,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    views: HashMap<PaneId, Result<PlacedView, String>>,
    #[cfg(target_os = "linux")]
    platform: Option<Result<linux::Platform, String>>,
    browser_pages: Option<tempfile::TempDir>,
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
struct PlacedView {
    #[cfg(target_os = "macos")]
    view: wry::WebView,
    #[cfg(target_os = "linux")]
    view: linux::View,
    bounds: Bounds,
    arrival: Option<u64>,
    visible: bool,
}

struct Shown<'a> {
    path: &'a str,
    html: &'a str,
    #[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
    arrival: u64,
    #[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
    markdown: bool,
}

fn page_for(model: &Model, pane_id: PaneId) -> Option<Shown<'_>> {
    match model.layout.pane(pane_id)? {
        Pane::Visualization { fragment_path } => {
            let page = model.visualizations.pages.get(fragment_path)?;
            Some(Shown {
                path: fragment_path,
                html: &page.html,
                arrival: page.arrival,
                markdown: false,
            })
        }
        Pane::File { .. } => {
            let editor = model.file_editors.get(&pane_id)?;
            let page = &editor.markdown_page;
            Some(Shown {
                path: &editor.file_path,
                html: page.html.as_deref()?,
                arrival: page.arrival,
                markdown: true,
            })
        }
        _ => None,
    }
}

impl Webviews {
    #[cfg(test)]
    pub(crate) fn read_room_reserved_for_test(&self, pane_id: PaneId) -> Option<Rect> {
        self.drawn.get(&pane_id).copied()
    }

    fn unavailable(&self, _pane_id: PaneId) -> Option<&str> {
        #[cfg(target_os = "linux")]
        if let Some(Err(error)) = &self.platform {
            return Some(error);
        }
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        return self
            .views
            .get(&_pane_id)
            .and_then(|view| view.as_ref().err().map(String::as_str));
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        Some("Embedded webviews are unavailable on this platform.")
    }

    fn open_in_browser(&mut self, page: Shown<'_>) -> anyhow::Result<()> {
        let dir = match &self.browser_pages {
            Some(dir) => dir,
            None => self
                .browser_pages
                .insert(tempfile::Builder::new().prefix("moon-preview-").tempdir()?),
        };
        let name = Path::new(page.path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        // A private directory holds the pages while the window is open. Keep separate files
        // for identically named previews from different paths.
        let path = dir.path().join(format!(
            "{name:.80}-{:016x}.html",
            super::model::hash_of(page.path)
        ));
        std::fs::write(&path, page.html)?;
        webbrowser::open(&path.to_string_lossy())?;
        Ok(())
    }
}

pub(crate) fn draw(app: &mut App, ui: &mut Ui, pane_id: PaneId) {
    reserve_room(app, ui, pane_id, "loading the visualization");
}

/// Keep the visible part of the pane below its header for the webview.
pub(crate) fn reserve_room(app: &mut App, ui: &mut Ui, pane_id: PaneId, waiting: &str) {
    if let Some(reason) = app.webviews.unavailable(pane_id) {
        let open = ui
            .vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(reason);
                if page_for(&app.model, pane_id).is_some() {
                    widgets::quiet_button(ui, "[open in browser]").clicked()
                } else {
                    ui.label(waiting);
                    false
                }
            })
            .inner;
        if open
            && let Some(page) = page_for(&app.model, pane_id)
            && let Err(error) = app.webviews.open_in_browser(page)
        {
            app.model
                .error(format!("could not open the preview: {error}"));
        }
        return;
    }

    let rect = ui.available_rect_before_wrap().intersect(ui.clip_rect());
    ui.allocate_rect(rect, Sense::hover());
    if rect.is_positive() {
        app.webviews.drawn.insert(pane_id, rect);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        waiting,
        FontId::proportional(theme::UI_SIZE),
        app.palette_of().muted,
    );
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl App {
    pub(crate) fn place_webviews(&mut self, window: &eframe::Frame, ctx: &egui::Context) {
        let drawn = std::mem::take(&mut self.webviews.drawn);
        let model = &self.model;
        let webviews = &mut self.webviews;
        webviews
            .views
            .retain(|pane_id, _| model.layout.pane(*pane_id).is_some());

        #[cfg(target_os = "linux")]
        if webviews.platform.is_none() && !drawn.is_empty() {
            webviews.platform =
                Some(linux::Platform::new(window).map_err(|error| error.to_string()));
            if matches!(webviews.platform, Some(Err(_))) {
                ctx.request_repaint();
            }
        }
        #[cfg(target_os = "linux")]
        let Some(Ok(platform)) = &webviews.platform else {
            return;
        };

        let covered = model.palette.is_open() || model.find.is_some();
        for (pane_id, placed) in &mut webviews.views {
            if let Ok(view) = placed
                && (covered || !drawn.contains_key(pane_id))
                && let Err(error) = view.set_visible(false)
            {
                *placed = Err(error.to_string());
                ctx.request_repaint();
            }
        }
        if !covered {
            for (pane_id, rect) in drawn {
                // A tab can be closed after its content was drawn earlier in the frame.
                let Some(page) = page_for(model, pane_id) else {
                    continue;
                };
                let bounds = Bounds::from_rect(rect, ctx.pixels_per_point());
                let placed = webviews.views.entry(pane_id).or_insert_with(|| {
                    #[cfg(target_os = "macos")]
                    let view = build_macos_view(window, &page, bounds);
                    #[cfg(target_os = "linux")]
                    let view = platform.build(page.markdown, bounds);
                    view.map(|view| PlacedView {
                        view,
                        bounds,
                        arrival: cfg!(target_os = "macos").then_some(page.arrival),
                        visible: false,
                    })
                    .map_err(|error| {
                        ctx.request_repaint();
                        format!("Could not open an embedded webview: {error}")
                    })
                });
                if let Ok(view) = placed
                    && let Err(error) = view.update(&page, bounds)
                {
                    *placed = Err(format!("Could not update the embedded webview: {error}"));
                    ctx.request_repaint();
                }
            }
        }
        #[cfg(target_os = "linux")]
        platform.pump(
            ctx,
            webviews
                .views
                .values()
                .any(|view| view.as_ref().is_ok_and(|view| view.visible)),
        );
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl PlacedView {
    fn set_visible(&mut self, visible: bool) -> anyhow::Result<()> {
        if self.visible != visible {
            self.view.set_visible(visible)?;
            self.visible = visible;
        }
        Ok(())
    }

    fn update(&mut self, page: &Shown<'_>, bounds: Bounds) -> anyhow::Result<()> {
        if self.bounds != bounds {
            #[cfg(target_os = "macos")]
            self.view.set_bounds(bounds.into())?;
            #[cfg(target_os = "linux")]
            self.view.set_bounds(bounds);
            self.bounds = bounds;
        }
        // Give the new document a visible surface at its final size before loading it.
        self.set_visible(true)?;
        if self.arrival != Some(page.arrival) {
            self.view.load_html(page.html)?;
            self.arrival = Some(page.arrival);
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn build_macos_view(
    window: &eframe::Frame,
    page: &Shown<'_>,
    bounds: Bounds,
) -> anyhow::Result<wry::WebView> {
    let mut builder = wry::WebViewBuilder::new();
    if page.markdown {
        builder = builder.with_navigation_handler(|url| navigate_within_the_page(&url));
    }
    Ok(builder
        .with_html(page.html)
        .with_accept_first_mouse(true)
        .with_bounds(bounds.into())
        .with_visible(false)
        .build_as_child(window)?)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn navigate_within_the_page(url: &str) -> bool {
    if url.starts_with("http://") || url.starts_with("https://") {
        let _ = webbrowser::open(url);
        return false;
    }
    true
}

/// Physical pixels relative to the top left of Moon's window.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Bounds {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl Bounds {
    fn from_rect(rect: Rect, pixels_per_point: f32) -> Self {
        let x = (rect.min.x * pixels_per_point).round() as i32;
        let y = (rect.min.y * pixels_per_point).round() as i32;
        Self {
            x,
            y,
            width: ((rect.max.x * pixels_per_point).round() as i32 - x).max(1),
            height: ((rect.max.y * pixels_per_point).round() as i32 - y).max(1),
        }
    }
}

#[cfg(target_os = "macos")]
impl From<Bounds> for wry::Rect {
    fn from(bounds: Bounds) -> Self {
        Self {
            position: wry::dpi::PhysicalPosition::new(bounds.x, bounds.y).into(),
            size: wry::dpi::PhysicalSize::new(bounds.width as u32, bounds.height as u32).into(),
        }
    }
}
