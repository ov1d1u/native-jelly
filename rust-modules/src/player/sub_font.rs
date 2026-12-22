//! The viewer's subtitle font (#82): one of the Jellyfin server's fallback fonts in place of Inter
//! for TEXT subtitles. Authored ASS keeps its own fonts and image subtitles have none.
//!
//! The choice is the font's file name. Its bytes are fetched on a worker; until they land, and
//! whenever the server no longer has the file, captions stay in Inter. [`current_id`] is what
//! [`super::text_style::TextStyle`] carries, so a font that arrives restyles the captions the way
//! a size change does.
use super::ass::Font;
use std::sync::{Mutex, MutexGuard};

/// Leaves room beside the bundled faces in the renderer's font budget (`src/ass.c`).
const MAX_FONT_BYTES: usize = 16 * 1024 * 1024;

struct State {
    choice: String,
    loaded: Option<(u32, Font)>,
    /// The loaded face's em ratio, measured once: `(id, ratio)`.
    measured: Option<(u32, f64)>,
    loading: bool,
    ids: u32,
    list: Vec<String>,
    listing: bool,
    list_generation: u32,
}

static STATE: Mutex<State> = Mutex::new(State {
    choice: String::new(), loaded: None, measured: None, loading: false, ids: 0,
    list: Vec::new(), listing: false, list_generation: 0,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The chosen font's file name, empty for the bundled Inter.
pub(crate) fn choice() -> String {
    state().choice.clone()
}

pub(crate) fn restore(name: &str) {
    state().choice = name.to_string();
}

/// A pick in Settings: live at once, then written like the caption size.
pub(crate) fn select(name: String, reply: Option<std::sync::mpsc::Sender<bool>>) {
    restore(&name);
    load();
    nj_machine::idle::invalidate();
    let _ = nj_base::storage_worker::submit_retained(move || {
        let saved = crate::catalog::session::update_with_outcome(|s| Some(s.with_subtitle_font(&name)))
            .is_some_and(|write| matches!(write.classify(),
                crate::catalog::session::async_persistence::CompletionOutcome::Durable(_)));
        if !saved {
            nj_base::eventlog::log("subtitle font: durable write failed (live value kept for this session)");
        }
        if let Some(reply) = reply {
            let _ = reply.send(saved);
        }
        nj_machine::idle::invalidate();
    });
}

/// The id of the face captions are drawn in, 0 for Inter. While a new pick is being fetched the
/// previous face stays, so switching fonts does not flash Inter.
pub(crate) fn current_id() -> u32 {
    let st = state();
    match &st.loaded {
        Some((id, font)) if !st.choice.is_empty() && (font.name == st.choice || st.loading) => *id,
        _ => 0,
    }
}

/// The em ratio libass sizes face `id` by (0 is Inter), so a caption is the same size in any font
/// (#82). Measured by the renderer on first use and kept; Inter's when the face is gone or cannot
/// be measured, which is the size the captions had before.
pub(crate) fn em(id: u32) -> f64 {
    use super::text_style::INTER_BOLD_WIN_EM;
    if id == 0 {
        return INTER_BOLD_WIN_EM;
    }
    if let Some((measured, em)) = state().measured {
        if measured == id {
            return em;
        }
    }
    let Some(font) = font(id) else { return INTER_BOLD_WIN_EM };
    let em = super::ass::face_em(&font.data);
    if let Some(em) = em {
        state().measured = Some((id, em));
    }
    em.unwrap_or(INTER_BOLD_WIN_EM)
}

/// A face as if the server had answered, chosen and loaded. Returns its style id.
#[cfg(test)]
pub(super) fn install(name: &str, data: &[u8]) -> u32 {
    let mut st = state();
    st.choice = name.to_string();
    st.ids += 1;
    st.loaded = Some((st.ids, Font { name: name.to_string(), data: data.into() }));
    st.ids
}

/// The bytes behind an id a caption style carries; `None` once another face replaced it.
pub(super) fn font(id: u32) -> Option<Font> {
    state().loaded.as_ref().filter(|(loaded, _)| *loaded == id).map(|(_, font)| font.clone())
}

/// Fetch the chosen face unless it is already held. Called on a pick and whenever a text subtitle
/// track is built, so a failed fetch is tried again by the next one.
pub(crate) fn load() {
    let name = {
        let mut st = state();
        let held = st.loaded.as_ref().is_some_and(|(_, font)| font.name == st.choice);
        if st.choice.is_empty() || held || st.loading {
            return;
        }
        st.loading = true;
        st.choice.clone()
    };
    let spawned = nj_base::task::spawn("subtitle font", move || {
        let bytes = crate::catalog::client_opt()
            .and_then(|c| c.jf())
            .and_then(|j| j.fallback_font(&name, MAX_FONT_BYTES));
        let again = {
            let mut st = state();
            st.loading = false;
            let again = st.choice != name;
            match bytes {
                Some(data) => {
                    st.ids = st.ids.wrapping_add(1).max(1);
                    st.loaded = Some((st.ids, Font { name, data: data.into() }));
                }
                None => nj_base::eventlog::log("subtitle font: the server's font could not be fetched"),
            }
            again
        };
        if again {
            load();
        }
        nj_machine::present::wake_from_worker();
    });
    if spawned.is_none() {
        state().loading = false;
    }
}

/// What both pickers offer, as `(label, file name)`: Inter (an empty file name), then the
/// server's files labelled without their extension. A choice the list does not hold (not fetched
/// yet, or removed from the server) keeps its own entry.
pub(crate) fn options(choice: &str) -> Vec<(String, String)> {
    let mut files = state().list.clone();
    if !choice.is_empty() && !files.iter().any(|f| f == choice) {
        files.push(choice.to_string());
    }
    let inter = (nj_platform::i18n::msg::settings_playback_subtitle_font_default().to_string(), String::new());
    std::iter::once(inter)
        .chain(files.into_iter().map(|file| {
            let label = file.rsplit_once('.').map_or(file.as_str(), |(stem, _)| stem).to_string();
            (label, file)
        }))
        .collect()
}

/// A list as if the server had answered.
#[cfg(test)]
pub(crate) fn set_list(files: &[&str]) {
    let mut st = state();
    st.list = files.iter().map(|f| f.to_string()).collect();
    st.list_generation = st.list_generation.wrapping_add(1);
}

pub(crate) fn list_generation() -> u32 {
    state().list_generation
}

pub(crate) fn refresh_list() {
    {
        let mut st = state();
        if st.listing {
            return;
        }
        st.listing = true;
    }
    let spawned = nj_base::task::spawn("subtitle font list", || {
        let list = crate::catalog::client_opt().and_then(|c| c.jf()).and_then(|j| j.fallback_fonts());
        let mut st = state();
        st.listing = false;
        if let Some(list) = list.filter(|list| *list != st.list) {
            st.list = list;
            st.list_generation = st.list_generation.wrapping_add(1);
            drop(st);
            nj_machine::present::wake_from_worker();
        }
    });
    if spawned.is_none() {
        state().listing = false;
    }
}
