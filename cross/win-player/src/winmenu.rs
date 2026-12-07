//! Puts menu.rs's menus on the control window as Windows' own menu bar (CreateMenu / SetMenu): the look, Alt and
//! the access keys, F10 and the arrow keys are Windows' own. Each menu is filled when it opens (WM_INITMENUPOPUP)
//! from what the control window last drew, and a chosen item (WM_COMMAND) waits in menu.rs for the next frame.
//! The window's messages are watched with a subclass (comctl32 SetWindowSubclass), as winit does not pass them on.
//! In the dark look the bar and its menus are dark too (Akira 2026-12-07: "メニューが暗くなっていない"): the open
//! menus by uxtheme's app mode (SetPreferredAppMode, as Explorer and Notepad), the bar itself drawn here on
//! WM_UAHDRAWMENU / WM_UAHDRAWMENUITEM, the messages Windows sends a themed menu bar before drawing it.

#[cfg(windows)]
mod imp {
    use crate::menu::{self, Cmd, Item};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    type Hwnd = *mut c_void;
    type Hmenu = *mut c_void;
    type SubProc = unsafe extern "system" fn(Hwnd, u32, usize, isize, usize, usize) -> isize;

    const MF_STRING: u32 = 0x0;
    const MF_GRAYED: u32 = 0x1;
    const MF_CHECKED: u32 = 0x8;
    const MF_POPUP: u32 = 0x10;
    const MF_SEPARATOR: u32 = 0x800;
    const MF_BYPOSITION: u32 = 0x400;
    const WM_COMMAND: u32 = 0x0111;
    const WM_INITMENUPOPUP: u32 = 0x0117;
    const WM_NCDESTROY: u32 = 0x0082;
    const SUBCLASS_ID: usize = 0x5359_4e43; // "SYNC"
    const WM_NCPAINT: u32 = 0x0085;
    const WM_NCACTIVATE: u32 = 0x0086;
    const WM_UAHDRAWMENU: u32 = 0x0091;
    const WM_UAHDRAWMENUITEM: u32 = 0x0092;
    const OBJID_MENU: i32 = -3;
    const MIIM_STRING: u32 = 0x40;
    const ODS_SELECTED: u32 = 0x1;
    const ODS_GRAYED: u32 = 0x2;
    const ODS_DISABLED: u32 = 0x4;
    const ODS_HOTLIGHT: u32 = 0x40;
    const ODS_INACTIVE: u32 = 0x80;
    const ODS_NOACCEL: u32 = 0x100;
    const DT_CENTER: u32 = 0x1;
    const DT_VCENTER: u32 = 0x4;
    const DT_SINGLELINE: u32 = 0x20;
    const DT_HIDEPREFIX: u32 = 0x0010_0000;
    const TRANSPARENT: i32 = 1;
    /// the dark bar's colours (theme.rs's dark panel, header, text and weak text)
    const BAR_BG: u32 = 0x303030;
    const BAR_HOT: u32 = 0x545454;
    const BAR_TEXT: u32 = 0xe0e0e0;
    const BAR_WEAK: u32 = 0x9e9e9e;

    #[repr(C)] #[derive(Default, Clone, Copy)] struct Rect { l: i32, t: i32, r: i32, b: i32 }
    #[repr(C)] struct MenuBarInfo { cb: u32, bar: Rect, menu: Hmenu, hwnd_menu: Hwnd, flags: u32 }
    #[repr(C)] struct UahMenu { menu: Hmenu, hdc: *mut c_void, flags: u32 }
    #[repr(C)] struct DrawItem { ctl_type: u32, ctl_id: u32, item_id: u32, action: u32, state: u32, hwnd: Hwnd, hdc: *mut c_void, rc: Rect, data: usize }
    #[repr(C)] struct UahMenuItem { position: i32, metrics: [i32; 8], popup: [u32; 5] }
    #[repr(C)] struct UahDrawMenuItem { dis: DrawItem, um: UahMenu, item: UahMenuItem }
    #[repr(C)] struct MenuItemInfo { cb: u32, mask: u32, kind: u32, state: u32, id: u32, sub: Hmenu, checked: *mut c_void, unchecked: *mut c_void,
        data: usize, text: *mut u16, cch: u32, bmp: *mut c_void }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateMenu() -> Hmenu;
        fn CreatePopupMenu() -> Hmenu;
        fn AppendMenuW(menu: Hmenu, flags: u32, id: usize, text: *const u16) -> i32;
        fn DeleteMenu(menu: Hmenu, pos: u32, flags: u32) -> i32;
        fn GetMenuItemCount(menu: Hmenu) -> i32;
        fn SetMenu(hwnd: Hwnd, menu: Hmenu) -> i32;
        fn ModifyMenuW(menu: Hmenu, pos: u32, flags: u32, id: usize, text: *const u16) -> i32;
        fn DrawMenuBar(hwnd: Hwnd) -> i32;
        fn InvalidateRect(hwnd: Hwnd, rect: *const c_void, erase: i32) -> i32;
        fn GetMenuBarInfo(hwnd: Hwnd, object: i32, item: i32, info: *mut MenuBarInfo) -> i32;
        fn GetMenuItemInfoW(menu: Hmenu, item: u32, by_position: i32, info: *mut MenuItemInfo) -> i32;
        fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
        fn GetClientRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
        fn MapWindowPoints(from: Hwnd, to: Hwnd, points: *mut Rect, n: u32) -> i32;
        fn GetWindowDC(hwnd: Hwnd) -> *mut c_void;
        fn ReleaseDC(hwnd: Hwnd, hdc: *mut c_void) -> i32;
        fn FillRect(hdc: *mut c_void, rect: *const Rect, brush: *mut c_void) -> i32;
        fn DrawTextW(hdc: *mut c_void, text: *const u16, n: i32, rect: *mut Rect, format: u32) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateSolidBrush(color: u32) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
        fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }

    /// 0xRRGGBB as Windows' COLORREF (0x00BBGGRR).
    fn colorref(rgb: u32) -> u32 { ((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff) }

    fn fill_rect(hdc: *mut c_void, r: &Rect, rgb: u32) {
        unsafe { let b = CreateSolidBrush(colorref(rgb)); FillRect(hdc, r, b); DeleteObject(b); }
    }

    /// uxtheme's unnamed exports (by ordinal; Windows 10 1903 and later): 135 SetPreferredAppMode (2 = dark,
    /// 3 = light), 136 FlushMenuThemes, 133 AllowDarkModeForWindow. Missing on older Windows: nothing happens.
    fn app_mode(hwnd: Hwnd, dark: bool) {
        unsafe {
            let lib = LoadLibraryW(wide("uxtheme.dll").as_ptr());
            if lib.is_null() { return; }
            let get = |n: usize| GetProcAddress(lib, n as *const u8);
            let (mode, flush, allow) = (get(135), get(136), get(133));
            if !allow.is_null() {
                let f: unsafe extern "system" fn(Hwnd, i32) -> i32 = std::mem::transmute(allow);
                f(hwnd, dark as i32);
            }
            if !mode.is_null() {
                let f: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(mode);
                f(if dark { 2 } else { 3 });
            }
            if !flush.is_null() {
                let f: unsafe extern "system" fn() = std::mem::transmute(flush);
                f();
            }
        }
    }

    /// The dark bar's background, across the whole bar.
    fn paint_bar(hwnd: Hwnd, hdc: *mut c_void) {
        let mut info = MenuBarInfo { cb: std::mem::size_of::<MenuBarInfo>() as u32, bar: Rect::default(), menu: std::ptr::null_mut(), hwnd_menu: std::ptr::null_mut(), flags: 0 };
        let mut win = Rect::default();
        unsafe {
            if GetMenuBarInfo(hwnd, OBJID_MENU, 0, &mut info) == 0 || GetWindowRect(hwnd, &mut win) == 0 { return; }
        }
        let r = Rect { l: info.bar.l - win.l, t: info.bar.t - win.t, r: info.bar.r - win.l, b: info.bar.b - win.t };
        fill_rect(hdc, &r, BAR_BG);
    }

    /// One top menu's name on the dark bar: lighter while it is pointed at or open, its access key underlined
    /// only when Windows says so (Alt).
    fn paint_item(d: &UahDrawMenuItem) {
        let mut buf = [0u16; 256];
        let mut mii = MenuItemInfo { cb: std::mem::size_of::<MenuItemInfo>() as u32, mask: MIIM_STRING, kind: 0, state: 0, id: 0, sub: std::ptr::null_mut(),
            checked: std::ptr::null_mut(), unchecked: std::ptr::null_mut(), data: 0, text: buf.as_mut_ptr(), cch: (buf.len() - 1) as u32, bmp: std::ptr::null_mut() };
        unsafe { GetMenuItemInfoW(d.um.menu, d.item.position as u32, 1, &mut mii); }
        let s = d.dis.state;
        let hot = s & (ODS_HOTLIGHT | ODS_SELECTED) != 0;
        let dim = s & (ODS_INACTIVE | ODS_GRAYED | ODS_DISABLED) != 0;
        let hdc = d.um.hdc;
        fill_rect(hdc, &d.dis.rc, if hot { BAR_HOT } else { BAR_BG });
        let mut rc = d.dis.rc;
        let format = DT_CENTER | DT_VCENTER | DT_SINGLELINE | if s & ODS_NOACCEL != 0 { DT_HIDEPREFIX } else { 0 };
        unsafe {
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, colorref(if dim && !hot { BAR_WEAK } else { BAR_TEXT }));
            DrawTextW(hdc, buf.as_ptr(), -1, &mut rc, format);
        }
    }

    /// The one-pixel light line Windows leaves between the bar and the window's inside.
    fn paint_line(hwnd: Hwnd) {
        let (mut client, mut win) = (Rect::default(), Rect::default());
        unsafe {
            GetClientRect(hwnd, &mut client);
            MapWindowPoints(hwnd, std::ptr::null_mut(), &mut client, 2);
            GetWindowRect(hwnd, &mut win);
        }
        let top = client.t - win.t;
        let line = Rect { l: client.l - win.l, t: top - 1, r: client.r - win.l, b: top };
        unsafe {
            let hdc = GetWindowDC(hwnd);
            if hdc.is_null() { return; }
            fill_rect(hdc, &line, BAR_BG);
            ReleaseDC(hwnd, hdc);
        }
    }
    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn SetWindowSubclass(hwnd: Hwnd, proc: SubProc, id: usize, data: usize) -> i32;
        fn RemoveWindowSubclass(hwnd: Hwnd, proc: SubProc, id: usize) -> i32;
        fn DefSubclassProc(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize;
    }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

    struct Bar {
        hwnd: usize,
        bar: usize,
        /// the top menus' handles and the names they show
        pops: Vec<(usize, String)>,
        /// the six top menus, by handle → their place
        tops: HashMap<usize, usize>,
        /// the command of each item id, as the open menu was filled
        cmds: HashMap<usize, Cmd>,
        next_id: usize,
    }
    thread_local! { static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) }; }
    /// The bar and its menus are drawn dark (None: not set yet). Apart from BAR, as drawing can be asked for
    /// while BAR is borrowed.
    thread_local! { static DARK: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) }; }

    fn clear(m: Hmenu) {
        // DeleteMenu also destroys a submenu that an item holds
        unsafe { while GetMenuItemCount(m) > 0 { DeleteMenu(m, 0, MF_BYPOSITION); } }
    }

    fn fill(m: Hmenu, items: &[Item], bar: &mut Bar) {
        for i in items {
            match i {
                Item::Sep => unsafe { AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null()); },
                Item::Label(t) => {
                    // greyed words; a literal & is doubled so it is not taken as an access key
                    let w = wide(&t.replace('&', "&&"));
                    unsafe { AppendMenuW(m, MF_STRING | MF_GRAYED, 0, w.as_ptr()); }
                }
                Item::Cmd { text, key, enabled, checked, cmd } => {
                    bar.next_id = if bar.next_id >= 0xF000 { 100 } else { bar.next_id + 1 };
                    bar.cmds.insert(bar.next_id, cmd.clone());
                    let w = wide(&if key.is_empty() { text.clone() } else { format!("{text}\t{key}") });
                    let flags = MF_STRING | if *enabled { 0 } else { MF_GRAYED } | if *checked { MF_CHECKED } else { 0 };
                    unsafe { AppendMenuW(m, flags, bar.next_id, w.as_ptr()); }
                }
                Item::Sub { text, enabled, items } => {
                    let sub = unsafe { CreatePopupMenu() };
                    fill(sub, items, bar);
                    let w = wide(text);
                    unsafe { AppendMenuW(m, MF_POPUP | if *enabled { 0 } else { MF_GRAYED }, sub as usize, w.as_ptr()); }
                }
            }
        }
    }

    fn is_dark() -> bool { DARK.with(|d| d.get()).unwrap_or(false) }

    unsafe extern "system" fn proc(hwnd: Hwnd, msg: u32, w: usize, l: isize, _id: usize, _data: usize) -> isize {
        match msg {
            WM_UAHDRAWMENU if is_dark() && l != 0 => {
                let m = unsafe { &*(l as *const UahMenu) };
                paint_bar(hwnd, m.hdc);
                return 1;
            }
            WM_UAHDRAWMENUITEM if is_dark() && l != 0 => {
                paint_item(unsafe { &*(l as *const UahDrawMenuItem) });
                return 1;
            }
            WM_NCPAINT | WM_NCACTIVATE if is_dark() => {
                let r = unsafe { DefSubclassProc(hwnd, msg, w, l) };
                paint_line(hwnd);
                return r;
            }
            WM_INITMENUPOPUP => {
                // a top menu opening: fill it from what the window drew last (its submenus are filled with it)
                BAR.with(|b| if let Some(bar) = b.borrow_mut().as_mut() {
                    if let Some(&at) = bar.tops.get(&w) {
                        if let Some(top) = menu::shown().get(at) {
                            clear(w as Hmenu);
                            bar.cmds.clear();
                            fill(w as Hmenu, &top.items, bar);
                        }
                    }
                });
            }
            // a menu item (the high word is 0 for a menu, 1 for an accelerator)
            WM_COMMAND if (w >> 16) & 0xffff == 0 && l == 0 => {
                let chosen = BAR.with(|b| b.borrow().as_ref().and_then(|bar| bar.cmds.get(&(w & 0xffff)).cloned()));
                if let Some(c) = chosen {
                    menu::choose(c);
                    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0); }
                    return 0;
                }
            }
            WM_NCDESTROY => unsafe { RemoveWindowSubclass(hwnd, proc, SUBCLASS_ID); },
            _ => {}
        }
        unsafe { DefSubclassProc(hwnd, msg, w, l) }
    }

    /// After a frame: the menus' names follow the language (they are set once the window has drawn), and the bar
    /// and its menus follow the window's look (`dark`).
    pub fn refresh(dark: bool) {
        let names: Vec<String> = menu::shown().iter().map(|t| t.text.clone()).collect();
        let hwnd = BAR.with(|b| b.borrow().as_ref().map(|bar| bar.hwnd));
        if let Some(hwnd) = hwnd {
            if DARK.with(|d| d.replace(Some(dark))) != Some(dark) {
                app_mode(hwnd as Hwnd, dark);
                unsafe { DrawMenuBar(hwnd as Hwnd); }
            }
        }
        BAR.with(|b| if let Some(bar) = b.borrow_mut().as_mut() {
            if names.len() != bar.pops.len() || names.iter().zip(&bar.pops).all(|(n, (_, o))| n == o) { return; }
            for (i, (n, (pop, old))) in names.iter().zip(bar.pops.iter_mut()).enumerate() {
                let w = wide(n);
                unsafe { ModifyMenuW(bar.bar as Hmenu, i as u32, MF_BYPOSITION | MF_POPUP, *pop, w.as_ptr()); }
                *old = n.clone();
            }
            unsafe { DrawMenuBar(bar.hwnd as Hwnd); }
        });
    }

    /// Gives the window the menu bar (the menus' names from what the window will draw; their items when opened).
    pub fn attach(window: &winit::window::Window) {
        let Ok(h) = window.window_handle() else { return };
        let RawWindowHandle::Win32(h) = h.as_raw() else { return };
        let hwnd = h.hwnd.get() as Hwnd;
        // the names first: the model of an empty view in this language is enough for the bar itself
        let names: Vec<String> = menu::shown().iter().map(|t| t.text.clone()).collect();
        let names = if names.is_empty() { vec!["&File".into(), "&Edit".into(), "&View".into(), "&Screens".into(), "S&ync".into(), "&Help".into()] } else { names };
        let bar_menu = unsafe { CreateMenu() };
        let mut tops = HashMap::new();
        let mut pops = vec![];
        for (i, n) in names.iter().enumerate() {
            let pop = unsafe { CreatePopupMenu() };
            // an empty menu does not open: a placeholder, replaced when it opens
            let dash = wide("-");
            unsafe { AppendMenuW(pop, MF_STRING | MF_GRAYED, 0, dash.as_ptr()); }
            let w = wide(n);
            unsafe { AppendMenuW(bar_menu, MF_POPUP, pop as usize, w.as_ptr()); }
            tops.insert(pop as usize, i);
            pops.push((pop as usize, n.clone()));
        }
        BAR.with(|b| *b.borrow_mut() = Some(Bar { hwnd: hwnd as usize, bar: bar_menu as usize, pops, tops, cmds: HashMap::new(), next_id: 100 }));
        unsafe {
            SetWindowSubclass(hwnd, proc, SUBCLASS_ID, 0);
            SetMenu(hwnd, bar_menu);
            DrawMenuBar(hwnd);
        }
    }
}

#[cfg(windows)]
pub use imp::{attach, refresh};

/// Not Windows (checks elsewhere): no menu bar.
#[cfg(not(windows))]
pub fn attach(_window: &winit::window::Window) {}
#[cfg(not(windows))]
pub fn refresh(_dark: bool) {}
