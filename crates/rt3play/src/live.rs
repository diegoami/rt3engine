//! The bot at play on a thread of its own, for a window that watches (#653). It plays the
//! same start the window has and hands out what it did after every month: the window plays
//! that forward in its own time, so that looking on cannot change a game.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use engine::session::{Session, TimedOrder};
use rt3ctl::diary::Diary;
use rt3ctl::player;

/// What the bot did since it last told.
pub(crate) struct Told {
    pub orders: Vec<TimedOrder>,
    pub diary: Diary,
    /// The tick up to which all its orders are told; at this one more may come.
    pub known: u64,
    /// The game's state, where it has ended.
    pub end: Option<[u8; 32]>,
}

/// A game that is being played. Whoever lets go of it stops the bot.
pub(crate) struct Feed {
    from: Receiver<Result<Told, String>>,
    stop: Arc<AtomicBool>,
}

impl std::fmt::Debug for Feed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Feed")
    }
}

impl Feed {
    /// Lets the bot go on with a session. What was ordered in it before is not told.
    pub fn of(session: Session, map: &str, seed: u64) -> Feed {
        let (into, from) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (map, stopped) = (map.to_string(), Arc::clone(&stop));
        std::thread::spawn(move || {
            let (mut orders, mut lines) = (session.orders().len(), 0);
            let mut tell = |session: &Session, diary: &Diary, end| {
                let told = Told {
                    orders: session.orders()[orders..].to_vec(),
                    diary: diary.after(lines),
                    known: session.tick(),
                    end,
                };
                (orders, lines) = (session.orders().len(), diary.len());
                into.send(Ok(told)).is_ok()
            };
            let played = player::bot(session, &map, seed, &mut |session, diary| {
                !stopped.load(Ordering::Relaxed) && tell(session, diary, None)
            });
            // Nobody listens any more where the window is closed.
            if stopped.load(Ordering::Relaxed) {
                return;
            }
            match played {
                Ok((session, diary)) => {
                    let digest = session.state_digest();
                    tell(&session, &diary, Some(digest));
                }
                Err(why) => {
                    let _ = into.send(Err(why));
                }
            }
        });
        Feed { from, stop }
    }

    /// What was told since the last call.
    pub fn take(&self) -> Result<Vec<Told>, String> {
        let mut all = Vec::new();
        loop {
            match self.from.try_recv() {
                Ok(told) => all.push(told?),
                Err(TryRecvError::Empty) => return Ok(all),
                Err(TryRecvError::Disconnected) => {
                    let ended = all.last().is_some_and(|told: &Told| told.end.is_some());
                    return match ended {
                        true => Ok(all),
                        false => Err("The bot has stopped: it met a fault.".to_string()),
                    };
                }
            }
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
