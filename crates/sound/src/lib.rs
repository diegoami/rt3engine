//! Sound for a game (`docs/decisions/0011-sound.md`): it reads the files ([`clip`]), mixes
//! what sounds at a time ([`mix`]) and gives that to a loudspeaker, where there is one
//! ([`device`]). What sounds when is for the game to say.

pub mod clip;
pub mod device;
pub mod mix;

pub use clip::Clip;
pub use mix::{Desk, Play, Voice};
