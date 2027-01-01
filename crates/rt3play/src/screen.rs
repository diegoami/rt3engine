//! The program's window on a thread of its own, and the game on another (#701). The window is
//! asked for the mouse and the keys every few milliseconds, however long a picture takes to
//! draw: so a click or a key that goes down and up within one picture is not lost, and the
//! window never stands still for the system.

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use minifb::{InputCallback, Key, KeyRepeat, MouseButton, MouseMode, Scale, Window, WindowOptions};

use crate::chrome::{Chrome, Typed};
use crate::keys::{self, Act, Held};
use crate::sounds::Sounds;
use crate::{HostKey, PointerState, Poll};

/// From one showing to the next.
const PACE: Duration = Duration::from_micros(16_667);
/// From one look at the mouse and the keys to the next.
const LOOKS: Duration = Duration::from_millis(4);
/// A picture that stays is shown again after so long, for a window that was covered.
const AGAIN: Duration = Duration::from_millis(100);
/// The game had the main thread's stack before, which is larger than another's.
const STACK: usize = 16 << 20;

/// The pixels of a picture, as the window takes them.
pub type Pixels = Arc<Vec<u32>>;

/// What the mouse and the keys did, from one look to the next.
#[derive(Debug, Clone, Default, PartialEq)]
struct Input {
    /// The pointer in the picture, as parts of its width and height.
    at: Option<(f32, f32)>,
    /// The left, the middle and the right button.
    buttons: [bool; 3],
    wheel: f32,
    /// Keys that went down, and those that are held and repeat.
    fresh: Vec<Key>,
    repeats: Vec<Key>,
    held: Held,
    /// Those that are down.
    down: Vec<Key>,
    /// The letters they wrote, by the keyboard the player has.
    text: String,
}

impl Input {
    /// How the pointer and the buttons stand after it, with nothing new.
    fn stands(&self) -> Input {
        Input {
            wheel: 0.0,
            fresh: Vec::new(),
            repeats: Vec::new(),
            text: String::new(),
            ..self.clone()
        }
    }
}

/// What was done and not told yet. A change of a button stands alone, at the place where it
/// was: the game sees each. So does a key that is pressed again. All else between them is one.
#[derive(Debug, Default)]
struct Queue {
    waits: VecDeque<(Input, bool)>,
    last: Input,
}

impl Queue {
    fn push(&mut self, input: Input) {
        let before = self.waits.back().map_or(&self.last, |(input, _)| input);
        if before.buttons != input.buttons {
            self.waits.push_back((input, true));
            return;
        }
        match self.waits.back_mut() {
            Some((run, false)) if !input.fresh.iter().any(|key| run.fresh.contains(key)) => {
                run.at = input.at;
                run.held = input.held;
                run.down.clone_from(&input.down);
                run.wheel += input.wheel;
                run.fresh.extend(input.fresh);
                run.repeats.extend(input.repeats);
                run.text.push_str(&input.text);
            }
            _ => self.waits.push_back((input, false)),
        }
    }

    /// The next to tell; where nothing is new, how it stands.
    fn next(&mut self) -> Input {
        let quiet = |one: &(Input, bool)| {
            let (input, edge) = one;
            let keys = !(input.fresh.is_empty() && input.repeats.is_empty());
            !edge && input.wheel == 0.0 && !keys && input.text.is_empty()
        };
        // Where the pointer went on its way to a click costs no picture.
        if self.waits.len() > 1 && self.waits.front().is_some_and(quiet) {
            self.waits.pop_front();
        }
        let next = self.waits.pop_front().map(|(input, _)| input);
        let next = next.unwrap_or_else(|| self.last.clone());
        self.last = next.stands();
        next
    }

    /// Lets go of what waits: only how it stands now is left.
    fn forget(&mut self) {
        if let Some((input, _)) = self.waits.drain(..).next_back() {
            self.last = input.stands();
        }
    }
}

/// What the two threads tell each other.
#[derive(Debug, Default)]
struct Shared {
    queue: Queue,
    /// The window's size, and whether it is there and in front.
    size: (usize, usize),
    open: bool,
    active: bool,
    /// The next picture and title, once.
    picture: Option<(Pixels, (u32, u32))>,
    title: Option<String>,
    /// How long it took to show the last picture, and why one could not be shown.
    shown: Duration,
    failure: Option<String>,
}

type Link = Arc<Mutex<Shared>>;

fn lock(link: &Link) -> MutexGuard<'_, Shared> {
    link.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// The window as the game has it.
pub struct Screen {
    link: Link,
    /// Pixels of the window for one of a picture's.
    scale: usize,
    /// The picture that the window has.
    has: Option<Pixels>,
    last: Instant,
    /// The keys that went down by the last poll.
    /// What was typed by the last poll.
    typed: Typed,
    fresh: Vec<Key>,
    shifted: bool,
    down: Vec<HostKey>,
    /// What the window lets be heard.
    pub sounds: Sounds,
}

/// Opens a window of a size, else as large as the screen holds `shape`, and has `game` play in
/// it until that is done.
pub fn run<T: Send>(
    title: &str,
    size: Option<(u32, u32)>,
    shape: (usize, usize),
    scale: Scale,
    game: impl FnOnce(&mut Screen) -> T + Send,
) -> Result<T, String> {
    let (opens, by) = match size {
        Some((width, height)) => ((width as usize, height as usize), scale),
        None => (shape, Scale::FitScreen),
    };
    let how = WindowOptions {
        scale: by,
        resize: true,
        ..WindowOptions::default()
    };
    let mut window = Window::new(title, opens.0, opens.1, how)
        .map_err(|error| format!("open the window: {error}"))?;
    // The pace is kept in `present`.
    window.set_target_fps(0);
    let link = Link::default();
    {
        let mut shared = lock(&link);
        (shared.size, shared.open, shared.active) = (window.get_size(), true, true);
    }
    let mut screen = Screen {
        link: Arc::clone(&link),
        // `--scale` holds for every size the window has.
        scale: match scale {
            Scale::X2 => 2,
            Scale::X4 => 4,
            Scale::X8 => 8,
            Scale::X16 => 16,
            Scale::X32 => 32,
            _ => 1,
        },
        has: None,
        last: Instant::now(),
        typed: Typed::default(),
        fresh: Vec::new(),
        shifted: false,
        down: Vec::new(),
        sounds: Sounds::open(),
    };
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .name("game".to_string())
            .stack_size(STACK);
        let game = thread
            .spawn_scoped(scope, move || game(&mut screen))
            .map_err(|error| format!("start the game: {error}"))?;
        attend(&mut window, &link, &|| game.is_finished());
        // A game whose window was closed is still kept.
        drop(window);
        game.join()
            .map_err(|panic| std::panic::resume_unwind(panic))
    })
}

/// The keys as the system reports them, each press once.
#[derive(Debug, Default)]
struct Heard {
    held: BTreeSet<u8>,
    fresh: Vec<Key>,
    text: String,
}

struct Hears(Rc<RefCell<Heard>>);

impl InputCallback for Hears {
    fn add_char(&mut self, letter: u32) {
        let letter = char::from_u32(letter).filter(|one| !one.is_control());
        self.0.borrow_mut().text.extend(letter);
    }

    fn set_key_state(&mut self, key: Key, down: bool) {
        let mut heard = self.0.borrow_mut();
        // One that is held is reported again and again.
        if !down {
            heard.held.remove(&(key as u8));
        } else if heard.held.insert(key as u8) {
            heard.fresh.push(key);
        }
    }
}

/// Tells the game that the window is gone, however that came: a game whose window failed ends
/// and is kept, and does not wait for ever.
struct Closes<'a>(&'a Link);

impl Drop for Closes<'_> {
    fn drop(&mut self) {
        lock(self.0).open = false;
    }
}

/// Shows what the game draws and tells it of the mouse and the keys, until the game is done or
/// the window is closed.
fn attend(window: &mut Window, link: &Link, done: &dyn Fn() -> bool) {
    let _closes = Closes(link);
    let heard = Rc::new(RefCell::new(Heard::default()));
    window.set_input_callback(Box::new(Hears(Rc::clone(&heard))));
    // The window draws from this for as long as it has no other.
    let mut picture: Option<(Pixels, (u32, u32))> = None;
    let (mut size, mut when) = (window.get_size(), Instant::now());
    let (mut told, mut held) = (Input::default(), Input::default());
    while window.is_open() && !done() {
        let (new, title) = {
            let mut shared = lock(link);
            (shared.picture.take(), shared.title.take())
        };
        if let Some(title) = title {
            window.set_title(&title);
        }
        let fresh = new.is_some();
        let old = match new {
            Some(new) => picture.replace(new),
            None => None,
        };
        let stale = when.elapsed() >= AGAIN || window.get_size() != size;
        size = window.get_size();
        match &picture {
            Some((pixels, (width, height))) if fresh || stale => {
                let began = Instant::now();
                let shown = window.update_with_buffer(pixels, *width as usize, *height as usize);
                when = Instant::now();
                let mut shared = lock(link);
                if fresh {
                    shared.shown = began.elapsed();
                }
                if let Err(error) = shown {
                    shared.failure = Some(format!("show the frame: {error}"));
                }
            }
            _ => window.update(),
        }
        drop(old);
        // The window library asks where the pointer is before it hears of a button: where a
        // press was is known at the next look.
        let next = look(window, &heard);
        let input = Input {
            at: next.at,
            ..std::mem::replace(&mut held, next)
        };
        {
            let mut shared = lock(link);
            (shared.size, shared.active) = (window.get_size(), window.is_active());
            let same = input.stands();
            if input != told {
                shared.queue.push(input);
            }
            told = same;
        }
        std::thread::sleep(LOOKS);
    }
}

/// The mouse and the keys after an update of the window.
fn look(window: &Window, heard: &Rc<RefCell<Heard>>) -> Input {
    let (width, height) = window.get_size();
    let part = |at: f32, all: usize| at / all.max(1) as f32;
    let pressed = window.get_keys_pressed(KeyRepeat::No);
    let mut repeats = window.get_keys_pressed(KeyRepeat::Yes);
    // The press itself is among those that were heard.
    repeats.retain(|key| !pressed.contains(key));
    // Borrowed once: two borrows in the value below would both last to its end.
    let (fresh, text) = {
        let mut heard = heard.borrow_mut();
        (
            std::mem::take(&mut heard.fresh),
            std::mem::take(&mut heard.text),
        )
    };
    Input {
        at: window
            .get_unscaled_mouse_pos(MouseMode::Discard)
            .map(|(x, y)| (part(x, width), part(y, height))),
        buttons: [MouseButton::Left, MouseButton::Middle, MouseButton::Right]
            .map(|button| window.get_mouse_down(button)),
        wheel: window.get_scroll_wheel().map_or(0.0, |(_, y)| y),
        fresh,
        text,
        repeats,
        down: match window.is_active() {
            true => window.get_keys(),
            false => Vec::new(),
        },
        held: Held {
            ctrl: window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl),
            shift: window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift),
        },
    }
}

impl Screen {
    pub fn is_open(&self) -> bool {
        lock(&self.link).open
    }

    /// Whether the window is in front.
    pub fn is_active(&self) -> bool {
        lock(&self.link).active
    }

    pub fn set_title(&self, title: &str) {
        lock(&self.link).title = Some(title.to_string());
    }

    /// How long it took to show the last picture.
    pub fn shown(&self) -> Duration {
        lock(&self.link).shown
    }

    /// The size a picture is drawn at to fill the window as it is now. In a window that is
    /// smaller than the controls need, the picture is shown smaller than it is.
    pub fn size(&self) -> (u32, u32) {
        let (width, height) = lock(&self.link).size;
        let side = |side: usize| u32::try_from(side / self.scale).unwrap_or(u32::MAX);
        Chrome::fitting(side(width), side(height))
    }

    /// Whether the shift key was held at the last [`Screen::poll`].
    pub fn shifted(&self) -> bool {
        self.shifted
    }

    /// What the mouse and the keys did next, for a picture of this size.
    pub fn poll(&mut self, clock: &Instant, size: (u32, u32)) -> Poll {
        let input = lock(&self.link).queue.next();
        let again: Vec<Key> = (input.fresh.iter().chain(&input.repeats))
            .copied()
            .collect();
        let host = keys::polled;
        let acts = keys::acts(&again, &input.fresh, input.held);
        let [primary, middle, secondary] = input.buttons;
        let pressed = |key: Key| input.fresh.contains(&key);
        let backs = again.iter().filter(|key| **key == Key::Backspace);
        self.typed = Typed {
            back: backs.count(),
            done: pressed(Key::Enter) || pressed(Key::NumPadEnter),
            gives_up: pressed(Key::Escape),
            text: input.text,
        };
        self.fresh = input.fresh;
        self.shifted = input.held.shift;
        self.down = keys::acts(&input.down, &[], input.held)
            .into_iter()
            .filter_map(host)
            .collect();
        Poll {
            pointer: PointerState {
                position: input
                    .at
                    .map(|(x, y)| (x * size.0 as f32, y * size.1 as f32)),
                primary,
                middle,
                secondary,
                wheel: input.wheel,
            },
            keys: acts.into_iter().filter_map(host).collect(),
            t_ms: clock.elapsed().as_millis() as u64,
        }
    }

    /// Lets go of the clicks and the keys that nobody was told of, as when a map was read: they
    /// were not meant for what is shown now.
    pub fn forget(&mut self) {
        lock(&self.link).queue.forget();
        self.fresh.clear();
        self.typed = Typed::default();
    }

    /// What the keys do that are down as of the last poll, of those that go on for as long.
    pub fn down(&self) -> &[HostKey] {
        &self.down
    }

    /// The keys that went down by the last poll.
    pub fn fresh(&self) -> &[Key] {
        &self.fresh
    }

    /// What was typed by the last poll, for where a name is asked for.
    pub fn typed(&self) -> &Typed {
        &self.typed
    }

    /// What they are for that do something once a press.
    pub fn asked(&self) -> Vec<Act> {
        keys::acts(&[], &self.fresh, Held::default())
    }

    /// Has the window show a picture, and keeps the pace.
    pub fn present(&mut self, pixels: &Pixels, size: (u32, u32)) -> Result<(), String> {
        let has = self.has.as_ref();
        let mut shared = lock(&self.link);
        if !has.is_some_and(|has| Arc::ptr_eq(has, pixels)) {
            shared.picture = Some((Arc::clone(pixels), size));
        }
        let failure = shared.failure.take();
        drop(shared);
        self.has = Some(Arc::clone(pixels));
        std::thread::sleep(PACE.saturating_sub(self.last.elapsed()));
        self.last = Instant::now();
        failure.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> Input {
        Input {
            at: Some((x, 0.5)),
            ..Input::default()
        }
    }

    fn down(x: f32) -> Input {
        Input {
            buttons: [true, false, false],
            ..at(x)
        }
    }

    #[test]
    fn a_click_within_one_picture_is_seen_down_and_up_where_it_was() {
        let mut queue = Queue::default();
        for input in [at(0.1), at(0.2), down(0.2), at(0.2), at(0.7), at(0.9)] {
            queue.push(input);
        }
        let seen: Vec<Input> = (0..5).map(|_| queue.next()).collect();
        assert_eq!(seen, [down(0.2), at(0.2), at(0.9), at(0.9), at(0.9)]);
    }

    #[test]
    fn two_clicks_are_two() {
        let mut queue = Queue::default();
        for input in [down(0.3), at(0.3), down(0.6), at(0.6)] {
            queue.push(input);
        }
        let presses = (0..6).filter(|_| queue.next().buttons[0]).count();
        assert_eq!(presses, 2);
    }

    #[test]
    fn keys_and_the_wheel_are_told_once_and_none_is_lost() {
        let mut queue = Queue::default();
        let key = |key, wheel| Input {
            fresh: vec![key],
            wheel,
            ..at(0.4)
        };
        queue.push(key(Key::H, 1.0));
        queue.push(key(Key::Tab, 0.5));
        queue.push(down(0.4));
        let first = queue.next();
        assert_eq!((first.fresh, first.wheel), (vec![Key::H, Key::Tab], 1.5));
        assert!(!first.buttons[0]);
        assert_eq!(queue.next(), down(0.4));
        assert_eq!(queue.next(), down(0.4), "it is still held");
    }

    #[test]
    fn a_key_pressed_twice_is_told_twice() {
        let mut queue = Queue::default();
        let escape = Input {
            fresh: vec![Key::Escape],
            ..at(0.4)
        };
        queue.push(escape.clone());
        queue.push(escape.clone());
        assert_eq!(
            [queue.next(), queue.next(), queue.next()],
            [escape.clone(), escape, at(0.4)]
        );
    }

    #[test]
    fn what_was_done_while_a_map_was_read_is_let_go_of() {
        let mut queue = Queue::default();
        for input in [down(0.1), at(0.1), down(0.6)] {
            queue.push(input);
        }
        queue.forget();
        assert_eq!(queue.next(), down(0.6), "the button is still held");
        queue.push(at(0.6));
        assert_eq!(queue.next(), at(0.6));
    }

    #[test]
    fn a_drag_goes_along_while_the_button_is_held() {
        let mut queue = Queue::default();
        for input in [down(0.1), down(0.2), down(0.3)] {
            queue.push(input);
        }
        assert_eq!(queue.next(), down(0.1));
        assert_eq!(queue.next(), down(0.3));
        queue.push(down(0.5));
        queue.push(at(0.5));
        assert_eq!(queue.next(), at(0.5));
    }

    #[test]
    fn a_held_key_is_one_press_until_it_is_let_go() {
        let heard = Rc::new(RefCell::new(Heard::default()));
        let mut hears = Hears(Rc::clone(&heard));
        for down in [true, true, true, false, true] {
            hears.set_key_state(Key::H, down);
        }
        assert_eq!(heard.borrow().fresh, [Key::H, Key::H]);
    }
}
