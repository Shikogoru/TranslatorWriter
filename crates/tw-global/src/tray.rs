use tw_core::Language;

use crate::ffi::{self, Handle, TrayMenuSpec};

pub const WM_TRAY_ICON: u32 = ffi::WM_APP + 40;
pub const MENU_READ_ID: u32 = 101;
pub const MENU_AUTO_ID: u32 = 102;
pub const MENU_QUIT_ID: u32 = 103;
pub const MENU_SETTINGS_ID: u32 = 104;
pub const MENU_ABOUT_ID: u32 = 105;
pub const MENU_PARTNER_BASE: u32 = 200;

const TRAY_ICON_ID: u32 = 1;
const TRAY_TOOLTIP: &str = "TranslatorWriter — Ctrl+Alt+Space";
const PARTNER_LANGS: [Language; 5] = [
    Language::Vi,
    Language::En,
    Language::Zh,
    Language::Ja,
    Language::Ko,
];

pub fn partner_from_cmd(cmd_id: u32) -> Option<Language> {
    let idx = cmd_id.checked_sub(MENU_PARTNER_BASE)? as usize;
    PARTNER_LANGS.get(idx).copied()
}

fn partner_index(lang: Language) -> usize {
    PARTNER_LANGS.iter().position(|&l| l == lang).unwrap_or(2)
}

pub struct TrayIcon {
    host: Handle,
    added: bool,
    custom_icon: Option<Handle>,
}

impl TrayIcon {
    pub fn add(host: Handle) -> Self {
        let (added, custom_icon) = ffi::tray_add(host, TRAY_ICON_ID, WM_TRAY_ICON, TRAY_TOOLTIP);
        Self {
            host,
            added,
            custom_icon,
        }
    }

    pub fn show_menu_for(host: Handle, auto_enabled: bool, partner: Language) {
        let spec = TrayMenuSpec {
            auto_enabled,
            partner_idx: partner_index(partner),
            read_id: MENU_READ_ID as usize,
            auto_id: MENU_AUTO_ID as usize,
            partner_base_id: MENU_PARTNER_BASE as usize,
            settings_id: MENU_SETTINGS_ID as usize,
            about_id: MENU_ABOUT_ID as usize,
            quit_id: MENU_QUIT_ID as usize,
        };
        ffi::show_tray_popup_menu(host, &spec);
    }

    pub fn remove(&mut self) {
        if self.added {
            ffi::tray_remove(self.host, TRAY_ICON_ID);
            self.added = false;
        }
        if let Some(icon) = self.custom_icon.take() {
            ffi::destroy_icon(icon);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.remove();
    }
}
