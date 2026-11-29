pub mod client;
pub mod events;
pub mod pipe;
pub mod types;

pub use client::{CinemaRpcClient, EventHandler, RpcError};
pub use events::{HelloPayload, HostMessage, PeekPayload, ReplyPayload, UpdateProgressPayload};
pub use pipe::{MAX_FRAME_BYTES, decode_frame_len, encode_frame, read_frame, write_frame};
pub use types::*;
