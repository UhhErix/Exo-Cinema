pub mod host;
pub mod model;
pub mod protocol;
pub mod view;

pub use model::{Job, Screen, Setup};
pub use protocol::{Flags, Mode, Plan, plan};
pub use view::{WINDOW_H, WINDOW_W, view};

pub const VERSION: &str = env!("EXO_VERSION");
