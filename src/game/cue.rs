//! Cues: what the game would sound, for whoever plays it. Nothing here makes
//! a noise, and without a player the game is silent.

use bevy_app::App;
use bevy_ecs::prelude::{Local, Message, MessageReader, MessageWriter, Res, ResMut, Resource};
use plurimus::bevy_input::ButtonState;
use plurimus::bevy_input::keyboard::{KeyCode, KeyboardInput};
use serde::{Deserialize, Serialize};

use super::intro::Intro;
use super::layout::Screen;
use super::menu::Menu;
use super::news::{befell, is_good_news};
use super::pause::Open;
use super::play::{Play, SEAT};
use super::settings::turned;
use super::ship;
use crate::sim::{ColonyEvent, Deed, Event, Mood, Phase, Race, SeatId};

/// What a sound effect is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// A choice, a setting or a box on the map moved, or the sound came on.
    Move,
    /// Something was chosen, or opened.
    Choose,
    /// Something was closed.
    Back,
    /// The title or the last choice before a game was left for what follows.
    Launch,
    /// The manual turned a page.
    Page,
    /// A cat of this race speaks up: its turn starts, or it is looked at.
    Call(Race),
    /// The player, whose cat is of this race, asked for something they can't
    /// have.
    Refuse(Race),
    /// A cat's paw came down.
    Step,
    /// The boot of a human behind a cat came down.
    Boot,
    /// A cat came into the base.
    GoIn,
    /// A cat went out of the base.
    GoOut,
    /// Someone bought a human.
    Buy,
    /// Someone equipped a human.
    Equip,
    /// The Vet upgraded a human.
    Upgrade,
    /// Someone bought a survey.
    Survey,
    /// Someone did something on a plot.
    Place,
    /// Someone has a human work late.
    Overwork,
    /// Someone inspected a human.
    Inspect,
    /// Someone stirred up a rival's human.
    Incite,
    /// The Informant told someone something.
    Tip,
    /// The humans took or broke something of the player's.
    Mischief,
    /// The humans' mood got worse.
    Murmur,
    /// The player's humans had soup.
    Soup,
    /// The Milk Bar paid.
    Win,
    /// The humans rose.
    Alarm,
    /// Someone landed on a human.
    Pounce,
    /// Someone landed on nothing.
    Miss,
    /// A human got away.
    Escape,
    /// A human wandered off.
    Stray,
    /// Something happened to the colony.
    Scene(ColonyEvent),
    /// Something good happened to the player.
    GoodNews,
    /// Something bad did.
    BadNews,
    /// A salvage beacon lit up.
    Beacon,
    /// A land rush started.
    Rush,
    /// Someone got a plot.
    Claim,
    /// Every plot that makes this much shows another unit. Higher each time.
    Dot,
    /// The player went short of Rations or Power.
    Short,
    /// The bidding opened.
    Bell,
    /// The best bid rose or the best ask fell.
    Offer,
    /// A unit changed hands.
    Sale,
    /// The store sold its last unit.
    SoldOut,
    /// One of a clock's last seconds went by.
    Tick,
    /// An auction closed.
    Close,
    /// A round is over.
    Finish,
    /// The game is over.
    Over,
    /// The humans take their place on the final standings.
    Reveal,
    /// The intro typed a few letters.
    Type,
    /// The intro stamped something.
    Stamp,
}

/// One sound effect to play now.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    /// Which one.
    pub effect: Effect,
    /// How high to play it, as a multiple of its own pitch.
    pub pitch: f32,
    /// How loud to play it, as a multiple of its own volume.
    pub volume: f32,
}

/// A piece of music.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tune {
    /// On the title and the choices before a game.
    Theme,
    /// While the traders walk out of the ship, and on the standings.
    March,
    /// While everyone races to a free plot.
    Rush,
    /// During the traders' turns, by the humans' mood.
    Turns(Mood),
    /// At an auction or a land sale.
    Auction,
    /// While a trader hunts.
    Hunt,
    /// The ship's engine, while it is in the sky.
    Engine,
    /// The hum of the machine that began it all.
    Machine,
}

/// The music to play from now on, over and over, or `None` for silence. Sent
/// only when that changes. A tune asked for again after a silence goes on where
/// it was.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Music(pub Option<Tune>);

/// What the player wants to hear.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::game) enum Sound {
    #[default]
    On,
    /// The effects, and what an engine or a machine sounds like, which is no music to
    /// anybody.
    NoMusic,
    Off,
}

impl Sound {
    const ALL: [Self; 3] = [Self::On, Self::NoMusic, Self::Off];

    pub const fn name(self) -> &'static str {
        match self {
            Self::On => "On",
            Self::NoMusic => "No music",
            Self::Off => "Off",
        }
    }

    /// Goes `by` steps round what there is to choose.
    pub fn turn(&mut self, by: i32) {
        *self = Self::ALL[turned(*self as usize, by, Self::ALL.len())];
    }

    fn plays(self, tune: Tune) -> bool {
        self == Self::On || self == Self::NoMusic && matches!(tune, Tune::Engine | Tune::Machine)
    }
}

/// Whether the player has pressed a key that lets a page make a sound. One
/// that opens its sound before stays silent for good, and Esc does not count.
#[derive(Resource, Debug, Clone, Copy)]
pub(in crate::game) struct Awake(pub bool);

/// How loud a rival's doings are beside the player's own.
const RIVAL: f32 = 0.5;

/// What an event's cue depends on beside the event.
#[derive(Debug, Clone, Copy)]
pub(in crate::game) struct Around {
    /// The market's price, which an auction's cues are pitched by.
    pub price: i32,
    /// The player's own cat.
    pub race: Race,
    pub is_rivals_turn: bool,
}

impl Cue {
    /// An effect as it is.
    pub(in crate::game) const fn new(effect: Effect) -> Self {
        Self {
            effect,
            pitch: 1.0,
            volume: 1.0,
        }
    }

    /// An effect of something the trader in `seat` does.
    pub(in crate::game) const fn by(seat: SeatId, effect: Effect) -> Self {
        let volume = if seat.0 == SEAT.0 { 1.0 } else { RIVAL };
        Self {
            volume,
            ..Self::new(effect)
        }
    }

    pub(in crate::game) const fn pitched(self, pitch: f32) -> Self {
        Self { pitch, ..self }
    }

    /// The cue for something that happened, if it has one.
    pub(in crate::game) fn of(event: Event, around: Around) -> Option<Self> {
        let at = |offer: i32| (offer as f32 / around.price.max(1) as f32).clamp(0.5, 3.0);
        Some(match event {
            Event::Bid(offer) | Event::Ask(offer) => Self::new(Effect::Offer).pitched(at(offer)),
            Event::Traded { price, .. } => Self::new(Effect::Sale).pitched(at(price)),
            Event::SoldOut => Self::new(Effect::SoldOut),
            Event::Countdown(_) if !around.is_rivals_turn => Self::new(Effect::Tick),
            Event::AuctionClosed => Self::new(Effect::Close),
            Event::RoundClosed => Self::new(Effect::Finish),
            Event::GameOver => Self::new(Effect::Over),
            Event::Claimed { seat, .. }
            | Event::Auctioned {
                won: Some((seat, _)),
                ..
            } => Self::by(seat, Effect::Claim),
            Event::Did { seat, deed, .. } => Self::by(seat, done(deed)),
            Event::Refused { seat: SEAT, .. } => Self::new(Effect::Refuse(around.race)),
            Event::Produced(units) => {
                Self::new(Effect::Dot).pitched(1.0 + 0.125 * f32::from(units.min(16)))
            }
            Event::Short { seat: SEAT, .. } => Self::new(Effect::Short),
            Event::MoodChanged { from, to } if to > from => Self::new(Effect::Murmur),
            Event::Fed { seat: SEAT, .. } => Self::new(Effect::Soup),
            Event::Stolen { seat: SEAT, .. } | Event::Sabotaged { seat: SEAT, .. } => {
                Self::new(Effect::Mischief)
            }
            Event::Rose(_) => Self::new(Effect::Alarm),
            Event::Caught { seat, .. } => Self::by(seat, Effect::Pounce),
            Event::Missed { seat, .. } => Self::by(seat, Effect::Miss),
            Event::Escaped { hunter, .. } => Self::by(hunter, Effect::Escape),
            Event::Won { seat, .. } | Event::Salvaged { seat, .. } => Self::by(seat, Effect::Win),
            Event::BeaconLit => Self::new(Effect::Beacon),
            Event::Happened(event) => Self::new(Effect::Scene(event)),
            Event::Strayed(seat) => Self::by(seat, Effect::Stray),
            Event::Countdown(_)
            | Event::Harvested
            | Event::Interest { .. }
            | Event::Fed { .. }
            | Event::Refused { .. }
            | Event::Short { .. }
            | Event::MoodChanged { .. }
            | Event::Stolen { .. }
            | Event::Sabotaged { .. }
            | Event::Auctioned { won: None, .. } => return None,
        })
    }
}

const fn news_of(is_good: bool) -> Effect {
    if is_good {
        Effect::GoodNews
    } else {
        Effect::BadNews
    }
}

/// The effect of a deed.
const fn done(deed: Deed) -> Effect {
    match deed {
        Deed::Buy => Effect::Buy,
        Deed::Equip(_) => Effect::Equip,
        Deed::Upgrade => Effect::Upgrade,
        Deed::Survey => Effect::Survey,
        Deed::Drink => Effect::Win,
        Deed::Place | Deed::PickUp | Deed::Read => Effect::Place,
        Deed::Overwork => Effect::Overwork,
        Deed::Inspect { .. } => Effect::Inspect,
        Deed::Incite => Effect::Incite,
        Deed::Ask => Effect::Tip,
    }
}

/// The cues of what happened in one frame. The end of a round stands for its
/// last auction's too, and the end of the game for its last round's.
fn heard(events: &[Event], around: Around) -> impl Iterator<Item = Cue> {
    let is_drowned = |event: &Event| match event {
        Event::AuctionClosed => events.contains(&Event::RoundClosed),
        Event::RoundClosed => events.contains(&Event::GameOver),
        _ => false,
    };
    let events = events.iter().filter(move |event| !is_drowned(event));
    events.filter_map(move |event| Cue::of(*event, around))
}

/// One frame's cues with each effect once, at its loudest, so the same sound
/// does not pile up on itself.
pub(in crate::game) fn each_once(cues: impl IntoIterator<Item = Cue>) -> Vec<Cue> {
    let mut once: Vec<Cue> = Vec::new();
    for cue in cues {
        match once.iter_mut().find(|it| it.effect == cue.effect) {
            Some(same) if same.volume < cue.volume => *same = cue,
            Some(_) => {}
            None => once.push(cue),
        }
    }
    once
}

/// Whether something is so now and was not a frame ago.
const fn begins(was: &mut bool, is: bool) -> bool {
    !std::mem::replace(was, is) && is
}

/// Gives a cue for each thing that happened this frame, unless the sound is off.
pub(in crate::game) fn give(
    play: Res<Play>,
    sound: Res<Sound>,
    (mut were_shown, mut had_card): (Local<bool>, Local<bool>),
    mut cues: MessageWriter<Cue>,
) {
    let card = befell(&play);
    let is_reveal = begins(&mut were_shown, play.humans().is_some());
    let is_dealt = begins(&mut had_card, card.is_some());
    if *sound == Sound::Off {
        return;
    }
    let around = Around {
        price: play.market().map_or(1, |market| market.price),
        race: play.cat(SEAT).race,
        is_rivals_turn: play.is_bots_turn(),
    };
    let reveal = is_reveal.then(|| Cue::new(Effect::Reveal));
    let card = card.filter(|_| is_dealt);
    let card = card.map(|turn| Cue::new(news_of(is_good_news(turn))));
    let compared = reveal.into_iter().chain(card);
    cues.write_batch(each_once(heard(play.events(), around).chain(compared)));
}

/// The music for what is on screen: what hums in the intro, the theme before a game, and
/// in one that goes on a tune for everything the traders do. What only happens to them has
/// its own sounds.
fn wanted(play: &Play, (menu, intro): (Menu, &Intro), open: Open) -> Option<Tune> {
    match menu {
        Menu::Playing => {}
        Menu::Intro => return Some(intro.tune()),
        _ => return Some(Tune::Theme),
    }
    if open.holds(play) {
        return None;
    }
    let view = play.view();
    match &view.phase {
        Phase::Arrival(_) if ship::walking_out(play).is_some() => Some(Tune::March),
        Phase::Arrival(_) | Phase::Departure(_) => Some(Tune::Engine),
        // The walk-out's march goes on into the table it walks to.
        Phase::Standings { .. } | Phase::Over => Some(Tune::March),
        Phase::LandRush(_) => Some(Tune::Rush),
        Phase::Turn(_) => Some(Tune::Turns(view.colony.mood)),
        Phase::Auction(_) => Some(Tune::Auction),
        Phase::Uprising(uprising) if uprising.hunter().is_some() => Some(Tune::Hunt),
        Phase::Uprising(_) | Phase::Happening { .. } | Phase::Production(_) => None,
    }
}

/// Notes the first key that lets a page make a sound.
pub(in crate::game) fn wake(mut keys: MessageReader<KeyboardInput>, mut awake: ResMut<Awake>) {
    awake.0 |= keys
        .read()
        .any(|key| key.state == ButtonState::Pressed && key.key_code != KeyCode::Escape);
}

/// Asks for other music when what is on screen or the player wants it, and for
/// silence when there is to be none, as in a window too small to play in.
pub(in crate::game) fn score(
    (play, open): (Res<Play>, Res<Open>),
    (menu, intro): (Res<Menu>, Res<Intro>),
    (sound, awake, screen): (Res<Sound>, Res<Awake>, Res<Screen>),
    mut asked: Local<Option<Music>>,
    mut music: MessageWriter<Music>,
) {
    let wanted = wanted(&play, (*menu, &intro), *open);
    let is_heard = awake.0 && screen.0.is_some();
    let now = Music(wanted.filter(|tune| is_heard && sound.plays(*tune)));
    if asked.replace(now) != Some(now) {
        music.write(now);
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Sound>();
    // Only a page has to wait for a key.
    app.insert_resource(Awake(!cfg!(target_arch = "wasm32")));
    app.add_message::<Cue>();
    app.add_message::<Music>();
}
