//! What a trader on their turn does out on the plots.

use super::Input;
use super::colony::{Plot, PlotId, Plotting, Worker};
use super::turn::{Around, Deed, Hands, Refusal, Turn};

impl Turn {
    /// What Space would do on the plot `at`.
    pub(in crate::sim) fn offer_on_plot(
        &self,
        at: PlotId,
        around: &Around,
    ) -> Result<Deed, Refusal> {
        let plot = around.colony.plot(at);
        let is_theirs = plot.owner == Some(self.seat);
        match self.hands {
            Hands::Survey if around.secrets.knows(self.seat, at) => Err(Refusal::Done),
            Hands::Survey => Ok(Deed::Read),
            Hands::Human { .. } if !is_theirs => Err(Refusal::NotYours),
            Hands::Human { job: None, .. } => Err(Refusal::Unequipped),
            Hands::Human { .. } => Ok(Deed::Place),
            Hands::Empty if is_theirs && plot.human.is_some() => Ok(Deed::PickUp),
            Hands::Empty => Err(Refusal::Nothing),
        }
    }

    /// The plot under the cat, if it is outside and somebody works there.
    fn at_work<'a>(&self, around: &'a Around) -> Result<&'a Plot, Refusal> {
        let plot = around.colony.plot(self.plot().ok_or(Refusal::Nothing)?);
        plot.human.map(|_| plot).ok_or(Refusal::NobodyHere)
    }

    /// Whether the human under the cat can be asked this, and what comes of it.
    pub(in crate::sim) fn offer_to_tend(
        &self,
        input: Input,
        around: &Around,
    ) -> Result<Deed, Refusal> {
        match input {
            Input::Overwork => self.overwork(around),
            Input::Inspect => self.inspect(around),
            Input::Incite => self.incite(around),
            Input::Walk(_) | Input::Act => Err(Refusal::Nothing),
        }
    }

    /// Whether the human here can work late.
    fn overwork(&self, around: &Around) -> Result<Deed, Refusal> {
        match self.at_work(around)? {
            plot if plot.owner != Some(self.seat) => Err(Refusal::NotYours),
            plot if plot.is_buried() => Err(Refusal::Buried),
            plot if plot.is_overworked() => Err(Refusal::Done),
            _ if around.colony.round >= around.rules.rounds => Err(Refusal::LastRound),
            _ => Ok(Deed::Overwork),
        }
    }

    /// Whether there is a human here to inspect, whoever owns the plot.
    fn inspect(&self, around: &Around) -> Result<Deed, Refusal> {
        let was_plotting = self.at_work(around)?.is_plotting();
        Ok(Deed::Inspect { was_plotting })
    }

    /// Whether the human here can be stirred up: once a turn, and nobody does it to
    /// their own.
    fn incite(&self, around: &Around) -> Result<Deed, Refusal> {
        let human = self.at_work(around)?;
        match human.owner {
            Some(seat) if seat == self.seat => Err(Refusal::Yours),
            _ if self.has_incited || human.is_incited() => Err(Refusal::Done),
            _ => Ok(Deed::Incite),
        }
    }

    /// Does something with the plot under the cat: surveys it, or changes the
    /// human there for the one the cat has. Either of them may be nobody.
    pub(in crate::sim) fn work(&mut self, around: &mut Around) {
        let Some(here) = self.plot() else {
            return;
        };
        let brought = match self.hands {
            Hands::Survey => {
                around.secrets.survey(self.seat, here);
                self.hands = Hands::Empty;
                return;
            }
            Hands::Human {
                job,
                upgrades,
                had_soup,
            } => job.map(|job| Worker {
                upgrades,
                had_soup,
                ..Worker::new(job)
            }),
            Hands::Empty => None,
        };
        let plot = around.colony.plot_mut(here);
        let was = std::mem::replace(&mut plot.human, brought);
        self.hands = was.map_or(Hands::Empty, |human| Hands::Human {
            // Sand ruins an outfit.
            job: (!human.is_buried).then_some(human.job),
            upgrades: human.upgrades,
            had_soup: human.had_soup,
        });
        // What the last one made is not this one's.
        plot.produced = 0;
    }

    /// Has the human under the cat work late, stirs them up, or puts a stop to
    /// what they were up to. Everyone else hears of it.
    pub(in crate::sim) fn tend(&mut self, deed: Deed, around: &mut Around) {
        let Some(here) = self.plot() else {
            return;
        };
        let plot = around.colony.plot_mut(here);
        let (Some(human), rules) = (&mut plot.human, &around.rules.unrest) else {
            return;
        };
        match deed {
            Deed::Overwork => {
                human.is_overworked = true;
                around.secrets.stir(rules.overwork.into());
            }
            Deed::Inspect { was_plotting: true } => {
                human.plotting = Plotting::No;
                around.secrets.stir(-i32::from(rules.calmed));
            }
            Deed::Incite => {
                human.plotting = Plotting::Incited;
                self.has_incited = true;
                around.secrets.stir(rules.incite.into());
            }
            _ => {}
        }
    }
}
