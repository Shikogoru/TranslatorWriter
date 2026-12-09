use tw_core::Language;
use tw_ui_win::candidate_bar::{CandidateBar, BAR_CLASS};
use tw_ui_win::Rect;

use super::{Flow, FlowState, ERROR_HIDE_MS, HIDE_BAR_TIMER_ID, POLL_CLIP_TIMER_ID};
use crate::emit_log;
use crate::ffi::{self, Handle};
use crate::hook::KeyHook;
use crate::selection::abort_capture;

pub fn clamp_anchor(anchor: (i32, i32), work: Rect) -> (i32, i32) {
    let max_x = (work.right - 1).max(work.left);
    let max_y = (work.bottom - 1).max(work.top);
    (
        anchor.0.clamp(work.left, max_x),
        anchor.1.clamp(work.top, max_y),
    )
}

pub(super) fn bar_geometry_for_anchor(anchor: (i32, i32)) -> ((i32, i32), Rect, Rect, u32) {
    let (clamped, work) = if let Some(exact) = ffi::monitor_work_area_exact(anchor.0, anchor.1) {
        (clamp_anchor(anchor, exact), exact)
    } else {
        let pt = ffi::get_cursor_pos();
        let fallback_work = ffi::monitor_work_area(pt.0, pt.1);
        (clamp_anchor(pt, fallback_work), fallback_work)
    };
    let caret = Rect {
        left: clamped.0,
        top: clamped.1,
        right: clamped.0 + 1,
        bottom: clamped.1 + 1,
    };
    let dpi = ffi::get_dpi_for_point(clamped.0, clamped.1);
    (clamped, caret, work, dpi)
}

impl Flow {
    pub(super) fn sync_bar_dpi(&mut self, bar: &mut CandidateBar, dpi: u32, work: Rect) {
        let work_w = (work.right - work.left).max(0);
        let work_h = (work.bottom - work.top).max(0);
        let pt = tw_ui_win::bar_metrics::effective_pt(work_w, self.bar_font_pt);
        emit_log(
            self.log,
            &format!("bar metrics dpi={dpi} pt={pt} work={work_w}x{work_h}"),
        );
        if self.last_dpi != dpi || self.last_bar_pt != pt {
            bar.set_dpi(dpi, pt);
            self.last_dpi = dpi;
            self.last_bar_pt = pt;
        }
    }

    pub(super) fn record_bar_show(&self) {
        if let Some(rc) = ffi::find_own_window_rect(BAR_CLASS) {
            emit_log(
                self.log,
                &format!(
                    "bar show x={} y={} w={} h={}",
                    rc.left,
                    rc.top,
                    rc.right - rc.left,
                    rc.bottom - rc.top
                ),
            );
        }
    }

    pub(crate) fn dismiss(&mut self, host: Handle, bar: &mut CandidateBar, hook: &mut KeyHook) {
        let reason = match self.state {
            FlowState::ShowingError => "error",
            _ => "auto",
        };
        self.dismiss_with_reason(host, bar, hook, reason);
    }

    pub(crate) fn dismiss_with_reason(
        &mut self,
        host: Handle,
        bar: &mut CandidateBar,
        hook: &mut KeyHook,
        reason: &str,
    ) {
        ffi::kill_timer(host, POLL_CLIP_TIMER_ID);
        ffi::kill_timer(host, HIDE_BAR_TIMER_ID);
        let was_visible = self.is_bar_visible();
        hook.uninstall();
        bar.hide();
        if let FlowState::Capturing { pending, .. } = &self.state {
            abort_capture(host, pending);
        }
        if was_visible && !reason.is_empty() {
            emit_log(self.log, &format!("bar hide reason={reason}"));
        }
        self.state = FlowState::Idle;
    }

    pub(crate) fn show_notice_at(
        &mut self,
        host: Handle,
        bar: &mut CandidateBar,
        target: Language,
        anchor: (i32, i32),
        msg: &str,
    ) {
        let (clamped, caret, work, dpi) = bar_geometry_for_anchor(anchor);
        emit_log(self.log, &format!("anchor x={} y={}", clamped.0, clamped.1));
        self.sync_bar_dpi(bar, dpi, work);
        bar.show_error(msg, target, caret, work);
        self.record_bar_show();
        ffi::set_timer(host, HIDE_BAR_TIMER_ID, ERROR_HIDE_MS);
        self.state = FlowState::ShowingError;
    }

    pub(super) fn finish_error(
        &mut self,
        host: Handle,
        bar: &mut CandidateBar,
        hook: &mut KeyHook,
        target: Language,
        anchor: (i32, i32),
        msg: &str,
    ) {
        hook.uninstall();
        self.show_notice_at(host, bar, target, anchor, msg);
    }

    pub(crate) fn on_auto_hide_timer(
        &mut self,
        host: Handle,
        bar: &mut CandidateBar,
        hook: &mut KeyHook,
    ) {
        let reason = if matches!(self.state, FlowState::ShowingError) {
            "error"
        } else {
            "auto"
        };
        self.dismiss_with_reason(host, bar, hook, reason);
    }
}
