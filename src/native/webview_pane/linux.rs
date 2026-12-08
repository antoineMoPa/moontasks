//! Load the desktop's WebKitGTK runtime on demand. Moon's winit window can host
//! a GTK child on X11, including XWayland when Moon itself is running on X11.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_uint, c_ulong, c_void},
    ptr::{self, NonNull},
    sync::OnceLock,
    time::Duration,
};

use anyhow::{Context, ensure};
use libloading::os::unix::{Library, RTLD_NOW};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::{Bounds, navigate_within_the_page};

type Object = *mut c_void;
const GTK_WINDOW_TOPLEVEL: c_int = 0;
const NAVIGATION_ACTION: c_int = 0;
const NEW_WINDOW_ACTION: c_int = 1;

#[repr(C)]
struct GtkAllocation {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
}

// The versioned soname works with a runtime-only installation. Keep the library
// loaded for the process lifetime because GTK registers global GObject types.
macro_rules! webkit_api {
    ($(fn $name:ident($($arg:ty),*) $(-> $result:ty)?;)*) => {
        struct WebKit {
            $( $name: unsafe extern "C" fn($($arg),*) $(-> $result)?, )*
        }

        impl WebKit {
            fn load() -> anyhow::Result<Self> {
                // GTK, GDK, and GLib symbols are available through WebKit's dependencies.
                let library = unsafe {
                    Library::open(Some("libwebkit2gtk-4.1.so.0"), RTLD_NOW | libc::RTLD_NODELETE)
                }?;
                Ok(Self {
                    $( $name: unsafe { *library.get(concat!(stringify!($name), "\0").as_bytes())? }, )*
                })
            }
        }
    };
}

type PolicyCallback = unsafe extern "C" fn(Object, Object, c_int, *const WebKit) -> c_int;

webkit_api! {
    fn gdk_set_allowed_backends(*const c_char);
    fn gtk_init_check(Object, Object) -> c_int;
    fn g_main_context_iteration(Object, c_int) -> c_int;
    fn gdk_display_get_default() -> Object;
    fn gdk_display_sync(Object);
    fn gdk_x11_window_foreign_new_for_display(Object, c_ulong) -> Object;
    fn g_object_unref(Object);
    fn gtk_window_new(c_int) -> Object;
    fn gtk_window_set_focus(Object, Object);
    fn gtk_window_set_decorated(Object, c_int);
    fn gtk_window_set_focus_on_map(Object, c_int);
    fn gtk_window_set_default_size(Object, c_int, c_int);
    fn gtk_container_add(Object, Object);
    fn gtk_widget_realize(Object);
    fn gtk_widget_get_window(Object) -> Object;
    fn gtk_widget_get_scale_factor(Object) -> c_int;
    fn gtk_widget_size_allocate(Object, *mut GtkAllocation);
    fn gtk_widget_show(Object);
    fn gtk_widget_hide(Object);
    fn gtk_widget_destroy(Object);
    fn gdk_window_reparent(Object, Object, c_int, c_int);
    fn gdk_window_ensure_native(Object) -> c_int;
    fn gdk_window_set_override_redirect(Object, c_int);
    fn gdk_window_move_resize(Object, c_int, c_int, c_int, c_int);
    fn webkit_web_context_new_ephemeral() -> Object;
    fn webkit_web_view_new_with_context(Object) -> Object;
    fn webkit_web_view_load_html(Object, *const c_char, *const c_char);
    fn webkit_web_view_is_loading(Object) -> c_int;
    fn webkit_web_view_get_estimated_load_progress(Object) -> f64;
    fn g_signal_connect_data(Object, *const c_char, PolicyCallback, *const WebKit, Object, c_uint) -> c_ulong;
    fn webkit_navigation_policy_decision_get_navigation_action(Object) -> Object;
    fn webkit_navigation_action_get_request(Object) -> Object;
    fn webkit_uri_request_get_uri(Object) -> *const c_char;
    fn webkit_policy_decision_ignore(Object);
}

pub(super) struct Platform {
    api: &'static WebKit,
    parent: NonNull<c_void>,
}

impl Platform {
    pub(super) fn new(window: &eframe::Frame) -> anyhow::Result<Self> {
        let handle = window
            .window_handle()
            .map_err(|error| anyhow::anyhow!("Could not get Moon's window handle: {error}"))?;
        let xid = match handle.as_raw() {
            RawWindowHandle::Xlib(handle) => handle.window,
            RawWindowHandle::Xcb(handle) => handle.window.get().into(),
            _ => anyhow::bail!("Embedded webviews on Linux require an X11 window."),
        };
        static WEBKIT: OnceLock<Result<WebKit, String>> = OnceLock::new();
        let api = WEBKIT
            .get_or_init(|| WebKit::load().map_err(|error| error.to_string()))
            .as_ref()
            .map_err(|error| anyhow::anyhow!("Could not load WebKitGTK 4.1: {error}"))?;

        // Use the same display backend as Moon even in an XWayland session.
        let parent = unsafe {
            (api.gdk_set_allowed_backends)(c"x11".as_ptr());
            ensure!(
                (api.gtk_init_check)(ptr::null_mut(), ptr::null_mut()) != 0,
                "Could not initialize GTK for X11."
            );
            (api.gdk_x11_window_foreign_new_for_display)((api.gdk_display_get_default)(), xid)
        };
        let parent =
            NonNull::new(parent).context("Could not attach WebKitGTK to Moon's window.")?;
        Ok(Self { api, parent })
    }

    pub(super) fn build(&self, markdown: bool, bounds: Bounds) -> anyhow::Result<View> {
        let api = self.api;
        // Give WebKit an ordinary GTK window for event handling. X11 sees it
        // as an unmanaged child of Moon's window.
        let window = unsafe { (api.gtk_window_new)(GTK_WINDOW_TOPLEVEL) };
        let mut view = View {
            api,
            window,
            webview: ptr::null_mut(),
            remap_after_first_load: markdown,
        };
        view.webview = unsafe {
            let context = (api.webkit_web_context_new_ephemeral)();
            let webview = (api.webkit_web_view_new_with_context)(context);
            (api.g_object_unref)(context);
            webview
        };
        ensure!(
            !view.webview.is_null(),
            "WebKitGTK could not create a view."
        );
        unsafe {
            (api.gtk_window_set_decorated)(window, 0);
            (api.gtk_window_set_focus_on_map)(window, 0);
            (api.gtk_container_add)(window, view.webview);
            (api.gtk_window_set_focus)(window, view.webview);
            (api.gtk_widget_show)(view.webview);
            (api.gtk_widget_realize)(window);
            let child = (api.gtk_widget_get_window)(window);
            (api.gdk_window_set_override_redirect)(child, 1);
            (api.gdk_window_reparent)(child, self.parent.as_ptr(), 0, 0);
            // WebKit normally shares the container's native window and relies on
            // GDK to redirect its pointer events. Give it its own X11 window so
            // wheel and drag input goes directly to WebKit inside Moon.
            (api.gtk_widget_realize)(view.webview);
            let input_window = (api.gtk_widget_get_window)(view.webview);
            ensure!(
                !input_window.is_null() && (api.gdk_window_ensure_native)(input_window) != 0,
                "Could not create the WebKitGTK input window."
            );
            if markdown {
                (api.g_signal_connect_data)(
                    view.webview,
                    c"decide-policy".as_ptr(),
                    markdown_navigation,
                    api,
                    ptr::null_mut(),
                    0,
                );
            }
        }
        view.set_bounds(bounds);
        Ok(view)
    }

    pub(super) fn pump(&self, ctx: &egui::Context, view_visible: bool) {
        // eframe owns the event loop. Service GTK on that same thread, with a
        // bounded drain so a busy page cannot hold up Moon's own input.
        for _ in 0..64 {
            if unsafe { (self.api.g_main_context_iteration)(ptr::null_mut(), 0) } == 0 {
                break;
            }
        }
        if view_visible {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}

impl Drop for Platform {
    fn drop(&mut self) {
        unsafe { (self.api.g_object_unref)(self.parent.as_ptr()) };
    }
}

pub(super) struct View {
    api: &'static WebKit,
    window: Object,
    webview: Object,
    remap_after_first_load: bool,
}

impl View {
    pub(super) fn set_bounds(&self, bounds: Bounds) {
        unsafe {
            let scale = (self.api.gtk_widget_get_scale_factor)(self.window).max(1);
            let window = (self.api.gtk_widget_get_window)(self.window);
            // Round inward when GTK is scaled so the child stays below the pane header.
            let x = (bounds.x + scale - 1).div_euclid(scale);
            let y = (bounds.y + scale - 1).div_euclid(scale);
            let right = (bounds.x + bounds.width).div_euclid(scale);
            let bottom = (bounds.y + bounds.height).div_euclid(scale);
            let mut allocation = GtkAllocation {
                x: 0,
                y: 0,
                width: (right - x).max(1),
                height: (bottom - y).max(1),
            };
            // An embedded X11 child has no window manager to negotiate its
            // size. Set both the native bounds and the GTK child allocation.
            (self.api.gtk_window_set_default_size)(
                self.window,
                allocation.width,
                allocation.height,
            );
            (self.api.gdk_window_move_resize)(window, x, y, allocation.width, allocation.height);
            (self.api.gtk_widget_size_allocate)(self.window, &mut allocation);
        }
    }

    pub(super) fn load_html(&self, html: &str) -> anyhow::Result<()> {
        // HTML parsers replace NUL with U+FFFD. Do the same before calling the C API.
        let html = match CString::new(html) {
            Ok(html) => html,
            Err(_) => CString::new(html.replace('\0', "\u{fffd}"))?,
        };
        unsafe { (self.api.webkit_web_view_load_html)(self.webview, html.as_ptr(), ptr::null()) };
        Ok(())
    }

    pub(super) fn set_visible(&self, visible: bool) -> anyhow::Result<()> {
        unsafe {
            if visible {
                (self.api.gtk_widget_show)(self.window);
                // The web process draws over a separate connection. Make the
                // child's first map and configure reach X11 before loading HTML.
                (self.api.gdk_display_sync)((self.api.gdk_display_get_default)());
            } else {
                (self.api.gtk_widget_hide)(self.window);
            }
        }
        Ok(())
    }

    /// Give the first loaded Markdown page the same native remap as Edit → Preview.
    /// The caller shows the child on the next frame if the pane is still in front.
    pub(super) fn hide_after_first_load(&mut self) -> bool {
        if !self.remap_after_first_load {
            return false;
        }
        unsafe {
            if (self.api.webkit_web_view_is_loading)(self.webview) != 0
                || (self.api.webkit_web_view_get_estimated_load_progress)(self.webview) < 1.0
            {
                return false;
            }
            (self.api.gtk_widget_hide)(self.window);
            (self.api.gdk_display_sync)((self.api.gdk_display_get_default)());
        }
        self.remap_after_first_load = false;
        true
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // The container owns the WebKit widget and its signal connections.
        unsafe { (self.api.gtk_widget_destroy)(self.window) };
    }
}

unsafe extern "C" fn markdown_navigation(
    _view: Object,
    decision: Object,
    kind: c_int,
    api: *const WebKit,
) -> c_int {
    // Navigation and new-window decisions carry a URI. Response decisions do not.
    if kind != NAVIGATION_ACTION && kind != NEW_WINDOW_ACTION {
        return 0;
    }
    unsafe {
        let api = &*api;
        let action = (api.webkit_navigation_policy_decision_get_navigation_action)(decision);
        let request = (api.webkit_navigation_action_get_request)(action);
        let uri = (api.webkit_uri_request_get_uri)(request);
        if !uri.is_null() && !navigate_within_the_page(&CStr::from_ptr(uri).to_string_lossy()) {
            (api.webkit_policy_decision_ignore)(decision);
            return 1;
        }
    }
    0
}
