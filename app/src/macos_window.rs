use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

static PENDING_OPEN_FILES: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
static REPAINT_CTX: OnceLock<Mutex<Option<eframe::egui::Context>>> = OnceLock::new();

pub fn register_repaint_ctx(ctx: &eframe::egui::Context) {
    let lock = REPAINT_CTX.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(ctx.clone());
    }
}

#[cfg_attr(test, allow(dead_code))]
pub fn push_open_file(path: PathBuf) {
    let lock = PENDING_OPEN_FILES.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = lock.lock() {
        guard.push(path);
    }
    if let Some(ctx_lock) = REPAINT_CTX.get() {
        if let Ok(guard) = ctx_lock.lock() {
            if let Some(ctx) = guard.as_ref() {
                ctx.request_repaint();
            }
        }
    }
}

pub fn take_pending_open_files() -> Vec<PathBuf> {
    let Some(lock) = PENDING_OPEN_FILES.get() else {
        return Vec::new();
    };
    let Ok(mut guard) = lock.lock() else {
        return Vec::new();
    };
    std::mem::take(&mut *guard)
}

pub fn decode_file_url(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(b) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let decoded = String::from_utf8(out).ok()?;
    (!decoded.is_empty()).then(|| PathBuf::from(decoded))
}

pub const TRAFFIC_LIGHT_X0: f64 = 20.0;
pub const TRAFFIC_LIGHT_DX: f64 = 20.0;
pub const TRAFFIC_LIGHT_CENTER_Y: f64 = 22.0;
pub const TITLEBAR_H: f64 = 44.0;
#[allow(dead_code)]
pub const TITLEBAR_W: f64 = 92.0;

static WINDOW_CORNER_RADIUS: AtomicU32 = AtomicU32::new(
    if cfg!(target_os = "macos") { 16.0_f32 } else { 10.0_f32 }.to_bits(),
);

// Kept as a design primitive: `WINDOW_CORNER_RADIUS` is refreshed from the live
// NSWindow (see `patch_traffic_lights`), so a future concentric inset can use the
// real radius without re-plumbing. Nothing consumes it today.
#[allow(dead_code)]
pub fn concentric_radius(outer_window_radius: f32, inset: f32) -> f32 {
    (outer_window_radius - inset).clamp(6.0, 20.0)
}

#[allow(dead_code)]
pub fn window_corner_radius() -> f32 {
    f32::from_bits(WINDOW_CORNER_RADIUS.load(Ordering::Relaxed))
}

#[allow(dead_code)]
pub fn sidebar_corner_radius(inset: f32) -> f32 {
    concentric_radius(window_corner_radius(), inset)
}

pub fn button_origin_y(titlebar_h: f64, btn_h: f64, flipped: bool) -> f64 {
    if flipped {
        TRAFFIC_LIGHT_CENTER_Y - btn_h * 0.5
    } else {
        titlebar_h - TRAFFIC_LIGHT_CENTER_Y - btn_h * 0.5
    }
}

pub fn app_menu_item_title(action: &str, app_name: &str) -> Option<String> {
    match action {
        "orderFrontStandardAboutPanel:" => Some(format!("关于 {app_name}")),
        "hide:" => Some(format!("隐藏 {app_name}")),
        "hideOtherApplications:" => Some("隐藏其他".into()),
        "unhideAllApplications:" => Some("全部显示".into()),
        "terminate:" => Some(format!("退出 {app_name}")),
        _ => None,
    }
}

#[cfg(all(target_os = "macos", not(test)))]
mod cocoa {
    use std::ffi::{c_char, c_void, CStr, CString};

    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct NSPoint {
        pub x: f64,
        pub y: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct NSSize {
        pub width: f64,
        pub height: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct NSRect {
        pub origin: NSPoint,
        pub size: NSSize,
    }

    pub type Id = *mut c_void;
    pub type Sel = *mut c_void;

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn objc_allocateClassPair(superclass: Id, name: *const c_char, extra_bytes: usize) -> Id;
        fn objc_registerClassPair(cls: Id);
        fn class_addMethod(cls: Id, name: Sel, imp: *const c_void, types: *const c_char) -> i8;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn sel_getName(sel: Sel) -> *const c_char;
        fn objc_msgSend();
        #[cfg(target_arch = "x86_64")]
        fn objc_msgSend_stret();
        #[cfg(target_arch = "x86_64")]
        fn objc_msgSend_fpret();
    }

    #[inline]
    pub unsafe fn class(name: &CStr) -> Id {
        objc_getClass(name.as_ptr())
    }

    #[inline]
    pub unsafe fn sel(name: &[u8]) -> Sel {
        sel_registerName(name.as_ptr().cast())
    }

    #[inline]
    pub unsafe fn sel_name(s: Sel) -> &'static str {
        if s.is_null() {
            return "";
        }
        CStr::from_ptr(sel_getName(s)).to_str().unwrap_or("")
    }

    #[inline]
    pub unsafe fn new_class(superclass: Id, name: &CStr) -> Id {
        objc_allocateClassPair(superclass, name.as_ptr(), 0)
    }

    #[inline]
    pub unsafe fn register_class(cls: Id) {
        objc_registerClassPair(cls);
    }

    #[inline]
    pub unsafe fn add_method(cls: Id, name: Sel, imp: *const c_void, types: &CStr) {
        class_addMethod(cls, name, imp, types.as_ptr());
    }

    #[inline]
    pub unsafe fn msg_id(obj: Id, s: Sel) -> Id {
        let f: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s)
    }

    #[inline]
    pub unsafe fn msg_sel(obj: Id, s: Sel) -> Sel {
        let f: unsafe extern "C" fn(Id, Sel) -> Sel = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s)
    }

    #[inline]
    pub unsafe fn msg_usize(obj: Id, s: Sel) -> usize {
        let f: unsafe extern "C" fn(Id, Sel) -> usize = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s)
    }

    #[inline]
    pub unsafe fn msg_id_usize(obj: Id, s: Sel, arg: usize) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, usize) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, arg)
    }

    #[inline]
    pub unsafe fn msg_id_ptr(obj: Id, s: Sel, arg: *const c_char) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, arg)
    }

    #[inline]
    pub unsafe fn msg_id_id(obj: Id, s: Sel, arg: Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, arg)
    }

    #[inline]
    pub unsafe fn msg_void_id(obj: Id, s: Sel, arg: Id) {
        let f: unsafe extern "C" fn(Id, Sel, Id) = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, arg);
    }

    #[inline]
    pub unsafe fn msg_bool(obj: Id, s: Sel) -> bool {
        let f: unsafe extern "C" fn(Id, Sel) -> i8 = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s) != 0
    }

    #[inline]
    pub unsafe fn msg_responds(obj: Id, s: Sel, query: Sel) -> bool {
        let f: unsafe extern "C" fn(Id, Sel, Sel) -> i8 = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, query) != 0
    }

    #[inline]
    pub unsafe fn msg_f64(obj: Id, s: Sel) -> f64 {
        #[cfg(target_arch = "aarch64")]
        {
            let f: unsafe extern "C" fn(Id, Sel) -> f64 = std::mem::transmute(objc_msgSend as *const c_void);
            f(obj, s)
        }
        #[cfg(target_arch = "x86_64")]
        {
            let f: unsafe extern "C" fn(Id, Sel) -> f64 = std::mem::transmute(objc_msgSend_fpret as *const c_void);
            f(obj, s)
        }
    }

    #[inline]
    pub unsafe fn msg_rect(obj: Id, s: Sel) -> NSRect {
        #[cfg(target_arch = "aarch64")]
        {
            let f: unsafe extern "C" fn(Id, Sel) -> NSRect = std::mem::transmute(objc_msgSend as *const c_void);
            f(obj, s)
        }
        #[cfg(target_arch = "x86_64")]
        {
            let f: unsafe extern "C" fn(*mut NSRect, Id, Sel) = std::mem::transmute(objc_msgSend_stret as *const c_void);
            let mut out = NSRect {
                origin: NSPoint { x: 0.0, y: 0.0 },
                size: NSSize { width: 0.0, height: 0.0 },
            };
            f(&mut out, obj, s);
            out
        }
    }

    #[inline]
    pub unsafe fn msg_set_rect(obj: Id, s: Sel, rect: NSRect) {
        let f: unsafe extern "C" fn(Id, Sel, NSRect) = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, rect);
    }

    #[inline]
    pub unsafe fn msg_set_point(obj: Id, s: Sel, pt: NSPoint) {
        let f: unsafe extern "C" fn(Id, Sel, NSPoint) = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, pt);
    }

    #[inline]
    pub unsafe fn msg_isize(obj: Id, s: Sel) -> isize {
        let f: unsafe extern "C" fn(Id, Sel) -> isize = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s)
    }

    #[inline]
    pub unsafe fn msg_ptr(obj: Id, s: Sel) -> *const c_void {
        let f: unsafe extern "C" fn(Id, Sel) -> *const c_void = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s)
    }

    #[inline]
    pub unsafe fn msg_id_u32(obj: Id, s: Sel, arg: u32) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, u32) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, arg)
    }

    #[inline]
    pub unsafe fn msg_id_isize(obj: Id, s: Sel, arg: isize) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, isize) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, arg)
    }

    #[inline]
    pub unsafe fn msg_void_id_sel_u32_u32(obj: Id, s: Sel, target: Id, action: Sel, class_id: u32, event_id: u32) {
        let f: unsafe extern "C" fn(Id, Sel, Id, Sel, u32, u32) = std::mem::transmute(objc_msgSend as *const c_void);
        f(obj, s, target, action, class_id, event_id);
    }

    pub unsafe fn ns_string(text: &str) -> Id {
        let Ok(cstr) = CString::new(text) else {
            return std::ptr::null_mut();
        };
        let cls = class(c"NSString");
        if cls.is_null() {
            return std::ptr::null_mut();
        }
        msg_id_ptr(cls, sel(b"stringWithUTF8String:\0"), cstr.as_ptr())
    }
}

#[cfg(all(target_os = "macos", not(test)))]
pub fn position_traffic_lights() {
    use cocoa::*;
    unsafe {
        let cls = class(c"NSApplication");
        if cls.is_null() {
            return;
        }
        let app = msg_id(cls, sel(b"sharedApplication\0"));
        if app.is_null() {
            return;
        }
        let windows = msg_id(app, sel(b"windows\0"));
        if windows.is_null() {
            return;
        }
        let count = msg_usize(windows, sel(b"count\0"));
        let sel_obj_at = sel(b"objectAtIndex:\0");
        let sel_style_mask = sel(b"styleMask\0");
        let sel_std_btn = sel(b"standardWindowButton:\0");
        let sel_superview = sel(b"superview\0");
        let sel_frame = sel(b"frame\0");
        let sel_is_flipped = sel(b"isFlipped\0");
        let sel_set_frame = sel(b"setFrame:\0");
        let sel_set_origin = sel(b"setFrameOrigin:\0");
        let sel_responds = sel(b"respondsToSelector:\0");
        let sel_corner_radius = sel(b"cornerRadius\0");

        const FULLSIZE_CONTENT_VIEW: usize = 1 << 15;
        const FULLSCREEN: usize = 1 << 14;

        for idx in 0..count {
            let win = msg_id_usize(windows, sel_obj_at, idx);
            if win.is_null() {
                continue;
            }
            let mask = msg_usize(win, sel_style_mask);
            if (mask & FULLSIZE_CONTENT_VIEW) == 0 || (mask & FULLSCREEN) != 0 {
                continue;
            }
            let close = msg_id_usize(win, sel_std_btn, 0);
            let mini = msg_id_usize(win, sel_std_btn, 1);
            let zoom = msg_id_usize(win, sel_std_btn, 2);
            if close.is_null() || mini.is_null() || zoom.is_null() {
                continue;
            }
            let titlebar_view = msg_id(close, sel_superview);
            if titlebar_view.is_null() {
                continue;
            }
            let titlebar_container = msg_id(titlebar_view, sel_superview);
            if titlebar_container.is_null() {
                continue;
            }
            let theme_frame = msg_id(titlebar_container, sel_superview);
            if theme_frame.is_null() {
                continue;
            }
            if msg_responds(theme_frame, sel_responds, sel_corner_radius) {
                let r = msg_f64(theme_frame, sel_corner_radius);
                if r.is_finite() && (4.0..=40.0).contains(&r) {
                    WINDOW_CORNER_RADIUS.store((r as f32).to_bits(), Ordering::Relaxed);
                }
            }
            let theme_rect = msg_rect(theme_frame, sel_frame);
            let theme_flipped = msg_bool(theme_frame, sel_is_flipped);
            let container_y = if theme_flipped {
                0.0
            } else {
                (theme_rect.size.height - TITLEBAR_H).max(0.0)
            };
            let cur_container = msg_rect(titlebar_container, sel_frame);
            if (cur_container.origin.x - 0.0).abs() > 0.25
                || (cur_container.origin.y - container_y).abs() > 0.25
                || (cur_container.size.width - TITLEBAR_W).abs() > 0.25
                || (cur_container.size.height - TITLEBAR_H).abs() > 0.25
            {
                msg_set_rect(
                    titlebar_container,
                    sel_set_frame,
                    NSRect {
                        origin: NSPoint { x: 0.0, y: container_y },
                        size: NSSize { width: TITLEBAR_W, height: TITLEBAR_H },
                    },
                );
            }
            let cur_tb = msg_rect(titlebar_view, sel_frame);
            if (cur_tb.origin.x - 0.0).abs() > 0.25
                || (cur_tb.origin.y - 0.0).abs() > 0.25
                || (cur_tb.size.width - TITLEBAR_W).abs() > 0.25
                || (cur_tb.size.height - TITLEBAR_H).abs() > 0.25
            {
                msg_set_rect(
                    titlebar_view,
                    sel_set_frame,
                    NSRect {
                        origin: NSPoint { x: 0.0, y: 0.0 },
                        size: NSSize { width: TITLEBAR_W, height: TITLEBAR_H },
                    },
                );
            }
            let tb_flipped = msg_bool(titlebar_view, sel_is_flipped);
            for (i, btn) in [close, mini, zoom].into_iter().enumerate() {
                let b_rect = msg_rect(btn, sel_frame);
                let x = TRAFFIC_LIGHT_X0 + (i as f64) * TRAFFIC_LIGHT_DX;
                let y = button_origin_y(TITLEBAR_H, b_rect.size.height, tb_flipped);
                if (b_rect.origin.x - x).abs() > 0.25 || (b_rect.origin.y - y).abs() > 0.25 {
                    msg_set_point(btn, sel_set_origin, NSPoint { x, y });
                }
            }
        }
    }
}

#[cfg(all(target_os = "macos", not(test)))]
pub fn configure_app_menu(app_name: &str) {
    use cocoa::*;
    unsafe {
        let cls = class(c"NSApplication");
        if cls.is_null() {
            return;
        }
        let app = msg_id(cls, sel(b"sharedApplication\0"));
        if app.is_null() {
            return;
        }
        let main_menu = msg_id(app, sel(b"mainMenu\0"));
        if main_menu.is_null() {
            return;
        }
        let count = msg_usize(main_menu, sel(b"numberOfItems\0"));
        if count == 0 {
            return;
        }
        let app_menu_item = msg_id_usize(main_menu, sel(b"itemAtIndex:\0"), 0);
        if app_menu_item.is_null() {
            return;
        }
        let ns_name = ns_string(app_name);
        let sel_set_title = sel(b"setTitle:\0");
        if !ns_name.is_null() {
            msg_void_id(app_menu_item, sel_set_title, ns_name);
        }
        let app_menu = msg_id(app_menu_item, sel(b"submenu\0"));
        if app_menu.is_null() {
            return;
        }
        if !ns_name.is_null() {
            msg_void_id(app_menu, sel_set_title, ns_name);
        }
        let sub_count = msg_usize(app_menu, sel(b"numberOfItems\0"));
        let sel_item_at = sel(b"itemAtIndex:\0");
        let sel_action = sel(b"action\0");
        for i in 0..sub_count {
            let item = msg_id_usize(app_menu, sel_item_at, i);
            if item.is_null() {
                continue;
            }
            let act = sel_name(msg_sel(item, sel_action));
            if let Some(title) = app_menu_item_title(act, app_name) {
                let ns_title = ns_string(&title);
                if !ns_title.is_null() {
                    msg_void_id(item, sel_set_title, ns_title);
                }
            }
        }
    }
}

#[cfg(all(target_os = "macos", not(test)))]
pub fn sync_dev_dock_icon() {
    use cocoa::*;
    let Ok(exe) = std::env::current_exe() else { return; };
    if exe.to_string_lossy().contains(".app/Contents/MacOS/") {
        return;
    }
    let Some(app_bundle) = exe
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|p| p.join("MindCraft.app"))
        .filter(|p| p.is_dir())
    else {
        return;
    };
    let Some(path_str) = app_bundle.to_str() else { return; };
    unsafe {
        let ws_cls = class(c"NSWorkspace");
        let app_cls = class(c"NSApplication");
        if ws_cls.is_null() || app_cls.is_null() {
            return;
        }
        let ws = msg_id(ws_cls, sel(b"sharedWorkspace\0"));
        let app = msg_id(app_cls, sel(b"sharedApplication\0"));
        let ns_path = ns_string(path_str);
        if ws.is_null() || app.is_null() || ns_path.is_null() {
            return;
        }
        let icon = msg_id_id(ws, sel(b"iconForFile:\0"), ns_path);
        if !icon.is_null() {
            msg_void_id(app, sel(b"setApplicationIconImage:\0"), icon);
        }
    }
}

#[cfg(all(target_os = "macos", not(test)))]
pub fn install_open_file_handler() {
    use cocoa::*;
    use std::sync::Once;

    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        unsafe extern "C" fn extract_descriptor(desc: Id) {
            if desc.is_null() {
                return;
            }
            const TYPE_FILE_URL: u32 = 0x6675_726c;
            let furl = msg_id_u32(desc, sel(b"coerceToDescriptorType:\0"), TYPE_FILE_URL);
            if furl.is_null() {
                return;
            }
            let data = msg_id(furl, sel(b"data\0"));
            if data.is_null() {
                return;
            }
            let len = msg_usize(data, sel(b"length\0"));
            let ptr = msg_ptr(data, sel(b"bytes\0"));
            if ptr.is_null() || len == 0 {
                return;
            }
            let bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), len);
            if let Ok(url) = std::str::from_utf8(bytes) {
                if let Some(path) = decode_file_url(url) {
                    push_open_file(path);
                }
            }
        }

        unsafe extern "C" fn handle_open_documents(_this: Id, _cmd: Sel, event: Id, _reply: Id) {
            if event.is_null() {
                return;
            }
            const KEY_DIRECT_OBJECT: u32 = 0x2d2d_2d2d;
            let direct = msg_id_u32(event, sel(b"paramDescriptorForKeyword:\0"), KEY_DIRECT_OBJECT);
            if direct.is_null() {
                return;
            }
            let count = msg_isize(direct, sel(b"numberOfItems\0"));
            if count > 0 {
                let sel_at = sel(b"descriptorAtIndex:\0");
                for i in 1..=count {
                    extract_descriptor(msg_id_isize(direct, sel_at, i));
                }
            } else {
                extract_descriptor(direct);
            }
        }

        let ns_obj = class(c"NSObject");
        let mgr_cls = class(c"NSAppleEventManager");
        if ns_obj.is_null() || mgr_cls.is_null() {
            return;
        }
        let cls_name = c"MindCraftAppleEventHandler";
        let mut handler_cls = class(cls_name);
        let action_sel = sel(b"handleOpenDocuments:withReplyEvent:\0");
        if handler_cls.is_null() {
            handler_cls = new_class(ns_obj, cls_name);
            if handler_cls.is_null() {
                return;
            }
            add_method(handler_cls, action_sel, handle_open_documents as *const std::ffi::c_void, c"v@:@@");
            register_class(handler_cls);
        }
        let handler = msg_id(msg_id(handler_cls, sel(b"alloc\0")), sel(b"init\0"));
        let mgr = msg_id(mgr_cls, sel(b"sharedAppleEventManager\0"));
        if handler.is_null() || mgr.is_null() {
            return;
        }
        const K_CORE_EVENT_CLASS: u32 = 0x6165_7674;
        const K_AE_OPEN_DOCUMENTS: u32 = 0x6f64_6f63;
        msg_void_id_sel_u32_u32(
            mgr,
            sel(b"setEventHandler:andSelector:forEventClass:andEventID:\0"),
            handler,
            action_sel,
            K_CORE_EVENT_CLASS,
            K_AE_OPEN_DOCUMENTS,
        );
    });
}

#[cfg(any(not(target_os = "macos"), test))]
pub fn position_traffic_lights() {}

#[cfg(any(not(target_os = "macos"), test))]
#[allow(dead_code)]
pub fn configure_app_menu(_app_name: &str) {}

#[cfg(any(not(target_os = "macos"), test))]
#[allow(dead_code)]
pub fn sync_dev_dock_icon() {}

#[cfg(any(not(target_os = "macos"), test))]
#[allow(dead_code)]
pub fn install_open_file_handler() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concentric_sidebar_radius_matches_window_inset() {
        assert_eq!(concentric_radius(16.0, 8.0), 8.0);
        assert_eq!(concentric_radius(10.0, 8.0), 6.0);
        assert_eq!(concentric_radius(24.0, 8.0), 16.0);
        assert_eq!(sidebar_corner_radius(8.0), if cfg!(target_os = "macos") { 8.0 } else { 6.0 });
    }

    #[test]
    fn app_menu_titles_use_mindcraft_never_branchbook() {
        for action in [
            "orderFrontStandardAboutPanel:",
            "hide:",
            "hideOtherApplications:",
            "unhideAllApplications:",
            "terminate:",
        ] {
            let title = app_menu_item_title(action, "MindCraft").unwrap();
            assert!(!title.to_lowercase().contains("branchbook"));
        }
        assert_eq!(app_menu_item_title("terminate:", "MindCraft").as_deref(), Some("退出 MindCraft"));
        assert_eq!(app_menu_item_title("orderFrontStandardAboutPanel:", "MindCraft").as_deref(), Some("关于 MindCraft"));
    }

    #[test]
    fn traffic_lights_sit_inside_homepage_sidebar_and_clear_editor_nav() {
        // Flipped and non-flipped button origins center on TRAFFIC_LIGHT_CENTER_Y = 22.0
        assert!((button_origin_y(TITLEBAR_H, 14.0, true) - 15.0).abs() < 1e-6);
        assert!((button_origin_y(TITLEBAR_H, 14.0, false) - 15.0).abs() < 1e-6);

        // Homepage sidebar & Editor 44pt toolbar reserve 84pt left inset for traffic lights
        let last_btn_right = TRAFFIC_LIGHT_X0 + 2.0 * TRAFFIC_LIGHT_DX + 14.0;
        let btn_top = TRAFFIC_LIGHT_CENTER_Y - 7.0;
        let btn_bottom = TRAFFIC_LIGHT_CENTER_Y + 7.0;
        assert!(TRAFFIC_LIGHT_X0 >= 18.0 && last_btn_right <= 80.0);
        assert!(btn_top >= 14.0 && btn_bottom <= 30.0);
        // Editor toolbar controls start at x >= 84
        assert!(last_btn_right + 10.0 <= 84.0);
    }

    #[test]
    fn decode_file_url_handles_spaces_and_cjk() {
        assert_eq!(
            decode_file_url("file:///tmp/%E6%B5%8B%E8%AF%95%20%E5%AF%BC%E5%9B%BE.xmind"),
            Some(PathBuf::from("/tmp/测试 导图.xmind"))
        );
        assert_eq!(
            decode_file_url("file://localhost/Users/test/demo.xmind"),
            Some(PathBuf::from("/Users/test/demo.xmind"))
        );
        assert_eq!(decode_file_url("https://example.com/a.xmind"), None);
    }
}
