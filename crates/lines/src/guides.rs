//! The guides that the model gets. Months of measuring are in them, so they are taken out of Python by a script
//! (migration/guides.py) and compared byte by byte in a test. Never improve them here.

/// For the way without a picture: names only.
pub const GUIDE: &str = include_str!("../guides/guide.txt");
/// For a model that sees the screen itself.
pub const SEE: &str = include_str!("../guides/see.txt");
/// The same guide for a conversation that goes on from answer to answer, and from one task to the next.
pub const TALK: &str = include_str!("../guides/talk.txt");
/// The same two on a PC with reflexes: with the part about small programs.
pub const SEE_QUICK: &str = include_str!("../guides/see-quick.txt");
pub const TALK_QUICK: &str = include_str!("../guides/talk-quick.txt");
/// Behind SEE, when the model has its own computer tool as well.
pub const TOOL: &str = include_str!("../guides/tool.txt");
/// A second look by somebody who did not do the work.
pub const REVIEW: &str = include_str!("../guides/review.txt");
/// Asked before an app is opened that the user did not name. Whoever answers sees the request only, never a page.
pub const SCOPE: &str = include_str!("../guides/scope.txt");
pub const WISH: &str = include_str!("../guides/wish.txt");
/// Before a form is saved.
pub const PROOF: &str = include_str!("../guides/proof.txt");
pub const EXPLAIN: &str = include_str!("../guides/explain.txt");
pub const HINT: &str = include_str!("../guides/hint.txt");
/// Of a page: what to read out of it.
pub const PAGE: &str = include_str!("../guides/page.txt");
pub const DIGEST: &str = include_str!("../guides/digest.txt");
pub const COMPOSE: &str = include_str!("../guides/compose.txt");
/// What stands on a chess board in a picture.
pub const CHESS_READ: &str = include_str!("../guides/chess-read.txt");
pub use crate::listed::UNSEEN;
