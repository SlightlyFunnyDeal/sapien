//! For tests: a room and the lines into it, without a network and without a clock.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{ClientMsg, Kept, Line, News, Room, ServerMsg, Who, pack, read};

/// A room whose people are clients in the same test.
#[derive(Debug, Clone)]
pub struct Hall(Arc<Mutex<Inside>>);

#[derive(Debug)]
struct Inside {
    room: Room,
    lines: HashMap<Who, Ended>,
    /// Every frame anybody was told, end to end.
    frames: Vec<Vec<u8>>,
    /// The games that were played to their end.
    kept: Vec<Kept>,
}

/// The room's end of a line.
#[derive(Debug)]
struct Ended {
    news: VecDeque<News>,
    is_cut: bool,
}

/// A client's end of a line into a hall.
#[derive(Debug, Clone)]
pub struct Way {
    who: Who,
    hall: Hall,
}

impl Hall {
    /// Opens the doors of `room`.
    #[must_use]
    pub fn new(room: Room) -> Self {
        Self(Arc::new(Mutex::new(Inside {
            room,
            lines: HashMap::new(),
            frames: Vec::new(),
            kept: Vec::new(),
        })))
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Has a look at the room.
    pub fn look<T>(&self, look: impl FnOnce(&mut Room) -> T) -> T {
        look(&mut self.inside().room)
    }

    /// The line of the person this number stands for, for the first time or again.
    #[must_use]
    pub fn line(&self, who: u8) -> Way {
        let who = Who([who; 32]);
        let line = Ended {
            news: VecDeque::from([News::Open]),
            is_cut: false,
        };
        self.inside().lines.insert(who, line);
        Way {
            who,
            hall: self.clone(),
        }
    }

    /// Cuts somebody's line, or has it lead here again.
    pub fn cut(&self, who: u8, is_cut: bool) {
        let who = Who([who; 32]);
        let mut inside = self.inside();
        if is_cut {
            inside.room.lose(who);
        }
        if let Some(line) = inside.lines.get_mut(&who) {
            line.is_cut = is_cut;
            line.news.push_back(if is_cut {
                News::Lost("cut".into())
            } else {
                News::Open
            });
        }
    }

    /// Has this come out of somebody's line, whatever the room says.
    pub fn tell(&self, who: u8, news: News) {
        if let Some(line) = self.inside().lines.get_mut(&Who([who; 32])) {
            line.news.push_back(news);
        }
    }

    /// Lets a tick's time pass, and hands out what the room says. When a game is over the
    /// next one gets a seed of its own.
    ///
    /// # Panics
    ///
    /// When something can't go over a line.
    pub fn tick(&self) {
        let mut inside = self.inside();
        let Inside {
            room,
            lines,
            frames,
            kept,
        } = &mut *inside;
        for (who, message) in room.tick() {
            let frame = pack(&message).expect("a message fits in a frame");
            let message: ServerMsg = read(&mut frame.as_slice()).expect("it makes sense");
            frames.push(frame);
            if let Some(line) = lines.get_mut(&who).filter(|line| !line.is_cut) {
                line.news.push_back(News::Said(message));
            }
        }
        kept.extend(room.again(kept.len() as u64));
    }

    /// The games that were played to their end, oldest first.
    #[must_use]
    pub fn kept(&self) -> Vec<Kept> {
        self.inside().kept.clone()
    }

    /// Everything anybody has been told, as bytes.
    #[must_use]
    pub fn frames(&self) -> Vec<Vec<u8>> {
        self.inside().frames.clone()
    }
}

impl Line for Way {
    fn send(&mut self, message: ClientMsg) {
        let mut inside = self.hall.inside();
        let Inside { room, lines, .. } = &mut *inside;
        let Some(line) = lines.get_mut(&self.who).filter(|line| !line.is_cut) else {
            return;
        };
        match message {
            ClientMsg::Hello(hello) => {
                if hello.is_open && room.welcome(self.who, hello.cat, hello.opening.mode) {
                    return;
                }
                if let Err(denial) = room.enter(self.who, hello.name, hello.cat) {
                    line.news.push_back(News::Said(ServerMsg::Denied(denial)));
                    // Nothing follows on it, as a server closes such a line.
                    line.is_cut = true;
                }
            }
            message => room.hear(self.who, &message),
        }
    }

    fn poll(&mut self) -> Option<News> {
        let mut inside = self.hall.inside();
        inside.lines.get_mut(&self.who)?.news.pop_front()
    }
}
