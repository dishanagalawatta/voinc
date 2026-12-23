//! The loaded-transcriber wrapper: a GGUF model ([`super::Gguf`]) or
//! Google Transcribe's cloud runtime, behind the one [`super::LocalTranscriber`]
//! surface the engine, download paths, and hosts call.

use std::sync::atomic::AtomicBool;

use color_eyre::eyre::Result;

use super::{Gguf, LocalTranscriber, Runtime, TimedSpan, check_canceled, device};
use crate::app_settings::TranscriptionDevice;
use crate::transcription::gemini;
use crate::transcription::gpu_health;
use crate::transcription::models::{
    ModelRuntime, TranscriptionModelId, TranscriptionSelection, validate,
};
use crate::transcription::stream_feed::StreamFeed;

impl LocalTranscriber {
    /// Loads and prewarms `selection`: a GGUF model where Settings › Speech
    /// engine says, or Google Transcribe's cloud runtime, which has no
    /// weights to load and no device to choose.
    pub fn load(selection: &TranscriptionSelection) -> Result<Self> {
        Self::load_cancellable(selection, &AtomicBool::new(false))
    }

    pub(crate) fn load_cancellable(
        selection: &TranscriptionSelection,
        canceled: &AtomicBool,
    ) -> Result<Self> {
        let definition = validate(selection)?;
        if matches!(definition.runtime, ModelRuntime::Gemini) {
            check_canceled(canceled)?;
            return Ok(Self {
                runtime: Runtime::Gemini(gemini::Gemini::load_selection(selection)?),
            });
        }
        Ok(Self {
            runtime: Runtime::Gguf(Box::new(Gguf::load_cancellable(selection, canceled)?)),
        })
    }

    /// The stream options of this model, when it can stream: a GGUF model's
    /// probed session, or the constant options a Live session ignores.
    pub(crate) fn stream_options(&self) -> Option<&transcribe_cpp::StreamOptions> {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.stream_options(),
            Runtime::Gemini(_) => gemini::stream_options(),
        }
    }

    /// Whether this model's family can stream on some device; Google
    /// Transcribe streams unless batch-only says otherwise.
    pub(crate) fn supports_streaming(&self) -> bool {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.supports_streaming(),
            Runtime::Gemini(_) => gemini::stream_options().is_some(),
        }
    }

    /// Re-probes a GGUF model's live stream; Google Transcribe's options
    /// are constant, so there is nothing to refresh.
    pub(crate) fn refresh_stream(&mut self) {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.refresh_stream(),
            Runtime::Gemini(_) => {}
        }
    }

    /// Whether a live stream of this model must end its text with closing
    /// sentence punctuation before it is trusted; Google's never must.
    pub(crate) fn stream_requires_closing_mark(&self) -> bool {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.stream_requires_closing_mark(),
            Runtime::Gemini(_) => false,
        }
    }

    /// Whether this model streams with buffered chunk menus; Google's
    /// Live session is not Parakeet's.
    pub(crate) fn streams_buffered_parakeet(&mut self) -> bool {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.streams_buffered_parakeet(),
            Runtime::Gemini(_) => false,
        }
    }

    /// The out-of-memory fallback a GGUF load took; Google Transcribe has
    /// no GPU to run out of.
    pub(crate) fn out_of_memory(&self) -> Option<&gpu_health::Failure> {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.out_of_memory(),
            Runtime::Gemini(_) => None,
        }
    }

    /// Where this model runs, for status: a GGUF model's backend and
    /// device, or Google's cloud service.
    pub(crate) fn backend(&self) -> crate::transcription::SpeechBackend {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.backend().clone(),
            Runtime::Gemini(_) => crate::transcription::SpeechBackend {
                kind: "cloud".to_owned(),
                device: "Google Transcribe".to_owned(),
                crash_fallback: false,
            },
        }
    }

    /// One meeting chunk in `language` for this run only; Google's batch
    /// path takes no per-run language here.
    pub(crate) fn transcribe_segments_in(
        &mut self,
        samples: Vec<f32>,
        language: &str,
    ) -> Result<crate::transcription::transcript::Transcript> {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.transcribe_segments_in(samples, language),
            Runtime::Gemini(model) => model.transcribe_segments(&samples),
        }
    }

    /// Silence a live stream of this model hears before it finalizes, the
    /// same trailing silence its whole-clip runs get.
    pub(crate) fn stream_trailing_silence(&self) -> usize {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.stream_trailing_silence(),
            Runtime::Gemini(_) => gemini::LIVE_TRAILING_SILENCE_SAMPLES,
        }
    }

    /// The model this transcriber was loaded for.
    pub(crate) fn model_id(&self) -> TranscriptionModelId {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.selection.model,
            Runtime::Gemini(model) => model.model_id(),
        }
    }

    pub(crate) fn with_stream<R>(
        &mut self,
        stream_options: &transcribe_cpp::StreamOptions,
        cancel: &transcribe_cpp::CancelToken,
        drive: impl FnOnce(&mut dyn StreamFeed) -> R,
    ) -> transcribe_cpp::Result<R> {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.with_stream(stream_options, cancel, drive),
            Runtime::Gemini(model) => model.with_stream(stream_options, cancel, drive),
        }
    }

    /// The selection this model was loaded for, so the transcription engine
    /// can say which model it holds.
    pub(crate) fn gguf_selection(&self) -> Option<&TranscriptionSelection> {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.gguf_selection(),
            Runtime::Gemini(model) => Some(model.selection()),
        }
    }

    pub(crate) fn matches_selection(&self, selection: &TranscriptionSelection) -> bool {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.matches_selection(selection),
            Runtime::Gemini(model) => model.matches_selection(selection),
        }
    }

    /// Brings an idle model's weights back before audio arrives; Google
    /// Transcribe has none and reads its key afresh.
    pub(crate) fn prewarm(&mut self) -> Result<()> {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.prewarm(),
            Runtime::Gemini(model) => model.prewarm(),
        }
    }

    /// Transcribes a complete 16 kHz clip as a dictation does: a GGUF model
    /// padded, Google Transcribe the clip as it is.
    pub(crate) fn transcribe_clip(&mut self, samples: Vec<f32>) -> Result<String> {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.transcribe_clip(samples),
            Runtime::Gemini(model) => model.transcribe(&samples),
        }
    }

    /// [`Self::transcribe_clip`] with the model's own timings.
    pub(crate) fn transcribe_timed(
        &mut self,
        samples: Vec<f32>,
    ) -> Result<crate::transcription::transcript::Transcript> {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.transcribe_timed(samples),
            Runtime::Gemini(model) => model.transcribe_timed(&samples),
        }
    }

    /// The finest native timings this model gives, as a timed request needs
    /// them. Never the level a caller asked for.
    pub(crate) fn timestamps(&self) -> crate::transcription::transcript::TimestampLevel {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.timestamps(),
            Runtime::Gemini(_) => crate::transcription::transcript::TimestampLevel::Word,
        }
    }

    /// Where this model runs, for status: the device a GGUF model loaded on,
    /// or Google's service.
    pub fn device_label(&self) -> &str {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.device_label(),
            Runtime::Gemini(_) => "Google Transcribe (cloud)",
        }
    }

    /// The device setting this load ran for; Google Transcribe has no device
    /// and answers the setting as it stands.
    pub(crate) fn preference(&self) -> TranscriptionDevice {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.preference,
            Runtime::Gemini(_) => device(),
        }
    }

    /// Whether this load fell back to the CPU only because another model
    /// filled the GPU; Google Transcribe has no GPU.
    pub(crate) fn gpu_full(&self) -> bool {
        match &self.runtime {
            Runtime::Gguf(gguf) => gguf.gpu_full,
            Runtime::Gemini(_) => false,
        }
    }

    /// Text and word times (ms from the clip's start) for a capture, in
    /// chunks the model takes whole.
    pub fn transcribe_words(&mut self, samples: &[f32]) -> Result<(String, Vec<TimedSpan>)> {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.transcribe_words(samples),
            Runtime::Gemini(model) => model.transcribe_words(samples),
        }
    }

    /// One meeting chunk with segment and word timings, padded as dictation
    /// pads a clip.
    pub(crate) fn transcribe_segments(
        &mut self,
        samples: Vec<f32>,
    ) -> Result<crate::transcription::transcript::Transcript> {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.transcribe_segments(samples),
            Runtime::Gemini(model) => model.transcribe_segments(&samples),
        }
    }

    pub fn transcribe(&mut self, samples: &[f32]) -> Result<String> {
        self.transcribe_with_language(samples)
            .map(|heard| heard.text)
    }

    /// [`Self::transcribe`] with the language the model reported hearing;
    /// Google Transcribe reports none, like Apple Speech.
    pub fn transcribe_with_language(
        &mut self,
        samples: &[f32],
    ) -> Result<crate::transcription::Heard> {
        match &mut self.runtime {
            Runtime::Gguf(gguf) => gguf.transcribe_with_language(samples),
            Runtime::Gemini(model) => model.transcribe(samples).map(|text| text.into()),
        }
    }
}
