//! Where things are kept from one run of the program to the next. The game says
//! what, and whoever launches it knows where.

use std::fmt::Debug;

use bevy_ecs::prelude::Resource;

/// What is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// The game being played, until its last round is over.
    Game,
    /// What was chosen in the settings.
    Settings,
    /// What the player goes by on which server, and the game there that was left.
    Online,
}

impl Item {
    /// What to keep it under: a file's name, or a key's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Game => "game.save",
            Self::Settings => "settings.ron",
            Self::Online => "online.ron",
        }
    }
}

/// Keeps things for the next run.
pub trait Shelf: Debug + Send + Sync + 'static {
    /// What was last kept, if it is there and can be read.
    fn read(&self, item: Item) -> Option<Vec<u8>>;
    /// Keeps `bytes` in place of what was there, and returns whether it could.
    fn write(&mut self, item: Item, bytes: &[u8]) -> bool;
    /// Keeps it no longer.
    fn clear(&mut self, item: Item);
}

/// The shelf the game uses, if it has one. Insert it before the first frame. Without
/// one nothing is kept for the next run, and nothing is said about it.
#[derive(Resource, Debug, Default)]
pub struct Storage {
    shelf: Option<Box<dyn Shelf>>,
    is_stuck: bool,
}

impl Storage {
    /// Keeps things on `shelf`.
    #[must_use]
    pub fn new(shelf: impl Shelf) -> Self {
        Self {
            shelf: Some(Box::new(shelf)),
            is_stuck: false,
        }
    }

    /// Whether there is a shelf, whatever it can keep.
    pub(in crate::game) const fn is_there(&self) -> bool {
        self.shelf.is_some()
    }

    pub(in crate::game) fn read(&self, item: Item) -> Option<Vec<u8>> {
        self.shelf.as_ref()?.read(item)
    }

    pub(in crate::game) fn write(&mut self, item: Item, bytes: &[u8]) {
        if let Some(shelf) = &mut self.shelf {
            let is_kept = shelf.write(item, bytes);
            if item == Item::Game {
                self.is_stuck = !is_kept;
            }
        }
    }

    pub(in crate::game) fn clear(&mut self, item: Item) {
        if let Some(shelf) = &mut self.shelf {
            shelf.clear(item);
        }
    }

    /// Whether the game could not be kept when it last should have been.
    pub(in crate::game) const fn is_stuck(&self) -> bool {
        self.is_stuck
    }
}
