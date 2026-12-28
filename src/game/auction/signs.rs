//! The text in the hall: prices beside the cats, and what each trader has
//! under their column. In a large window it is in our letters.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Entity, Query, Res, Single, With};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_transform::components::Transform;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::{Color, Style, Stylize};
use plurimus::ratatui_core::text::Line;
use plurimus::ratatui_widgets::paragraph::Paragraph;
use plurimus::sprite::PixelBlock;
use plurimus::widget::{UiArea, UiWidget};

use super::{COLUMN, FOOTER, STORE, TRACK, WAITING, beside, column, drawn, shown, track};
use crate::game::art::Art;
use crate::game::hud::{self, NOWHERE, TextCamera, Written};
use crate::game::layout::{AUCTION, Layout, Screen};
use crate::game::letters;
use crate::game::play::{Play, SEAT, name};
use crate::game::sprite::{self, CLEAR};
use crate::game::words::version;
use crate::sim::{Lot, Market, SeatId, Side, Stage, View, credits};

/// One piece of text.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Sign {
    /// What the store has.
    Store,
    /// What the store charges this client's trader.
    Sells,
    /// What the store pays them.
    Buys,
    /// A trader's name, credits and units.
    Holdings(SeatId),
    /// The price a trader stands at, unless the window has room to draw it.
    Price(SeatId),
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<TextCamera>>) {
    let mut hang = |sign: Sign| {
        let lettered = (PixelBlock::default(), Transform::default(), AUCTION);
        commands.spawn((sign, hud::unwritten(*camera), lettered));
    };
    for sign in [Sign::Store, Sign::Sells, Sign::Buys] {
        hang(sign);
    }
    for seat in SeatId::ALL {
        hang(Sign::Holdings(seat));
        hang(Sign::Price(seat));
    }
}

/// Hangs each sign where it belongs and writes it again when it changes. With
/// no market on, or nothing to say, it is not drawn.
pub(super) fn write(
    play: Res<Play>,
    art: Res<Art>,
    screen: Res<Screen>,
    mut signs: Query<(&Sign, &mut Written, &mut UiWidget, &mut UiArea, Lettered)>,
) {
    for (sign, mut written, mut widget, mut area, (mut sprite, mut transform)) in &mut signs {
        let market = play.market().filter(|_| play.for_sale().is_none());
        let large = market.zip(screen.0.filter(Layout::is_large));
        let (rows, palette, at) = large
            .and_then(|(market, layout)| sign.letters(market, play.view(), &art, &layout))
            .unwrap_or_default();
        if sprite.rows != rows {
            (sprite.rows, sprite.palette) = (rows, palette);
        }
        if let Some(layout) = screen.0 {
            transform.set_if_neq(layout.place(at, sprite::size(&sprite.rows), SIGN_Z));
        }
        let shown = market.zip(screen.0).and_then(|(market, layout)| {
            let text = sign.text(market, play.view(), &art);
            text.map(|text| (text, layout))
        });
        let Some((text, layout)) = shown else {
            area.set_if_neq(UiArea::Fixed(NOWHERE));
            continue;
        };
        area.set_if_neq(UiArea::Fixed(sign.place(&text, &play, &layout)));
        written.write(text, &mut widget, |text| sign.paint(text, &art));
    }
}

/// A sign's letters and where they stand.
type Lettered = (&'static mut PixelBlock, &'static mut Transform);

/// In front of the floor and behind the cats.
const SIGN_Z: f32 = 1.5;

/// What letters in the hall are drawn in.
const TEXT: char = 't';
const SELLS: char = 'r';
const BUYS: char = 'g';
const SUIT: char = 'u';
const FLOOR: char = 'f';

impl Sign {
    /// Its rows in our letters on a patch of floor, their colours, and the top
    /// left pixel in the world view, or `None` when it has nothing to say or
    /// is drawn by `prices`.
    fn letters(
        self,
        market: &Market,
        view: &View,
        art: &Art,
        layout: &Layout,
    ) -> Option<(Vec<String>, Vec<(char, Color)>, (f32, f32))> {
        if matches!(self, Self::Price(_)) {
            return None;
        }
        let plot = matches!(market.lot, Lot::Plot(_));
        let number = |credits: i32| credits.to_string();
        let (lines, ink): (Vec<String>, char) = match self {
            Self::Store if plot => (vec!["ONE".into(), "PLOT".into()], TEXT),
            Self::Store if market.is_off_world => (vec!["OFF".into(), "WORLD".into()], TEXT),
            Self::Store => (vec!["STORE".into(), market.store.to_string()], TEXT),
            Self::Sells => (vec![number(market.store_charges(SEAT)?)], SELLS),
            Self::Buys if plot => (vec![number(credits(market.low))], BUYS),
            Self::Buys => (vec![number(market.store_pays(SEAT)?)], BUYS),
            Self::Holdings(seat) | Self::Price(seat) => (holdings(market, view, seat), SUIT),
        };
        let footer = drawn(layout, f32::from(WAITING + TRACK + FOOTER));
        let wide = |pixels: u16| drawn(layout, pixels.into()) as usize;
        let (at, width) = match self {
            Self::Store => ((0.0, footer), wide(STORE)),
            Self::Holdings(seat) | Self::Price(seat) => {
                ((column(layout, seat), footer), wide(COLUMN))
            }
            Self::Sells | Self::Buys => {
                let height = if self == Self::Sells { 1.0 } else { 0.0 };
                let line = track(layout, height) - (letters::HEIGHT / 2 + 1) as f32;
                ((1.0, line), letters::width(&lines[0]) + 2)
            }
        };
        let seat = match self {
            Self::Holdings(seat) => seat,
            _ => SEAT,
        };
        let suit = art.suit(view.colony.cats[usize::from(seat.0)].suit).colour;
        let palette = vec![
            (TEXT, art.hall.text.into()),
            (SELLS, art.hall.sells.into()),
            (BUYS, art.hall.buys.into()),
            (SUIT, suit.into()),
            (FLOOR, art.hall.floor.into()),
        ];
        Some((on_floor(&lines, ink, width), palette, at))
    }

    /// What it says, line by line, or `None` when it has nothing to say.
    fn text(self, market: &Market, view: &View, art: &Art) -> Option<Vec<Line<'static>>> {
        let colony = &view.colony;
        let plot = match market.lot {
            Lot::Good(_) => None,
            Lot::Plot(plot) => colony.plot(plot).terrain,
        };
        match self {
            Self::Store if let Some(terrain) = plot => {
                Some(vec!["One plot".into(), terrain.name().into()])
            }
            Self::Store if market.is_off_world => {
                Some(vec!["Off-world".into(), "takes it all".into()])
            }
            Self::Store => Some(vec![
                "The store".into(),
                format!("{} left", market.store).into(),
            ]),
            Self::Sells => Some(vec![
                Line::from(format!("sells {}", market.store_charges(SEAT)?)).fg(art.hall.sells),
            ]),
            Self::Buys if plot.is_some() => Some(vec![
                Line::from(format!("from {}", credits(market.low))).fg(art.hall.buys),
            ]),
            Self::Buys => Some(vec![
                Line::from(format!("buys {}", market.store_pays(SEAT)?)).fg(art.hall.buys),
            ]),
            Self::Holdings(seat) => {
                let trader = market.trader(seat);
                let suit = art.suit(view.colony.cats[usize::from(seat.0)].suit).colour;
                Some(vec![
                    Line::from(format!("{} credits", trader.credits)).fg(suit),
                    match plot {
                        Some(_) => match colony.land(seat) {
                            1 => "1 plot".into(),
                            plots => format!("{plots} plots").into(),
                        },
                        None => stock(market, seat).into(),
                    },
                ])
            }
            Self::Price(seat) => Some(vec![Line::from(shown(market, seat)?.to_string()).bold()]),
        }
    }

    /// The cells it covers.
    fn place(self, text: &[Line], play: &Play, layout: &Layout) -> Rect {
        let world = layout.world;
        // Two pixels to a row.
        let row = |y: f32| world.y + (y / 2.0) as u16;
        let footer = row(drawn(layout, f32::from(WAITING + TRACK + FOOTER)));
        let wide = |pixels: u16| drawn(layout, pixels.into()) as u16;
        let length = text.iter().map(Line::width).max().unwrap_or(0) as u16;
        match self {
            Self::Store => Rect::new(world.x, footer, wide(STORE), 3),
            Self::Sells => Rect::new(world.x + 1, row(track(layout, 1.0)), length, 1),
            Self::Buys => Rect::new(world.x + 1, row(track(layout, 0.0)), length, 1),
            Self::Holdings(seat) => {
                let left = world.x + column(layout, seat) as u16;
                Rect::new(left, footer, wide(COLUMN), 3)
            }
            Self::Price(seat) => {
                let left = world.x + beside(layout, seat) as u16;
                let line = track(layout, play.height(seat).0.clamp(0.0, 1.0));
                Rect::new(left, row(line), length, 1)
            }
        }
    }

    fn paint(self, text: Paragraph<'static>, art: &Art) -> Paragraph<'static> {
        let on_floor = Style::new()
            .fg(art.hall.text.into())
            .bg(art.hall.floor.into());
        match self {
            Self::Store | Self::Holdings(_) => text.centered().style(on_floor),
            Self::Sells | Self::Buys | Self::Price(_) => text.style(on_floor),
        }
    }
}

/// Lines of letters in `ink`, each in the middle of `width` pixels of floor,
/// with a row of floor round them.
fn on_floor(lines: &[String], ink: char, width: usize) -> Vec<String> {
    let floor = FLOOR.to_string();
    let mut rows = vec![floor.repeat(width)];
    for line in lines {
        for row in letters::inked(letters::rows(line), ink) {
            let row = row.replace(CLEAR, &floor);
            let left = width.saturating_sub(row.len()) / 2;
            let right = width.saturating_sub(left + row.len());
            rows.push(floor.repeat(left) + &row + &floor.repeat(right));
        }
        rows.push(floor.repeat(width));
    }
    rows
}

/// A trader's credits, then their stock and need, or their plots in a land
/// sale, short enough for their column.
fn holdings(market: &Market, view: &View, seat: SeatId) -> Vec<String> {
    let trader = market.trader(seat);
    let second = match (market.lot, trader.need) {
        (Lot::Plot(_), _) => match view.colony.land(seat) {
            1 => "1 PLOT".into(),
            plots => format!("{plots} PLOTS"),
        },
        (Lot::Good(_), 0) => trader.stock.to_string(),
        (Lot::Good(_), need) => format!("{}/{need}", trader.stock),
    };
    vec![trader.credits.to_string(), second]
}

/// What a trader has, and what of it they will use.
fn stock(market: &Market, seat: SeatId) -> String {
    let trader = market.trader(seat);
    match trader.need {
        0 => format!("has {}", trader.stock),
        need => format!("has {}, needs {need}", trader.stock),
    }
}

/// What comes after the news that the store is sold out.
const SOLD_OUT: [&str; 3] = [
    "It asks everyone to remain calm.",
    "The shelves are for display.",
    "There was a sign, but it sold too.",
];

/// What the player is being asked, or who is trading.
pub(in crate::game) fn message(market: &Market, view: &View) -> String {
    let party = |seat: Option<SeatId>| match seat {
        Some(SEAT) => "you",
        Some(seat) => name(seat, view),
        None => "the store",
    };
    let side = market.trader(SEAT).side;
    match (market.stage, market.meeting) {
        (Stage::Declare(_), _) => {
            let side = match side {
                Side::Buy => "buying",
                Side::Sell => "selling",
            };
            format!("You are {side}. Walk down to buy, or up to sell.")
        }
        (_, Some(meeting)) if meeting.buyer == Some(SEAT) => {
            format!("You are buying from {}.", party(meeting.seller))
        }
        (_, Some(meeting)) if meeting.seller == Some(SEAT) => {
            format!("You are selling to {}.", party(meeting.buyer))
        }
        (_, Some(meeting)) => {
            let (seller, buyer) = (party(meeting.seller), party(meeting.buyer));
            format!("A sale from {seller} to {buyer}.")
        }
        (_, None) if side == Side::Sell => "Walk down to lower your price.".into(),
        (_, None) if market.is_off_world => {
            "Walk up to raise your bid. Off-world only buys.".into()
        }
        (_, None) if market.store == 0 => {
            // It can run out of more than one good in a round.
            let good = match market.lot {
                Lot::Good(good) => good as usize,
                Lot::Plot(_) => 0,
            };
            let rest = version(SOLD_OUT, view.colony.round as usize + good);
            format!("The store is sold out. {rest}")
        }
        (_, None) => "Walk up to raise your bid.".into(),
    }
}

/// How the sale of a plot stands, and who leads it.
pub(in crate::game) fn bidding(market: &Market, view: &View) -> (SeatId, String) {
    let leader = market.leader();
    let text = match leader {
        None => "Walk up to bid. The highest bid when time runs out wins.".into(),
        Some((SEAT, price)) => format!("You lead with {price}. You may still back down."),
        Some((seat, price)) => format!("{} leads with {price}.", name(seat, view)),
    };
    (leader.map_or(SEAT, |(seat, _)| seat), text)
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Startup, spawn.after(hud::spawn));
}
