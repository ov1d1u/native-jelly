//! Settings > Playback > Title during playback (#100): the item's logo at the top left of the
//! player HUD in place of the text title. An item without a logo keeps the text.
use std::sync::atomic::{AtomicBool, Ordering};

static LOGO: AtomicBool = AtomicBool::new(false);

pub(crate) fn logo() -> bool {
    LOGO.load(Ordering::Relaxed)
}

pub(crate) fn restore(logo: bool) {
    LOGO.store(logo, Ordering::Relaxed);
}

/// A pick in Settings: live at once, then written like the caption size.
pub(crate) fn select(logo: bool, reply: Option<std::sync::mpsc::Sender<bool>>) {
    restore(logo);
    nj_machine::idle::invalidate();
    let _ = nj_base::storage_worker::submit_retained(move || {
        let saved = crate::catalog::session::update_with_outcome(|s| Some(s.with_player_logo(logo)))
            .is_some_and(|write| matches!(write.classify(),
                crate::catalog::session::async_persistence::CompletionOutcome::Durable(_)));
        if !saved {
            nj_base::eventlog::log("player title: durable write failed (live value kept for this session)");
        }
        if let Some(reply) = reply {
            let _ = reply.send(saved);
        }
        nj_machine::idle::invalidate();
    });
}
