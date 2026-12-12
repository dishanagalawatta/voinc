//! Labs › Google Transcribe's card rows: the Gemini API key field (shown
//! whether the lab is on or off; it is what makes the runtime available at
//! all) and the Skip live streaming switch while it is on.

use rune::{El, col, row, text};
use rune_kit::{ControlSize, Switch, TextInput};

use super::super::Ui;
use super::super::controls::{self, Paint};
use crate::desktop::i18n::tr;

/// The key field, and while the lab is on the batch-only switch under it.
pub(super) fn body(ui: &Ui, p: Paint, on: bool) -> El {
    let mut google = col()
        .key("google-extras")
        .gap(8.0)
        .child(api_key_field(ui, p));
    if on {
        google = google.child(batch_only(ui, p));
    }
    google
}

/// How wide the API-key field is, on the card.
const GOOGLE_KEY_WIDTH: f32 = 280.0;

/// The person's Gemini API key, saved as they type (the window's draft
/// mechanism commits it once typing pauses) and masked while shown; the
/// saved key lives in the OS keychain.
fn api_key_field(ui: &Ui, p: Paint) -> El {
    let field = TextInput::new(&ui.lab_store.api_key)
        .placeholder(tr("Paste your Gemini API key"))
        .secure()
        .width(Some(GOOGLE_KEY_WIDTH))
        .on_edit(|ui: &mut Ui| &mut ui.lab_store.api_key)
        .build(p.k)
        .key("google-api-key");
    row()
        .key("google-api-key-row")
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(
            text(tr("API key"))
                .key("label")
                .font(controls::DESCRIPTION)
                .color(p.muted()),
        )
        .child(field)
}

/// Whether dictation skips Google's live session: each capture transcribes
/// the whole clip with the batch API after it ends, so nothing shows while
/// it records. For networks that cannot hold a live session.
fn batch_only(ui: &Ui, p: Paint) -> El {
    let switch = Switch::new(ui.settings.google_transcribe.batch_only)
        .control_size(ControlSize::Small)
        .label(tr("Skip live streaming"))
        .hide_label()
        .on_toggle(|ui: &mut Ui| {
            ui.update(|settings| {
                settings.google_transcribe.batch_only = !settings.google_transcribe.batch_only;
            });
        })
        .build(p.k)
        .key("google-batch-only");
    row()
        .key("google-batch-only-row")
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(
            text(tr("Skip live streaming"))
                .key("label")
                .font(controls::DESCRIPTION)
                .color(p.muted()),
        )
        .child(switch)
}
