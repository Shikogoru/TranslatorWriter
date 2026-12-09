use std::collections::HashMap;

use tw_core::{cjk_context, script_of, CjkContext, ScriptClass};

use crate::ffi::{
    create_font, font_face_matches, has_glyph, screen_dc, text_metrics, text_width, FontHandle,
    ScreenDc,
};
use crate::text_layout::TextMeasurer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontRole {
    Latin,
    Han,
    Kana,
    Hangul,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metrics {
    pub ascent: i32,
    pub descent: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontAvailability {
    pub latin: bool,
    pub han: bool,
    pub kana: bool,
    pub hangul: bool,
}

impl FontAvailability {
    pub fn any_missing(self) -> bool {
        !(self.latin && self.han && self.kana && self.hangul)
    }
}

const LATIN_FACES: [&str; 3] = ["Segoe UI", "Tahoma", "Arial"];
const HAN_FACES: [&str; 3] = ["Microsoft YaHei UI", "Microsoft YaHei", "SimSun"];
const KANA_FACES: [&str; 3] = ["Yu Gothic UI", "Yu Gothic", "MS Gothic"];
const HANGUL_FACES: [&str; 3] = ["Malgun Gothic", "Gulim", "Batang"];

fn candidates_for(role: FontRole) -> &'static [&'static str] {
    match role {
        FontRole::Latin => &LATIN_FACES,
        FontRole::Han => &HAN_FACES,
        FontRole::Kana => &KANA_FACES,
        FontRole::Hangul => &HANGUL_FACES,
    }
}

fn sample_glyph(role: FontRole) -> char {
    match role {
        FontRole::Latin => 'ă',
        FontRole::Han => '你',
        FontRole::Kana => 'あ',
        FontRole::Hangul => '한',
    }
}

pub fn role_for(class: ScriptClass, ctx: CjkContext) -> FontRole {
    match class {
        ScriptClass::Latin | ScriptClass::Common => FontRole::Latin,
        ScriptClass::Kana => FontRole::Kana,
        ScriptClass::Hangul => FontRole::Hangul,
        ScriptClass::Han => match ctx {
            CjkContext::Zh => FontRole::Han,
            CjkContext::Ja => FontRole::Kana,
            CjkContext::Ko => FontRole::Hangul,
        },
    }
}

pub fn mul_div(pt: u32, dpi: u32, divisor: u32) -> i32 {
    if divisor == 0 {
        return 0;
    }
    let num = i64::from(pt) * i64::from(dpi) + i64::from(divisor) / 2;
    (num / i64::from(divisor)) as i32
}

struct FontSlot {
    handle: FontHandle,
    metrics: Metrics,
    available: bool,
}

pub struct FontSet {
    dpi: u32,
    pt: u32,
    slots: HashMap<(FontRole, u32, u32), FontSlot>,
}

impl FontSet {
    pub fn new(dpi: u32, pt: u32) -> Result<Self, u32> {
        let dc = screen_dc()?;
        let height = -mul_div(pt, dpi, 72);
        let mut slots = HashMap::with_capacity(4);
        // Chỉ nạp Latin khi mở cửa sổ để đạt ngân sách khởi động; các vai trò CJK nạp lười khi gặp chữ.
        let slot = load_role_font(&dc, FontRole::Latin, height)?;
        slots.insert((FontRole::Latin, pt, dpi), slot);
        Ok(Self { dpi, pt, slots })
    }

    pub fn dpi(&self) -> u32 {
        self.dpi
    }

    pub fn ensure_role(&mut self, dc: &ScreenDc, role: FontRole) -> bool {
        let key = (role, self.pt, self.dpi);
        if self.slots.contains_key(&key) {
            return false;
        }
        let height = -mul_div(self.pt, self.dpi, 72);
        if let Ok(slot) = load_role_font(dc, role, height) {
            self.slots.insert(key, slot);
            return true;
        }
        false
    }

    pub fn ensure_roles_for_text(
        &mut self,
        dc: &ScreenDc,
        text: &str,
        default_ctx: CjkContext,
    ) -> bool {
        if self.slots.len() >= 4 || text.is_ascii() {
            return false;
        }
        let mut loaded = false;
        for line in text.split('\n') {
            if line.is_ascii() {
                continue;
            }
            let line_ctx = match cjk_context(line) {
                CjkContext::Zh => default_ctx,
                specific => specific,
            };
            for ch in line.chars().filter(|c| !c.is_ascii()) {
                let role = role_for(script_of(ch), line_ctx);
                if role != FontRole::Latin {
                    loaded |= self.ensure_role(dc, role);
                    if self.slots.len() >= 4 {
                        return loaded;
                    }
                }
            }
        }
        loaded
    }

    pub fn validate(&self) -> FontAvailability {
        let is_ok = |role: FontRole| {
            self.slots
                .get(&(role, self.pt, self.dpi))
                .is_none_or(|s| s.available)
        };
        FontAvailability {
            latin: is_ok(FontRole::Latin),
            han: is_ok(FontRole::Han),
            kana: is_ok(FontRole::Kana),
            hangul: is_ok(FontRole::Hangul),
        }
    }

    pub fn metrics(&self, role: FontRole) -> Metrics {
        self.slots.get(&(role, self.pt, self.dpi)).map_or(
            Metrics {
                ascent: 12,
                descent: 4,
            },
            |s| s.metrics,
        )
    }

    pub fn handle(&self, role: FontRole) -> Option<&FontHandle> {
        self.slots
            .get(&(role, self.pt, self.dpi))
            .map(|s| &s.handle)
    }

    pub fn space_width(&self, dc: &ScreenDc) -> i32 {
        self.handle(FontRole::Latin)
            .map_or(8, |h| text_width(dc, h, " ").max(1))
    }
}

fn load_role_font(dc: &ScreenDc, role: FontRole, height: i32) -> Result<FontSlot, u32> {
    let glyph = sample_glyph(role);
    for face in candidates_for(role) {
        let Ok(handle) = create_font(face, height) else {
            continue;
        };
        if font_face_matches(dc, &handle, face) && has_glyph(dc, &handle, glyph) {
            let (ascent, descent) = text_metrics(dc, &handle)?;
            return Ok(FontSlot {
                handle,
                metrics: Metrics { ascent, descent },
                available: true,
            });
        }
    }
    // Hết danh sách dự phòng vẫn tạo font mặc định của vai trò để không chặn khởi động.
    let fallback_face = candidates_for(role).first().copied().unwrap_or("Segoe UI");
    let handle = create_font(fallback_face, height)?;
    let (ascent, descent) = text_metrics(dc, &handle)?;
    Ok(FontSlot {
        handle,
        metrics: Metrics { ascent, descent },
        available: false,
    })
}

pub struct GdiMeasurer<'a> {
    pub dc: &'a ScreenDc,
    pub fonts: &'a FontSet,
    pub tab_width: i32,
}

impl TextMeasurer for GdiMeasurer<'_> {
    fn metrics(&self, role: FontRole) -> Metrics {
        self.fonts.metrics(role)
    }

    fn width(&self, role: FontRole, text: &str) -> i32 {
        let Some(font) = self.fonts.handle(role) else {
            return 0;
        };
        if !text.contains('\t') {
            return text_width(self.dc, font, text);
        }
        let mut total = 0;
        for (idx, part) in text.split('\t').enumerate() {
            if idx > 0 {
                total += self.tab_width;
            }
            if !part.is_empty() {
                total += text_width(self.dc, font, part);
            }
        }
        total
    }
}
