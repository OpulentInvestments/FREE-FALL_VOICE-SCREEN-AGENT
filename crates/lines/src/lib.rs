//! What the model is shown and what it may answer.
//!
//! `listed` makes the numbered list of the screen and reads the short lines that come back, `guides` holds the texts that
//! it is told, `proof` checks what it claims against what stands there, `research` prepares long texts. No window, no
//! network, no clock.

pub mod guides;
pub mod listed;
pub mod proof;
pub mod research;
