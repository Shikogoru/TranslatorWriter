use std::cell::RefMut;
use std::rc::Rc;

use super::settings_bridge::{open_settings_dialog, ApplySource};
use super::HostState;
use crate::emit_log;
use crate::ffi::{destroy_window, Handle, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_RBUTTONUP};
use crate::flow::Intent;
use crate::tray::{
    partner_from_cmd, TrayIcon, MENU_ABOUT_ID, MENU_AUTO_ID, MENU_QUIT_ID, MENU_READ_ID,
    MENU_SETTINGS_ID,
};

pub(super) fn handle_tray_icon(
    st: RefMut<'_, HostState>,
    shared: &Rc<std::cell::RefCell<HostState>>,
    hwnd: Handle,
    l_param: isize,
) {
    let event = (l_param as u32) & 0xFFFF;
    if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
        let auto_enabled = st.auto_on_select;
        let partner = st.flow.partner_lang();
        // Thả RefCell trước TrackPopupMenu để WM_COMMAND / WM_TIMER xử lý bình thường trong menu modal.
        drop(st);
        TrayIcon::show_menu_for(hwnd, auto_enabled, partner);
    } else if event == WM_LBUTTONDBLCLK {
        let snap = st.settings_snapshot();
        let log = st.log;
        drop(st);
        open_settings_dialog(shared, hwnd, snap, log);
    }
}

pub(super) fn handle_tray_command(
    mut st: RefMut<'_, HostState>,
    shared: &Rc<std::cell::RefCell<HostState>>,
    hwnd: Handle,
    cmd_id: u32,
) -> Option<isize> {
    if let Some(lang) = partner_from_cmd(cmd_id) {
        st.flow.set_partner_lang(lang);
        emit_log(
            st.log,
            &format!("partner selected lang={}", lang.google_code()),
        );
        return Some(0);
    }
    match cmd_id {
        MENU_READ_ID => {
            st.start_with_cursor(hwnd, Intent::Ask);
            Some(0)
        }
        MENU_AUTO_ID => {
            let mut snap = st.settings_snapshot();
            snap.auto_on_select = !snap.auto_on_select;
            st.apply_settings(hwnd, snap, ApplySource::Tray);
            Some(0)
        }
        MENU_SETTINGS_ID => {
            let snap = st.settings_snapshot();
            let log = st.log;
            drop(st);
            open_settings_dialog(shared, hwnd, snap, log);
            Some(0)
        }
        MENU_ABOUT_ID => {
            let dir = st.config_dir.clone();
            let log = st.log;
            drop(st);
            crate::about::open_dialog(hwnd, dir, log);
            Some(0)
        }
        MENU_QUIT_ID => {
            drop(st);
            destroy_window(hwnd);
            Some(0)
        }
        _ => None,
    }
}
