//! Large parts that do not come with the app: a speech model, and two small networks that read what is on the screen. They lie beside the
//! program, with the things of the user, or still in the folder of the app from before.

pub use xenode_home::part;

/// From now on the app writes with the typeface of Xenode, when its file is on this PC. It is a bought one, so it is no part of the source. Without
/// it the app writes as Windows does.
pub fn take_typeface() {
    xenode_glass::text::typeface(part("fonts/SuisseIntl-Regular.ttf"));
}

/// Whether the speech model for the languages of India is there: the model itself, and the program that runs it.
pub fn speech_model() -> bool {
    part("indic/transcribe.dll").is_some()
        && part("models/Indic-Transcribe-flex-mixed-Q8_0.gguf").is_some()
}

/// Whether this PC can read what is on the screen by itself.
pub fn reads() -> bool {
    ["PP-OCRv6_det_small.onnx", "PP-OCRv6_rec_small.onnx"]
        .iter()
        .all(|name| part(&format!("models/reading/{name}")).is_some())
}
