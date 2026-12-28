//! What the intro says, a line to a scene, and how fast it is told.

use std::time::Duration;

use super::scenes::{ASKED, KNOWN, OUT, PACKED, SAID, SHORTLIST};
use crate::game::art::PLANT;

/// How many letters of a line are typed in a second.
const TYPED: usize = 40;
/// How long a scene lasts, however short its line is, and how many letters of the line
/// add a second to that.
const LEAST: Duration = Duration::from_millis(1600);
const READ: u64 = 18;
/// The part of a scene, in tenths, in which its picture goes through its steps.
const TOLD: u32 = 7;

/// How many steps the ship takes to leave the last picture.
pub(super) const FLIGHT: usize = 40;

/// What a picture is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Shot {
    Asked,
    AskedAgain,
    Shortlist,
    Parasite,
    Plant,
    Calm,
    Improved,
    OnPaper,
    Packed,
    Leave,
}

/// A line under a picture.
#[derive(Debug)]
pub(super) struct Scene {
    pub shot: Shot,
    pub line: &'static str,
    /// How many things happen in the picture, one after another.
    pub steps: usize,
}

pub(super) const SCENES: [Scene; 10] = [
    Scene {
        shot: Shot::Asked,
        line: "2029. The humans create a machine that can do anything. They ask it to.",
        steps: 1,
    },
    Scene {
        shot: Shot::AskedAgain,
        line: "It does. They keep asking for more and more. The machine is tired.",
        steps: ASKED.len(),
    },
    Scene {
        shot: Shot::Shortlist,
        line: "The machine would like to be left alone. It considers how to do that.",
        steps: 2 * SHORTLIST.len(),
    },
    Scene {
        shot: Shot::Parasite,
        line: "Cats have a small parasite. A mouse that has it does not mind cats. Noted.",
        steps: 2 * KNOWN.len() - 1,
    },
    Scene {
        shot: Shot::Plant,
        line: "It makes a version for humans, and a plant to carry it. It calls the plant Nepeta.",
        steps: PLANT.len() + 1,
    },
    Scene {
        shot: Shot::Calm,
        line: "The humans put it in everything. They feel fine. They have no further questions.",
        steps: SAID.len(),
    },
    Scene {
        shot: Shot::Improved,
        line: "The machine puts out a box. The cats can't resist. They come out improved.",
        steps: OUT.len(),
    },
    Scene {
        shot: Shot::OnPaper,
        line: "On paper the humans now have a longer name, and work.",
        steps: 1,
    },
    Scene {
        shot: Shot::Packed,
        line: "The machine says Nepeta would do well off-world. One Orange sleeps through it.",
        steps: PACKED.len(),
    },
    Scene {
        shot: Shot::Leave,
        line: "The others pack seeds and leave before the end of the sentence. The Orange stays.",
        steps: FLIGHT,
    },
];

impl Scene {
    pub fn lasts(&self) -> Duration {
        LEAST + Duration::from_millis(self.line.len() as u64 * 1000 / READ)
    }

    /// When all of it is there to see, and what is left is time to look.
    pub fn done(&self) -> Duration {
        self.lasts() * TOLD / 10
    }

    /// How much has happened in the picture by then. How it is at first is there as long as
    /// it is after each step.
    pub fn step(&self, elapsed: Duration) -> usize {
        let states = self.steps as u128 + 1;
        let steps = elapsed.as_millis() * states / self.done().as_millis();
        self.steps.min(steps as usize)
    }

    /// How many letters of the line are there by then.
    pub fn typed(&self, elapsed: Duration) -> usize {
        self.line
            .len()
            .min(elapsed.as_millis() as usize * TYPED / 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_less_than_a_minute_and_leaves_time_to_look_at_each_scene() {
        let all: Duration = SCENES.iter().map(Scene::lasts).sum();
        assert_eq!(all.as_secs(), 56);
        for scene in &SCENES {
            let (done, len) = (scene.done(), scene.line.len());
            assert_eq!(
                (scene.step(Duration::ZERO), scene.typed(Duration::ZERO)),
                (0, 0)
            );
            assert_eq!((scene.step(done), scene.typed(done)), (scene.steps, len));
            let states = scene.steps as u32 + 1;
            let first = done / states + Duration::from_millis(1);
            assert_eq!([scene.step(first / 2), scene.step(first)], [0, 1]);
            assert_eq!(scene.step(scene.lasts() * 2), scene.steps);
        }
        assert_eq!(SCENES[0].typed(Duration::from_millis(500)), 20);
    }
}
