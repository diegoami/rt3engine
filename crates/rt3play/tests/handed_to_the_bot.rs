//! A person's own game goes to the bot and comes back (#653), by the mouse: from the menu and
//! from the bar, as often as one likes. It stays one kept game, whose log says who had it
//! when. It needs `RT3_HOME` and skips without.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use engine::session::{Outcome, Session, SessionOrder};
use rt3ctl::diary::Diary;
use rt3ctl::player;
use rt3ctl::session_cmd::SessionStore;
use rt3play::chrome::{Control, MenuDo, MenuPage, Viewing, Watching};
use rt3play::clock::{SessionClock, Speed};
use rt3play::launch::{prepare, NotHanded, Pair, Play, Shelf, Shown};
use rt3play::skin::Skin;
use rt3play::watch::{self, TICK_MS};
use rt3play::{HostKey, PointerState, Poll, Projection, SessionHost};

mod common;
use common::Window;

const ASK: Control = Control::Menu(MenuDo::Show(MenuPage::Bot));
const LET: Control = Control::Menu(MenuDo::LetTheBot);
const NOT: Control = Control::Menu(MenuDo::GoOn);

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping");
    }
    home
}

fn shelf(tag: &str) -> (Temp, Shelf) {
    let name = format!("rt3play-hands-{tag}-{}", std::process::id());
    let folder = Temp(std::env::temp_dir().join(name));
    let shelf = Shelf::new(folder.0.clone(), "the folder".to_string());
    (folder, shelf)
}

fn play() -> Play {
    Play {
        width: 1280,
        height: 800,
        projection: Projection::ThreeD,
        boxes: true,
        profile: Default::default(),
    }
}

/// The player's window on a kept game.
fn open(pair: &Pair, home: &Path) -> Window {
    let (checkpoint, log) = (pair.checkpoint.clone(), pair.log.clone());
    let skin = Rc::new(Skin::plain());
    let opened = prepare(checkpoint, log, Some(home.to_path_buf()), skin, play());
    let (mut chrome, host) = opened.expect("it opens");
    chrome.close_briefing();
    let mut clock = SessionClock::new(TICK_MS, false);
    clock.set_paused(true, 0);
    Window {
        chrome,
        host,
        clock,
    }
}

/// Begins a map as a person does, with one station, some days on.
fn begun(shelf: &Shelf, home: &Path, map: &str) -> Pair {
    let pair = shelf.create(home, map, true).expect("a new game");
    let files = (pair.checkpoint.clone(), pair.log.clone());
    let opened = SessionStore::open(files.0, files.1, Some(home.to_path_buf()));
    let mut opened = opened.expect("it opens");
    let mut session: Session = opened.session.clone();
    let mut give = |session: &mut Session, order: SessionOrder| {
        session.apply(order.clone()).expect("an order");
        opened.store.commit(session, &order).expect("it is kept");
    };
    while let Some(event) = session.asked().map(|asked| asked.event.id) {
        give(
            &mut session,
            SessionOrder::AnswerChoice { event, answer: 1 },
        );
    }
    let at = session.places()[0].at;
    let site = (0..400).map(|nth| SessionOrder::BuildTracksideStation {
        at: [
            at[0] + 40.0 + f64::from(nth % 20) * 30.0,
            at[1] + f64::from(nth / 20) * 30.0,
        ],
        heading: 0.0,
        size: Default::default(),
    });
    let mut site = site.filter(|order| session.clone().apply(order.clone()).is_ok());
    let site = site.next().expect("a site");
    give(&mut session, site);
    session.step_ticks(11);
    opened.store.save(&session).expect("it is kept");
    pair
}

fn click(window: &mut Window, control: Control, now: &mut u64) {
    *now += 200;
    window.click_control(control, *now);
    *now += 100;
    window.poll(&Poll {
        t_ms: *now,
        ..Poll::default()
    });
}

/// Hands the game over by the bar's button and its question.
fn hand(window: Window, shelf: &Shelf, pair: &Pair, now: &mut u64) -> Shown {
    let mut window = window;
    click(&mut window, ASK, now);
    assert!(window.chrome.menu_open() && window.clock.paused());
    click(&mut window, LET, now);
    assert!(!window.chrome.menu_open());
    assert!(window.chrome.hands_to_the_bot());
    assert!(!window.chrome.hands_to_the_bot(), "once");
    let shown = shelf.hand_to_the_bot(window.chrome, window.host, pair.clone());
    shown.map_err(|NotHanded(back)| back.0).expect("the bot's")
}

fn look(shown: &mut Shown, clock: &mut SessionClock, pointer: PointerState, now: &mut u64) {
    *now += 16;
    let poll = Poll {
        pointer,
        t_ms: *now,
        ..Poll::default()
    };
    let (chrome, host) = (&mut shown.chrome, &mut shown.host);
    watch::poll(chrome, host, clock, &mut shown.watch, &poll, false);
    assert_eq!(shown.watch.failure(), None);
}

/// Watches the bot for so many months, clicks on Take over, and has the game back.
fn watched(mut shown: Shown, months: u32, (shelf, home): (&Shelf, &Path), now: &mut u64) -> Window {
    let mut clock = SessionClock::new(TICK_MS, false);
    clock.run(Speed::VeryFast, *now);
    let last = shown.host.session().month() + months;
    while shown.host.session().month() < last {
        let before = shown.host.session().tick();
        look(&mut shown, &mut clock, PointerState::default(), now);
        if shown.host.session().tick() == before {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    assert_eq!(shown.chrome.rect_of(ASK), None, "the bot has it already");
    let take = shown.chrome.rect_of(Control::Watch(Viewing::TakeOver));
    let (x, y) = take.expect("the bar").centre();
    for primary in [false, true, false] {
        let position = Some((x as f32, y as f32));
        let pointer = PointerState {
            position,
            primary,
            ..PointerState::default()
        };
        look(&mut shown, &mut clock, pointer, now);
    }
    assert!(shown.watch.asks_for_it());
    let pair = shown.pair.clone().expect("it is kept");
    let mine = shelf.hand_over(home, &mut shown).expect("it is mine");
    assert_eq!(mine, pair);
    let Shown { chrome, host, .. } = shown;
    let mut clock = SessionClock::new(TICK_MS, false);
    clock.set_paused(true, *now);
    Window {
        chrome,
        host,
        clock,
    }
}

/// Who had the game when, by its log.
fn hands(host: &SessionHost) -> Vec<(u64, String)> {
    let log = host.log();
    let log = log.borrow();
    let hands = log.events().iter();
    let hands = hands.filter(|one| one.words.ends_with(" from here"));
    let hands = hands.map(|one| (one.tick, one.words.clone()));
    hands.collect()
}

#[test]
fn a_game_goes_to_the_bot_and_back_as_often_as_one_likes() {
    let Some(home) = home() else { return };
    let (_folder, shelf) = shelf("often");
    let pair = begun(&shelf, &home, "Ireland");
    let mut window = open(&pair, &home);
    let mut now = 1_000;
    let own = window.host.orders().to_vec();
    let digest = window.host.session().state_digest();

    // Asked, and not wanted: the game is as it was.
    click(&mut window, ASK, &mut now);
    click(&mut window, NOT, &mut now);
    assert!(!window.chrome.menu_open() && !window.chrome.hands_to_the_bot());
    // The menu has it too.
    window.poll(&Poll {
        keys: vec![HostKey::Escape],
        t_ms: now + 50,
        ..Poll::default()
    });
    now += 100;
    window.poll(&Poll {
        t_ms: now,
        ..Poll::default()
    });
    assert!(window.chrome.menu_open());
    assert!(window.chrome.rect_of(ASK).is_some());
    click(&mut window, NOT, &mut now);
    assert_eq!(window.host.session().state_digest(), digest);

    // The view stays where the player had it.
    let view = window.host.view().centre();
    let start = window.host.session().tick();
    let shown = hand(window, &shelf, &pair, &mut now);
    let moved = shown.host.view().centre();
    assert!((moved[0] - view[0]).hypot(moved[1] - view[1]) < 1.0);
    assert_eq!(shown.host.session().state_digest(), digest);
    let mut window = watched(shown, 4, (&shelf, &home), &mut now);
    let first = window.host.orders().len();
    assert_eq!(window.host.orders()[..own.len()], own);
    assert!(first > own.len(), "the bot did something");

    // What came on sale while one watched is no news.
    assert!(window.host.new_things().is_empty());
    // It is a player's window again: time runs, orders are taken, and it can be handed over.
    let back = window.host.session().tick();
    window.clock.run(Speed::VeryFast, now);
    while window.host.session().tick() < back + 20 {
        now += 50;
        window.poll(&Poll {
            t_ms: now,
            ..Poll::default()
        });
        window.read_on(now);
    }
    window.clock.set_paused(true, now);
    let again = window.host.session().tick();
    let shown = hand(window, &shelf, &pair, &mut now);
    let mut window = watched(shown, 3, (&shelf, &home), &mut now);
    let told = hands(&window.host);
    let when: Vec<(u64, &str)> = told.iter().map(|one| (one.0, &*one.1)).collect();
    let end = window.host.session().tick();
    let (bot, you) = ("The bot plays from here", "You play from here");
    assert_eq!(when, [(start, bot), (back, you), (again, bot), (end, you)]);
    // And whose each order is, by what is written beside the game.
    let written = rt3ctl::diary::beside(&pair.checkpoint).into_iter();
    let written = written.filter(|one| one.hands_to_the_bot().is_some());
    let from: Vec<usize> = written.map(|one| one.after).collect();
    assert_eq!(from[..2], [own.len(), first]);
    assert_eq!(from[3], window.host.orders().len());

    // One kept game, which comes to the same, with the same log.
    window.host.save().expect("kept");
    let digest = window.host.session().state_digest();
    let orders = window.host.orders().to_vec();
    drop(window);
    let games = shelf.games(None);
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].bot, None, "it is the player's");
    assert_eq!(games[0].played, rt3ctl::whose::Played::Bot, "in part");
    let whose = rt3ctl::whose::hands(&pair.checkpoint);
    use rt3ctl::whose::Whose::{Bot, You};
    let at = [0, own.len()].map(|order| whose.of(order));
    assert_eq!(at, [Some(You), Some(Bot)]);
    let window = open(&pair, &home);
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.orders(), orders);
    assert_eq!(hands(&window.host), told);
    drop(window);

    // It can be watched from its first order to there.
    let files = (pair.checkpoint.clone(), pair.log.clone());
    let skin = Rc::new(Skin::plain());
    let shown = watch::open(files.0, files.1, Some(home.clone()), skin, play());
    let (chrome, host, watch) = shown.expect("it opens");
    let mut shown = Shown {
        chrome,
        host,
        watch,
        pair: None,
    };
    let mut clock = SessionClock::new(TICK_MS, false);
    clock.run(Speed::VeryFast, now);
    while !shown.watch.over() {
        look(&mut shown, &mut clock, PointerState::default(), &mut now);
    }
    assert_eq!(shown.host.session().state_digest(), digest);
}

/// The window is closed while the bot plays: whoever opens the game next plays it.
#[test]
fn a_game_that_was_closed_in_the_bots_hands_is_the_players_again() {
    let Some(home) = home() else { return };
    let (_folder, shelf) = shelf("closed");
    let pair = begun(&shelf, &home, "Ireland");
    let mut now = 1_000;
    let mut shown = hand(open(&pair, &home), &shelf, &pair, &mut now);
    let mut clock = SessionClock::new(TICK_MS, false);
    clock.run(Speed::VeryFast, now);
    for _ in 0..400 {
        look(&mut shown, &mut clock, PointerState::default(), &mut now);
    }
    shown.watch.keep(&mut shown.host).expect("kept");
    let digest = shown.host.session().state_digest();
    drop(shown);
    assert!(Diary::of(&pair.checkpoint).is_in_the_bots_hands());
    let window = open(&pair, &home);
    assert_eq!(window.host.session().state_digest(), digest);
    pair.is_played_by_you(&window.host);
    assert!(!Diary::of(&pair.checkpoint).is_in_the_bots_hands());
    assert_eq!(hands(&window.host).len(), 2);
}

/// A game of the campaign that the bot plays a part of is not counted there any more, which
/// the question says before.
#[test]
fn the_campaign_does_not_count_a_game_of_the_bots() {
    let Some(home) = home() else { return };
    let (_folder, shelf) = shelf("campaign");
    let pair = begun(&shelf, &home, "Ireland");
    let sign = pair.checkpoint.with_extension("campaign");
    fs::write(&sign, "of the campaign\n").expect("a sign");
    assert!(pair.is_of_the_campaign());
    let mut window = open(&pair, &home);
    let mut now = 1_000;
    click(&mut window, ASK, &mut now);
    let short = window.chrome.menu_rect().expect("the question").h;
    click(&mut window, NOT, &mut now);
    window.chrome.tell_campaign(Some(false));
    click(&mut window, ASK, &mut now);
    let sheet = window.chrome.menu_rect().expect("the question");
    assert!(sheet.h > short, "one line more");
    click(&mut window, NOT, &mut now);
    assert!(pair.is_of_the_campaign());
    let shown = hand(window, &shelf, &pair, &mut now);
    assert!(!pair.is_of_the_campaign());
    drop(shown);
}

/// Where the bot cannot play the button says why, and there is nothing else to click.
#[test]
fn the_button_says_why_the_bot_cannot() {
    let Some(home) = home() else { return };
    let (_folder, shelf) = shelf("why");
    for (map, costs) in [("Go West!", true), ("War Effort", true), ("Ireland", false)] {
        let pair = shelf.create(&home, map, costs).expect("a new game");
        let mut window = open(&pair, &home);
        let mut now = 1_000;
        window.poll(&Poll {
            t_ms: now,
            ..Poll::default()
        });
        assert!(window.chrome.rect_of(ASK).is_some(), "{map}");
        click(&mut window, ASK, &mut now);
        assert!(window.chrome.menu_open());
        let open = window.chrome.controls();
        assert_eq!(open.iter().map(|one| one.0).collect::<Vec<_>>(), [NOT]);
        click(&mut window, NOT, &mut now);
        let why = player::why_not(window.host.session()).expect("a reason");
        // And nothing changes hands behind it.
        let digest = window.host.session().state_digest();
        let back = shelf.hand_to_the_bot(window.chrome, window.host, pair);
        let Err(NotHanded(back)) = back else {
            panic!("{map}: the bot has it");
        };
        assert_eq!(back.0, why);
        assert_eq!(back.2.session().state_digest(), digest);
        assert_eq!(back.2.session().outcome(), Outcome::Pending);
    }
    // One that was opened by its files has no place to be handed over in.
    let pair = begun(&shelf, &home, "Ireland");
    let mut window = open(&pair, &home);
    window.chrome.tell_only_opened();
    let mut now = 1_000;
    click(&mut window, ASK, &mut now);
    assert_eq!(window.chrome.rect_of(LET), None);
}

/// The button is there in a window of any size that has a menu's, and what to do next has its
/// room beside it.
#[test]
fn the_button_is_always_to_be_seen() {
    let Some(home) = home() else { return };
    let (_folder, shelf) = shelf("seen");
    let pair = begun(&shelf, &home, "Ireland");
    let mut window = open(&pair, &home);
    let sizes = [(1024, 768), (1280, 800), (1707, 960), (1920, 1080)];
    for (nth, (width, height)) in sizes.into_iter().enumerate() {
        rt3play::launch::resize(&mut window.chrome, &mut window.host, (width, height));
        window.poll(&Poll {
            t_ms: 1_000 + 100 * nth as u64,
            ..Poll::default()
        });
        let bar = window.chrome.controls();
        let own = window.chrome.rect_of(ASK).expect("the button");
        assert!(own.x > 0 && own.right() < i64::from(width));
        for (other, rect) in bar.iter().filter(|one| one.0 != ASK) {
            let apart = rect.right() <= own.x
                || own.right() <= rect.x
                || rect.bottom() <= own.y
                || own.bottom() <= rect.y;
            assert!(apart, "{other:?} lies on it at {width}");
        }
        // While the bot plays, Take over stands in the very same place, and the keys of the
        // recorder in one block at the left, clear of it.
        window.chrome.set_watching(Some(Watching {
            line: String::new(),
            paused: false,
            speed: Speed::Normal,
            by_hand: false,
            film: false,
        }));
        let take = Control::Watch(Viewing::TakeOver);
        assert_eq!(window.chrome.rect_of(take), Some(own));
        assert_eq!(window.chrome.rect_of(ASK), None);
        let keys = [
            Viewing::Slower,
            Viewing::Pause,
            Viewing::Faster,
            Viewing::Next,
            Viewing::Year,
        ];
        let keys = keys.map(|key| window.chrome.rect_of(Control::Watch(key)).expect("a key"));
        assert!(keys.windows(2).all(|two| two[0].right() == two[1].x));
        let speed = window.chrome.speed_rect().expect("the speed");
        assert_eq!(speed.x, keys[4].right());
        let others = window.chrome.controls().into_iter();
        let mut others =
            others.filter(|one| !matches!(one.0, Control::Watch(key) if key != Viewing::TakeOver));
        let bar = speed.y;
        assert!(
            others.all(|(_, rect)| rect.y > bar || rect.x >= speed.right()),
            "{width}"
        );
        window.chrome.set_watching(None);
        let label = window.chrome.label_of(ASK);
        assert_eq!(label.as_deref(), Some("Bot plays"));
    }
}
