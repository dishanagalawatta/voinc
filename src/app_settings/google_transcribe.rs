//! Google Transcribe's settings (Labs › Google Transcribe): the person's
//! Gemini API key, held for [`crate::transcription::gemini`] to read at each
//! request. Kept outside `labs` so the key is not a switch.

use serde::{Deserialize, Serialize};

/// The Gemini key moved to the OS keychain; the file keeps carrying it only
/// while the keychain is unavailable.
pub(crate) const GOOGLE_KEY_MIGRATION: &str = "google-key-in-keychain";

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct GoogleTranscribeSettings {
    /// The key saved in Settings › Labs, held in the OS keychain
    /// (`transcription::gemini::key_store`) and only carried in memory here;
    /// the file leaves it out unless the keychain is unavailable. `None`
    /// asks `VOINC_GOOGLE_API_KEY` first and otherwise leaves Google
    /// Transcribe unavailable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// Whether dictation skips Google's live session: each capture
    /// transcribes the whole clip over the batch API after it ends. Off by
    /// default; a live session is how dictation runs unless this says
    /// otherwise.
    pub batch_only: bool,
}

/// Publishes the Google settings to the runtime at each apply:
/// `set_api_key` trims and drops an empty key itself, and the engine
/// re-reads whether the loaded model can stream now that the batch-only
/// choice may have changed.
pub(crate) fn apply_runtime(api_key: &Option<String>, batch_only: bool) {
    crate::transcription::gemini::set_api_key(api_key.clone());
    crate::transcription::gemini::set_batch_only(batch_only);
    if let Some(engine) = crate::transcription::engine::TranscriptionEngine::shared() {
        engine.note_streams_setting_changed();
    }
}
