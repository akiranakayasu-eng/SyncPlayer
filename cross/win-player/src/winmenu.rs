//! Puts menu.rs's menus on the control window as Windows' own menu bar (CreateMenu / SetMenu): the look, Alt and
//! the access keys, F10 and the arrow keys are Windows' own. Each menu is filled when it opens (WM_INITMENUPOPUP)
//! from what the control window last drew, and a chosen item (WM_COMMAND) waits in menu.rs for the next frame.
//! The window's messages are watched with a subclass (comctl32 SetWindowSubclass), as winit does not pass them on.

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

    unsafe extern "system" fn proc(hwnd: Hwnd, msg: u32, w: usize, l: isize, _id: usize, _data: usize) -> isize {
        match msg {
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

    /// After a frame: the menus' names follow the language (they are set once the window has drawn).
    pub fn refresh() {
        let names: Vec<String> = menu::shown().iter().map(|t| t.text.clone()).collect();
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
pub fn refresh() {}
